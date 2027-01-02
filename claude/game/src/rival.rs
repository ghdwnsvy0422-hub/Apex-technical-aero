use crate::race::TANK;
use crate::driver::steer_towards;
use crate::pits::Lane;
use crate::setup::Tune;
use crate::sim::{cornering_over, pull_with, stopping, Car, Controls, TICK};
use crate::track::{mix, smoothstep, Located, Track};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

pub const HARDEST: f32 = 100.0;
const SLOWEST: f32 = 1.235;
const EVENNESS: f32 = 0.014;
pub const LIMIT: f32 = 0.965;
const LOWEST: f32 = 0.24;
const RUNGS: usize = 24;
pub const TOP_SPEED: f32 = 99.0;
const LENGTH: f32 = 5.3;
const WIDTH: f32 = 1.95;
const BESIDE: f32 = 2.7;
const APART: f32 = 2.55;
const OUTSIDE: f32 = 0.5;
const KERBED: f32 = 1.5;
const LOCKED: f32 = 0.95;
const ROLLING: f32 = 9.0;
const WALLWARD: (f32, f32, f32) = (0.45, 0.6, 0.8);
const COMING: f32 = 0.6;
const GENTLY: f32 = 0.3;
const WAITING: (f32, f32) = (1.5, 4.0);
const ENOUGH: f32 = 2.3;
const ROOM: f32 = 1.3;
const TIGHTEST: f32 = 0.6;
const DRIFT: f32 = 3.0;
const CHASING: f32 = 1.2;
const BOOSTING: f32 = 50.0;
const PUSHING: f32 = 38.0;
const TURNS: [f32; 2] = [38.0, 58.0];
const APPROACH: f32 = 45.0;
const STRAIGHT: f32 = 0.0022;
const FRESH_MOTOR: f32 = 0.84;
const TIRED_MOTOR: f32 = 0.10;
const WOUND_UP: (f32, f32, f32) = (0.022, 0.060, 0.24);
const AROUND: f32 = 26.0;
const NARROWING: (f32, f32) = (0.015, 0.04);
const ELSEWHERE: f32 = 5.0;
const NOVICE: f32 = 1.154;
const EXPERT: f32 = 1.025;
const FORESIGHT: f32 = 0.45;
const MISSED: f32 = 1.2;
const MISSING: f32 = 0.08;
const BENDING: (f32, f32) = (0.012, 0.03);
const OFF_LINE: f32 = 0.07;
const STRAYING: f32 = 2.5;
const ATTACKING_WIDE: f32 = 0.05;
const RAID: (f32, f32) = (30.0, 260.0);
const HEAVY: f32 = 9.0;
const REACHING: f32 = 24.0;
const DIVE: f32 = 7.0;
const TOWED: f32 = 0.1;
const DIVING: f32 = 1.045;
const SPARE: f32 = 0.6;
const LAST_CALL: f32 = 32.0;
const SOON_ENOUGH: f32 = 60.0;
const KEEPING_ON: f32 = 3.0;
const EASY_BRAKING: f32 = 9.0;
const GRIPPY: f32 = 0.85;
const WASH: (f32, f32) = (0.018, 0.048);
const SWELL: f32 = 15.0;
const CREST: f32 = 1.6;
const LEANT: f32 = 0.2;
const NOSE: f32 = 1.0;
const ATTACKING: f32 = 14.0;
const ALONGSIDE: (f32, f32) = (1.8, 4.5);
const CLOSING: f32 = 0.45;
const HUNTING: f32 = 60.0;
const STRETCH: f32 = 50.0;
const WIDE: f32 = 0.9;
const CREEPING: f32 = 15.0;
const NEARBY: f32 = 40.0;
const PASSING: f32 = 2.7;
const BRUSH: f32 = 2.5;
const LAST_ENTRY: f32 = 0.35;
const GIVING_WAY: f32 = 2.5;
const SQUEEZED_IN: f32 = 6.0;
const BEHIND: f32 = 0.75;
const TURNING: f32 = 0.006;
const SQUEEZING: f32 = 3.6;
const LOOKING_BACK: usize = 3;
const LESSON: f32 = 0.96;
const SLIPPING: (f32, f32) = (0.088, 0.125);
const FLOWING: (f32, f32) = (30.0, 50.0);
const CATCHING: (f32, f32) = (0.07, 5.0);
const GENTLE: (f32, f32) = (3.0, 0.7);
const OPEN: (f32, f32) = (0.0015, 0.0040);
const PLOUGHING: f32 = 0.8;
const PACKED: f32 = 24.0;
const CROWDED: f32 = 0.018;
const PRESSING: f32 = 0.7;
const SPOILT: f32 = 0.74;
const RUN_WIDE: f32 = 4.2;
const REJOINING: f32 = 18.0;
const GAP_TO_REJOIN: f32 = 3.5;
const TIGHT: f32 = 42.0;
const CLUMSY: (f32, f32) = (0.030, 0.003);
const RASH: f32 = 0.004;
const SLIP_SECONDS: f32 = 2.4;
const COMMIT: f32 = 1.2;
const FILES: f32 = 1.6;
const SHARED_ARC: (f32, f32, f32) = (0.3, 5.0, 6.0);
const FILED: f32 = 1.5;
const SETTLED: f32 = 1.0;
const STAYING: f32 = 8.0;
const BUNCH: (usize, f32) = (4, 30.0);
const BUNCHING: f32 = 42.0;
const HAIRPIN: f32 = 24.0;
const LINK: f32 = 22.0;
const FADING: f32 = 6.0;
const TURNING_IN: (usize, f32) = (12, 6.0);
const CHORD: f32 = 8.0;
const LINKED: (f32, f32, f32) = (0.025, 0.040, 0.9);
pub const LAPPED: f32 = 0.6;
const BEND_REACH: usize = 6;

pub struct Pace {
    pub difficulty: f32,
    pub grip: f32,
    pub lap: f32,
    ladder: Arc<Ladder>,
}

pub struct Ladder {
    pub length: f32,
    step: f32,
    pub tune: Tune,
    rungs: Vec<Rung>,
    cramped: Arc<Vec<f32>>,
}

struct Rung {
    speed: Vec<f32>,
    most: Vec<f32>,
    lap: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Forecast {
    pub lap: f32,
    pub top: f32,
    pub bends: f32,
    pub straights: f32,
    pub used: f32,
    pub tyres: f32,
    pub corners: [f32; 3],
    pub heat: f32,
}

impl Forecast {
    pub fn race(&self) -> f32 {
        self.lap + self.tyres
    }
}

pub struct Course {
    pub length: f32,
    step: f32,
    bend: Vec<f32>,
    climb: Vec<f32>,
    swell: Vec<f32>,
    lean: Vec<[f32; 2]>,
    cramped: Arc<Vec<f32>>,
    rough: f32,
    laps: Mutex<HashMap<[u32; Tune::PARTS], f32>>,
    kinds: OnceLock<Vec<Option<usize>>>,
}

impl Course {
    pub fn new(track: &Track) -> Course {
        let n = track.samples.len();
        let climb = (0..n)
            .map(|i| {
                let (a, b) = (track.samples[(i + n - 3) % n].pos, track.samples[(i + 3) % n].pos);
                9.81 * (b.y - a.y) / a.distance(b).max(0.1)
            })
            .collect::<Vec<f32>>();
        let reach = ((SWELL / track.step) as usize).max(1);
        let swell = (0..n).map(|i| (climb[(i + reach) % n] - climb[(i + n - reach) % n]) / (9.81 * 2.0 * reach as f32 * track.step)).collect();
        let bend = bends(track);
        let lean = track.samples.iter().map(|sample| (sample.bank * sample.curvature.signum()).sin_cos().into()).collect();
        let cramped = Arc::new(cramped(track, &bend));
        Course { length: track.length, step: track.step, bend, climb, swell, lean, cramped, rough: track.rough, laps: Default::default(), kinds: OnceLock::new() }
    }

    pub fn ladder(&self, tune: &Tune) -> Ladder {
        let threads = crate::host::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, RUNGS);
        let rung = |k: usize| self.plan(mix(LOWEST, LIMIT, k as f32 / (RUNGS - 1) as f32), tune, FRESH_MOTOR);
        let rungs = crate::host::thread::scope(|scope| {
            let share = RUNGS.div_ceil(threads);
            let jobs: Vec<_> = (0..RUNGS).step_by(share).map(|from| scope.spawn(move || (from..(from + share).min(RUNGS)).map(rung).collect::<Vec<_>>())).collect();
            jobs.into_iter().flat_map(|job| job.join().unwrap()).collect()
        });
        Ladder { length: self.length, step: self.step, tune: *tune, rungs, cramped: self.cramped.clone() }
    }

    pub fn lap(&self, tune: &Tune) -> f32 {
        let key = tune.key();
        let known = || self.laps.lock().unwrap_or_else(|broken| broken.into_inner());
        if let Some(lap) = known().get(&key) {
            return *lap;
        }
        let lap = self.plan(LIMIT, tune, TIRED_MOTOR).lap;
        known().insert(key, lap);
        lap
    }

    pub fn forecast(&self, tune: &Tune, level: f32) -> Forecast {
        let plan = self.plan(LIMIT, tune, TIRED_MOTOR);
        let slower = mix(NOVICE, EXPERT, level.clamp(0.0, HARDEST) / HARDEST);
        let n = plan.speed.len();
        let (mut bends, mut straights, mut corners) = (0.0, 0.0, [0.0; 3]);
        let kinds = self.kinds();
        for i in 0..n {
            let spent = 2.0 * self.step / (plan.speed[i] + plan.speed[(i + 1) % n]) * slower;
            if let Some(kind) = kinds[i] {
                corners[kind] += spent;
            }
            *if self.bend[i] > STRAIGHT { &mut bends } else { &mut straights } += spent;
        }
        Forecast { lap: bends + straights, top: plan.speed.iter().copied().fold(0.0, f32::max), bends, straights, used: tune.wear, tyres: 0.0, corners, heat: 0.0 }
    }

    pub fn bent(&self) -> Vec<bool> {
        self.bend.iter().map(|k| *k > STRAIGHT).collect()
    }

    pub fn kinds(&self) -> &[Option<usize>] {
        self.kinds.get_or_init(|| {
            let speed = self.plan(LIMIT, &Tune::default(), TIRED_MOTOR).speed;
            let (n, reach) = (speed.len(), (APPROACH / self.step) as usize);
            let slowest = |i: usize| (0..=reach * 2).map(|k| speed[(i + n + k - reach) % n]).fold(f32::MAX, f32::min);
            (0..n).map(|i| (self.bend[i] > STRAIGHT).then(|| TURNS.iter().filter(|limit| slowest(i) > **limit).count())).collect()
        })
    }

    pub fn straights(&self, longest: f32) -> usize {
        let n = self.bend.len();
        let Some(corner) = self.bend.iter().position(|k| *k > STRAIGHT) else { return 1 };
        let (mut run, mut found) = (0, 0);
        for i in 1..=n {
            if self.bend[(corner + i) % n] > STRAIGHT {
                found += (run as f32 * self.step > longest) as usize;
                run = 0;
            } else {
                run += 1;
            }
        }
        found
    }

    fn plan(&self, grip: f32, tune: &Tune, motor: f32) -> Rung {
        let (bend, climb, step) = (&self.bend, &self.climb, self.step);
        let n = bend.len();
        let grip = grip * tune.clear(self.rough, 0.0);
        let hold = |v: f32, i: usize| cornering_over(v, tune, v * v * self.swell[i] * if self.swell[i] < 0.0 { CREST } else { 1.0 } + v * v * bend[i] * self.lean[i][0] * LEANT + 9.81 * (self.lean[i][1] - 1.0)) * grip * (1.0 - WOUND_UP.2 * smoothstep(WOUND_UP.0, WOUND_UP.1, bend[i]));
        let pushed = |v: f32, i: usize| (v * v * bend[i] * self.lean[i][1] - 9.81 * self.lean[i][0]).max(0.0);
        let mut speed: Vec<f32> = (0..n)
            .map(|i| {
                let (mut low, mut high) = (4.0, TOP_SPEED);
                for _ in 0..14 {
                    let v = (low + high) * 0.5;
                    if pushed(v, i) > hold(v, i) {
                        high = v;
                    } else {
                        low = v;
                    }
                }
                low
            })
            .collect();
        let spare = |v: f32, i: usize| (1.0 - (pushed(v, i) / hold(v, i)).min(1.0).powi(2)).sqrt();
        let slow = |speed: &mut Vec<f32>| {
            for i in (0..n).rev() {
                let next = (i + 1) % n;
                let v = speed[next];
                let loss = stopping(v, tune) * grip * spare(v, next).max(0.12) + climb[i];
                speed[i] = speed[i].min((v * v + 2.0 * loss.max(0.5) * step).sqrt());
            }
        };
        let mut most = speed.clone();
        (0..2).for_each(|_| slow(&mut most));
        for _ in 0..2 {
            for i in 0..n {
                let (v, next) = (speed[i], (i + 1) % n);
                let gain = pull_with(v, tune, motor).min(hold(v, i) * 0.5 * spare(v, i)) - climb[i];
                speed[next] = speed[next].min((v * v + 2.0 * gain * step).max(1.0).sqrt());
            }
            slow(&mut speed);
        }
        let lap = (0..n).map(|i| 2.0 * step / (speed[i] + speed[(i + 1) % n])).sum();
        Rung { speed, most, lap }
    }
}

impl Ladder {
    pub fn new(track: &Track) -> Ladder {
        Ladder::tuned(track, &Tune::default())
    }

    pub fn tuned(track: &Track, tune: &Tune) -> Ladder {
        Course::new(track).ladder(tune)
    }

    fn between(&self, grip: f32) -> (&Rung, &Rung, f32) {
        let place = ((grip - LOWEST) / (LIMIT - LOWEST) * (RUNGS - 1) as f32).clamp(0.0, (RUNGS - 1) as f32);
        let k = (place as usize).min(RUNGS - 2);
        (&self.rungs[k], &self.rungs[k + 1], place - k as f32)
    }

    pub fn lap(&self, share: f32) -> f32 {
        let (low, high, t) = self.between(LIMIT * share);
        mix(low.lap, high.lap, t)
    }

    pub fn speed(&self, s: f32, grip: f32) -> f32 {
        self.read(s, grip, |rung| &rung.speed)
    }

    pub fn most(&self, s: f32, grip: f32) -> f32 {
        self.read(s, grip, |rung| &rung.most)
    }

    fn read(&self, s: f32, grip: f32, of: impl Fn(&Rung) -> &Vec<f32>) -> f32 {
        let (low, high, t) = self.between(grip);
        let (low, high) = (of(low), of(high));
        let n = low.len();
        let place = s.rem_euclid(n as f32 * self.step) / self.step;
        let i = place as usize % n;
        let j = (i + 1) % n;
        let f = place.fract();
        mix(mix(low[i], low[j], f), mix(high[i], high[j], f), t)
    }

    fn cramped(&self, s: f32) -> f32 {
        self.cramped[(s / self.step) as usize % self.cramped.len()]
    }

    pub fn fastest(&self, s: f32) -> f32 {
        self.speed(s, LIMIT)
    }

    pub fn time(&self, difficulty: f32) -> f32 {
        let share = difficulty.clamp(0.0, HARDEST) / HARDEST;
        self.lap(1.0) * (mix(SLOWEST, 1.0, share) + EVENNESS * share * (1.0 - share))
    }

    pub fn level(&self, lap: f32) -> f32 {
        (0..=HARDEST as u32).map(|level| level as f32).min_by(|a, b| (self.time(*a) - lap).abs().total_cmp(&(self.time(*b) - lap).abs())).unwrap_or_default()
    }

    pub fn grip(&self, difficulty: f32) -> f32 {
        let wanted = self.time(difficulty);
        let k = (1..RUNGS - 1).find(|k| self.rungs[*k].lap <= wanted).unwrap_or(RUNGS - 1);
        let (slow, fast) = (self.rungs[k - 1].lap, self.rungs[k].lap);
        let place = (k - 1) as f32 + ((slow - wanted) / (slow - fast).max(1e-4)).clamp(0.0, 1.0);
        mix(LOWEST, LIMIT, place / (RUNGS - 1) as f32)
    }

    pub fn pace(self: &Arc<Self>, difficulty: f32) -> Pace {
        let difficulty = difficulty.clamp(0.0, HARDEST);
        Pace { difficulty, grip: self.grip(difficulty), lap: self.time(difficulty), ladder: self.clone() }
    }
}

impl Pace {
    pub fn new(track: &Track, difficulty: f32) -> Pace {
        Arc::new(Ladder::new(track)).pace(difficulty)
    }

    pub fn at(&self, s: f32) -> f32 {
        self.with(s, 1.0)
    }

    pub fn with(&self, s: f32, share: f32) -> f32 {
        self.ladder.speed(s, self.grip * share)
    }

    pub fn most(&self, s: f32, share: f32) -> f32 {
        self.ladder.most(s, self.grip * share)
    }
}

fn done(near: &[Near], me: usize) -> f32 {
    near.get(me).map_or(f32::MIN, |own| own.distance)
}

fn file(track: &Track, s: f32, side: f32) -> f32 {
    let most = (track.half_width - ROOM - FILES).max(0.0) * mix(1.0, SHARED_ARC.0, smoothstep(SHARED_ARC.1, SHARED_ARC.2, track.half_width));
    track.at(s).line.clamp(-most, most) + side * FILES
}

fn linked(track: &Track, s: f32) -> f32 {
    let [now, next] = [0.0, LINK].map(|ahead| track.at(s + ahead).curvature);
    if now * next < 0.0 { smoothstep(LINKED.0, LINKED.1, now.abs().min(next.abs())) } else { 0.0 }
}

fn curved(track: &Track, s: f32, path: &dyn Fn(f32) -> f32) -> f32 {
    let [a, b, c] = [-CHORD, 0.0, CHORD].map(|along| {
        let sample = track.at(s + along);
        sample.pos + sample.right * path(s + along)
    });
    arc(a, b, c)
}

fn arc(a: glam::Vec3, b: glam::Vec3, c: glam::Vec3) -> f32 {
    let (u, v) = (b - a, c - b);
    2.0 * (u.x * v.z - u.z * v.x).abs() / (u.length() * v.length() * (c - a).length()).max(1e-3)
}

fn bends(track: &Track) -> Vec<f32> {
    let n = track.samples.len();
    let line = |i: usize| track.samples[i % n].line_pos;
    (0..n)
        .map(|i| arc(line(i + n - BEND_REACH), line(i), line(i + BEND_REACH)))
        .collect()
}

fn cramped(track: &Track, bend: &[f32]) -> Vec<f32> {
    let n = track.samples.len();
    let reach = (AROUND / track.step) as usize;
    let most = |i: usize, of: &dyn Fn(usize) -> f32| (0..=2 * reach).map(|k| of((i + n + k - reach) % n)).fold(0.0, f32::max);
    (0..n)
        .map(|i| {
            let road = most(i, &|k| track.samples[k].curvature.abs());
            let line = most(i, &|k| bend[k]);
            1.0 - (1.0 - (line / road.max(1e-4)).min(1.0).sqrt()) * smoothstep(NARROWING.0, NARROWING.1, road)
        })
        .collect()
}

#[derive(Clone, Copy, Debug)]
pub struct Near {
    pub s: f32,
    pub d: f32,
    pub speed: f32,
    pub drift: f32,
    pub distance: f32,
    pub pitting: bool,
    pub joining: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Duel {
    Alone,
    Attacking,
    Yielding,
}

impl Duel {
    fn share(self) -> f32 {
        match self {
            Duel::Alone => 1.0,
            Duel::Attacking => 1.02,
            Duel::Yielding => 0.96,
        }
    }
}

pub struct Rival {
    pub pace: Arc<Pace>,
    pub form: f32,
    pub risk: f32,
    seed: u32,
    calm: bool,
    corner: u32,
    nerve: f32,
    shift: f32,
    aim: f32,
    wait: f32,
    raid: Option<(f32, f32)>,
    settled: bool,
    lessons: Vec<f32>,
    wide: bool,
    slipped: f32,
    waited: f32,
    turning: bool,
    file: Option<f32>,
    filed: f32,
    moved: f32,
    edge: f32,
    inside: f32,
    pub turning_in: Option<f32>,
}

impl Rival {
    pub fn new(pace: Arc<Pace>, seed: u32) -> Rival {
        Rival { pace, form: 1.0, risk: 1.0, seed, calm: false, corner: u32::MAX, nerve: 1.0, shift: 0.0, aim: 0.0, wait: 0.0, raid: None, settled: false, lessons: Vec::new(), wide: false, slipped: 0.0, waited: 0.0, turning: false, file: None, filed: 0.0, moved: 0.0, edge: ROOM, inside: 0.0, turning_in: None }
    }

    pub fn aim_for(&mut self, difficulty: f32) {
        self.pace = Arc::new(self.pace.ladder.pace(difficulty));
    }

    pub fn steady(pace: Arc<Pace>) -> Rival {
        Rival { calm: true, ..Rival::new(pace, 1) }
    }

    pub fn alone(&mut self, car: &Car, track: &Track) -> Controls {
        self.drive(car, track, &[], 0)
    }

    pub fn drive(&mut self, car: &Car, track: &Track, near: &[Near], me: usize) -> Controls {
        let located = track.locate(car.position.x, car.position.z, Some(car.track_index()));
        self.settle(located.s);
        if !self.settled {
            self.settled = true;
            self.shift = located.d - self.base(track, located.s);
        }
        let speed = car.velocity.length();
        self.line_up(track, near, me, &located, speed);
        let pressed = near.iter().any(|other| (1.0..speed * PRESSING).contains(&(done(near, me) - other.distance)));
        self.slip(track, &located, speed, pressed);
        let limit = self.look(track, near, me, &located, speed, car.pace() * self.form);
        let drift = (0.4 + speed * 0.10).min(DRIFT) * TICK;
        self.shift += (self.aim - self.shift).clamp(-drift, drift);
        let missed = located.d - self.base(track, located.s) - self.shift;
        let nearer = missed - missed.clamp(-CHASING, CHASING);
        let making_room = near.iter().enumerate().any(|(k, other)| k != me && (other.distance - done(near, me)).abs() < LENGTH + 2.5 && (0.0..SQUEEZING).contains(&((other.d - located.d) * nearer.signum())));
        if !making_room {
            self.shift += nearer;
        }
        let duel = self.duel(near, me, &located, track.length);
        let off = if duel == Duel::Attacking { ATTACKING_WIDE } else { OFF_LINE };
        let astray = self.shift.abs().max((located.d - track.at(located.s).line).abs() - STRAYING);
        self.inside = astray.max(self.inside - speed * TICK / FADING);
        let care = (1.0 - off * (astray / 4.0).min(1.2)) * (1.0 - mix(WASH.0, WASH.1, smoothstep(35.0, 65.0, speed)) * car.tow) * if self.raid.is_some() && duel != Duel::Yielding { DIVING } else { duel.share() };
        let care = care * (1.0 - (1.0 - self.pace.ladder.cramped(located.s + speed * 0.3)) * (self.inside / ELSEWHERE).min(1.0));
        let mine = done(near, me);
        let crowd = near.iter().enumerate().filter(|(k, other)| *k != me && (other.distance - mine).abs() < PACKED).count();
        let care = care * (1.0 - CROWDED * crowd.saturating_sub(1).min(4) as f32);
        let error = located.d - self.base(track, located.s) - self.shift;
        let bend = [0.25, 0.6, 1.0].map(|ahead| track.at(located.s + speed * ahead).curvature.abs()).into_iter().fold(0.0, f32::max);
        let care = care * (1.0 - MISSING * (error.abs() - MISSED).clamp(0.0, 4.0) * smoothstep(BENDING.0, BENDING.1, bend));
        let limit = limit.min(self.remember(&located, track, speed));
        let off_pace = if self.slipped > 0.0 { SPOILT } else { 1.0 };
        let pace = &self.pace;
        let tyres = car.pace() * self.form;
        let free = car.tow > TOWED || self.raid.is_some();
        let plan = |s: f32| if free { pace.most(s, tyres) } else { pace.with(s, tyres) };
        let target = (plan(located.s + speed * 0.12) * self.nerve * care * off_pace).min(limit);
        let soon = (plan(located.s + speed * 0.30) * self.nerve * care * off_pace).min(limit);
        let busy = near.iter().enumerate().any(|(k, other)| k != me && other.d.abs() < track.half_width + WIDTH && (-speed * COMING..LENGTH * 2.0).contains(&((other.s - located.s + track.length * 1.5).rem_euclid(track.length) - track.length * 0.5)));
        let outside = located.d.abs() > track.half_width + OUTSIDE + if busy { 0.0 } else { KERBED * smoothstep(50.0, 75.0, speed) } && speed > REJOINING;
        let mut controls = if outside {
            self.waited += TICK;
            let back = if busy { GENTLY * smoothstep(WAITING.0, WAITING.1, self.waited) } else { GENTLY };
            steer_towards(car, track, &located, 0.0, |s| located.d + (track.at(s).line - located.d) * back)
        } else {
            self.waited = 0.0;
            let pull = self.base(track, located.s) + self.shift - located.d;
            let straight = [0.0, 0.3].iter().all(|ahead| track.at(located.s + speed * ahead).curvature.abs() < TURNING);
            let beside = straight && near.iter().enumerate().any(|(k, other)| k != me && (other.distance - mine).abs() < LENGTH + 1.5 && (other.d - located.d).abs() < SQUEEZING && (other.d - located.d) * pull > 0.0);
            let room = |s: f32| (track.half_width - self.edge).max(track.at(s).line.abs());
            let calm = mix(GENTLE.0, GENTLE.1, smoothstep(FLOWING.0, FLOWING.1, speed) * (1.0 - smoothstep(OPEN.0, OPEN.1, bend)) * (crowd > 0) as u8 as f32);
            steer_towards(car, track, &located, 0.0, |s| {
                let wanted = (self.base(track, s) + self.shift).clamp(-room(s), room(s));
                match s == located.s {
                    true if beside => located.d,
                    true => wanted.clamp(located.d - calm, located.d + calm),
                    false => wanted,
                }
            })
        };
        let slip = (car.wheels[0].slip_angle + car.wheels[1].slip_angle).abs() * 0.5;
        let tail = (car.wheels[2].slip_angle + car.wheels[3].slip_angle) * 0.5;
        if speed > CREEPING * 0.5 {
            controls.steer = (controls.steer - (tail - tail.clamp(-CATCHING.0, CATCHING.0)) * CATCHING.1).clamp(-1.0, 1.0);
        }
        if speed - target > 0.4 {
            controls.brake = ((speed - target.min(soon + 1.0)) * 0.35).clamp(0.0, 1.0);
            controls.throttle = 0.0;
        } else {
            let demand = (soon.max(target) - speed) * 0.5 + (soon - target).max(0.0) * 2.0;
            controls.throttle *= demand.clamp(0.0, (0.30 + speed / 16.0).min(1.0));
            controls.throttle *= 1.0 - PLOUGHING * smoothstep(SLIPPING.0, SLIPPING.1, slip) * smoothstep(FLOWING.0, FLOWING.1, speed);
            controls.throttle *= 1.0 - LINKED.2 * linked(track, located.s + 4.0);
            let here = track.at(located.s);
            let sliding = car.velocity.dot(here.right);
            let (foresight, near_edge, over) = WALLWARD;
            let wall = (located.d + sliding * foresight).abs() - track.half_width + near_edge;
            if !outside && speed > ROLLING && here.curvature.abs() > BENDING.1 && controls.steer.abs() > LOCKED && sliding * located.d > 0.0 {
                controls.throttle *= 1.0 - (wall / over).clamp(0.0, 1.0);
            }
            let room = self.turning_in.unwrap_or(f32::MAX).min(track.length - located.s);
            let window = track.length * (1.0 - SPARE) * car.tune.surge.max(car.boost / TANK).max(1.0).sqrt();
            let brisk = if self.turning_in.is_some() { PUSHING } else { BOOSTING };
            controls.boost = !outside && car.boost > 0.0 && bend.max(track.at(located.s).curvature.abs()) < STRAIGHT && speed > brisk && slip < SLIPPING.0 && controls.throttle > 0.95 && (room < window && !pressed || room < (car.boost * speed * LAST_CALL * if car.controls.boost { KEEPING_ON } else { 1.0 } + SOON_ENOUGH).min(window) || duel == Duel::Attacking || car.tow > 0.15 || near.iter().any(|o| (0.0..HUNTING).contains(&(o.distance - done(near, me))) && o.distance != done(near, me)));
        }
        controls
    }

    pub fn visit(&mut self, car: &Car, track: &Track, lane: &Lane, stall: usize, served: bool, near: &[Near], me: usize) -> Controls {
        let located = track.locate(car.position.x, car.position.z, Some(car.track_index()));
        self.settled = false;
        let along = lane.along(located.s);
        let speed = car.velocity.length();
        let drift = DRIFT * TICK;
        self.shift -= self.shift.clamp(-drift, drift);
        let entry = |s: f32| lane.path(lane.along(s), track.at(s).line, track.half_width, Some(stall));
        let across = entry(located.s + speed * 0.5) - located.d;
        let beside = near
            .iter()
            .enumerate()
            .filter(|(k, _)| *k != me && along < lane.walled.0 * LAST_ENTRY)
            .map(|(k, other)| (k, (other.s - located.s + track.length * 1.5).rem_euclid(track.length) - track.length * 0.5, other))
            .filter(|(k, gap, other)| !other.pitting || *gap > 0.0 || *gap == 0.0 && *k < me)
            .filter(|(_, gap, other)| (-LENGTH - 1.0..LENGTH + 2.0).contains(gap) && (0.0..SQUEEZING).contains(&((other.d - located.d) * across.signum())))
            .map(|(_, _, other)| (other.speed - GIVING_WAY).max(SQUEEZED_IN))
            .fold(f32::MAX, f32::min);
        if beside < f32::MAX {
            self.shift = located.d - entry(located.s);
        }
        let shift = if along < lane.walled.0 { self.shift } else { 0.0 };
        let held = beside < f32::MAX;
        let path = |s: f32| if held { located.d } else { lane.path(lane.along(s), track.at(s).line, track.half_width, Some(stall)) + shift };
        let mut controls = steer_towards(car, track, &located, (along > -20.0) as u8 as f32, path);
        let strayed = |other: &Near| (other.d - entry(other.s)).abs() > track.half_width * 2.0;
        let queue = near
            .iter()
            .enumerate()
            .filter(|(k, _)| *k != me)
            .map(|(_, other)| (lane.along(other.s) - along, other))
            .filter(|(gap, other)| *gap > 0.0 && *gap < 60.0 && (other.joining || other.pitting && along + *gap < lane.walled.0 && !strayed(other) || (other.d - located.d).abs() < 2.3 || (other.d + other.drift - located.d).abs() < 2.3))
            .map(|(gap, other)| (other.speed.powi(2) + 2.0 * EASY_BRAKING * (gap - LENGTH - 1.5).max(0.0)).sqrt())
            .fold(f32::MAX, f32::min);
        let pace = self.pace.with(located.s + speed * 0.12, car.pace()) * 0.97;
        let turning = match along < lane.walled.0 && !served {
            true => (0..TURNING_IN.0)
                .map(|k| (located.s + k as f32 * TURNING_IN.1, k as f32 * TURNING_IN.1))
                .map(|(s, ahead)| {
                    let bend = curved(track, s, &entry);
                    let easier = (curved(track, s, &|s| track.at(s).line).max(TURNING) / bend.max(TURNING)).sqrt().min(1.0);
                    ((self.pace.with(s, car.pace()) * easier).powi(2) + 2.0 * EASY_BRAKING * ahead).sqrt()
                })
                .fold(f32::MAX, f32::min),
            false => f32::MAX,
        };
        let target = lane.speed(along + speed * 0.05, (!served).then_some(stall)).min(queue).min(pace).min(beside).min(turning * (1.0 - MISSING * ((located.d - path(located.s)).abs() - MISSED).clamp(0.0, 4.0)));
        if speed > target + 0.1 || target < 0.4 {
            controls.brake = ((speed - target) * 0.35 + if target < 1.0 { 0.4 } else { 0.0 }).clamp(0.0, 1.0);
            controls.throttle = 0.0;
        } else {
            controls.throttle *= ((target - speed) * 0.4).clamp(0.0, (0.25 + speed / 20.0).min(1.0));
        }
        controls
    }

    pub fn park(&mut self, car: &Car, track: &Track, beyond: f32, clear: f32, brake: f32) -> Controls {
        let located = track.locate(car.position.x, car.position.z, Some(car.track_index()));
        let side = if located.d < 0.0 { 0 } else { 1 };
        let edge = |s: f32| {
            let sample = track.at(s);
            (track.half_width + beyond).min(sample.barrier[side] - clear) * if side == 0 { -1.0 } else { 1.0 }
        };
        let near = (located.d.abs() > track.half_width - WIDTH) as u8 as f32;
        let mut controls = steer_towards(car, track, &located, 0.0, |s| located.d + (edge(s) - located.d) * 0.5);
        controls.throttle = 0.0;
        controls.brake = brake + near * 0.4 + if car.velocity.length() < 12.0 { 0.3 } else { 0.0 };
        controls
    }

    fn remember(&mut self, place: &Located, track: &Track, speed: f32) -> f32 {
        let count = (track.length / STRETCH).ceil() as usize;
        self.lessons.resize(count, f32::MAX);
        let here = (place.s / STRETCH) as usize % count;
        let wide = place.d.abs() > track.half_width + WIDE && speed > CREEPING;
        if wide && !self.wide {
            for back in 0..LOOKING_BACK {
                let spot = &mut self.lessons[(here + count - back) % count];
                *spot = spot.min(((speed * LESSON).powi(2) + 2.0 * EASY_BRAKING * STRETCH * back as f32).sqrt());
            }
        }
        self.wide = wide;
        self.lessons[((place.s + speed * 0.12) / STRETCH) as usize % count]
    }

    fn duel(&self, near: &[Near], me: usize, place: &Located, length: f32) -> Duel {
        let done = done(near, me);
        let beside = |other: &Near, reach: std::ops::Range<f32>| {
            let gap = (other.s - place.s + length * 1.5).rem_euclid(length) - length * 0.5;
            reach.contains(&gap) && (ALONGSIDE.0..ALONGSIDE.1).contains(&(other.d - place.d).abs())
        };
        let mut others = near.iter().enumerate().filter(|(k, o)| *k != me && (o.distance - done).abs() < length * LAPPED).map(|(_, o)| o);
        if others.clone().any(|other| beside(other, NOSE..LENGTH * 1.3)) && self.wait <= 0.0 {
            return Duel::Yielding;
        }
        if others.any(|other| beside(other, -LENGTH..ATTACKING)) { Duel::Attacking } else { Duel::Alone }
    }

    fn look(&mut self, track: &Track, near: &[Near], me: usize, place: &Located, speed: f32, tyres: f32) -> f32 {
        let (s, d) = (place.s, place.d);
        self.wait = (self.wait - TICK).max(0.0);
        let line = self.base(track, s + speed * 0.5);
        let room = track.half_width - ROOM;
        let gap = |other: &Near| {
            let gap = (other.s - s + track.length * 1.5).rem_euclid(track.length) - track.length * 0.5;
            if gap.abs() > NEARBY { gap } else { gap * (1.0 - track.at(s + gap * 0.5).curvature * (d + other.d) * 0.5).max(0.3) }
        };
        let done = done(near, me);
        let others = || near.iter().enumerate().filter(move |(k, o)| *k != me && (o.distance - done).abs() < track.length * LAPPED).map(|(_, o)| (gap(o), o));
        let mut wanted = line + if self.wait > 0.0 { self.aim } else { 0.0 } - if self.slipped > 0.0 { line.signum() * RUN_WIDE } else { 0.0 };
        let sight = 14.0 + speed * 0.9;
        let ahead = others()
            .filter(|(g, o)| *g > LENGTH * 0.9 && *g < sight && (o.d - d).abs() < 3.2)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((g, other)) = ahead {
            let closing = speed - other.speed;
            let free = self.pace.with(s + speed * 0.3, tyres) * self.nerve;
            let quicker = free > other.speed + 1.5 || other.speed < 8.0;
            if self.raid.is_none() && self.wait <= 0.0 && other.speed > CREEPING && self.file.is_none() {
                if let Some((zone, apex, inside)) = self.braking(track, s) {
                    let seconds = zone / speed.max(1.0);
                    let left = g - LENGTH - closing.max(0.0) * seconds;
                    let lane = other.d + inside * BESIDE;
                    let taken = others().any(|(h, o)| h > -LENGTH - 2.0 && h < g + LENGTH && (o.d - lane).abs() < BESIDE - 0.3);
                    if g < REACHING && left < DIVE && closing > -0.5 && lane.abs() <= room && !taken {
                        self.raid = Some((apex, inside));
                    }
                }
            }
            if quicker && self.wait <= 0.0 && g < 8.0 + speed * 0.20 + closing.max(0.0) * 2.2 {
                let side = |sign: f32| {
                    let lane = other.d + sign * BESIDE;
                    let taken = others().any(|(h, o)| h > -LENGTH - 2.0 && h < g + LENGTH && (o.d - lane).abs() < BESIDE - 0.3);
                    (lane.abs() <= room && !taken).then_some((lane - d).abs())
                };
                let choice = [-1.0, 1.0]
                    .into_iter()
                    .filter_map(|sign| side(sign).map(|cost| (cost, sign)))
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, sign)) = choice {
                    wanted = other.d + sign * BESIDE;
                    self.wait = COMMIT;
                }
            }
        }
        if let Some((apex, inside)) = self.raid {
            let to = (apex - s + track.length * 1.5).rem_euclid(track.length) - track.length * 0.5;
            let target = others().filter(|(g, _)| *g > -LENGTH * 1.5 && *g < REACHING + LENGTH).min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
            match target {
                Some((_, other)) if to > 0.0 => wanted = other.d + inside * BESIDE,
                _ => self.raid = None,
            }
        }
        let mut lane = wanted.clamp(-room.max(line.abs()), room.max(line.abs()));
        let mut room = room.max(line.abs());
        self.edge = ROOM;
        let here = mix(line, self.base(track, s), smoothstep(FLOWING.0, FLOWING.1, speed));
        for (g, other) in others().filter(|(g, _)| g.abs() < LENGTH + 2.5) {
            if (other.d - d).abs() > WIDTH * 0.8 || g.abs() < LENGTH * 0.8 {
                room = room.max(track.half_width - TIGHTEST);
                self.edge = TIGHTEST;
                let soon = other.d + (other.drift - near.get(me).map_or(0.0, |own| own.drift)) * FORESIGHT;
                if other.d > d {
                    lane = lane.min(other.d.min(soon) - APART - (here - line).max(0.0));
                } else {
                    lane = lane.max(other.d.max(soon) + APART + (line - here).max(0.0));
                }
            }
        }
        let lane = lane.clamp(-room, room);
        self.aim = lane - line;
        let (left, right) = (d.min(lane) - WIDTH - 0.25, d.max(lane) + WIDTH + 0.25);
        let waiting = d.abs() > track.half_width + 0.6 && speed < REJOINING && others().any(|(g, o)| o.speed > REJOINING && (-o.speed * GAP_TO_REJOIN..LENGTH).contains(&g) && o.d.abs() < track.half_width + 1.0);
        let soon = |g: f32, o: &Near| if o.speed < speed - 1.0 { o.d + o.drift * (g / (speed - o.speed)).min(if o.speed < speed * 0.5 { 1.5 } else { FORESIGHT }) } else { o.d };
        let limit = if waiting { 0.0 } else { f32::MAX };
        let slant = near.get(me).map_or(0.0, |own| own.drift) / speed.max(CREEPING);
        let braking = EASY_BRAKING * (tyres / GRIPPY).min(1.0);
        let there = |g: f32| d + slant * g;
        let turn = (1..=5).map(|k| k as f32 * 0.1).find(|ahead| track.at(s + speed * ahead).curvature.abs() > TURNING);
        let crossed = |g: f32, o: &Near| speed > CREEPING * 2.0 && turn.is_some_and(|left| g - (speed - o.speed).max(0.0) * left > LENGTH * BEHIND) && (track.at(s + speed * 0.8).line - o.d) * (d - o.d) > 0.0;
        let brush = others()
            .filter(|(g, o)| *g > LENGTH * 0.7 && *g < LENGTH + (speed - o.speed).max(0.0) * CLOSING + 0.5 && [o.d - d, soon(*g, o) - d, o.d - there(*g)].iter().any(|side| side.abs() < if crossed(*g, o) { SQUEEZING } else { PASSING }))
            .map(|(g, o)| if crossed(g, o) { o.speed - GIVING_WAY } else { o.speed + BRUSH })
            .fold(limit, f32::min);
        others()
            .filter(|(g, o)| *g > LENGTH * 0.8 && *g < sight * 1.3 && (o.d > left && o.d < right || soon(*g, o) > left && soon(*g, o) < right))
            .map(|(g, o)| {
                let clear = (o.d - d).abs() > ENOUGH && (o.d - there(g)).abs() > ENOUGH && (o.d - lane).abs() > ENOUGH;
                let slack = g - LENGTH - 0.8;
                let safe = (o.speed.powi(2) + 2.0 * braking * slack.max(0.0)).sqrt().max(o.speed + slack * CLOSING);
                match slack < 1.5 && !clear {
                    true => safe.min(o.speed - 1.0),
                    false => safe,
                }
            })
            .fold(brush, f32::min)
            .max(0.0)
    }

    fn base(&self, track: &Track, s: f32) -> f32 {
        self.file.map_or_else(|| track.at(s).line, |side| file(track, s, side))
    }

    fn line_up(&mut self, track: &Track, near: &[Near], me: usize, place: &Located, speed: f32) {
        self.filed = (self.filed - TICK).max(0.0);
        self.moved = (self.moved - TICK).max(0.0);
        let done = done(near, me);
        let others = || near.iter().enumerate().filter(move |(k, o)| *k != me && !o.pitting && (o.distance - done).abs() < BUNCH.1).map(move |(_, o)| (o.distance - done, o));
        let tight = || (0..=6).any(|k| self.pace.at(place.s + k as f32 * 20.0) < HAIRPIN);
        if speed < BUNCHING && others().count() >= BUNCH.0 && tight() {
            self.filed = FILED;
        }
        let before = self.base(track, place.s);
        if self.filed <= 0.0 {
            self.file = None;
        } else if self.moved <= 0.0 {
            let worth = |side: f32| {
                let own = |gap: f32, other: &Near| (other.d - file(track, place.s + gap, side)).abs() < FILES;
                let ahead = others().filter(|(gap, other)| *gap > 0.0 && own(*gap, other)).map(|(gap, _)| gap).fold(BUNCH.1, f32::min);
                let taken = others().any(|(gap, other)| gap.abs() < LENGTH + 1.0 && own(gap, other));
                let kept = if self.file == Some(side) { STAYING } else { 0.0 };
                ahead + kept - if taken { BUNCH.1 } else { 0.0 } - 3.0 * (place.d - file(track, place.s, side)).abs()
            };
            let side = if worth(-1.0) > worth(1.0) { -1.0 } else { 1.0 };
            if self.file != Some(side) {
                (self.file, self.moved) = (Some(side), SETTLED);
            }
        }
        let jump = before - self.base(track, place.s);
        self.shift += jump;
        self.aim += jump;
    }

    fn braking(&self, track: &Track, s: f32) -> Option<(f32, f32, f32)> {
        let step = 10.0;
        let pace = |k: usize| self.pace.at(s + k as f32 * step);
        let last = (RAID.1 / step) as usize;
        let start = (0..last).find(|k| pace(k + 1) < pace(*k) - 1.0)?;
        let apex = (start + 1..start + 30).find(|k| pace(k + 1) >= pace(*k))?;
        let zone = start as f32 * step;
        let inside = track.at(s + apex as f32 * step).line;
        (zone > RAID.0 && pace(start) - pace(apex) > HEAVY && inside.abs() > 1.0).then_some((zone, s + apex as f32 * step, inside.signum()))
    }

    pub fn is_raiding(&self) -> bool {
        self.raid.is_some()
    }

    pub fn has_slipped(&self) -> bool {
        self.slipped > 0.0
    }

    fn slip(&mut self, track: &Track, place: &Located, speed: f32, pressed: bool) {
        self.slipped = (self.slipped - TICK).max(0.0);
        if self.calm {
            return;
        }
        let corner = track.at(place.s + speed * 0.3).speed;
        let turning = corner < TIGHT && speed < TIGHT * 1.1;
        if !std::mem::replace(&mut self.turning, turning) && turning {
            let chance = mix(CLUMSY.0, CLUMSY.1, self.pace.difficulty / HARDEST) * if pressed { 4.0 } else { 1.0 };
            let chance = chance * self.risk + (self.risk - 1.0).max(0.0) * RASH;
            if self.luck() < chance {
                self.slipped = SLIP_SECONDS;
            }
        }
    }

    fn luck(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    fn settle(&mut self, s: f32) {
        let corner = (s / 250.0) as u32;
        if self.calm || corner == self.corner {
            return;
        }
        self.corner = corner;
        let luck = self.luck();
        let wobble = mix(0.035, 0.006, smoothstep(0.0, HARDEST, self.pace.difficulty));
        self.nerve = 1.0 - luck * luck * wobble;
    }
}
