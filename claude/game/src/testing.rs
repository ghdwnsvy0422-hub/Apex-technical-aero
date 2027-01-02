use crate::game::portrait;
use crate::growth::{Growth, POWERS};
use crate::pair::{bite, Moment, Part, Place};
use crate::pits;
use crate::race::{fading, scheme, Race, TANK};
use crate::report::{corners, Corner};
use crate::rival::{Course, Forecast, Ladder, Rival};
use crate::setup::{best, changes, proven_at, Lost, Setup, Step, Tune};
use crate::sim::{Car, TICK};
use crate::track::Track;
use crate::tyres::{Compound, Law, Tyres};
use crate::weather::{Sky, Turns, Weather};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard, OnceLock};
use crate::host::thread;

const LAPS: usize = 3;
const LONGEST: f32 = 200.0;
const LAUNCH: f32 = 30.0;
const SEED: u32 = 1;
#[cfg(not(target_arch = "wasm32"))]
const DRIVERS: usize = 4;
const REMEMBERED: usize = 64;
const WORTH: f32 = 0.05;
const AIMED: f32 = 0.03;
const SEEN: f32 = 0.02;
const NEARLY: f32 = 0.45;
const USUAL_LAPS: u32 = 5;
const MOST_LAPS: u32 = 80;
const MARKS: usize = 512;
const COMING: f32 = 110.0;
const GOING: f32 = 140.0;
const MOST_ROAD: f32 = 500.0;
const APPROACH: f32 = 45.0;
const MOST_OF_IT: f32 = 0.6;
const BLINK: usize = 4;

type Road = Vec<[f32; 2]>;

#[derive(Clone, PartialEq, Debug)]
pub struct Shift {
    pub gaps: Vec<f32>,
    pub speeds: Vec<[f32; 2]>,
    pub corners: Vec<(usize, f32, f32)>,
}

impl Shift {
    fn new(own: &[[f32; 2]], before: &[[f32; 2]], corners: &[Corner], length: f32) -> Shift {
        let gaps: Vec<f32> = own.iter().zip(before).map(|(own, before)| own[0] - before[0]).collect();
        let middle = |k: usize| gaps[k].clamp(gaps[k - 1].min(gaps[k + 1]), gaps[k - 1].max(gaps[k + 1]));
        let gaps: Vec<f32> = (0..gaps.len()).map(|k| if k == 0 || k + 1 == gaps.len() { gaps[k] } else { middle(k) }).collect();
        let speeds = own.iter().zip(before).map(|(own, before)| [own[1], before[1]]).collect();
        let last = gaps.len() - 1;
        let at = |s: f32| {
            let place = s.rem_euclid(length) / length * last as f32;
            let k = (place as usize).min(last - 1);
            gaps[k] + (gaps[k + 1] - gaps[k]) * (place - k as f32)
        };
        let across = |corner: &Corner| at(corner.to) - at(corner.from) + if corner.to < corner.from { gaps[last] } else { 0.0 };
        let middle = |corner: &Corner| (corner.from + (corner.to - corner.from).rem_euclid(length) * 0.5).rem_euclid(length) / length;
        let corners = corners.iter().map(|corner| (corner.number, middle(corner), across(corner))).collect();
        Shift { gaps, speeds, corners }
    }

    pub fn key(&self) -> Option<(usize, f32, f32)> {
        [true, false].into_iter().filter_map(|won| self.most(won)).max_by(|a, b| a.2.abs().total_cmp(&b.2.abs()))
    }

    pub fn most(&self, won: bool) -> Option<(usize, f32, f32)> {
        let side = if won { -1.0 } else { 1.0 };
        self.corners.iter().copied().filter(|(.., gap)| gap * side > SEEN).max_by(|a, b| (a.2 * side).total_cmp(&(b.2 * side)))
    }
}

pub struct Ground {
    corners: Vec<Corner>,
    track: Track,
    kinds: Vec<Option<usize>>,
    law: Arc<Law>,
    fades: Arc<Vec<(f32, f32)>>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Day {
    pub level: f32,
    pub laps: u32,
    pub water: f32,
    pub growth: [u32; POWERS],
}

impl Day {
    pub fn dry(level: f32, laps: u32) -> Day {
        Day { level, laps, water: 0.0, growth: [0; POWERS] }
    }
}

impl Ground {
    pub fn new(track: Track) -> Ground {
        let course = Course::new(&track);
        let ladder = course.ladder(&best(&course).0.tune());
        let stop = pits::loss(&track, &ladder);
        let law = Arc::new(Law::new(&ladder, USUAL_LAPS, stop));
        let fades = Arc::new((1..=MOST_LAPS).map(|laps| fading(&Law::new(&ladder, laps, stop), laps, stop)).collect());
        Ground { corners: corners(&track), kinds: course.kinds().to_vec(), track, law, fades }
    }

    pub fn test(&self, setup: &Setup, day: &Day) -> Option<Forecast> {
        self.drive_tuned(grown(setup, day.growth), day.level, day.water).map(|told| worn(told, &self.fades, day.laps))
    }

    pub fn raced(&self, told: Forecast, laps: u32) -> f32 {
        worn(told, &self.fades, laps).race()
    }

    pub fn drive(&self, setup: &Setup, level: f32, water: f32) -> Option<Forecast> {
        self.drive_tuned(setup.tune(), level, water)
    }

    pub fn drive_tuned(&self, tune: Tune, level: f32, water: f32) -> Option<Forecast> {
        self.traced(tune, level, water, false).map(|(told, ..)| told)
    }

    fn traced(&self, tune: Tune, level: f32, water: f32, filmed: bool) -> Option<(Forecast, Road, Vec<Moment>)> {
        let track = &self.track;
        let mut rival = Rival::new(Arc::new(Arc::new(Ladder::tuned(track, &tune)).pace(level)), SEED);
        let mut car = Car::on_grid(track, 0.0, track.at(0.0).line);
        (car.tune, car.water) = (tune, water);
        car.tyres = Tyres::new(if water > 0.0 { Compound::fitting(water) } else { Compound::Soft }, self.law.clone());
        car.velocity = car.forward() * LAUNCH;
        let mut last = 0.0;
        let mut lap: Option<Forecast> = None;
        let (mut best, mut clock, mut laps): (Option<(Forecast, Road, Vec<Moment>)>, f32, usize) = (None, 0.0, 0);
        let (mut trail, mut ticks): (Vec<Moment>, usize) = (Vec::new(), 0);
        let mut marks: Road = Vec::new();
        while laps <= LAPS {
            car.controls = rival.alone(&car, track);
            car.step(track);
            clock += TICK;
            let used = std::mem::take(&mut car.tyres.used).iter().sum::<f32>() / 4.0;
            if clock > LONGEST {
                return None;
            }
            let s = track.locate(car.position.x, car.position.z, Some(car.track_index())).s;
            let speed = car.velocity.length();
            if last > track.length * 0.75 && s < track.length * 0.25 {
                let over = s / speed.max(1.0);
                if let Some(done) = lap.map(|lap| Forecast { lap: clock - over, heat: lap.heat / clock.max(1.0), ..lap }).filter(|done| best.as_ref().is_none_or(|(best, ..)| done.lap < best.lap)) {
                    marks.push([done.lap, speed]);
                    best = Some((done, std::mem::take(&mut marks), std::mem::take(&mut trail)));
                }
                (lap, clock, laps) = (Some(Forecast { lap: 0.0, top: 0.0, bends: 0.0, straights: 0.0, used: 0.0, tyres: 0.0, corners: [0.0; 3], heat: 0.0 }), over, laps + 1);
                car.boost = TANK * tune.surge;
                marks.clear();
                trail.clear();
            }
            last = s;
            ticks += 1;
            if filmed && lap.is_some() && ticks % BLINK == 0 {
                trail.push(Moment { clock, along: s, car: portrait(&car, (0, 0), car.tyres.compound.index()), velocity: car.velocity, engine: (car.rpm, car.controls.throttle, car.gear as usize) });
            }
            while lap.is_some() && marks.len() < MARKS && marks.len() as f32 * track.length / MARKS as f32 <= s {
                marks.push([clock - (s - marks.len() as f32 * track.length / MARKS as f32) / speed.max(1.0), speed]);
            }
            if let Some(lap) = &mut lap {
                lap.top = lap.top.max(speed);
                lap.used += used;
                lap.heat += car.tyres.heat.iter().sum::<f32>() * 0.25 * TICK;
                match self.kinds[(s / track.step) as usize % self.kinds.len()] {
                    Some(kind) => {
                        lap.bends += TICK;
                        lap.corners[kind] += TICK;
                    }
                    None => lap.straights += TICK,
                }
            }
        }
        best
    }
}

fn grown(setup: &Setup, power: [u32; POWERS]) -> Tune {
    Growth::of(power).on(setup.tune())
}

fn worn(told: Forecast, fades: &[(f32, f32)], laps: u32) -> Forecast {
    let (usual, more) = fades[laps.clamp(1, MOST_LAPS) as usize - 1];
    Forecast { tyres: usual + more * (told.used - 1.0), ..told }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Wish {
    circuit: String,
    setup: [u32; 9],
    level: u32,
    water: u32,
    growth: [u32; POWERS],
}

impl Wish {
    fn new(circuit: &str, setup: &Setup, day: &Day) -> Wish {
        let Setup { aero, gearbox, suspension, energy, wing, ratio, balance, height, pressure } = setup.sane();
        let trim = |value: f32| ((value + 1.0) * 100.0).round() as u32;
        Wish { circuit: circuit.into(), setup: [aero as u32, gearbox as u32, suspension as u32, energy as u32, trim(wing), trim(ratio), trim(balance), trim(height), trim(pressure)], level: day.level.round() as u32, water: (day.water * 100.0).round() as u32, growth: day.growth }
    }
}

#[derive(Default)]
struct Board {
    waiting: Vec<(Wish, Setup)>,
    driving: HashSet<Wish>,
    done: HashMap<Wish, Option<(Forecast, Road)>>,
    corners: HashMap<String, (Vec<Corner>, f32)>,
    fades: HashMap<String, Arc<Vec<(f32, f32)>>>,
    closed: bool,
}

type Shared = (Mutex<Board>, Condvar);

pub struct Bench(Arc<Shared>);

fn locked(shared: &Shared) -> MutexGuard<'_, Board> {
    shared.0.lock().unwrap_or_else(|broken| broken.into_inner())
}

type Rules = (Arc<Law>, f32, Arc<Ladder>);
type Asked = (String, u32, bool);

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shelter {
    pub turns: Turns,
    pub stop: f32,
    pub soaked: f32,
}

pub fn shelter(circuit: &str, day: &Day) -> Option<Shelter> {
    let (_, stop, ladder) = rules(circuit, day)?;
    let water = Weather::sample(Sky::Rain).water(0.0);
    let lap = |compound: Compound| ladder.lap(compound.hold(water));
    Some(Shelter { turns: Turns::over(day.laps, ladder.lap(1.0)), stop, soaked: lap(Compound::Hard) - lap(Compound::fitting(water)) })
}

pub fn stops(circuit: &str, day: &Day, setup: &Setup, start: Compound) -> Option<Vec<(u32, Compound)>> {
    rules(circuit, day).map(|(law, stop, _)| scheme(&law, day.laps, stop, grown(setup, day.growth).wear, start))
}

fn rules(circuit: &str, day: &Day) -> Option<Rules> {
    static KNOWN: LazyLock<Mutex<HashMap<Asked, Option<Rules>>>> = LazyLock::new(Default::default);
    let known = || KNOWN.lock().unwrap_or_else(|broken| broken.into_inner());
    let asked = (circuit.to_string(), day.laps, proven_at(circuit, day.level) == proven_at(circuit, 0.0));
    let found = known().get(&asked).cloned();
    let Some(rules) = found else {
        known().insert(asked.clone(), None);
        let level = day.level;
        thread::spawn(move || {
            let rules = std::panic::catch_unwind(|| Track::named(&asked.0).ok().map(|track| Race::rules(&track, level, asked.1))).ok().flatten();
            known().insert(asked, rules);
        });
        return None;
    };
    rules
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

#[cfg(not(target_arch = "wasm32"))]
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
        try_one(shared, wish, setup);
    }
}

fn try_one(shared: &Shared, wish: Wish, setup: Setup) {
    let found = std::panic::catch_unwind(|| ground(&wish.circuit).map(|ground| (ground.traced(grown(&setup, wish.growth), wish.level as f32, wish.water as f32 / 100.0, false).map(|(told, road, _)| (told, road)), ground))).ok().flatten();
    let mut board = locked(shared);
    board.driving.remove(&wish);
    let told = found.and_then(|(told, ground)| {
        board.fades.insert(wish.circuit.clone(), ground.fades.clone());
        board.corners.entry(wish.circuit.clone()).or_insert_with(|| (ground.corners.clone(), ground.track.length));
        told
    });
    board.done.insert(wish, told);
}

pub fn watched(circuit: &str, setups: [Setup; 2], day: &Day) -> Option<(Place, [Vec<Moment>; 2])> {
    let ground = ground(circuit)?;
    let [own, before] = crate::host::thread::scope(|both| {
        let ground = &ground;
        setups.map(|setup| both.spawn(move || ground.traced(grown(&setup, day.growth), day.level.round(), day.water, true))).map(|run| run.join().ok().flatten())
    });
    let (own, before) = own.zip(before)?;
    let length = ground.track.length;
    let shift = Shift::new(&own.1, &before.1, &ground.corners, length);
    let (number, _, won) = shift.key().filter(|(.., gap)| gap.abs() > SEEN * 0.5)?;
    let corner = ground.corners.iter().find(|corner| corner.number == number)?;
    let to = if corner.to < corner.from { length } else { corner.to };
    let (from, to) = ((corner.from - COMING).max(0.0), (to + GOING).min(length));
    let last = shift.gaps.len() - 1;
    let gap = |s: f32| shift.gaps[((s / length * last as f32) as usize).min(last)] * won.signum();
    let starts = (0..).map(|k| from + k as f32 * 10.0).take_while(|start| start + MOST_ROAD <= to);
    let start = starts.max_by(|a, b| (gap(a + MOST_ROAD) - gap(*a)).total_cmp(&(gap(b + MOST_ROAD) - gap(*b))));
    let (from, to) = start.map_or((from, to), |start| (start, start + MOST_ROAD));
    let bites = [&own.2, &before.2].map(|seen| {
        let inside = |s: f32| seen.partition_point(|moment| moment.along <= s);
        bite(&seen[inside(from)..inside(to)])
    });
    let won = |start: f32| (gap(to) - gap(start)).max(0.0);
    let late = bites.into_iter().flatten().reduce(f32::min).map(|bite| from.max(bite - APPROACH));
    let late = late.filter(|late| won(*late) >= won(from) * MOST_OF_IT);
    let begun = late.unwrap_or(from);
    let near = |moment: &&Moment| (corner.from..=corner.to.max(to)).contains(&moment.along);
    let slowest = own.2.iter().filter(near).min_by(|a, b| a.velocity.length().total_cmp(&b.velocity.length())).map_or(from, |moment| moment.along);
    let part = match slowest {
        _ if late.is_some() => Part::Through,
        slowest if slowest > (from + to) * 0.5 || bites.iter().any(Option::is_some) || corner.to < corner.from => Part::Before,
        _ => Part::After,
    };
    let from = begun;
    let settled = |mut seen: Vec<Moment>| {
        seen.truncate(seen.partition_point(|moment| moment.along <= to));
        seen.drain(..seen.partition_point(|moment| moment.along <= from).saturating_sub(1));
        let first = *seen.first()?;
        let entered = first.clock - (first.along - from) / first.velocity.length().max(1.0);
        seen.iter_mut().for_each(|moment| moment.clock -= entered);
        Some(seen)
    };
    Some((Place { number, part }, [settled(own.2)?, settled(before.2)?]))
}

type Loss = Arc<OnceLock<Option<f32>>>;

pub fn lost(circuit: &str, setup: &Setup, level: f32) -> Option<f32> {
    static KNOWN: Mutex<Vec<(String, Setup, f32, Loss)>> = Mutex::new(Vec::new());
    let right = proven_at(circuit, level)?;
    if *setup == right {
        return Some(0.0);
    }
    let loss = {
        let mut known = KNOWN.lock().unwrap_or_else(|broken| broken.into_inner());
        let at = known.iter().position(|(place, tried, hard, _)| place == circuit && tried == setup && *hard == level).unwrap_or_else(|| {
            if known.len() >= REMEMBERED {
                known.remove(0);
            }
            known.push((circuit.into(), *setup, level, Default::default()));
            known.len() - 1
        });
        known[at].3.clone()
    };
    *loss.get_or_init(|| worked_out(circuit, setup, &right, level))
}

fn worked_out(circuit: &str, setup: &Setup, right: &Setup, level: f32) -> Option<f32> {
    let ground = ground(circuit)?;
    let lap = |setup: &Setup| ground.drive(setup, level, 0.0).map(|told| told.lap);
    Some((lap(setup)? - lap(right)?).max(0.0))
}

impl Default for Bench {
    fn default() -> Bench {
        let shared: Arc<Shared> = Default::default();
        #[cfg(not(target_arch = "wasm32"))]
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
    pub fn want(&self, circuit: &str, setups: &[Setup], day: &Day) {
        self.want_each(circuit, setups.iter().map(|setup| (*setup, *day)));
    }

    pub fn want_each(&self, circuit: &str, wishes: impl Iterator<Item = (Setup, Day)>) {
        let mut board = locked(&self.0);
        board.waiting.clear();
        for (setup, day) in wishes {
            let wish = Wish::new(circuit, &setup, &day);
            if !board.done.contains_key(&wish) && !board.driving.contains(&wish) && board.waiting.iter().all(|(known, _)| *known != wish) {
                board.waiting.push((wish, setup));
            }
        }
        self.0 .1.notify_all();
    }

    pub fn turn(&self) {
        let mut board = locked(&self.0);
        if board.waiting.is_empty() {
            return;
        }
        let (wish, setup) = board.waiting.remove(0);
        board.driving.insert(wish.clone());
        drop(board);
        try_one(&self.0, wish, setup);
    }

    pub fn rest(&self) {
        locked(&self.0).waiting.clear();
    }

    pub fn told(&self, circuit: &str, setup: &Setup, day: &Day) -> Option<Forecast> {
        let board = locked(&self.0);
        let (told, _) = board.done.get(&Wish::new(circuit, setup, day))?.as_ref()?;
        Some(worn(*told, board.fades.get(circuit)?, day.laps))
    }

    pub fn shift(&self, circuit: &str, own: &Setup, before: &Setup, day: &Day) -> Option<Shift> {
        let board = locked(&self.0);
        let road = |setup: &Setup| Some(&board.done.get(&Wish::new(circuit, setup, day))?.as_ref()?.1).filter(|road| road.len() == MARKS + 1);
        let (corners, length) = board.corners.get(circuit)?;
        Some(Shift::new(road(own)?, road(before)?, corners, *length))
    }

    pub fn has_tried(&self, circuit: &str, setup: &Setup, day: &Day) -> bool {
        locked(&self.0).done.contains_key(&Wish::new(circuit, setup, day))
    }

    pub fn is_idle(&self) -> bool {
        let board = locked(&self.0);
        board.waiting.is_empty() && board.driving.is_empty()
    }

    pub fn tried(&self) -> usize {
        locked(&self.0).done.len()
    }

    pub fn step(&self, circuit: &str, setup: &Setup, day: &Day) -> Option<Step> {
        chosen(self.steps(circuit, setup, day), None)
    }

    pub fn steps(&self, circuit: &str, setup: &Setup, day: &Day) -> Vec<Step> {
        let Some(own) = self.told(circuit, setup, day) else { return Vec::new() };
        changes(setup)
            .into_iter()
            .filter_map(|change| Some((change, self.told(circuit, &change.on(*setup), day)?)))
            .map(|(change, then)| Step { change, gain: own.race() - then.race(), bends: own.bends - then.bends, straights: own.straights - then.straights, tyres: own.tyres - then.tyres })
            .filter(|step| step.gain > WORTH)
            .collect()
    }
}

pub fn chosen(steps: Vec<Step>, lost: Option<Lost>) -> Option<Step> {
    let most = steps.iter().copied().max_by(|a, b| a.gain.total_cmp(&b.gain))?;
    let aimed = |step: &&Step| lost.is_some_and(|lost| lost.won_by(step) > AIMED) && step.gain > most.gain * NEARLY;
    Some(steps.iter().filter(aimed).max_by(|a, b| a.gain.total_cmp(&b.gain)).copied().unwrap_or(most))
}
