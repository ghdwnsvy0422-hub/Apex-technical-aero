use serde::{Deserialize, Serialize};

pub const PLACEMENTS: u32 = 6;
const FIRST: f32 = 1000.0;
const USUAL: f32 = 40.0;
const PLACING: f32 = 64.0;
const TRUST: [f32; 3] = [0.7, 0.5, 0.35];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Tier {
    Bronze,
    Silver,
    Gold,
    Platinum,
    Diamond,
    Master,
    GrandChampion,
}

impl Tier {
    pub fn of(value: f32) -> Tier {
        match value {
            v if v >= 2000.0 => Tier::GrandChampion,
            v if v >= 1800.0 => Tier::Master,
            v if v >= 1600.0 => Tier::Diamond,
            v if v >= 1400.0 => Tier::Platinum,
            v if v >= 1200.0 => Tier::Gold,
            v if v >= 1000.0 => Tier::Silver,
            _ => Tier::Bronze,
        }
    }

    pub fn name(self) -> &'static str {
        ["BRONZE", "SILVER", "GOLD", "PLATINUM", "DIAMOND", "MASTER", "GRAND CHAMPION"][self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Rating {
    pub value: f32,
    pub peak: f32,
    pub races: u32,
}

impl Default for Rating {
    fn default() -> Rating {
        Rating { value: FIRST, peak: FIRST, races: 0 }
    }
}

pub fn artificial(level: f32) -> f32 {
    600.0 + 14.0 * level
}

pub fn change(own: f32, others: &[f32], place: usize, races: u32) -> f32 {
    if others.is_empty() {
        return 0.0;
    }
    let weight = if races < PLACEMENTS { PLACING } else { USUAL };
    let expected: f32 = others.iter().map(|other| 1.0 / (1.0 + 10f32.powf((other - own) / 400.0))).sum();
    let beaten = (others.len() + 1).saturating_sub(place) as f32;
    weight / others.len() as f32 * (beaten - expected)
}

impl Rating {
    pub fn finish(&mut self, place: usize, others: &[f32]) -> f32 {
        let gained = change(self.value, others, place, self.races);
        self.value = (self.value + gained).max(0.0);
        self.races += 1;
        if self.races >= PLACEMENTS {
            self.peak = self.peak.max(self.value);
        }
        gained
    }

    pub fn learn(&mut self, level: f32) -> f32 {
        let Some(trust) = self.races.checked_sub(1).and_then(|k| TRUST.get(k as usize)) else { return 0.0 };
        let gained = (artificial(level) - self.value) * trust;
        self.value += gained;
        gained
    }

    pub fn tier(&self) -> Option<Tier> {
        (self.races >= PLACEMENTS).then(|| Tier::of(self.value))
    }
}
