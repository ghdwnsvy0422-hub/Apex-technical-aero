use crate::rival::{Course, Forecast};
use crate::sim::{cornering, pull};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::LazyLock;

pub const PARTS: usize = 4;
pub const STATS: usize = 5;
pub const GENTLE: f32 = 15.0;
pub const HARD: f32 = 60.0;
const DRIVING: f32 = 63.0;
const TURNING: f32 = 42.0;
const LEANING: f32 = 0.016;
pub const TRIMS: [f32; 5] = [-1.0, -0.5, 0.0, 0.5, 1.0];
const LONG_STRAIGHT: f32 = 500.0;
const WORTH: f32 = 0.03;
const FLAPS: f32 = 6.5;
const SQUASHED: [f32; 2] = [42.0, 82.0];
const CHOKE: f32 = 0.085;
const SCRAPE: f32 = 0.013;
const DRAGGING: f32 = 1.0;
const FLEX: f32 = 0.18;
const STANCE: f32 = 0.024;
const WING: [f32; 2] = [1.4, 0.056];

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Setup {
    pub aero: usize,
    pub gearbox: usize,
    pub suspension: usize,
    pub energy: usize,
    pub wing: f32,
    pub ratio: f32,
    pub balance: f32,
    pub height: f32,
    pub pressure: f32,
}

impl Default for Setup {
    fn default() -> Setup {
        Setup { aero: 1, gearbox: 1, suspension: 1, energy: 1, wing: 0.0, ratio: 0.0, balance: 0.0, height: 0.0, pressure: 0.0 }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tune {
    pub downforce: f32,
    pub drag: f32,
    pub gearing: f32,
    pub thrust: f32,
    pub waste: f32,
    pub mechanical: f32,
    pub springs: f32,
    pub kerbs: f32,
    pub wear: f32,
    pub surge: f32,
    pub recovery: f32,
    pub balance: f32,
    pub choke: f32,
    pub grip: f32,
    pub scrape: f32,
    pub flex: f32,
    pub stance: f32,
}

impl Tune {
    pub const PARTS: usize = 17;

    pub fn key(&self) -> [u32; Tune::PARTS] {
        let Tune { downforce, drag, gearing, thrust, waste, mechanical, springs, kerbs, wear, surge, recovery, balance, choke, grip, scrape, flex, stance } = *self;
        [downforce, drag, gearing, thrust, waste, mechanical, springs, kerbs, wear, surge, recovery, balance, choke, grip, scrape, flex, stance].map(f32::to_bits)
    }
}

impl Default for Tune {
    fn default() -> Tune {
        Tune { downforce: 1.0, drag: 1.0, gearing: 1.0, thrust: 0.0, waste: 0.0, mechanical: 0.0, springs: 1.0, kerbs: 1.0, wear: 1.0, surge: 1.0, recovery: 1.0, balance: 0.0, choke: 0.0, grip: 1.0, scrape: 0.0, flex: 1.0, stance: 0.0 }
    }
}

fn slow_side(speed: f32, even: f32) -> f32 {
    (1.0 - speed / even).clamp(-1.0, 1.0)
}

impl Tune {
    pub fn push(&self, speed: f32) -> f32 {
        1.0 - self.waste + self.thrust * slow_side(speed, DRIVING)
    }

    pub fn flaps(&self) -> f32 {
        (1.0 - self.downforce) * FLAPS
    }

    pub fn press(&self, speed: f32) -> f32 {
        let [from, to] = SQUASHED;
        let deep = ((speed - from) / (to - from)).clamp(0.0, 1.0);
        self.downforce * (1.0 - self.choke * deep)
    }

    pub fn clear(&self, rough: f32, water: f32) -> f32 {
        1.0 - self.scrape * (rough + DRAGGING * water)
    }

    pub fn hold(&self, speed: f32) -> f32 {
        self.grip + self.mechanical * slow_side(speed, TURNING)
    }
}

impl Setup {
    pub fn get(&self, part: usize) -> usize {
        [self.aero, self.gearbox, self.suspension, self.energy][part]
    }

    pub fn set(&mut self, part: usize, choice: usize) {
        let choice = choice.min(2);
        match part {
            0 => self.aero = choice,
            1 => self.gearbox = choice,
            2 => self.suspension = choice,
            _ => self.energy = choice,
        }
    }

    pub fn unlike(&self, other: &Setup) -> usize {
        let parts = (0..PARTS).filter(|part| self.get(*part) != other.get(*part)).count();
        let trims = [(self.wing, other.wing), (self.ratio, other.ratio), (self.balance, other.balance), (self.height, other.height), (self.pressure, other.pressure)];
        parts + trims.into_iter().filter(|(own, other)| (own - other).abs() > 0.01).count()
    }

    pub fn sane(&self) -> Setup {
        let trim = |value: f32| if value.is_finite() { value.clamp(-1.0, 1.0) } else { 0.0 };
        Setup {
            aero: self.aero.min(2),
            gearbox: self.gearbox.min(2),
            suspension: self.suspension.min(2),
            energy: self.energy.min(2),
            wing: trim(self.wing),
            ratio: trim(self.ratio),
            balance: trim(self.balance),
            height: trim(self.height),
            pressure: trim(self.pressure),
        }
    }

    pub fn load(&self) -> f32 {
        2.0 * (self.aero as f32 - 1.0) + WING[0] * self.wing
    }

    pub fn tune(&self) -> Tune {
        let safe = self.sane();
        let of = |values: [f32; 3], choice: usize| values[choice];
        let Setup { wing, ratio, balance, height, pressure, .. } = safe;
        let load = safe.load();
        let springs = of([1.15, 1.0, 0.88], safe.suspension);
        let squat = (0.25 * load + 2.5 * (1.0 - springs) - height).max(0.0);
        Tune {
            downforce: of([0.92, 1.0, 1.08], safe.aero) * (1.0 + WING[1] * wing) * (1.0 - 0.019 * height),
            drag: (1.0 + 0.0515 * load + 0.006 * load * load) * (1.0 + 0.006 * height),
            gearing: of([1.05, 1.0, 0.96], safe.gearbox) * (1.0 - 0.01 * ratio),
            thrust: of([0.14, 0.0, -0.14], safe.gearbox) - 0.06 * ratio,
            waste: of([0.003, 0.0, 0.003], safe.gearbox) + 0.004 * ratio * ratio + 0.002 * balance * balance - 0.0015 * pressure,
            mechanical: of([0.036, 0.0, -0.077], safe.suspension) - LEANING * balance,
            springs,
            kerbs: of([0.95, 1.0, 1.01], safe.suspension) * (1.0 + 0.03 * height.min(0.0)),
            wear: of([1.04, 1.0, 0.955], safe.suspension) * (1.0 - 0.08 * pressure + 0.01 * pressure * pressure),
            surge: of([3.0, 1.0, 0.2], safe.energy),
            recovery: of([0.872, 1.0, 1.048], safe.energy),
            balance: 0.07 * balance,
            choke: CHOKE * squat * squat,
            grip: 1.0 - 0.005 * pressure - 0.001 * pressure * pressure,
            scrape: SCRAPE * height.min(0.0).powi(2),
            flex: 1.0 - FLEX * pressure,
            stance: STANCE * height,
        }
    }

    pub fn stats(&self) -> [f32; STATS] {
        let tune = self.tune();
        let plain = Tune::default();
        let against = |value: f32, usual: f32, reach: f32| (0.5 + (value / usual - 1.0) / reach * 0.5).clamp(0.0, 1.0);
        let slip = pull(82.0, &tune) - pull(82.0, &plain);
        [
            (0.5 + slip * 0.24 + 0.6 * (tune.recovery - 1.0)).clamp(0.0, 1.0),
            against(pull(38.0, &tune) * (1.0 + 0.03 * (tune.surge - 1.0)), pull(38.0, &plain), 0.14),
            against(0.65 * cornering(18.0, &tune) / cornering(18.0, &plain) + 0.35 * cornering(58.0, &tune) / cornering(58.0, &plain), 1.0, 0.08),
            against(tune.kerbs * tune.press(60.0), 1.0, 0.24),
            against(1.0 / tune.wear + 0.3 * (tune.downforce - 1.0), 1.0, 0.18),
        ]
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Kit {
    pub setups: [Setup; 3],
}

impl Default for Kit {
    fn default() -> Kit {
        let fast = Setup { aero: 0, gearbox: 2, suspension: 2, energy: 0, ratio: 0.25, balance: 0.5, height: -0.5, ..Setup::default() };
        let agile = Setup { gearbox: 0, suspension: 0, wing: 1.0, balance: -0.5, height: -0.5, ..Setup::default() };
        let planted = Setup { aero: 2, gearbox: 2, suspension: 2, energy: 2, wing: -0.5, balance: 1.0, ..Setup::default() };
        Kit { setups: [fast, agile, planted] }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Change {
    Part(usize, usize),
    Wing(f32),
    Ratio(f32),
    Balance(f32),
    Height(f32),
    Pressure(f32),
}

impl Change {
    pub fn on(self, mut setup: Setup) -> Setup {
        match self {
            Change::Part(part, choice) => setup.set(part, choice),
            Change::Wing(wing) => setup.wing = wing,
            Change::Ratio(ratio) => setup.ratio = ratio,
            Change::Balance(balance) => setup.balance = balance,
            Change::Height(height) => setup.height = height,
            Change::Pressure(pressure) => setup.pressure = pressure,
        }
        setup
    }
}

pub fn changes(setup: &Setup) -> Vec<Change> {
    let parts = (0..PARTS).flat_map(|part| (0..3).map(move |choice| Change::Part(part, choice)));
    let trims = TRIMS.into_iter().flat_map(|trim| [Change::Wing(trim), Change::Ratio(trim), Change::Balance(trim), Change::Height(trim), Change::Pressure(trim)]);
    parts.chain(trims).filter(|change| change.on(*setup) != *setup).collect()
}

pub fn improve(course: &Course, setup: &Setup, level: f32) -> Option<(Change, f32)> {
    let now = course.forecast(&setup.tune(), level).lap;
    changes(setup)
        .into_iter()
        .filter(|change| !matches!(change, Change::Pressure(_)))
        .map(|change| (change, now - course.forecast(&change.on(*setup).tune(), level).lap))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|(_, gain)| *gain > WORTH)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Step {
    pub change: Change,
    pub gain: f32,
    pub bends: f32,
    pub straights: f32,
    pub tyres: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lost {
    Bends,
    Straights,
}

impl Lost {
    pub fn between(bends: f32, straights: f32) -> Option<Lost> {
        let (more, less, lost) = if bends > straights { (bends, straights, Lost::Bends) } else { (straights, bends, Lost::Straights) };
        (more > 0.05 && more > less + 0.05).then_some(lost)
    }

    pub fn won_by(self, step: &Step) -> f32 {
        match self {
            Lost::Bends => step.bends,
            Lost::Straights => step.straights,
        }
    }
}

pub fn step(course: &Course, setup: &Setup, level: f32) -> Option<Step> {
    let (change, gain) = improve(course, setup, level)?;
    let (now, then) = outlook(course, setup, &change.on(*setup), level);
    Some(Step { change, gain, bends: now.bends - then.bends, straights: now.straights - then.straights, tyres: 0.0 })
}

pub fn outlook(course: &Course, own: &Setup, right: &Setup, level: f32) -> (Forecast, Forecast) {
    (course.forecast(&own.tune(), level), course.forecast(&right.tune(), level))
}

#[derive(Clone, PartialEq, Debug)]
pub struct Advice {
    pub pick: usize,
    pub setup: Setup,
    pub lap: f32,
    pub straights: usize,
    pub mean: f32,
    pub step: Option<Step>,
}

fn trimmed(course: &Course, setup: Setup) -> (Setup, f32) {
    let mut found = (setup, f32::MAX);
    for turn in [Change::Wing, Change::Height, Change::Ratio, Change::Balance, Change::Wing, Change::Height, Change::Ratio, Change::Balance] {
        for trim in TRIMS {
            let tried = turn(trim).on(found.0);
            let lap = course.lap(&tried.tune());
            if lap < found.1 {
                found = (tried, lap);
            }
        }
    }
    found
}

pub fn best(course: &Course) -> (Setup, f32) {
    let energy = if course.straights(LONG_STRAIGHT) > 2 { 0 } else { 2 };
    let mut setup = Setup { energy, ..Setup::default() };
    for _ in 0..2 {
        for part in 0..3 {
            let lap = |choice: usize| {
                let mut tried = setup;
                tried.set(part, choice);
                course.lap(&tried.tune())
            };
            let choice = (0..3).min_by(|a, b| lap(*a).total_cmp(&lap(*b))).expect("a choice");
            setup.set(part, choice);
        }
    }
    trimmed(course, setup)
}

pub fn proven(circuit: &str) -> Option<Setup> {
    proven_at(circuit, HARD)
}

pub fn tested(level: f32, auto: bool) -> f32 {
    match level > (GENTLE + HARD) * 0.5 {
        _ if auto => level,
        true => HARD,
        false => GENTLE,
    }
}

pub fn proven_at(circuit: &str, level: f32) -> Option<Setup> {
    static KNOWN: LazyLock<[BTreeMap<String, Setup>; 2]> =
        LazyLock::new(|| [include_str!("../data/setups_gentle.json"), include_str!("../data/setups.json")].map(|text| serde_json::from_str(text).unwrap_or_default()));
    KNOWN[(level > (GENTLE + HARD) * 0.5) as usize].get(circuit).copied()
}

pub fn choices(kit: &Kit) -> Vec<(usize, Setup)> {
    let mut found: Vec<(usize, Setup)> = Vec::new();
    for (pick, setup) in kit.setups.iter().enumerate() {
        if found.iter().all(|(_, known)| known != setup) {
            found.push((pick, *setup));
        }
    }
    found
}

pub fn advise(course: &Course, kit: &Kit) -> Advice {
    let (pick, setup, lap) = choices(kit)
        .into_iter()
        .map(|(pick, setup)| (pick, setup, course.lap(&setup.tune())))
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .expect("three setups");
    told(course, pick, setup, lap)
}

pub fn fit(course: &Course, kit: &Kit, slot: usize) -> Advice {
    let pick = slot.min(kit.setups.len() - 1);
    let (right, lap) = best(course);
    told(course, pick, right, lap)
}

fn told(course: &Course, pick: usize, setup: Setup, lap: f32) -> Advice {
    Advice { pick, setup, lap, straights: course.straights(LONG_STRAIGHT), mean: course.length / lap * 3.6, step: None }
}
