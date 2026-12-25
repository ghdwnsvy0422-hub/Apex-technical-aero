use crate::setup::Tune;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::LazyLock;

pub const AREAS: usize = 4;
pub const PRICES: [u32; 5] = [3, 5, 8, 11, 15];
pub const FIELD: u32 = 3;
const TURNING_UP: u32 = 3;
const PLACED: [u32; 10] = [6, 5, 4, 4, 3, 3, 2, 2, 1, 1];

pub fn worth(circuit: &str) -> [f32; AREAS] {
    static KNOWN: LazyLock<BTreeMap<String, [f32; AREAS]>> = LazyLock::new(|| serde_json::from_str(include_str!("../data/growth.json")).unwrap_or_default());
    KNOWN.get(circuit).copied().unwrap_or_default()
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Growth {
    pub levels: [usize; AREAS],
    pub points: u32,
}

impl Growth {
    pub fn is_sound(&self) -> bool {
        self.levels.iter().all(|level| *level <= PRICES.len())
    }

    pub fn earned(place: usize, finished: usize) -> u32 {
        TURNING_UP + PLACED.get(place).filter(|_| place < finished).copied().unwrap_or(0)
    }

    pub fn price(&self, area: usize) -> Option<u32> {
        PRICES.get(self.levels[area]).copied()
    }

    pub fn is_ready(&self) -> bool {
        (0..AREAS).any(|area| self.can(area))
    }

    pub fn can(&self, area: usize) -> bool {
        self.price(area).is_some_and(|price| price <= self.points)
    }

    pub fn raise(&mut self, area: usize) -> bool {
        let Some(price) = self.price(area).filter(|_| self.can(area)) else { return false };
        self.points -= price;
        self.levels[area] += 1;
        true
    }

    pub fn spread(points: u32) -> Growth {
        let mut growth = Growth { points, ..Growth::default() };
        while (0..AREAS).min_by_key(|area| growth.levels[*area]).is_some_and(|area| growth.raise(area)) {}
        growth
    }

    pub fn gain(&self, circuit: &str) -> f32 {
        self.levels.iter().zip(worth(circuit)).map(|(level, gain)| *level as f32 * gain).sum()
    }

    pub fn on(&self, tune: Tune) -> Tune {
        let [aero, engine, chassis, energy] = self.levels.map(|level| level as f32);
        Tune {
            downforce: tune.downforce * (1.0 + 0.010 * aero + 0.004 * chassis),
            drag: tune.drag * (1.0 - 0.002 * aero),
            waste: tune.waste - 0.0055 * engine,
            mechanical: tune.mechanical + 0.008 * chassis,
            wear: tune.wear * (1.0 - 0.03 * chassis),
            recovery: tune.recovery * (1.0 + 0.016 * energy),
            surge: tune.surge * (1.0 + 0.12 * energy),
            ..tune
        }
    }
}
