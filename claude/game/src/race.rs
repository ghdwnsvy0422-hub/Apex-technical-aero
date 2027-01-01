use crate::assist::FREE;
use crate::damage::Damage;
use crate::growth::Growth;
use crate::style::Style;
use crate::pits::{self, Lane, REACH, SERVICE, STALLS, TOLERANCE};
use crate::radio::UNLIKE;
use crate::report::{corners, Corner, Trace};
use crate::rival::{Course, Ladder, Near, Pace, Rival, LAPPED};
use crate::rules::Conduct;
use crate::setup::{best, proven_at, Setup, Tune};
use crate::sim::{collide, overlap, Car, Controls, BRAKE_BALANCE, FRONT_AXLE_Z, TICK};
use crate::track::{mix, smoothstep, Track};
use crate::tyres::{Compound, Law, Tyres};
use crate::weather::Weather;
use std::sync::Arc;

pub const SLOT: f32 = 8.0;
const SCRUBBED: f32 = 0.5;
const RECALLED: f32 = 6.0;
const SAFE_BALANCE: f32 = 0.61;
pub const FRONT_ROW: f32 = 12.0;
const NEXT_DOOR: std::ops::Range<f32> = 1.0..15.0;
const PASSING_BY: f32 = 5.0;
const HELD_BACK: f32 = 2.5;
const LINE_AHEAD: f32 = 0.55;
const BOX_HALF_WIDTH: f32 = 1.40;
const BOXES: usize = 22;
const LIGHTS: f32 = 5.0;
const LAST_CALL: f32 = 200.0;
const CHEQUERED: f32 = 60.0;
const STRIDES: [usize; 3] = [5, 7, 9];
const ALONGSIDE: f32 = 7.8;
const SIDE: f32 = 1.56;
const NEXT: f32 = 0.3;
const ELBOW: f32 = 2.5;
const SPARED: f32 = 1.2;
const CAR: f32 = 5.3;
const TRAILING: f32 = 0.7;
const LEAP: f32 = 100.0;
pub const SPREAD: f32 = 0.8;
const TODAY: (f32, f32) = (0.965, 1.010);
const TOW_REACH: f32 = 120.0;
const STUCK_SECONDS: f32 = 4.0;
const GHOSTLY: f32 = 4.0;
const SETTLING: f32 = 10.0;
const GENTLE: f32 = 2.0;
pub const TANK: f32 = 0.5;
const SAVING: f32 = 0.08;
const SAMPLES: usize = 12;
const CLOSE: f32 = 1.0;
const RUN_UP: f32 = 7.0;
const RUN_UP_STEP: f32 = 5.0;
const TOUCHED: f32 = 0.05;
const GRACE: f32 = 3.0;
const WELCOMED: f32 = 2.5;
const CATCHING_UP: f32 = 2.0;
const QUEUE: f32 = 45.0;
pub const SECTORS: usize = 3;
const CRAWLING: f32 = 9.0;
const NOWHERE: f32 = 1e4;
const SEEN_OUT: f32 = 12.0;
const CALLED: f32 = 190.0;
const WANDERED: f32 = 1.0;
const COMMITTED: f32 = 120.0;
const SURE: f32 = 2.0;
const AWAY: f32 = 30.0;
const TURNING_IN: f32 = 12.0;
const CARELESS: f32 = 0.9;
const ASTRAY: f32 = 1.9;
const SLOW: f32 = 4.0;
const STANDING: f32 = 1.0;
const MISSED: f32 = 12.0;
const PATIENCE: f32 = 1.2;
const PULLING_OUT: f32 = 2.2;
const HURRYING_OUT: f32 = 1.7;
const STUBBORN: f32 = 45.0;
const POLITE: f32 = 1.5;
const LETTING_IN: f32 = 12.0;
const STOPPING_FOR: f32 = 26.0;
const FAR_TO_LET_IN: f32 = 110.0;
const KEPT_CLEAR: f32 = 10.0;
const REACTING: f32 = 26.0;
const CLASSIFIED: f32 = 0.9;
const SHORTEST_WITH_STOPS: u32 = 4;
const FULL_RACE: u32 = 5;
const USUAL_LEVEL: f32 = 50.0;
const MATCH: f32 = 600.0;
const TIRED: f32 = 0.85;
const OUTLOOK: f32 = 240.0;
const WORTH_WAITING: f32 = 1.0;
const SAFE_GRIP: f32 = 0.68;
const DANGER: f32 = 260.0;
const THINKING: f32 = 1.0;
const CHOOSY: f32 = 0.03;
const FAVOUR: f32 = 0.45;
const AROUND: f32 = 120.0;
const COOLING: f32 = 20.0;
const HAZARD: f32 = 12.0;
const STRAY: f32 = 0.4;
const STRAYED: f32 = 1.0;
const FILING: f32 = 22.0;
const TRICKLE: f32 = 3.0;
const INCHING: f32 = 1.5;
const TRAIL: f32 = -600.0;
const MARK: f32 = 25.0;
const SPREADING: f32 = 30.0;
const AWARE: f32 = 1.5;
const LIFTING: f32 = 0.6;
const ROOM_BEHIND: f32 = 1.5;
const FALLING_BACK: f32 = 0.4;
const LIMPING: f32 = 0.7;
const BESIDE: f32 = 20.0;
const CLUTCHED: f32 = 0.5;
const SHY: f32 = 0.45;
const EASING: f32 = 0.8;
const BACKED_OFF: f32 = 1.5;
const ABREAST: f32 = 2.1;
const WATCHED: f32 = 220.0;
const FORESEEN: f32 = 0.5;
const CALM_BRAKING: f32 = 16.0;
const SPACE: f32 = 0.8;
const CREEPING: f32 = 6.0;
const WARNED: f32 = 450.0;
const LAPPING: f32 = 0.5;
const SOON: f32 = 1.5;
const JUMP: f32 = 0.35;
const REVVED: f32 = 5.0;
const NEUTRAL: f32 = 40.0;
const NOTICE: f32 = 6.0;
const SLOWED: f32 = 0.55;
const SLOWEST: f32 = 13.0;
const LUCKLESS: f32 = 0.35;
const LIMPING_ON: f32 = 0.15;
const PARKED: f32 = 1.4;
const BEFORE_WALL: f32 = 1.5;
const FEWEST: usize = 4;
const REACHED: f32 = 3.0;
const HASTENED: u32 = 3;
const ANSWERING: f32 = 0.6;
const EARLIER: u32 = 2;
const FORM: f32 = 7.0;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Kind {
    #[default]
    Race,
    Qualifying,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flag {
    Virtual,
    Yellow,
    Blue,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Grid,
    Green,
    Over,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Answer {
    pub by: usize,
    pub to: usize,
    pub lap: u32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Turn {
    pub time: f32,
    pub life: f32,
    pub heat: f32,
    pub compound: Compound,
    pub stops: u32,
    pub lost: f32,
    pub unfit: f32,
    pub cause: Cause,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Debug)]
pub enum Cause {
    #[default]
    Driven,
    Neutral,
    Mishap,
    Stop,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Aside {
    Left,
    Right,
    Ahead,
    Behind,
}

pub struct Racer {
    cause: Cause,
    entered: bool,
    pub car: Car,
    pub rival: Option<Rival>,
    pub distance: f32,
    pub finish: Option<f32>,
    pub lapped: u32,
    pub retired: bool,
    broken: bool,
    rank: usize,
    pub rescues: usize,
    pub s: f32,
    pub d: f32,
    pub stall: usize,
    pub plan: Vec<(u32, Compound)>,
    pub call: Option<Compound>,
    pub stops: u32,
    pub used: Vec<Compound>,
    pub service: Option<f32>,
    pub work: f32,
    pub crewed: f32,
    pub gone: f32,
    pub coming: Option<Compound>,
    pub shed: Option<Compound>,
    pub pitting: bool,
    pub ghost: f32,
    pub conduct: Conduct,
    pub splits: [Option<f32>; SECTORS],
    pub best: Option<f32>,
    pub laps: Vec<f32>,
    pub turns: Vec<Turn>,
    worn: Option<(Turn, f32)>,
    warmed: [f32; 2],
    unfit: f32,
    pub trace: Trace,
    pub clean: bool,
    crossed: f32,
    jumped: bool,
    slot: f32,
    began: Option<f32>,
    pub served: bool,
    slow: f32,
    drift: f32,
    stray: f32,
    caution: f32,
    followed: u32,
    shy: f32,
    touched: f32,
    guest: Option<usize>,
    hosted: bool,
}

impl Racer {
    pub fn clear_lap(&self) -> Option<f32> {
        let mut laps = self.laps.clone();
        laps.sort_by(f32::total_cmp);
        laps.truncate(laps.len().div_ceil(2));
        (!laps.is_empty()).then(|| laps.iter().sum::<f32>() / laps.len() as f32)
    }

    pub fn is_broken(&self) -> bool {
        self.broken
    }

    fn wears(&self) -> f32 {
        self.car.tune.wear * self.car.haste
    }

    pub fn slot(&self) -> f32 {
        self.slot
    }

    pub fn put(&mut self, track: &Track, s: f32, d: f32) {
        self.car = self.car.placed(track, s, d);
    }

    pub fn lap(&self, length: f32) -> u32 {
        (self.distance / length).max(0.0) as u32 + 1
    }

    pub fn quickest_on(&self) -> Option<Compound> {
        let best = self.best?;
        self.turns.iter().min_by(|a, b| (a.time - best).abs().total_cmp(&(b.time - best).abs())).map(|turn| turn.compound)
    }

    pub fn is_turning_in(&self) -> bool {
        self.pitting || self.entered
    }

    pub fn is_stopping(&self) -> bool {
        self.is_turning_in() || self.served || self.service.is_some()
    }

    fn is_coming_in(&self, lane: &Lane) -> bool {
        !self.served && (self.pitting && lane.along(self.s) >= -COMMITTED || lane.encloses(self.s, self.d))
    }

    fn is_leaving(&self, lane: &Lane) -> bool {
        self.served && self.service.is_none() && lane.holds(self.s, self.d)
    }

    fn tread(&self) -> Turn {
        Turn { time: 0.0, life: self.car.tyres.life(), heat: 0.0, compound: self.car.tyres.compound, stops: self.stops, lost: self.car.tyres.lost(), unfit: 0.0, cause: Cause::Driven }
    }

    fn attend(&mut self, lane: &Lane, clear: bool, planned: Option<Compound>, advised: impl Fn(&Racer) -> Compound) {
        let along = lane.along(self.s);
        if self.crewed > 0.0 {
            self.crewed += TICK;
            self.gone += if self.service.is_none() { TICK } else { 0.0 };
        }
        if !lane.holds(self.s, self.d) {
            self.served = false;
            self.service = None;
            self.coming = None;
            return;
        }
        let speed = self.car.velocity.length();
        let (place, d) = lane.stall(self.stall);
        let miss = (along - place).abs();
        if !self.served && self.service.is_none() && speed < 0.6 && miss < REACH && ((self.d - d).abs() < ASTRAY || self.rival.is_some()) {
            self.work = SERVICE + self.car.damage.repair() + (miss - TOLERANCE).max(0.0) * CARELESS;
            self.service = Some(self.work);
            (self.crewed, self.gone, self.shed) = (TICK, 0.0, None);
        }
        if let Some(left) = self.service.map(|left| left - TICK) {
            self.service = Some(left);
            if !self.served {
                self.coming = Some(self.call.or(planned).unwrap_or_else(|| advised(self)));
            }
            if let Some(wanted) = self.coming.filter(|_| left <= 0.0 && !self.served) {
                self.call = None;
                self.shed = Some(self.car.tyres.compound);
                self.worn = Some((self.tread(), self.s));
                self.car.tyres = self.car.tyres.swapped(wanted);
                self.car.damage = Damage::default();
                self.stops += 1;
                self.used.push(wanted);
                self.served = true;
                if !self.plan.is_empty() {
                    self.plan.remove(0);
                }
            }
            if left <= 0.0 && (clear || left < -STUBBORN) {
                self.service = None;
            }
        }
        if self.service.is_some() {
            self.car.controls = Controls { brake: 1.0, throttle: 0.0, steer: 0.0, ..self.car.controls };
        } else if lane.is_limited(self.s, self.d) && speed > lane.limit - 0.2 {
            self.car.controls.throttle = 0.0;
            self.car.controls.brake = self.car.controls.brake.max(((speed - lane.limit) * 0.6).clamp(0.0, 1.0));
        }
    }
}

fn held_back(gap: f32, waited: bool) -> f32 {
    (if waited { STOPPING_FOR } else { LETTING_IN } * (gap - KEPT_CLEAR).max(0.0)).sqrt()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sector {
    pub number: usize,
    pub place: usize,
    pub gap: f32,
    pub since: f32,
}

pub struct Race {
    pub racers: Vec<Racer>,
    pub player: Option<usize>,
    driven: bool,
    order: Order,
    usher: Option<Rival>,
    guide: Option<Rival>,
    resting: bool,
    led: bool,
    moved: Option<(u32, f32)>,
    trusting: bool,
    pub laps: u32,
    pub clock: f32,
    spare: f32,
    pub bump: f32,
    pub law: Arc<Law>,
    pub toll: f32,
    turning: f32,
    pub kind: Kind,
    pub corners: Vec<Corner>,
    pub bent: Vec<bool>,
    pub step: f32,
    difficulty: f32,
    growth: Growth,
    styles: Vec<Style>,
    ladders: Vec<Arc<Ladder>>,
    prepared: f32,
    pub ladder: Arc<Ladder>,
    hold: f32,
    ended: Option<f32>,
    seed: u32,
    pub answered: Vec<Answer>,
    stops: bool,
    fate: Option<(usize, f32)>,
    slowed: Option<f32>,
    trail: Vec<f32>,
    pub weather: Weather,
}

pub fn slot(track: &Track, place: usize) -> (f32, f32) {
    let side = if place % 2 == 0 { -1.0 } else { 1.0 };
    (track.length - FRONT_ROW - place as f32 * SLOT, side * track.grid_offset())
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct GridPaint {
    pub first: f32,
    pub gap: f32,
    pub offset: f32,
    pub half_width: f32,
    pub boxes: usize,
}

pub fn grid_paint(track: &Track) -> GridPaint {
    GridPaint { first: FRONT_ROW + FRONT_AXLE_Z - LINE_AHEAD, gap: SLOT, offset: track.grid_offset(), half_width: BOX_HALF_WIDTH, boxes: BOXES }
}

fn tow(track: &Track, near: &[Near], me: usize) -> f32 {
    let own = near[me];
    let aside = |car: &Near| car.d - track.at(car.s).line;
    let path = aside(&own);
    near.iter()
        .enumerate()
        .map(|(k, other)| (k, other, (other.s - own.s).rem_euclid(track.length)))
        .filter(|(k, other, gap)| *k != me && *gap < TOW_REACH && other.d < NOWHERE)
        .map(|(_, other, gap)| {
            let share = 1.0 - smoothstep(6.0, TOW_REACH, gap);
            let across = (aside(other) - path).abs().min((other.d - own.d).abs());
            let aligned = 1.0 - smoothstep(0.9, 2.2, across);
            share * aligned * smoothstep(20.0, 55.0, other.speed)
        })
        .fold(0.0, f32::max)
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Order {
    Save,
    #[default]
    Keep,
    Push,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stop {
    pub lap: u32,
    pub compound: Compound,
    pub was: Option<u32>,
}

impl Order {
    const ALL: [Order; 3] = [Order::Save, Order::Keep, Order::Push];

    pub fn next(self, by: i32) -> Order {
        Order::ALL[(self as i32 + by).clamp(0, 2) as usize]
    }

    pub fn name(self) -> &'static str {
        ["아끼기", "보통", "밀어붙이기"][self as usize]
    }

    fn form(self) -> f32 {
        [0.975, 1.0, 1.03][self as usize]
    }

    fn wear(self) -> f32 {
        [0.70, 1.0, 1.42][self as usize]
    }

    fn risk(self) -> f32 {
        [0.0, 1.0, 3.0][self as usize]
    }
}

pub fn ranked_laps(ladder: &Arc<Ladder>) -> u32 {
    let lap = ladder.pace(USUAL_LEVEL).lap;
    let longest = (MATCH - AROUND) / lap - 1.0;
    (longest as u32).clamp(SHORTEST_WITH_STOPS, FULL_RACE)
}

fn steadied(tune: Tune) -> Tune {
    Tune { balance: SAFE_BALANCE - BRAKE_BALANCE, ..tune }
}

fn paces(ladder: &Arc<Ladder>, difficulty: f32, count: usize) -> Vec<Arc<Pace>> {
    (0..count).map(|k| Arc::new(ladder.pace(difficulty - k as f32 * SPREAD))).collect()
}

fn shared(a: usize, b: usize) -> usize {
    if b == 0 { a } else { shared(b, a % b) }
}

struct Costs([Vec<f32>; 3]);

impl Costs {
    fn new(law: &Law, laps: u32, wear: f32, favour: [f32; 3]) -> Costs {
        Costs::since(law, laps, wear, favour, 0.0)
    }

    fn since(law: &Law, laps: u32, wear: f32, favour: [f32; 3], worn: f32) -> Costs {
        Costs(Compound::ALL.map(|compound| {
            let mut sum = 0.0;
            let more = |lap: u32| {
                sum += law.loss(compound, worn + (lap as f32 + 0.5) * wear) * favour[compound.index()];
                sum
            };
            std::iter::once(0.0).chain((0..laps).map(more)).collect()
        }))
    }

    fn stint(&self, compound: Compound, laps: u32) -> f32 {
        self.0[compound.index()][laps as usize]
    }
}

fn suited(law: &Law, racer: &Racer, laps: u32, two: bool, length: f32, stop: f32) -> Compound {
    let left = laps.saturating_sub(racer.lap(length)).max(1);
    let bound = |compound: Compound| two && racer.used.iter().all(|used| *used == compound);
    let costs = Costs::new(law, left, racer.wears(), [1.0; 3]);
    let cost = |next: Compound| {
        let last = Compound::ALL.into_iter().filter(|last| !(bound(next) && bound(*last)));
        let split = last.flat_map(|last| (1..left).map(move |at| (last, at))).map(|(last, at)| costs.stint(next, at) + costs.stint(last, left - at) + stop);
        split.fold(if bound(next) { f32::MAX } else { costs.stint(next, left) }, f32::min)
    };
    Compound::ALL.into_iter().min_by(|a, b| cost(*a).total_cmp(&cost(*b))).unwrap_or_default()
}

fn onward(law: &Law, racer: &Racer, laps: u32, two: bool, length: f32, stop: f32, worn: f32, missed: bool) -> Vec<(u32, Compound)> {
    let now = racer.lap(length);
    let left = laps.saturating_sub(now);
    let costs = Costs::new(law, left, racer.wears(), [1.0; 3]);
    let fitted = Costs::since(law, left, racer.wears(), [1.0; 3], worn);
    let (on, soonest) = (racer.car.tyres.compound, (missed || worn < SCRUBBED) as u32);
    let enough = |next: &[Compound]| !two || racer.used.iter().chain(next).any(|used| *used != racer.used[0]);
    let mut best = (if enough(&[]) { fitted.stint(on, left) } else { f32::MAX }, Vec::new());
    let mut consider = |cost: f32, plan: &[(u32, Compound)]| {
        if cost < best.0 {
            best = (cost, plan.iter().map(|(at, next)| (now + at, *next)).collect());
        }
    };
    for next in Compound::ALL {
        for a in (soonest..left).filter(|_| enough(&[next])) {
            consider(fitted.stint(on, a) + costs.stint(next, left - a) + stop, &[(a, next)]);
        }
        for last in Compound::ALL.into_iter().filter(|last| enough(&[next, *last])) {
            for (a, b) in (soonest..left).flat_map(|a| (a + 1..left).map(move |b| (a, b))) {
                consider(fitted.stint(on, a) + costs.stint(next, b - a) + costs.stint(last, left - b) + stop * 2.0, &[(a, next), (b, last)]);
            }
        }
    }
    best.1
}

fn strategy(law: &Law, laps: u32, stop: f32, seed: u32) -> (Compound, Vec<(u32, Compound)>) {
    planned(law, laps, stop, Some(seed), 1.0, &Compound::ALL)
}

pub fn scheme(law: &Law, laps: u32, stop: f32, wear: f32, start: Compound) -> Vec<(u32, Compound)> {
    planned(law, laps, stop, None, wear, &[start]).1
}

fn planned(law: &Law, laps: u32, stop: f32, seed: Option<u32>, wear: f32, starts: &[Compound]) -> (Compound, Vec<(u32, Compound)>) {
    let mut random = seed.unwrap_or(0);
    let mut taste = |reach: f32| {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        1.0 + ((random >> 8) as f32 / (1u32 << 24) as f32 - 0.5) * if seed.is_some() { reach } else { 0.0 }
    };
    let costs = Costs::new(law, laps, wear, Compound::ALL.map(|_| taste(FAVOUR)));
    let mut best = (f32::MAX, Compound::Medium, Vec::new());
    let mut consider = |cost: f32, start: Compound, plan: Vec<(u32, Compound)>| {
        let cost = cost * taste(CHOOSY);
        if cost < best.0 {
            best = (cost, start, plan);
        }
    };
    for start in starts.iter().copied() {
        if laps < SHORTEST_WITH_STOPS {
            consider(costs.stint(start, laps), start, Vec::new());
            continue;
        }
        for next in Compound::ALL.into_iter().filter(|next| *next != start) {
            for at in 1..laps {
                consider(costs.stint(start, at) + costs.stint(next, laps - at) + stop, start, vec![(at, next)]);
            }
        }
        for (next, last) in Compound::ALL.into_iter().flat_map(|next| Compound::ALL.map(|last| (next, last))).filter(|(next, last)| *next != start || *last != start) {
            let cost = |(a, b): (u32, u32)| costs.stint(start, a) + costs.stint(next, b - a) + costs.stint(last, laps - b) + stop * 2.0;
            let quickest = (1..laps).flat_map(|a| (a + 1..laps).map(move |b| (a, b))).min_by(|a, b| cost(*a).total_cmp(&cost(*b)));
            if let Some((a, b)) = quickest {
                consider(cost((a, b)), start, vec![(a, next), (b, last)]);
            }
        }
    }
    (best.1, best.2)
}

pub fn fading(law: &Law, laps: u32, stop: f32) -> (f32, f32) {
    let (start, plan) = strategy(law, laps.max(1), stop, 0);
    let cost = |used: f32| {
        let (mut compound, mut worn, mut sum) = (start, 0, 0.0);
        for lap in 0..laps.max(1) {
            if let Some((_, next)) = plan.iter().find(|(at, _)| *at == lap) {
                (compound, worn) = (*next, 0);
            }
            sum += law.loss(compound, (worn as f32 + 0.5) * used);
            worn += 1;
        }
        sum
    };
    let count = laps.max(1) as f32;
    ((cost(1.0) / count - law.loss(Compound::Soft, 0.0)).max(0.0), (cost(1.0 + SAVING) - cost(1.0 - SAVING)) / (2.0 * SAVING * count))
}

fn ruled(track: &Track, ladder: &Ladder, laps: u32) -> (Arc<Law>, f32) {
    let stop = pits::loss(track, ladder);
    (Arc::new(Law::new(ladder, laps, stop)), stop)
}

impl Race {
    pub fn rules(track: &Track, level: f32, laps: u32) -> (Arc<Law>, f32, Arc<Ladder>) {
        let course = Course::new(track);
        let ladder = Arc::new(course.ladder(&proven_at(&track.id, level).unwrap_or_else(|| best(&course).0).tune()));
        let (law, stop) = ruled(track, &ladder, laps);
        (law, stop, ladder)
    }

    pub fn new(track: &Track, count: usize, player: Option<usize>, difficulty: f32, laps: u32, seed: u32) -> Race {
        let course = Course::new(track);
        let right = proven_at(&track.id, difficulty).unwrap_or_else(|| best(&course).0);
        let tune = right.tune();
        let ladder = Arc::new(course.ladder(&tune));
        let (law, stop) = ruled(track, &ladder, laps);
        let stride = STRIDES.into_iter().find(|stride| shared(*stride, count) == 1).unwrap_or(1);
        let mut racers: Vec<Racer> = (0..count)
            .map(|place| {
                let (s, d) = slot(track, place);
                Racer {
                    car: Car::on_grid(track, s, d),
                    rival: None,
                    distance: s - track.length,
                    finish: None,
                    lapped: 0,
                    retired: false,
                    broken: false,
                    rank: (place * stride + seed as usize * 3 + 2) % count,
                    rescues: 0,
                    cause: Cause::Driven,
                    entered: false,
                    s,
                    d,
                    stall: place * 5 % STALLS,
                    plan: Vec::new(),
                    call: None,
                    stops: 0,
                    used: vec![Compound::Medium],
                    service: None,
                    work: 0.0,
                    crewed: 0.0,
                    gone: 0.0,
                    coming: None,
                    shed: None,
                    pitting: false,
                    ghost: 0.0,
                    conduct: Conduct::default(),
                    splits: [None; SECTORS],
                    best: None,
                    laps: Vec::new(),
                    turns: Vec::new(),
                    worn: None,
                    warmed: [0.0; 2],
                    unfit: 0.0,
                    trace: Trace::default(),
                    clean: true,
                    crossed: f32::NEG_INFINITY,
                    jumped: false,
                    slot: s,
                    began: None,
                    served: false,
                    slow: 0.0,
                    drift: 0.0,
                    stray: 0.0,
                    caution: 0.0,
                    followed: 0,
                    shy: 0.0,
                    touched: 0.0,
                    guest: None,
                    hosted: false,
                }
            })
            .collect();
        let paces = paces(&ladder, difficulty, count);
        for (place, racer) in racers.iter_mut().enumerate() {
            racer.car.tyres = Tyres::new(Compound::Medium, law.clone());
            if Some(place) != player {
                racer.car.fit(steadied(Setup { energy: (place + seed as usize) % 3, ..right }.tune()));
                let (compound, plan) = strategy(&law, laps, stop, seed.wrapping_mul(613).wrapping_add(place as u32 * 7919));
                racer.car.tyres = Tyres::new(compound, law.clone());
                racer.used = vec![compound];
                racer.plan = plan;
                let mut rival = Rival::new(paces[racer.rank].clone(), seed.wrapping_mul(977) + place as u32);
                let luck = seed.wrapping_mul(7_919).wrapping_add(place as u32 * 104_729 + 1).wrapping_mul(2_654_435_769) >> 8;
                rival.form = mix(TODAY.0, TODAY.1, luck as f32 / (1u32 << 24) as f32);
                racer.rival = Some(rival);
            }
        }
        let hold = LIGHTS + 0.4 + (seed.wrapping_mul(2_654_435_769) >> 24) as f32 / 256.0 * 1.6;
        Race { racers, player, laps, clock: 0.0, spare: 0.0, bump: 0.0, kind: Kind::Race, corners: corners(track), bent: course.bent(), step: track.step, difficulty, growth: Growth::default(), styles: Vec::new(), ladders: Vec::new(), prepared: 0.0, law, toll: stop, turning: track.lane.as_ref().map_or(0.0, |lane| lane.at(-COMMITTED)), ladder, hold, ended: None, seed, answered: Vec::new(), stops: track.lane.is_some(), fate: None, slowed: None, trail: Vec::new(), weather: Weather::default(), driven: false, order: Order::Keep, usher: None, guide: None, resting: false, led: false, moved: None, trusting: false }
    }

    pub fn qualifying(track: &Track, count: usize, player: Option<usize>, difficulty: f32, seed: u32) -> Race {
        let mut session = Race::new(track, count, player, difficulty, 1, seed);
        session.kind = Kind::Qualifying;
        session.hold = 0.0;
        let first = session.player.unwrap_or(0);
        session.guide = session.player.map(|_| Rival::new(Arc::new(session.ladder.pace(difficulty)), seed));
        let run_up = session.run_up(track.length);
        for k in 0..count {
            let behind = run_up + ((k + count - first) % count) as f32 * QUEUE;
            let s = track.length - behind;
            session.fit(k, Compound::Soft);
            let racer = &mut session.racers[k];
            racer.put(track, s, track.at(s).line);
            (racer.s, racer.d, racer.distance) = (s, track.at(s).line, -behind);
            racer.plan.clear();
            racer.rival.iter_mut().for_each(|rival| rival.form = 1.0);
            racer.ghost = f32::INFINITY;
            racer.conduct.strict = true;
        }
        session.roll();
        session
    }

    fn run_up(&self, length: f32) -> f32 {
        let steps = (1..).map(|k| k as f32 * RUN_UP_STEP);
        let mut left = RUN_UP;
        steps.take_while(|back| *back < length * 0.5).find(|back| {
            left -= RUN_UP_STEP / (self.ladder.fastest(length - back) * CARELESS);
            left <= 0.0
        }).unwrap_or(length * 0.5)
    }

    fn roll(&mut self) {
        for racer in &mut self.racers {
            racer.car.roll(self.ladder.fastest(racer.s) * CARELESS);
        }
        self.resting = false;
    }

    pub fn is_guided(&self) -> bool {
        self.guide.is_some() && !self.driven
    }

    pub fn is_resting(&self) -> bool {
        self.resting
    }

    pub fn handover(&self) -> Option<f32> {
        let own = &self.racers[self.player.filter(|_| self.kind == Kind::Qualifying && !self.resting)?];
        if own.distance >= 0.0 {
            return own.began.map(|began| began - self.clock).filter(|gone| *gone > -WELCOMED);
        }
        let mut speed = own.car.velocity.length().max(1.0);
        let steps = (-own.distance / RUN_UP_STEP).ceil();
        let step = -own.distance / steps;
        let left = (0..steps as usize).map(|k| {
            speed += (self.ladder.fastest(own.s + k as f32 * step) * CARELESS - speed) * (step / (speed * CATCHING_UP)).min(1.0);
            step / speed.max(1.0)
        });
        Some(left.sum())
    }

    pub fn hopes(&self) -> (f32, f32) {
        let mut laps: Vec<f32> = (0..self.racers.len()).filter(|k| Some(*k) != self.player).map(|k| self.ladder.pace(self.difficulty - self.racers[k].rank as f32 * SPREAD).lap).collect();
        laps.sort_by(f32::total_cmp);
        (laps.first().copied().unwrap_or(0.0), laps.get(laps.len() / 2).copied().unwrap_or(0.0))
    }

    pub fn grid(&self, track: &Track, laps: u32) -> Race {
        let mut race = Race::new(track, self.racers.len(), self.player, self.difficulty, laps, self.seed);
        race.develop(track, self.growth);
        race.lean(track, &self.styles);
        race.seat(track, &self.order());
        race
    }

    pub fn place_by_setup(&mut self, track: &Track, lost: f32) {
        let Some(player) = self.player else { return };
        let count = self.racers.len();
        let told = self.ladder.pace(self.difficulty - SPREAD * (count - 1) as f32 * 0.5).lap + lost;
        let ahead = (0..count).filter(|k| *k != player && self.ladder.pace(self.difficulty - self.racers[*k].rank as f32 * SPREAD).lap < told).count();
        let mut order: Vec<usize> = (0..count).filter(|k| *k != player).collect();
        order.insert(ahead, player);
        self.seat(track, &order);
    }

    fn seat(&mut self, track: &Track, order: &[usize]) {
        for (place, k) in order.iter().enumerate() {
            let (s, d) = slot(track, place);
            let racer = &mut self.racers[*k];
            racer.put(track, s, d);
            (racer.s, racer.d, racer.distance, racer.slot) = (s, d, s - track.length, s);
        }
    }

    pub fn prepare(&mut self, seconds: f32) {
        self.hold += seconds;
        self.prepared = seconds;
        if self.kind == Kind::Qualifying {
            self.resting = true;
            self.racers.iter_mut().for_each(|racer| racer.car.roll(0.0));
        }
    }

    pub fn skip(&mut self) {
        if let Some(left) = self.waiting() {
            self.hold -= left;
            self.prepared -= left;
        }
    }

    pub fn recover(&mut self, track: &Track) {
        let grid = self.phase() == Phase::Grid || self.is_guided();
        let Some(racer) = self.racers.get_mut(self.player.unwrap_or(0)).filter(|racer| !grid && racer.service.is_none()) else { return };
        let line = track.at(racer.s).line * 0.5;
        let lane = track.lane.filter(|lane| lane.holds(racer.s, racer.d));
        racer.put(track, racer.s, lane.map_or(line, |lane| lane.path(lane.along(racer.s), line, track.half_width, None)));
        racer.ghost = racer.ghost.max(GHOSTLY);
        racer.clean = false;
    }

    pub fn break_down(&mut self, racer: usize, distance: f32) {
        self.fate = Some((racer, distance));
    }

    pub fn fate(&self) -> Option<(usize, f32)> {
        self.fate
    }

    pub fn tempt_fate(&mut self) {
        let mut random = self.seed.wrapping_mul(2_246_822_519) ^ self.laps;
        let mut luck = || {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            random ^= random >> 13;
            (random >> 8) as f32 / (1u32 << 24) as f32
        };
        let (chance, who, when) = (luck(), luck(), luck());
        if self.kind == Kind::Qualifying || self.laps < SHORTEST_WITH_STOPS || self.racers.len() < FEWEST || chance > LUCKLESS {
            return;
        }
        let nemesis = self.nemesis();
        let able: Vec<usize> = (0..self.racers.len()).filter(|k| Some(*k) != self.player && Some(*k) != nemesis).collect();
        let racer = able[(who * able.len() as f32) as usize % able.len()];
        self.break_down(racer, self.ladder.length * (1.05 + when * (self.laps as f32 - 2.3)));
    }

    pub fn duel(&self) -> Option<(usize, bool, [f32; 2])> {
        let player = self.player.filter(|_| self.kind == Kind::Race && self.phase() == Phase::Green)?;
        let order = self.order();
        let place = order.iter().position(|k| *k == player)?;
        let rival = *order.get(if place > 0 { place - 1 } else { 1 })?;
        let (own, other) = (&self.racers[player], &self.racers[rival]);
        let gaps = own.trace.beside(&other.trace, 3).filter(|gaps| !other.retired && own.finish.is_none() && gaps.iter().all(|gap| gap.abs() < UNLIKE))?;
        Some((rival, place > 0, gaps))
    }

    pub fn neutral(&self) -> Option<f32> {
        self.slowed.map(|since| since + NEUTRAL - self.clock)
    }

    pub fn allowed(&self, s: f32) -> Option<f32> {
        let since = self.clock - self.slowed?;
        Some((self.ladder.fastest(s) * (1.0 - (1.0 - SLOWED) * smoothstep(0.0, NOTICE, since))).max(SLOWEST))
    }

    pub fn beside(&self, lane: &Lane) -> Option<Aside> {
        let own = &self.racers[self.player?];
        let (place, d) = lane.stall(own.stall);
        let (past, aside, speed) = (lane.along(own.s) - place, d - own.d, own.car.velocity.length());
        if speed > SLOW || own.pitting && self.is_guided() || !lane.holds(own.s, own.d) || own.served || own.service.is_some() {
            return None;
        }
        match past {
            past if past.abs() < REACH => (aside.abs() >= ASTRAY).then_some(if aside > 0.0 { Aside::Right } else { Aside::Left }),
            past if past.abs() > MISSED || speed > STANDING => None,
            past if past > 0.0 => Some(Aside::Behind),
            _ => Some(Aside::Ahead),
        }
    }

    pub fn is_rolling_back_into_its_box(&self, lane: &Lane) -> bool {
        let Some(own) = self.player.map(|player| &self.racers[player]) else { return false };
        let (place, d) = lane.stall(own.stall);
        let within = (lane.along(own.s) - place).abs() < REACH && (d - own.d).abs() < ASTRAY;
        within && lane.holds(own.s, own.d) && !own.served && own.service.is_none() && own.car.velocity.dot(own.car.forward()) < 0.0
    }

    pub fn held_up(&self, track: &Track) -> Option<f32> {
        self.held_up_after(track, 0.0)
    }

    pub fn held_up_after(&self, track: &Track, seconds: f32) -> Option<f32> {
        let own = &self.racers[self.player?];
        if own.ghost > 0.0 || own.pitting {
            return None;
        }
        let speed = own.car.velocity.length();
        self.racers
            .iter()
            .enumerate()
            .filter(|(k, other)| Some(*k) != self.player && !other.retired && other.ghost <= 0.0 && (other.distance - own.distance).abs() < track.length * LAPPED)
            .map(|(_, other)| ((other.s - own.s).rem_euclid(track.length), other))
            .filter(|(gap, other)| {
                let other_speed = other.car.velocity.length();
                let meeting = ((gap - CAR) / (speed - other_speed).max(1.0)).clamp(0.0, FORESEEN);
                let aside = |after: f32| (other.d - own.d + (other.drift - own.drift) * after).abs() < ABREAST;
                *gap > CAR * 0.8 && *gap < WATCHED && (aside(0.0) || aside(meeting))
            })
            .map(|(gap, other)| (other.car.velocity.length(), gap))
            .map(|(other, gap)| (other * other + 2.0 * CALM_BRAKING * (gap - (speed - other).max(0.0) * seconds - CAR - SPACE).max(0.0)).sqrt())
            .min_by(f32::total_cmp)
    }

    pub fn free(&self, track: &Track) -> (f32, f32) {
        let Some(own) = self.player.map(|k| &self.racers[k]).filter(|own| own.ghost <= 0.0 && !own.pitting) else { return FREE };
        self.racers
            .iter()
            .enumerate()
            .filter(|(k, other)| Some(*k) != self.player && !other.retired && other.ghost <= 0.0 && (other.distance - own.distance).abs() < track.length * LAPPED)
            .map(|(_, other)| (((other.s - own.s + track.length * 0.5).rem_euclid(track.length) - track.length * 0.5).abs(), other))
            .filter(|(gap, other)| *gap < CAR * 0.8 || *gap < ALONGSIDE && (other.d - own.d).abs() > SIDE)
            .fold(FREE, |free, (gap, other)| {
                let beside = 1.0 - smoothstep(CAR * 0.8, ALONGSIDE, gap);
                let soon = other.d + (other.drift - own.drift) * NEXT * beside;
                let elbow = ELBOW - (1.0 - beside) * SPARED;
                match other.d > own.d {
                    true => (free.0, free.1.min(other.d.min(soon) - elbow)),
                    false => (free.0.max(other.d.max(soon) + elbow), free.1),
                }
            })
    }

    pub fn flag(&self, track: &Track) -> Option<Flag> {
        let own = &self.racers[self.player.filter(|_| self.kind == Kind::Race && self.phase() == Phase::Green && self.green() > SETTLING)?];
        if own.finish.is_some() {
            return None;
        }
        if self.slowed.is_some() {
            return Some(Flag::Virtual);
        }
        if own.caution > 0.0 {
            return Some(Flag::Yellow);
        }
        let speed = own.car.velocity.length();
        let ahead = |other: &Racer| (other.s - own.s).rem_euclid(track.length);
        let away = |other: &Racer| track.lane.is_some_and(|lane| lane.holds(other.s, other.d));
        let mut others = self.racers.iter().enumerate().filter(|(k, _)| Some(*k) != self.player).map(|(_, other)| other).filter(|other| !away(other));
        let lapping = |other: &Racer| other.finish.is_none() && other.distance - own.distance > track.length * LAPPING && track.length - ahead(other) < speed.max(HAZARD) * SOON;
        others.any(lapping).then_some(Flag::Blue)
    }

    pub fn lined_up(&self, k: usize) -> usize {
        self.racers.iter().filter(|racer| racer.slot() > self.racers[k].slot()).count() + 1
    }

    pub fn is_done(&self) -> bool {
        self.player.is_some_and(|player| self.racers[player].finish.is_some())
    }

    pub fn expect(&mut self, weather: Weather) {
        self.weather = weather;
        let water = self.weather.water(0.0);
        let start = Compound::fitting(water);
        let seated = self.player;
        for (k, racer) in self.racers.iter_mut().enumerate() {
            racer.car.water = water;
            if !self.weather.is_dry() {
                racer.plan.clear();
            }
            if start.is_grooved() && Some(k) != seated {
                racer.car.tyres = Tyres::new(start, self.law.clone());
                racer.used = vec![start];
            }
        }
    }

    pub fn choice(&self) -> &'static [Compound] {
        const DRY: [Compound; 3] = Compound::ALL;
        const EVERY: [Compound; 5] = Compound::EVERY;
        if self.weather.is_dry() { &DRY } else { &EVERY }
    }

    pub fn dress_for_the_weather(&mut self, k: usize) {
        let now = self.racers[k].car.tyres.compound;
        let right = now.suited_to(self.weather.water(0.0));
        if right != now {
            self.fit(k, right);
        }
    }

    fn foreseen(&self, k: usize) -> Option<Stop> {
        let lap = self.racers[k].lap(self.ladder.length);
        (0..self.laps.saturating_sub(lap)).find_map(|later| self.shelter(k, later).map(|compound| Stop { lap: lap + later, compound, was: None }))
    }

    pub fn wasted(&self, k: usize) -> f32 {
        let (water, now) = (self.weather.water(self.green().max(0.0) + self.ladder.lap(1.0)), self.racers[k].car.tyres.compound);
        let lap = |compound: Compound| self.ladder.lap(compound.hold(water));
        (lap(now) - lap(self.advised(k))).max(0.0)
    }

    fn shelter(&self, k: usize, later: u32) -> Option<Compound> {
        let racer = &self.racers[k];
        self.weathered(k, later).filter(|(_, due)| *due && !racer.pitting && !racer.broken).map(|(best, _)| best)
    }

    pub fn pays(&self, k: usize) -> bool {
        let racer = &self.racers[k];
        let water = self.water_ahead(k, 0);
        if water.is_empty() || racer.finish.is_some() || !self.stops {
            return false;
        }
        let (tyres, damage) = (&racer.car.tyres, racer.car.damage);
        let used = tyres.used.iter().sum::<f32>() / 4.0;
        let fresh = [self.advised(k), tyres.compound].into_iter().map(|next| self.stint(next, 0.0, &water)).fold(f32::MAX, f32::min);
        let owing = self.needs_two_compounds() && racer.used.iter().all(|compound| *compound == racer.used[0]);
        owing || !racer.plan.is_empty() || self.limped(tyres.compound, used, &water, damage.pace()) - fresh > self.toll + damage.repair()
    }

    fn stint(&self, compound: Compound, worn: f32, water: &[f32]) -> f32 {
        self.limped(compound, worn, water, 1.0)
    }

    fn limped(&self, compound: Compound, worn: f32, water: &[f32], share: f32) -> f32 {
        let mut worn = worn;
        let lap = |water: &f32| {
            let grip = compound.hold(*water) * self.law.grip(compound, worn) * share;
            let taken = self.ladder.lap(grip) + (SAFE_GRIP - compound.hold(*water)).max(0.0) * DANGER;
            worn += compound.chewed(*water);
            taken
        };
        water.iter().map(lap).sum()
    }

    fn water_ahead(&self, k: usize, later: u32) -> Vec<f32> {
        let left = self.laps.saturating_sub(self.racers[k].lap(self.ladder.length) + later);
        let lap = self.ladder.lap(1.0);
        let now = self.green().max(0.0) + later as f32 * lap;
        (1..=left).map(|j| self.weather.water(now + (j as f32 * lap).min(OUTLOOK))).collect()
    }

    fn second_thoughts(&self, k: usize) -> Option<Compound> {
        let racer = &self.racers[k];
        let called = racer.call.filter(|_| racer.service.is_none() && !racer.pitting)?;
        let (better, water) = (self.advised(k), self.water_ahead(k, 0));
        (better != called && self.stint(called, 0.0, &water) - self.stint(better, 0.0, &water) > SURE).then_some(better)
    }

    fn weathered(&self, k: usize, later: u32) -> Option<(Compound, bool)> {
        let racer = &self.racers[k];
        let left = self.laps.saturating_sub(racer.lap(self.ladder.length) + later);
        if self.weather.is_dry() || left == 0 || racer.finish.is_some() {
            return None;
        }
        let lap = self.ladder.lap(1.0);
        let ahead = self.water_ahead(k, later);
        let used = racer.car.tyres.used.iter().sum::<f32>() / 4.0 + later as f32 * racer.wears();
        let current = racer.car.tyres.compound;
        let cost = |compound: Compound, worn: f32, from: usize, to: usize| self.stint(compound, worn, &ahead[from..to]);
        let tired = racer.car.tyres.worn(used) > TIRED;
        let slick = if current.is_grooved() || tired { self.dry(k) } else { current };
        let all = ahead.len();
        let fresh = |compound: Compound| cost(compound, if compound == current && !tired { used } else { 0.0 }, 0, all);
        let best = [slick, Compound::Intermediate, Compound::Wet].into_iter().min_by(|a, b| fresh(*a).total_cmp(&fresh(*b)))?;
        let nerve = 0.75 + (self.seed.wrapping_mul(31).wrapping_add(k as u32 * 97) % 64) as f32 / 64.0 * 0.6;
        let gain = cost(current, used, 0, all) - fresh(best);
        if best == current && !tired || gain <= self.toll * nerve {
            return Some((best, false));
        }
        let waiting = (1..all.min((OUTLOOK / lap) as usize + 1)).any(|wait| {
            let then = [slick, Compound::Intermediate, Compound::Wet].into_iter().map(|compound| cost(compound, 0.0, wait, all)).fold(f32::MAX, f32::min);
            cost(current, used, 0, wait) + then < fresh(best) - WORTH_WAITING
        });
        Some((best, tired || !waiting))
    }

    fn dry(&self, k: usize) -> Compound {
        suited(&self.law, &self.racers[k], self.laps, false, self.ladder.length, self.toll)
    }

    pub fn classified(&self, length: f32) -> usize {
        let enough = length * self.laps as f32 * CLASSIFIED;
        self.racers.iter().filter(|racer| !racer.retired && (racer.finish.is_some() || racer.distance >= enough)).count()
    }

    pub fn needs_two_compounds(&self) -> bool {
        self.kind == Kind::Race && self.laps >= SHORTEST_WITH_STOPS && self.stops && self.weather.is_dry()
    }

    pub fn conclude(&mut self, track: &Track) {
        if self.kind == Kind::Qualifying || !self.is_done() {
            return;
        }
        let until = self.clock + SEEN_OUT;
        while self.phase() != Phase::Over && self.clock < until {
            self.step(track, Controls::default());
        }
        let (length, run) = (self.ladder.length, self.clock - self.hold);
        let (goal, two) = (length * self.laps as f32, self.needs_two_compounds());
        for racer in self.racers.iter_mut().filter(|racer| racer.finish.is_none() && !racer.retired) {
            if racer.broken || racer.distance < length * 0.5 {
                racer.retired = true;
                continue;
            }
            let left = length - racer.distance.rem_euclid(length);
            racer.finish = Some(run + left * run / racer.distance);
            racer.distance += left;
            racer.lapped = ((goal - racer.distance) / length).round().max(0.0) as u32;
            if two && racer.used.iter().all(|compound| *compound == racer.used[0]) {
                racer.conduct.unchanged();
            }
        }
    }

    fn tick(&mut self) {
        let due = TICK - self.spare;
        let clock = self.clock + due;
        self.spare = (clock - self.clock) - due;
        self.clock = clock;
    }

    pub fn hold(&self) -> f32 {
        self.hold
    }

    pub fn waiting(&self) -> Option<f32> {
        Some(self.prepared - self.clock).filter(|left| *left > 0.0)
    }

    pub fn again(&self, track: &Track, difficulty: f32) -> Race {
        let mut race = Race::new(track, self.racers.len(), self.player, difficulty, self.laps, self.seed.wrapping_add(1));
        race.develop(track, self.growth);
        race.lean(track, &self.styles);
        race
    }

    pub fn develop(&mut self, track: &Track, growth: Growth) {
        if growth.levels == self.growth.levels {
            return;
        }
        let course = Course::new(track);
        let right = proven_at(&track.id, self.difficulty).unwrap_or_else(|| best(&course).0);
        self.growth = growth;
        self.ladder = Arc::new(course.ladder(&growth.on(right.tune())));
        for (_, racer) in self.racers.iter_mut().enumerate().filter(|(k, _)| Some(*k) != self.player) {
            racer.car.fit(growth.on(racer.car.tune));
        }
        self.set_difficulty(self.difficulty);
    }

    pub fn lean(&mut self, track: &Track, styles: &[Style]) {
        if styles.is_empty() {
            return;
        }
        let course = Course::new(track);
        let right = proven_at(&track.id, self.difficulty).unwrap_or_else(|| best(&course).0);
        let known = Style::ALL.map(|style| match style.on(right) {
            setup if !styles.contains(&style) || Setup { energy: right.energy, ..setup } == right && self.growth.styled(style).levels == self.growth.levels => self.ladder.clone(),
            setup => Arc::new(course.ladder(&self.growth.styled(style).on(setup.tune()))),
        });
        self.styles = styles.to_vec();
        self.ladders = (0..self.racers.len()).map(|k| known[self.style(k) as usize].clone()).collect();
        for k in (0..self.racers.len()).filter(|k| Some(*k) != self.player) {
            let usual = Setup { energy: (k + self.seed as usize) % 3, ..right };
            let tune = self.growth.styled(self.style(k)).on(self.style(k).on(usual).tune());
            self.racers[k].car.fit(steadied(tune));
        }
        self.set_difficulty(self.difficulty);
    }

    pub fn style(&self, racer: usize) -> Style {
        self.styles.get(racer).copied().unwrap_or_default()
    }

    pub fn fit(&mut self, racer: usize, compound: Compound) {
        self.racers[racer].car.tyres = Tyres::new(compound, self.law.clone());
        self.racers[racer].used = vec![compound];
        if (self.driven || self.led) && self.player == Some(racer) {
            self.plan_stops(racer);
        }
    }

    pub fn tune(&mut self, racer: usize, tune: Tune) {
        self.racers[racer].car.fit(tune);
    }

    pub fn order_given(&self) -> Order {
        self.order
    }

    pub fn takes_orders(&self) -> bool {
        self.driven && self.kind == Kind::Race && self.player.is_some_and(|player| self.racers[player].finish.is_none())
    }

    pub fn push(&mut self, by: i32) {
        if self.takes_orders() {
            self.order = self.order.next(by);
            self.obey();
            let before = self.next_stop();
            self.plan_again();
            if let (Some(before), now) = (before, self.next_stop()) {
                let was = self.moved.filter(|(_, since)| self.clock < since + RECALLED).map_or(before.lap, |(was, _)| was);
                self.moved = now.filter(|now| now.lap != was).map(|_| (was, self.clock));
            }
        }
    }

    fn obey(&mut self) {
        let Some(player) = self.player else { return };
        let racer = &mut self.racers[player];
        racer.car.haste = self.order.wear();
        if let Some(rival) = racer.rival.as_mut().filter(|_| self.driven) {
            (rival.form, rival.risk) = (self.order.form(), self.order.risk());
        }
    }

    pub fn drive_itself(&mut self, itself: bool, ladder: impl FnOnce(&Tune) -> Arc<Ladder>) {
        let Some(player) = self.player else { return };
        let racer = &mut self.racers[player];
        if self.driven == itself || racer.finish.is_some() {
            return;
        }
        (self.driven, self.usher, self.led) = (itself, None, false);
        racer.plan.clear();
        racer.pitting &= racer.served || racer.service.is_some() || racer.call.is_some();
        racer.rival = itself.then(|| Rival::new(Arc::new(ladder(&racer.car.tune).pace(self.difficulty)), self.seed.wrapping_mul(977) + player as u32));
        self.order = Order::Keep;
        self.obey();
        if itself {
            self.plan_stops(player);
        }
    }

    pub fn lead_to_the_pits(&mut self, called: bool, led: bool) {
        let Some(player) = self.player.filter(|_| !self.driven) else { return };
        if (called || led) != self.usher.is_some() {
            self.usher = (called || led).then(|| Rival::new(Arc::new(self.ladder.pace(self.difficulty)), self.seed));
        }
        self.racers[player].pitting &= self.usher.is_some();
        if led == self.led {
            return;
        }
        self.led = led;
        let racer = &mut self.racers[player];
        racer.plan.clear();
        racer.pitting &= racer.served || racer.service.is_some() || racer.call.is_some();
        if led {
            self.plan_stops(player);
        }
    }

    fn plan_again(&mut self) {
        let Some(player) = self.player else { return };
        if self.phase() == Phase::Grid {
            return self.plan_stops(player);
        }
        let (length, laps, two) = (self.ladder.length, self.laps, self.needs_two_compounds());
        let racer = &mut self.racers[player];
        if !self.stops || laps < SHORTEST_WITH_STOPS || !self.weather.is_dry() || racer.pitting || racer.service.is_some() || racer.lap(length) >= laps {
            return;
        }
        let missed = racer.s > self.turning && self.turning > length * 0.5;
        let rest = 1.0 - (racer.distance / length).max(0.0).fract();
        let worn = racer.car.tyres.used.iter().sum::<f32>() / 4.0 + rest * racer.wears();
        racer.plan = onward(&self.law, racer, laps, two, length, self.toll, worn, missed);
    }

    pub fn next_stop(&self) -> Option<Stop> {
        let was = self.moved.filter(|(_, since)| self.clock < since + RECALLED).map(|(was, _)| was);
        let player = self.player?;
        let planned = self.racers[player].plan.first().map(|(lap, compound)| Stop { lap: *lap, compound: *compound, was });
        planned.or_else(|| self.foreseen(player).filter(|_| self.kind == Kind::Race && self.stops))
    }

    fn plan_stops(&mut self, player: usize) {
        let (length, laps, two) = (self.ladder.length, self.laps, self.needs_two_compounds());
        let racer = &mut self.racers[player];
        if self.kind == Kind::Race && self.stops && self.weather.is_dry() {
            let start = racer.used.first().copied().unwrap_or(racer.car.tyres.compound);
            let plan = scheme(&self.law, laps, self.toll, racer.wears(), start);
            let now = racer.lap(length) + (racer.s > self.turning && self.turning > length * 0.5 && racer.distance > 0.0) as u32;
            racer.plan = plan.into_iter().skip(racer.stops as usize).map(|(lap, next)| (lap.max(now), next)).filter(|(lap, _)| *lap < laps).collect();
            let first = racer.used.first().copied();
            if racer.stops > 0 && two && racer.used.iter().chain(racer.plan.iter().map(|(_, next)| next)).all(|used| Some(*used) == first) {
                racer.plan = onward(&self.law, racer, laps, two, length, self.toll, 0.0, false);
            }
        }
    }

    pub fn trust(&mut self) {
        self.trusting = true;
    }

    pub fn is_trusting(&self) -> bool {
        self.trusting
    }

    pub fn call(&mut self, compound: Option<Compound>) {
        self.trusting = false;
        if let Some(player) = self.player {
            self.racers[player].call = compound;
        }
    }

    pub fn advised(&self, k: usize) -> Compound {
        if !self.weather.is_dry() {
            let soon = || Compound::fitting(self.weather.water(self.green().max(0.0) + self.ladder.lap(1.0)));
            let racer = &self.racers[k];
            if let Some((_, planned)) = racer.plan.first().filter(|(lap, _)| *lap <= racer.lap(self.ladder.length)) {
                return *planned;
            }
            let wanted = self.weathered(k, 0).map_or_else(soon, |(best, _)| best);
            return if wanted.is_grooved() { wanted } else { self.dry(k) };
        }
        suited(&self.law, &self.racers[k], self.laps, self.needs_two_compounds(), self.ladder.length, self.toll)
    }

    pub fn mean_water(&self) -> f32 {
        let whole = self.ladder.lap(1.0) * self.laps as f32;
        (0..SAMPLES).map(|k| self.weather.water(whole * (k as f32 + 0.5) / SAMPLES as f32)).sum::<f32>() / SAMPLES as f32
    }

    pub fn nemesis(&self) -> Option<usize> {
        self.player?;
        let away = |racer: &Racer| racer.rival.as_ref().map(|rival| (rival.pace.difficulty - self.difficulty).abs());
        (0..self.racers.len())
            .filter(|k| Some(*k) != self.player)
            .filter_map(|k| away(&self.racers[k]).map(|away| (k, away)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k)
    }

    pub fn beaten(&self) -> Option<bool> {
        let (player, nemesis) = (self.player?, self.nemesis()?);
        self.racers[player].finish?;
        self.order().into_iter().find(|k| *k == player || *k == nemesis).map(|k| k == player)
    }

    pub fn measured(&self) -> Option<f32> {
        let own = self.racers[self.player?].best?;
        let known = |racer: &Racer| Some(racer.best? / self.ladder.time(racer.rival.as_ref()?.pace.difficulty));
        let mut shares: Vec<f32> = self.racers.iter().enumerate().filter(|(k, _)| Some(*k) != self.player).map(|(_, racer)| racer).filter_map(known).collect();
        shares.sort_by(f32::total_cmp);
        Some(self.ladder.level(own / shares.get(shares.len() / 2)?))
    }

    pub fn rank_by(&mut self, strength: &[f32]) {
        let mut random = self.seed;
        let mut form = |strength: f32| {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            strength + ((random >> 8) as f32 / (1u32 << 24) as f32 - 0.5) * FORM
        };
        let form: Vec<f32> = strength.iter().map(|strength| form(*strength)).collect();
        let mut order: Vec<usize> = (0..self.racers.len()).collect();
        order.sort_by(|a, b| form[*b].total_cmp(&form[*a]));
        order.into_iter().enumerate().for_each(|(rank, k)| self.racers[k].rank = rank);
        self.set_difficulty(self.difficulty);
    }

    pub fn set_difficulty(&mut self, difficulty: f32) {
        self.difficulty = difficulty;
        let paces = paces(&self.ladder, difficulty, self.racers.len());
        let own = self.player.filter(|_| self.driven);
        for (k, racer) in self.racers.iter_mut().enumerate().filter(|(k, _)| Some(*k) != own) {
            if let Some(rival) = &mut racer.rival {
                rival.pace = match self.ladders.get(k).filter(|own| !Arc::ptr_eq(own, &self.ladder)) {
                    Some(own) => Arc::new(own.pace(difficulty - racer.rank as f32 * SPREAD)),
                    None => paces[racer.rank].clone(),
                };
            }
        }
        if let Some(rival) = self.player.filter(|_| self.driven).and_then(|k| self.racers[k].rival.as_mut()) {
            rival.aim_for(difficulty);
        }
    }

    pub fn phase(&self) -> Phase {
        match self.ended {
            _ if self.clock < self.hold => Phase::Grid,
            Some(since) if self.clock > since + if self.kind == Kind::Qualifying { CHEQUERED } else { LAST_CALL } || self.racers.iter().all(|r| r.finish.is_some() || r.retired) => Phase::Over,
            _ => Phase::Green,
        }
    }

    pub fn lights(&self) -> f32 {
        if self.phase() == Phase::Grid { ((self.clock - self.prepared) / LIGHTS * 5.0).floor().clamp(0.0, 5.0) } else { 0.0 }
    }

    pub fn order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.racers.len()).collect();
        order.sort_by(|&a, &b| {
            let (a, b) = (&self.racers[a], &self.racers[b]);
            match (a.finish, b.finish) {
                (Some(x), Some(y)) => a.lapped.cmp(&b.lapped).then((x + a.conduct.penalty).total_cmp(&(y + b.conduct.penalty))),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => a.retired.cmp(&b.retired).then(b.distance.total_cmp(&a.distance)),
            }
        });
        order
    }

    pub fn sector(&self, racer: usize) -> Option<Sector> {
        let own = &self.racers[racer];
        let total = |r: &Racer, k: usize| r.splits[..=k].iter().copied().sum::<Option<f32>>();
        let k = own.splits.iter().rposition(|split| split.is_some())?;
        let time = total(own, k)?;
        let others: Vec<f32> = self.racers.iter().filter_map(|r| total(r, k)).collect();
        let since = self.clock - own.began? - if own.finish.is_some() { 0.0 } else { time };
        Some(Sector {
            number: k + 1,
            place: others.iter().filter(|other| **other < time).count() + 1,
            gap: time - others.iter().copied().fold(f32::MAX, f32::min),
            since,
        })
    }

    fn follow(&mut self) {
        let front = self.racers.iter().map(|racer| racer.distance).fold(f32::MIN, f32::max);
        while TRAIL + self.trail.len() as f32 * MARK <= front {
            self.trail.push(self.green().max(0.0));
        }
    }

    fn since(&self, distance: f32) -> f32 {
        let now = self.green().max(0.0);
        let along = ((distance - TRAIL) / MARK).max(0.0);
        let Some(&from) = self.trail.get(along as usize) else { return 0.0 };
        let front = self.racers.iter().map(|racer| racer.distance).fold(f32::MIN, f32::max);
        let last = along as usize + 1 >= self.trail.len();
        let to = self.trail.get(along as usize + 1).copied().unwrap_or(now);
        let share = if last { along.fract() * MARK / (front - TRAIL - (self.trail.len() - 1) as f32 * MARK).max(1e-3) } else { along.fract() };
        now - from - (to - from) * share.min(1.0)
    }

    fn answer(&mut self, to: usize) {
        let (length, order) = (self.ladder.length, self.order());
        let Some(place) = order.iter().position(|k| *k == to) else { return };
        for at in [place.checked_sub(1), Some(place + 1)].into_iter().flatten().filter(|at| *at < order.len()) {
            let by = order[at];
            let racer = &self.racers[by];
            let apart = if at < place { self.gap(by, to) } else { self.gap(to, by) };
            let lap = racer.lap(length) + (racer.s > self.turning && self.turning > length * 0.5) as u32;
            let near = racer.plan.first().is_some_and(|(planned, _)| *planned > lap && *planned - lap <= HASTENED);
            let dice = self.seed.wrapping_mul(747_796_405).wrapping_add(by as u32 * 40_503 + lap * 9_973).wrapping_mul(2_654_435_769) >> 24;
            if racer.rival.is_none() || Some(by) == self.player || racer.pitting || racer.retired || racer.broken || racer.lapped > 0 || apart > REACHED || !near || lap >= self.laps || dice as f32 / 256.0 > ANSWERING {
                continue;
            }
            self.racers[by].plan[0].0 = lap;
            self.answered.push(Answer { by, to, lap });
        }
    }

    pub fn gap(&self, leader: usize, racer: usize) -> f32 {
        (self.since(self.racers[racer].distance) - self.since(self.racers[leader].distance)).max(0.0)
    }

    pub fn green(&self) -> f32 {
        self.clock - self.hold
    }

    fn boxed_in(&self, lane: &Lane) -> Vec<bool> {
        let place = |racer: &Racer| lane.stall(racer.stall).0;
        self.racers
            .iter()
            .map(|own| {
                own.service.is_some_and(|left| left > -HELD_BACK)
                    && self.racers.iter().any(|other| {
                        let next = NEXT_DOOR.contains(&(place(other) - place(own)));
                        next && other.pitting && !other.served && lane.holds(other.s, other.d) && lane.along(other.s) > place(own) - PASSING_BY
                    })
            })
            .collect()
    }

    fn let_in(&mut self, track: &Track, near: &[Near], boxed: &[bool]) -> Vec<Option<f32>> {
        let Some(lane) = &track.lane else { return vec![None; self.racers.len()] };
        let held: Vec<usize> = (0..self.racers.len()).filter(|k| boxed[*k]).map(|k| self.racers[k].stall).collect();
        let ready = |racer: &Racer| racer.service.is_some_and(|left| left < POLITE) && !held.contains(&racer.stall);
        let waits = |racer: &Racer| racer.service.is_some_and(|left| left < -PATIENCE);
        for k in 0..self.racers.len() {
            if !lane.holds(self.racers[k].s, self.racers[k].d) && !self.racers[k].pitting {
                self.racers[k].hosted = false;
            }
            if self.racers[k].guest.is_some_and(|guest| !ready(&self.racers[guest]) || lane.along(self.racers[k].s) > lane.stall(self.racers[guest].stall).0) {
                self.racers[k].guest = None;
            }
        }
        for k in (0..self.racers.len()).filter(|k| ready(&self.racers[*k])).collect::<Vec<_>>() {
            if self.racers.iter().any(|racer| racer.guest == Some(k)) {
                continue;
            }
            let place = lane.stall(self.racers[k].stall).0;
            let waited = waits(&self.racers[k]);
            let host = (0..self.racers.len())
                .filter(|j| *j != k && (self.racers[*j].rival.is_some() || Some(*j) == self.player && self.usher.is_some()))
                .filter_map(|j| {
                    let racer = &self.racers[j];
                    let passing = racer.served || !racer.pitting || lane.stall(racer.stall).0 > place;
                    let gap = place - lane.along(racer.s);
                    let willing = racer.guest.is_none() && (waited || !racer.hosted);
                    let able = near[j].speed <= held_back(gap, waited) * 1.08 && gap < FAR_TO_LET_IN;
                    (willing && able && !racer.broken && racer.service.is_none() && passing && (racer.pitting || lane.holds(racer.s, racer.d))).then_some((gap, j))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, j)) = host {
                self.racers[j].guest = Some(k);
                self.racers[j].hosted = true;
            }
        }
        self.racers
            .iter()
            .map(|racer| {
                let guest = &self.racers[racer.guest?];
                let gap = lane.stall(guest.stall).0 - lane.along(racer.s);
                (ready(guest) && gap > 0.0).then(|| held_back(gap, waits(guest)))
            })
            .collect()
    }

    pub fn step(&mut self, track: &Track, player: Controls) {
        self.tick();
        if self.resting {
            if self.phase() == Phase::Grid {
                return;
            }
            self.roll();
        }
        self.follow();
        self.bump = 0.0;
        let qualifying = self.kind == Kind::Qualifying;
        let grid = self.phase() == Phase::Grid;
        let near: Vec<Near> = self
            .racers
            .iter()
            .map(|r| Near { s: r.s, d: if r.ghost > 0.0 { NOWHERE } else { r.d }, speed: r.car.velocity.length(), drift: r.drift, distance: r.distance, pitting: r.pitting, joining: track.lane.as_ref().is_some_and(|lane| r.is_leaving(lane) && r.car.velocity.length() < lane.limit * 0.9) })
            .collect();
        let moving: Vec<Near> = near.iter().zip(&self.racers).map(|(near, racer)| Near { d: if near.speed < CRAWLING { NOWHERE } else { racer.d }, ..*near }).collect();
        let length = track.length;
        let lit = self.lights() > 0.0;
        let (two, toll) = (self.needs_two_compounds(), self.toll);
        let racing = !qualifying && !grid && self.green() > SETTLING;
        let away = |s: f32, d: f32| track.lane.is_some_and(|lane| lane.holds(s, d));
        let hazards: Vec<f32> = self.racers.iter().filter(|racer| racing && racer.stray > STRAYED).map(|racer| racer.s).collect();
        let strays: Vec<f32> = self.racers.iter().map(|racer| racer.stray).collect();
        if let Some((k, at)) = self.fate.filter(|_| racing) {
            let racer = &mut self.racers[k];
            if racer.distance >= at && racer.finish.is_none() && !racer.pitting && !away(racer.s, racer.d) {
                racer.broken = true;
                self.fate = None;
                self.slowed = Some(self.clock);
            }
        }
        if self.neutral().is_some_and(|left| left <= 0.0) {
            self.slowed = None;
        }
        let owing: Vec<u32> = self.racers.iter().map(|racer| racer.followed).collect();
        let allowed: Vec<Option<f32>> = self.racers.iter().map(|racer| self.allowed(racer.s)).collect();
        let slowing = self.slowed.is_some();
        let water = self.weather.water(self.green());
        let unfit: [f32; 5] = if self.weather.is_dry() {
            [0.0; 5]
        } else {
            let best = self.ladder.lap(Compound::fitting(water).hold(water));
            Compound::EVERY.map(|compound| 1.0 - best / self.ladder.lap(compound.hold(water)))
        };
        if racing && !self.weather.is_dry() && (self.clock / THINKING) as u32 != ((self.clock - TICK) / THINKING) as u32 {
            for k in (0..self.racers.len()).filter(|k| self.racers[*k].rival.is_some() || self.led && Some(*k) == self.player).collect::<Vec<_>>() {
                let now = self.racers[k].lap(length);
                if let Some(wanted) = self.shelter(k, 0) {
                    self.racers[k].plan = vec![(now, wanted)];
                } else if !self.racers[k].pitting && self.racers[k].plan.first().is_some_and(|(lap, _)| *lap <= now) {
                    self.racers[k].plan.clear();
                }
            }
        }
        if let Some(player) = self.player.filter(|_| self.trusting && racing && !self.weather.is_dry() && (self.clock / THINKING) as u32 != ((self.clock - TICK) / THINKING) as u32) {
            if let Some(better) = self.second_thoughts(player) {
                self.racers[player].call = Some(better);
            }
        }
        let weathered: Vec<Option<Compound>> = (0..self.racers.len()).map(|k| (!self.weather.is_dry() && self.racers[k].service.is_some()).then(|| self.advised(k))).collect();
        let mends: Vec<bool> = (0..self.racers.len()).map(|k| self.racers[k].car.damage.is_serious() && self.pays(k)).collect();
        let mut leaving: Vec<bool> = self.racers.iter().map(|racer| track.lane.as_ref().is_some_and(|lane| racer.is_leaving(lane))).collect();
        let halting: Vec<Option<f32>> = self.racers.iter().map(|racer| track.lane.as_ref().filter(|_| racer.pitting && !racer.served).map(|lane| lane.stall(racer.stall).0)).collect();
        let boxed = track.lane.as_ref().map_or_else(|| vec![false; self.racers.len()], |lane| self.boxed_in(lane));
        let letting_in = self.let_in(track, &near, &boxed);
        let sees: Vec<bool> = (0..self.racers.len()).map(|j| self.racers[j].rival.is_some() || Some(j) == self.player && self.usher.is_some()).collect();
        let mut usher = self.usher.take();
        let mut guide = self.guide.take().filter(|_| {
            let own = &self.racers[self.player.unwrap_or(0)];
            let touched = player.throttle.max(player.brake).max(player.steer.abs()) > TOUCHED;
            own.distance < 0.0 || own.rival.is_none() && !touched && own.began.is_none_or(|began| self.clock - began < GRACE)
        });
        for (k, racer) in self.racers.iter_mut().enumerate() {
            if racer.retired && !slowing {
                continue;
            }
            racer.car.water = water;
            let own = Some(k) == self.player;
            let loose = own && lit && racer.car.manual && !racer.car.aided && !racer.jumped && player.brake < CLUTCHED;
            let revs = if own { player.throttle } else if lit { 0.62 } else { 0.0 };
            let wanted = if grid && !(loose && player.throttle > 0.05) { revs } else { 0.0 };
            racer.car.clutch += (wanted - racer.car.clutch) * (TICK * REVVED).min(1.0);
            if !grid {
                racer.car.clutch = 0.0;
            }
            if let (Some(lane), true, false) = (&track.lane, racer.rival.is_some() || own && usher.is_some(), qualifying) {
                let along = lane.along(racer.s);
                let aided = !own || racer.rival.is_some() || self.led;
                let due = aided && mends[k] || racer.plan.first().is_some_and(|(lap, _)| racer.lap(length) + if slowing { EARLIER } else { 0 } >= *lap) || own && racer.call.is_some();
                if let Some(rival) = &mut racer.rival {
                    rival.turning_in = due.then(|| (-CALLED - along).rem_euclid(length));
                }
                racer.pitting = match racer.pitting {
                    true if own && !due && along < -COMMITTED => false,
                    true => along < lane.end + AWAY && (!lane.is_walled(along) || lane.encloses(racer.s, racer.d)),
                    false if own && (racer.rival.is_some() && lane.holds(racer.s, racer.d) || lane.encloses(racer.s, racer.d) && (racer.served || along < lane.stall(racer.stall).0 - TURNING_IN)) => !grid && !racer.broken && racer.finish.is_none(),
                    false => due && !grid && !racer.broken && along < -COMMITTED && along > -CALLED && racer.finish.is_none(),
                };
            }
            racer.car.toughness = if self.clock < self.hold + SETTLING { GENTLE } else { 1.0 };
            racer.car.tow = tow(track, &near, k);
            racer.car.controls = match &mut racer.rival {
                _ if grid && loose => Controls { brake: if player.throttle > 0.05 { player.brake } else { 1.0 }, ..player },
                _ if grid => Controls { brake: 1.0, throttle: 0.0, ..player },
                Some(rival) if racer.broken => rival.park(&racer.car, track, PARKED, BEFORE_WALL, LIMPING_ON),
                Some(rival) if racer.pitting => {
                    let lane = track.lane.as_ref().expect("lane");
                    rival.visit(&racer.car, track, lane, racer.stall, racer.served, &near, k)
                }
                Some(rival) if qualifying => rival.alone(&racer.car, track),
                Some(rival) if racer.ghost > 0.0 => rival.drive(&racer.car, track, &moving, k),
                Some(rival) => rival.drive(&racer.car, track, &near, k),
                None if own && guide.is_some() => guide.as_mut().expect("guide").alone(&racer.car, track),
                None => match (&track.lane, &mut usher) {
                    (Some(lane), Some(usher)) if racer.pitting && !racer.broken => usher.visit(&racer.car, track, lane, racer.stall, racer.served, &near, k),
                    _ => player,
                },
            };
            racer.shy = (racer.shy - TICK).max(0.0);
            if racer.shy > 0.0 && racer.rival.is_some() && racer.car.velocity.length() > CREEPING {
                racer.car.controls.throttle = 0.0;
                if racer.car.velocity.length() > racer.touched - BACKED_OFF {
                    racer.car.controls.brake = racer.car.controls.brake.max(EASING);
                }
            }
            if let Some(most) = letting_in[k] {
                let over = racer.car.velocity.length() - most;
                racer.car.controls.throttle *= (-over).clamp(0.0, 1.0);
                racer.car.controls.brake = racer.car.controls.brake.max((over * 0.2).clamp(0.0, 1.0));
            }
            let warned = slowing || hazards.iter().any(|at| (5.0..WARNED).contains(&(at - racer.s).rem_euclid(length)));
            racer.caution = if warned { racer.caution + TICK } else { 0.0 };
            let steered = racer.rival.is_some() || own && usher.is_some() && racer.pitting;
            if warned && steered {
                let reach = racer.car.velocity.length() * LIFTING;
                let blocked = near.iter().enumerate().any(|(j, other)| j != k && strays[j] <= 0.0 && other.d < NOWHERE && near[k].speed > other.speed - 0.3 && (0.0..reach).contains(&(other.s - racer.s).rem_euclid(length)));
                racer.car.controls.boost = false;
                racer.car.controls.throttle *= if blocked { 0.0 } else { 1.0 };
            }
            if let Some(limit) = allowed[k].filter(|_| steered && !racer.broken) {
                let holding = near
                    .iter()
                    .enumerate()
                    .filter(|(j, other)| *j != k && !other.pitting && strays[*j] <= 0.0 && other.d.abs() < NOWHERE && other.speed > near[k].speed * LIMPING)
                    .map(|(j, other)| (j, (other.s - racer.s + length * 1.5).rem_euclid(length) - length * 0.5, other.speed))
                    .filter(|(j, ahead, _)| if owing[k] & 1 << j != 0 { ahead.abs() < BESIDE } else { owing[*j] & 1 << k == 0 && (0.0..BESIDE).contains(ahead) })
                    .map(|(_, ahead, speed)| speed + (ahead - CAR - ROOM_BEHIND) * FALLING_BACK)
                    .fold(f32::MAX, f32::min);
                let limit = limit.min(holding.max(CREEPING));
                let over = racer.car.velocity.length() - limit;
                racer.car.controls.boost = false;
                if over > -0.5 {
                    racer.car.controls.throttle *= (-over).clamp(0.0, 1.0);
                    racer.car.controls.brake = racer.car.controls.brake.max(((over - 0.5) * 0.25).clamp(0.0, 1.0));
                }
            }
            if let Some(lane) = &track.lane {
                let along = lane.along(racer.s);
                let margin = if racer.service.is_some_and(|left| left < -PATIENCE) { HURRYING_OUT } else { PULLING_OUT };
                let place = lane.stall(racer.stall).0;
                let clear = near.iter().enumerate().filter(|(j, _)| *j != k && halting[*j].is_none_or(|stop| stop > place)).all(|(j, other)| {
                    let gap = along - lane.along(other.s);
                    let speed = if leaving[j] && !sees[j] && (other.speed >= 3.0 || gap < 0.0) { other.speed.max(lane.limit) } else { other.speed };
                    let needed = if sees[j] { speed * speed / REACTING + 7.0 } else { speed * margin + 6.0 };
                    !lane.holds(other.s, other.d) || speed < 3.0 || !(-6.0..needed).contains(&gap)
                }) && !boxed[k];
                let (stops, due) = (racer.stops, racer.plan.first().copied().filter(|(at, _)| racer.lap(length) + EARLIER >= *at).map(|(_, next)| next));
                racer.attend(lane, clear, due.or(weathered[k]), |racer| suited(&self.law, racer, self.laps, two, length, toll));
                if racer.stops > stops && self.weather.is_dry() && (racer.rival.is_some() || self.led && Some(k) == self.player) && due != Some(racer.car.tyres.compound) {
                    racer.plan = onward(&self.law, racer, self.laps, two, length, toll, 0.0, false);
                }
                leaving[k] = racer.is_leaving(lane);
            }
            let manual = racer.car.manual;
            racer.car.manual &= !own || guide.is_none();
            racer.car.step(track);
            racer.car.manual = manual;
        }
        (self.usher, self.guide) = (usher, guide);
        if self.kind == Kind::Race && self.weather.is_dry() && !slowing {
            let entering: Vec<usize> = (0..self.racers.len()).filter(|k| track.lane.as_ref().is_some_and(|lane| self.racers[*k].is_coming_in(lane)) && !self.racers[*k].entered).collect();
            entering.into_iter().for_each(|k| self.answer(k));
        }
        for racer in &mut self.racers {
            racer.entered = track.lane.as_ref().is_some_and(|lane| racer.is_coming_in(lane));
        }
        for k in 1..self.racers.len() {
            let (before, rest) = self.racers.split_at_mut(k);
            let solid = rest[0].ghost <= 0.0;
            let own = rest[0].distance;
            for other in before.iter_mut().filter(|other| solid && other.ghost <= 0.0 && (other.distance - own).abs() < track.length * LAPPED) {
                let hit = collide(&mut other.car, &mut rest[0].car);
                self.bump = self.bump.max(hit);
                if hit > 0.0 && !away(other.s, other.d) && other.finish.is_none() && rest[0].finish.is_none() {
                    let (behind, ahead) = if other.distance < own { (other, &mut rest[0]) } else { (&mut rest[0], other) };
                    let speed = ahead.car.velocity.length();
                    (behind.shy, behind.touched) = (SHY, speed);
                    let overlap = 1.0 - ((ahead.distance - behind.distance) / CAR).clamp(0.0, 1.0);
                    behind.conduct.rammed(hit, behind.car.controls.brake, speed, overlap);
                }
            }
        }
        let behind: Vec<bool> = near
            .iter()
            .enumerate()
            .map(|(k, own)| near.iter().enumerate().any(|(j, other)| j != k && !self.racers[j].retired && !self.racers[j].pitting && (CAR * 0.5..CAR + own.speed * TRAILING).contains(&(other.s - own.s).rem_euclid(length))))
            .collect();
        let slowed = self.slowed.is_some();
        for (k, racer) in self.racers.iter_mut().enumerate().filter(|(_, racer)| !racer.retired) {
            let place = track.locate(racer.car.position.x, racer.car.position.z, Some(racer.car.track_index()));
            let moved = (place.s - racer.s + length * 1.5).rem_euclid(length) - length * 0.5;
            let laps = (racer.distance / length).floor();
            racer.distance = ((racer.distance + moved - place.s) / length).round() * length + place.s;
            let reached = (racer.distance / length).floor();
            let crossing = reached > laps && reached > racer.crossed;
            racer.crossed = racer.crossed.max(reached);
            let free = racer.ghost <= 0.0 || qualifying;
            let counts = free && !slowed && !racer.pitting && !grid && racer.service.is_none() && racer.finish.is_none();
            racer.trace.record(&self.corners, length, place.s, &racer.car, self.bent[(place.s.rem_euclid(length) / self.step) as usize % self.bent.len()], counts, behind[k]);
            let cause = match () {
                _ if racer.pitting || racer.service.is_some() || track.lane.as_ref().is_some_and(|lane| lane.holds(place.s, place.d)) => Cause::Stop,
                _ if !free || racer.stray > WANDERED => Cause::Mishap,
                _ if slowed => Cause::Neutral,
                _ => Cause::Driven,
            };
            racer.cause = racer.cause.max(cause);
            let now = self.clock - (racer.distance.rem_euclid(length) / racer.car.velocity.length().max(1.0)).min(TICK);
            if qualifying {
                if let Some(began) = racer.began {
                    let sector = racer.splits.iter().position(|split| split.is_none());
                    if let Some(k) = sector.filter(|k| racer.distance >= length * (k + 1) as f32 / SECTORS as f32) {
                        let into = racer.distance - length * (k + 1) as f32 / SECTORS as f32;
                        let clock = self.clock - into / racer.car.velocity.length().max(1.0);
                        racer.splits[k] = Some(clock - began - racer.splits.iter().flatten().sum::<f32>());
                    }
                }
            }
            let heat = racer.car.tyres.heat.iter().sum::<f32>() / 4.0;
            racer.unfit += unfit[racer.car.tyres.compound.index()] * TICK;
            racer.warmed = [racer.warmed[0] + heat * TICK, racer.warmed[1] + TICK];
            if crossing {
                if let Some(began) = racer.began.filter(|_| racer.finish.is_none() && !qualifying) {
                    let worn = racer.worn.filter(|(_, at)| *at > length * 0.5).map_or(racer.tread(), |(worn, _)| worn);
                    racer.turns.push(Turn { time: now - began, heat: racer.warmed[0] / racer.warmed[1], unfit: racer.unfit, cause: racer.cause, ..worn });
                }
                racer.cause = Cause::Driven;
                racer.worn = None;
                racer.warmed = [0.0; 2];
                racer.unfit = 0.0;
                let done = racer.began.filter(|_| racer.finish.is_none() && racer.clean).map(|began| now - began);
                let quickest = done.is_some_and(|lap| racer.best.is_none_or(|best| lap < best));
                racer.trace.lap(quickest, !qualifying && laps < 1.0);
                racer.best = if quickest { done } else { racer.best };
                racer.laps.extend(done);
                (racer.began, racer.clean) = (Some(now), true);
            }
            if crossing && laps >= 0.0 {
                let speed = racer.car.velocity.length();
                let chasing = near.iter().any(|other| (0.1..speed * CLOSE).contains(&(other.distance - racer.distance + moved)));
                racer.car.chasing = chasing;
                racer.car.boost = if chasing { TANK * 2.0 } else { TANK } * racer.car.tune.surge;
            }
            if crossing && qualifying && laps < 0.0 {
                (racer.car.charge, racer.car.boost) = (1.0, TANK * racer.car.tune.surge);
                racer.car.tyres.used = [0.0; 4];
            }
            if grid && !racer.jumped && (place.s - racer.slot).abs() > JUMP {
                racer.jumped = true;
                racer.conduct.jumped();
            }
            racer.drift += ((place.d - racer.d) / TICK - racer.drift) * 0.05;
            (racer.s, racer.d) = (place.s, place.d);
            let flagged = !qualifying && self.ended.is_some() && laps >= 0.0 && crossing;
            if (reached >= self.laps as f32 || flagged) && racer.finish.is_none() {
                racer.lapped = (self.laps as f32 - reached).max(0.0) as u32;
                let late = (racer.distance - reached * length).max(0.0) / racer.car.velocity.length().max(1.0);
                racer.finish = Some(if qualifying { racer.splits.iter().flatten().sum() } else { self.clock - self.hold - late });
                if two && racer.used.iter().all(|compound| *compound == racer.used[0]) {
                    racer.conduct.unchanged();
                }
                self.ended.get_or_insert(self.clock);
                if Some(k) == self.player && (racer.rival.is_none() || self.driven) {
                    racer.rival = Some(Rival::new(Arc::new(self.ladder.pace(COOLING)), self.seed));
                    racer.car.manual = false;
                }
            }
            let sample = track.interpolated(place.index, place.blend);
            if racer.broken && !racer.retired && racer.car.velocity.length() < 0.5 {
                racer.retired = true;
                racer.ghost = f32::INFINITY;
            }
            let hasty = allowed[k].filter(|_| Some(k) == self.player && racer.finish.is_none() && !away(place.s, place.d));
            racer.conduct.hurried(hasty.map(|limit| racer.car.velocity.length() / limit - 1.0));
            let queued = |along: f32| {
                let next = |(j, other): (usize, &Near)| j != k && other.d < NOWHERE && strays[j] <= 0.0 && other.speed < along + TRICKLE && (1.0..FILING).contains(&(other.s - racer.s).rem_euclid(length));
                along > INCHING && racer.d.abs() < track.half_width && near.iter().enumerate().any(next)
            };
            let astray = racing && racer.ghost <= 0.0 && racer.finish.is_none() && !away(racer.s, racer.d) && racer.car.velocity.length() < sample.speed * STRAY && !queued(racer.car.velocity.dot(sample.tangent));
            racer.stray = if astray { racer.stray + TICK } else { 0.0 };
            let outside = free && racer.finish.is_none() && track.is_outside(&place);
            racer.clean &= !track.is_outside(&place);
            let usual = if free && moved < LEAP { moved.max(0.0) / self.ladder.fastest(place.s).max(1.0) } else { 0.0 };
            let along = if racer.car.backing() { 0.0 } else { racer.car.velocity.dot(sample.tangent) };
            let turned = racer.conduct.advance(outside, racer.car.velocity.length(), along, usual);
            let helped = racer.rival.is_some() || Some(k) == self.player && (self.led || self.usher.is_some() && racer.pitting) && racer.car.controls.throttle > if racer.pitting { 0.05 } else { 0.3 };
            racer.slow = if grid || racer.broken || !helped || racer.service.is_some() || racer.car.velocity.length() > 3.0 { 0.0 } else { racer.slow + TICK };
            if turned || racer.car.needs_rescue() || racer.slow > STUCK_SECONDS * if racer.pitting { 2.5 } else { 1.0 } {
                racer.put(track, racer.s, track.at(racer.s).line);
                racer.clean = false;
                racer.rescues += 1;
                racer.slow = 0.0;
                racer.ghost = racer.ghost.max(GHOSTLY);
            }
        }
        let gap = |from: f32, to: f32| (to - from + length * 1.5).rem_euclid(length) - length * 0.5;
        for k in 0..self.racers.len() {
            let own = &self.racers[k];
            if allowed[k].is_none() && self.green() < SPREADING || own.caution <= AWARE || own.ghost > 0.0 || own.finish.is_some() || away(own.s, own.d) {
                self.racers[k].followed = 0;
                continue;
            }
            let followed = own.followed;
            let mut following = followed;
            let passed = self.racers.iter().enumerate().any(|(j, other)| {
                let after = gap(own.s, other.s);
                if (CAR..BESIDE).contains(&after) {
                    following |= 1 << j;
                } else if after.abs() > BESIDE {
                    following &= !(1 << j);
                }
                let fair = other.broken || other.pitting || other.stray > 0.0 || other.ghost > 0.0 || away(other.s, other.d) || near[j].speed < near[k].speed * LIMPING;
                j != k && !fair && followed & 1 << j != 0 && (-BESIDE..-CAR).contains(&after)
            });
            self.racers[k].followed = following;
            if passed {
                self.racers[k].followed = 0;
                self.racers[k].conduct.passed();
            }
        }
        for k in 0..self.racers.len() {
            if self.racers[k].ghost > 0.0 {
                let left = self.racers[k].ghost - TICK;
                let inside = left <= 0.0 && self.racers.iter().enumerate().any(|(j, other)| j != k && overlap(&self.racers[k].car, &other.car).is_some());
                self.racers[k].ghost = if inside { TICK } else { left };
            }
        }
    }
}
