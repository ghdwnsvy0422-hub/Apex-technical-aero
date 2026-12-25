use crate::setup::Tune;
use crate::style::Style;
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
pub struct Project {
    pub left: u32,
    pub bold: bool,
}

impl Project {
    pub fn new(bold: bool) -> Project {
        Project { left: if bold { 2 } else { 1 }, bold }
    }

    pub fn range(bold: bool) -> (u32, u32) {
        if bold { (40, 220) } else { (85, 110) }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Growth {
    pub levels: [usize; AREAS],
    pub points: u32,
    pub power: [u32; AREAS],
    pub coming: [Option<Project>; AREAS],
    pub fresh: [u32; AREAS],
}

impl Growth {
    pub fn is_sound(&self) -> bool {
        let most = Project::range(true).1;
        let known = self.coming.iter().flatten().all(|project| project.left <= Project::new(project.bold).left);
        known && self.levels.iter().zip(self.power).all(|(level, power)| *level <= PRICES.len() && power <= *level as u32 * most)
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
        self.coming[area].is_none() && self.price(area).is_some_and(|price| price <= self.points)
    }

    pub fn of(power: [u32; AREAS]) -> Growth {
        Growth { levels: power.map(|power| power.div_ceil(100) as usize), power, ..Growth::default() }
    }

    pub fn powers(&self) -> [u32; AREAS] {
        std::array::from_fn(|area| if self.power[area] == 0 { self.levels[area] as u32 * 100 } else { self.power[area] })
    }

    pub fn order(&mut self, area: usize, bold: bool) -> bool {
        let Some(price) = self.price(area).filter(|_| self.can(area)) else { return false };
        self.points -= price;
        self.coming[area] = Some(Project::new(bold));
        true
    }

    pub fn wait(&mut self, seed: u32) {
        self.fresh = [0; AREAS];
        for area in 0..AREAS {
            let Some(project) = &mut self.coming[area] else { continue };
            project.left = project.left.saturating_sub(1);
            if project.left > 0 {
                continue;
            }
            let (low, high) = Project::range(project.bold);
            let luck = low + mixed(seed, area as u32) % (high - low + 1);
            self.power[area] = self.powers()[area] + luck;
            self.levels[area] += 1;
            (self.coming[area], self.fresh[area]) = (None, luck);
        }
    }

    pub fn styled(&self, style: Style) -> Growth {
        let liked = match style {
            Style::Even => [0, 0, 0, 0],
            Style::Straights => [0, 2, 0, 1],
            Style::Bends => [2, 0, 1, 0],
            Style::Tyres => [1, 0, 2, 0],
            Style::Attack => [0, 1, 0, 2],
        };
        let spent: u32 = self.levels.iter().map(|level| PRICES.iter().take(*level).sum::<u32>()).sum();
        Growth { points: self.points, ..Growth::spent(spent + self.points, liked) }
    }

    fn spent(points: u32, liked: [i32; AREAS]) -> Growth {
        let mut growth = Growth { points, ..Growth::default() };
        while (0..AREAS).filter(|area| growth.can(*area)).min_by_key(|area| growth.levels[*area] as i32 - liked[*area]).is_some_and(|area| growth.raise(area)) {}
        growth
    }

    pub fn raise(&mut self, area: usize) -> bool {
        let Some(price) = self.price(area).filter(|_| self.can(area)) else { return false };
        self.points -= price;
        self.levels[area] += 1;
        if self.power[area] > 0 {
            self.power[area] += 100;
        }
        true
    }

    pub fn spread(points: u32) -> Growth {
        Growth::spent(points, [0; AREAS])
    }

    pub fn gain(&self, circuit: &str) -> f32 {
        self.powers().into_iter().zip(worth(circuit)).map(|(power, gain)| power as f32 * 0.01 * gain).sum()
    }

    pub fn on(&self, tune: Tune) -> Tune {
        let [aero, engine, chassis, energy] = self.powers().map(|power| power as f32 * 0.01);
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

fn mixed(seed: u32, area: u32) -> u32 {
    let mut value = seed.wrapping_mul(0x9e3779b9) ^ area.wrapping_mul(0x85ebca6b) ^ 0x5bd1e995;
    value = (value ^ value >> 15).wrapping_mul(0x2c1b3c6d);
    value = (value ^ value >> 12).wrapping_mul(0x297a2d39);
    value ^ value >> 15
}
