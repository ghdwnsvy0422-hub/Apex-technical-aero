use crate::rival::{Course, Forecast};
use crate::sim::{cornering, pull};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::LazyLock;

pub const PARTS: usize = 4;
pub const STATS: usize = 5;
const DRIVING: f32 = 63.0;
const TURNING: f32 = 42.0;
pub const TRIMS: [f32; 5] = [-1.0, -0.5, 0.0, 0.5, 1.0];
const LONG_STRAIGHT: f32 = 500.0;
const WORTH: f32 = 0.03;
const FLAPS: f32 = 6.5;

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
}

impl Default for Setup {
    fn default() -> Setup {
        Setup { aero: 1, gearbox: 1, suspension: 1, energy: 1, wing: 0.0, ratio: 0.0, balance: 0.0 }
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
}

impl Tune {
    pub const PARTS: usize = 12;

    pub fn key(&self) -> [u32; Tune::PARTS] {
        let Tune { downforce, drag, gearing, thrust, waste, mechanical, springs, kerbs, wear, surge, recovery, balance } = *self;
        [downforce, drag, gearing, thrust, waste, mechanical, springs, kerbs, wear, surge, recovery, balance].map(f32::to_bits)
    }
}

impl Default for Tune {
    fn default() -> Tune {
        Tune { downforce: 1.0, drag: 1.0, gearing: 1.0, thrust: 0.0, waste: 0.0, mechanical: 0.0, springs: 1.0, kerbs: 1.0, wear: 1.0, surge: 1.0, recovery: 1.0, balance: 0.0 }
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

    pub fn hold(&self, speed: f32) -> f32 {
        1.0 + self.mechanical * slow_side(speed, TURNING)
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
        }
    }

    pub fn tune(&self) -> Tune {
        let safe = self.sane();
        let of = |values: [f32; 3], choice: usize| values[choice];
        let Setup { wing, ratio, balance, .. } = safe;
        Tune {
            downforce: of([0.94, 1.0, 1.06], safe.aero) * (1.0 + 0.03 * wing),
            drag: of([0.935, 1.0, 1.09], safe.aero) * (1.0 + 0.04 * wing + 0.01 * wing * wing),
            gearing: of([1.05, 1.0, 0.96], safe.gearbox) * (1.0 - 0.01 * ratio),
            thrust: of([0.14, 0.0, -0.14], safe.gearbox) - 0.06 * ratio,
            waste: of([0.003, 0.0, 0.003], safe.gearbox) + 0.002 * (ratio * ratio + balance * balance),
            mechanical: of([0.036, 0.0, -0.065], safe.suspension),
            springs: of([1.15, 1.0, 0.88], safe.suspension),
            kerbs: of([0.95, 1.0, 1.01], safe.suspension),
            wear: of([1.04, 1.0, 0.955], safe.suspension),
            surge: of([1.8, 1.0, 0.45], safe.energy),
            recovery: of([0.937, 1.0, 1.029], safe.energy),
            balance: 0.05 * balance,
        }
    }

    pub fn stats(&self) -> [f32; STATS] {
        let tune = self.tune();
        let plain = Tune::default();
        let against = |value: f32, usual: f32, reach: f32| (0.5 + (value / usual - 1.0) / reach * 0.5).clamp(0.0, 1.0);
        let slip = pull(82.0, &tune) - pull(82.0, &plain);
        [
            (0.5 + slip * 0.24 + 0.6 * (tune.recovery - 1.0)).clamp(0.0, 1.0),
            against(pull(38.0, &tune) * (1.0 + 0.06 * (tune.surge - 1.0)), pull(38.0, &plain), 0.14),
            against(0.65 * cornering(18.0, &tune) / cornering(18.0, &plain) + 0.35 * cornering(58.0, &tune) / cornering(58.0, &plain), 1.0, 0.08),
            against(tune.kerbs * tune.downforce, 1.0, 0.24),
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
        let fast = Setup { aero: 0, gearbox: 2, suspension: 2, energy: 0, ..Setup::default() };
        let agile = Setup { gearbox: 0, suspension: 0, ..Setup::default() };
        let planted = Setup { aero: 2, suspension: 2, energy: 2, ..Setup::default() };
        Kit { setups: [fast, agile, planted] }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Change {
    Part(usize, usize),
    Wing(f32),
    Ratio(f32),
    Balance(f32),
}

impl Change {
    pub fn on(self, mut setup: Setup) -> Setup {
        match self {
            Change::Part(part, choice) => setup.set(part, choice),
            Change::Wing(wing) => setup.wing = wing,
            Change::Ratio(ratio) => setup.ratio = ratio,
            Change::Balance(balance) => setup.balance = balance,
        }
        setup
    }
}

pub fn changes(setup: &Setup) -> Vec<Change> {
    let parts = (0..PARTS).flat_map(|part| (0..3).map(move |choice| Change::Part(part, choice)));
    let trims = TRIMS.into_iter().flat_map(|trim| [Change::Wing(trim), Change::Ratio(trim), Change::Balance(trim)]);
    parts.chain(trims).filter(|change| change.on(*setup) != *setup).collect()
}

pub fn improve(course: &Course, setup: &Setup, level: f32) -> Option<(Change, f32)> {
    let now = course.forecast(&setup.tune(), level).lap;
    changes(setup)
        .into_iter()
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
    for turn in [Change::Wing, Change::Ratio, Change::Wing, Change::Ratio] {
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
    static KNOWN: LazyLock<BTreeMap<String, Setup>> = LazyLock::new(|| serde_json::from_str(include_str!("../data/setups.json")).unwrap_or_default());
    KNOWN.get(circuit).copied()
}

fn leaning(setup: Setup, right: &Setup) -> Setup {
    let apart = |own: usize, right: usize| right as f32 - own as f32;
    let wing = right.wing + 2.0 * apart(setup.aero, right.aero);
    let ratio = right.ratio - apart(setup.gearbox, right.gearbox);
    Setup { wing, ratio, balance: right.balance, ..setup }.sane()
}

#[derive(Deserialize)]
struct Losses {
    parts: [[f32; 3]; PARTS],
    trims: [[f32; TRIMS.len()]; 3],
}

pub fn loss(circuit: &str, setup: &Setup) -> Option<f32> {
    static KNOWN: LazyLock<BTreeMap<String, Losses>> = LazyLock::new(|| serde_json::from_str(include_str!("../data/losses.json")).unwrap_or_default());
    let known = KNOWN.get(circuit)?;
    let setup = setup.sane();
    let parts: f32 = known.parts.iter().enumerate().map(|(part, lost)| lost[setup.get(part)]).sum();
    let between = |lost: &[f32; TRIMS.len()], value: f32| {
        let place = (value + 1.0) * 0.5 * (TRIMS.len() - 1) as f32;
        let low = (place as usize).min(TRIMS.len() - 2);
        lost[low] + (lost[low + 1] - lost[low]) * (place - low as f32)
    };
    Some(parts + known.trims.iter().zip([setup.wing, setup.ratio, setup.balance]).map(|(lost, value)| between(lost, value)).sum::<f32>())
}

pub fn choices(course: &Course, kit: &Kit, right: Option<&Setup>) -> Vec<(usize, Setup)> {
    let mut found = Vec::new();
    for (pick, setup) in kit.setups.iter().enumerate() {
        for tried in right.map(|right| leaning(*setup, right)).into_iter().chain([Setup { balance: setup.balance, ..trimmed(course, Setup { wing: 0.0, ratio: 0.0, balance: 0.0, ..*setup }).0 }, *setup]) {
            if !found.contains(&(pick, tried)) {
                found.push((pick, tried));
            }
        }
    }
    found
}

pub fn advise(course: &Course, kit: &Kit, right: Option<&Setup>) -> Advice {
    let (pick, setup, lap) = choices(course, kit, right)
        .into_iter()
        .map(|(pick, setup)| (pick, setup, if right == Some(&setup) { 0.0 } else { course.lap(&setup.tune()) }))
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(pick, setup, _)| (pick, setup, course.lap(&setup.tune())))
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
