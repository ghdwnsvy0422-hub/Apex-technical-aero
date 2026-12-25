use crate::setup::Tune;
use crate::style::Style;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::LazyLock;

pub const AREAS: usize = 4;
pub const KINDS: usize = 2;
pub const POWERS: usize = AREAS * KINDS;
pub const PRICES: [u32; 5] = [3, 5, 8, 11, 15];
pub const FIELD: u32 = 3;
const TURNING_UP: u32 = 3;
const PLACED: [u32; 10] = [6, 5, 4, 4, 3, 3, 2, 2, 1, 1];

pub fn worth(circuit: &str) -> [f32; POWERS] {
    static KNOWN: LazyLock<BTreeMap<String, [f32; POWERS]>> = LazyLock::new(|| serde_json::from_str(include_str!("../data/growth.json")).unwrap_or_default());
    KNOWN.get(circuit).copied().unwrap_or_default()
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub left: u32,
    pub bold: bool,
    pub kind: usize,
}

impl Project {
    pub fn new(bold: bool, kind: usize) -> Project {
        Project { left: if bold { 2 } else { 1 }, bold, kind }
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
    pub second: [Option<u32>; AREAS],
    pub coming: [Option<Project>; AREAS],
    pub fresh: [u32; AREAS],
}

impl Growth {
    pub fn is_sound(&self) -> bool {
        let most = Project::range(true).1;
        let known = self.coming.iter().flatten().all(|project| project.kind < KINDS && project.left <= Project::new(project.bold, 0).left);
        let split = self.second.iter().zip(self.power).all(|(second, power)| second.is_none_or(|second| second <= power));
        known && split && self.levels.iter().zip(self.power).all(|(level, power)| *level <= PRICES.len() && power <= *level as u32 * most)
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

    pub fn of(powers: [u32; POWERS]) -> Growth {
        let second: [u32; AREAS] = std::array::from_fn(|area| powers[area * KINDS + 1]);
        let power: [u32; AREAS] = std::array::from_fn(|area| powers[area * KINDS] + second[area]);
        Growth { levels: power.map(|power| power.div_ceil(100) as usize), power, second: second.map(Some), ..Growth::default() }
    }

    pub fn total(&self, area: usize) -> u32 {
        if self.power[area] == 0 { self.levels[area] as u32 * 100 } else { self.power[area] }
    }

    pub fn powers(&self) -> [u32; POWERS] {
        std::array::from_fn(|k| {
            let total = self.total(k / KINDS);
            let second = self.second[k / KINDS].unwrap_or(total / 2);
            if k % KINDS == 1 { second } else { total - second }
        })
    }

    pub fn order(&mut self, area: usize, bold: bool, kind: usize) -> bool {
        let Some(price) = self.price(area).filter(|_| self.can(area)) else { return false };
        self.points -= price;
        self.coming[area] = Some(Project::new(bold, kind));
        true
    }

    pub fn wait(&mut self, seed: u32) {
        self.fresh = [0; AREAS];
        for area in 0..AREAS {
            let Some(mut project) = self.coming[area] else { continue };
            project.left = project.left.saturating_sub(1);
            if project.left > 0 {
                self.coming[area] = Some(project);
                continue;
            }
            let (low, high) = Project::range(project.bold);
            let luck = low + mixed(seed, area as u32) % (high - low + 1);
            let second = self.powers()[area * KINDS + 1];
            self.power[area] = self.total(area) + luck;
            self.second[area] = Some(second + if project.kind == 1 { luck } else { 0 });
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
        true
    }

    pub fn spread(points: u32) -> Growth {
        Growth::spent(points, [0; AREAS])
    }

    pub fn gain(&self, circuit: &str) -> f32 {
        self.powers().into_iter().zip(worth(circuit)).map(|(power, gain)| power as f32 * 0.01 * gain).sum()
    }

    pub fn on(&self, tune: Tune) -> Tune {
        let [corner, straight, launch, top, agile, gentle, punch, charge] = self.powers().map(|power| power as f32 * 0.01);
        Tune {
            downforce: tune.downforce * (1.0 + 0.014 * corner + 0.004 * straight + 0.004 * (agile + gentle)),
            drag: tune.drag * (1.0 - 0.011 * straight),
            waste: tune.waste - 0.0055 * (launch + top),
            thrust: tune.thrust + 0.014 * (launch - top),
            mechanical: tune.mechanical + 0.014 * agile + 0.002 * gentle,
            wear: tune.wear * (1.0 - 0.06 * gentle),
            recovery: tune.recovery * (1.0 + 0.006 * punch + 0.026 * charge),
            surge: tune.surge * (1.0 + 0.22 * punch + 0.02 * charge),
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
