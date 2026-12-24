use crate::rival::{Course, Forecast, Ladder, Rival};
use crate::setup::{changes, Setup, Step};
use crate::sim::{Car, TICK};
use crate::track::Track;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard};
use std::thread;

const LAPS: usize = 3;
const LONGEST: f32 = 200.0;
const LAUNCH: f32 = 30.0;
const SEED: u32 = 1;
const DRIVERS: usize = 4;
const WORTH: f32 = 0.05;

pub struct Ground {
    track: Track,
    bent: Vec<bool>,
}

impl Ground {
    pub fn new(track: Track) -> Ground {
        Ground { bent: Course::new(&track).bent(), track }
    }

    pub fn drive(&self, setup: &Setup, level: f32) -> Option<Forecast> {
        let (track, tune) = (&self.track, setup.tune());
        let mut rival = Rival::new(Arc::new(Arc::new(Ladder::tuned(track, &tune)).pace(level)), SEED);
        let mut car = Car::on_grid(track, 0.0, track.at(0.0).line);
        car.tune = tune;
        car.velocity = car.forward() * LAUNCH;
        let mut last = 0.0;
        let mut lap: Option<Forecast> = None;
        let (mut best, mut clock, mut laps): (Option<Forecast>, f32, usize) = (None, 0.0, 0);
        while laps <= LAPS {
            car.controls = rival.alone(&car, track);
            car.step(track);
            clock += TICK;
            if clock > LONGEST {
                return None;
            }
            let s = track.locate(car.position.x, car.position.z, Some(car.track_index())).s;
            let speed = car.velocity.length();
            if last > track.length * 0.75 && s < track.length * 0.25 {
                let over = s / speed.max(1.0);
                if let Some(done) = lap.map(|lap| Forecast { lap: clock - over, ..lap }).filter(|done| best.is_none_or(|best| done.lap < best.lap)) {
                    best = Some(done);
                }
                (lap, clock, laps) = (Some(Forecast { lap: 0.0, top: 0.0, bends: 0.0, straights: 0.0 }), over, laps + 1);
            }
            last = s;
            if let Some(lap) = &mut lap {
                lap.top = lap.top.max(speed);
                *if self.bent[(s / track.step) as usize % self.bent.len()] { &mut lap.bends } else { &mut lap.straights } += TICK;
            }
        }
        best
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Wish {
    circuit: String,
    setup: [u32; 7],
    level: u32,
}

impl Wish {
    fn new(circuit: &str, setup: &Setup, level: f32) -> Wish {
        let Setup { aero, gearbox, suspension, energy, wing, ratio, balance } = setup.sane();
        let trim = |value: f32| ((value + 1.0) * 100.0).round() as u32;
        Wish { circuit: circuit.into(), setup: [aero as u32, gearbox as u32, suspension as u32, energy as u32, trim(wing), trim(ratio), trim(balance)], level: level.round() as u32 }
    }
}

#[derive(Default)]
struct Board {
    waiting: Vec<(Wish, Setup)>,
    driving: HashSet<Wish>,
    done: HashMap<Wish, Option<Forecast>>,
    closed: bool,
}

type Shared = (Mutex<Board>, Condvar);

pub struct Bench(Arc<Shared>);

fn locked(shared: &Shared) -> MutexGuard<'_, Board> {
    shared.0.lock().unwrap_or_else(|broken| broken.into_inner())
}

fn ground(circuit: &str) -> Option<Arc<Ground>> {
    static LAST: LazyLock<Mutex<Option<(String, Arc<Ground>)>>> = LazyLock::new(Default::default);
    let mut last = LAST.lock().unwrap_or_else(|broken| broken.into_inner());
    if let Some((_, ground)) = last.as_ref().filter(|(known, _)| known == circuit) {
        return Some(ground.clone());
    }
    let ground = Arc::new(Ground::new(Track::named(circuit).ok()?));
    *last = Some((circuit.into(), ground.clone()));
    Some(ground)
}

fn work(shared: &Shared) {
    loop {
        let (wish, setup) = {
            let mut board = locked(shared);
            loop {
                if board.closed {
                    return;
                }
                if !board.waiting.is_empty() {
                    break;
                }
                board = shared.1.wait(board).unwrap_or_else(|broken| broken.into_inner());
            }
            let next = board.waiting.remove(0);
            board.driving.insert(next.0.clone());
            next
        };
        let found = std::panic::catch_unwind(|| ground(&wish.circuit).and_then(|ground| ground.drive(&setup, wish.level as f32))).ok().flatten();
        let mut board = locked(shared);
        board.driving.remove(&wish);
        board.done.insert(wish, found);
    }
}

impl Default for Bench {
    fn default() -> Bench {
        let shared: Arc<Shared> = Default::default();
        for _ in 0..(thread::available_parallelism().map_or(2, |n| n.get()) / 2).clamp(1, DRIVERS) {
            let shared = shared.clone();
            thread::spawn(move || work(&shared));
        }
        Bench(shared)
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let mut board = locked(&self.0);
        (board.closed, board.waiting) = (true, Vec::new());
        self.0 .1.notify_all();
    }
}

impl Bench {
    pub fn want(&self, circuit: &str, setups: &[Setup], level: f32) {
        let mut board = locked(&self.0);
        board.waiting.clear();
        for setup in setups {
            let wish = Wish::new(circuit, setup, level);
            if !board.done.contains_key(&wish) && !board.driving.contains(&wish) && board.waiting.iter().all(|(known, _)| *known != wish) {
                board.waiting.push((wish, *setup));
            }
        }
        self.0 .1.notify_all();
    }

    pub fn rest(&self) {
        locked(&self.0).waiting.clear();
    }

    pub fn told(&self, circuit: &str, setup: &Setup, level: f32) -> Option<Forecast> {
        locked(&self.0).done.get(&Wish::new(circuit, setup, level)).copied().flatten()
    }

    pub fn has_tried(&self, circuit: &str, setup: &Setup, level: f32) -> bool {
        locked(&self.0).done.contains_key(&Wish::new(circuit, setup, level))
    }

    pub fn tried(&self) -> usize {
        locked(&self.0).done.len()
    }

    pub fn step(&self, circuit: &str, setup: &Setup, level: f32) -> Option<Step> {
        let own = self.told(circuit, setup, level)?;
        changes(setup)
            .into_iter()
            .filter_map(|change| Some((change, self.told(circuit, &change.on(*setup), level)?)))
            .min_by(|a, b| a.1.lap.total_cmp(&b.1.lap))
            .map(|(change, then)| Step { change, gain: own.lap - then.lap, bends: own.bends - then.bends, straights: own.straights - then.straights })
            .filter(|step| step.gain > WORTH)
    }
}
