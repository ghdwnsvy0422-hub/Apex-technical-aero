use crate::track::{mix, smoothstep};
use serde::{Deserialize, Serialize};

const STEP: f32 = 1.0;
const FILLING: [f32; 3] = [0.07, 22.0, 150.0];
const DRYING: [f32; 3] = [0.30, 60.0, 600.0];
const BEYOND: f32 = 1.4;
const ONSET: f32 = 14.0;
const DAMP: f32 = 0.02;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sky {
    #[default]
    Dry,
    Rain,
    Changing,
    Forecast,
}

impl Sky {
    pub const ALL: [Sky; 4] = [Sky::Dry, Sky::Rain, Sky::Changing, Sky::Forecast];

    pub fn named(name: &str) -> Option<Sky> {
        ["dry", "rain", "changing", "forecast"].iter().position(|known| *known == name).map(|k| Sky::ALL[k])
    }

    pub fn over(self, circuit: &str, seed: u32) -> Sky {
        if self != Sky::Forecast {
            return self;
        }
        let mut dice = Dice(seed ^ 0x5bd1);
        if dice.roll() >= chance(circuit) {
            Sky::Dry
        } else if dice.roll() < 0.4 {
            Sky::Rain
        } else {
            Sky::Changing
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Turns {
    pub dry: f32,
    pub from: u32,
    pub to: u32,
}

impl Turns {
    pub fn over(laps: u32, lap: f32) -> Turns {
        const DRAWN: u32 = 400;
        let seconds = lap * laps as f32;
        let skies = (0..DRAWN).map(|seed| Weather::new(Sky::Changing, seconds, seed.wrapping_mul(7919))).filter(|sky| sky.water(0.0) == 0.0);
        let mut begins: Vec<u32> = skies.filter_map(|sky| sky.starts(0.0)).map(|start| (start / lap) as u32 + 1).collect();
        begins.sort_unstable();
        let at = |share: f32| begins.get((begins.len() as f32 * share) as usize).copied().unwrap_or(1);
        Turns { dry: begins.len() as f32 / DRAWN as f32, from: at(0.1), to: at(0.9) }
    }
}

pub fn chance(circuit: &str) -> f32 {
    static KNOWN: std::sync::LazyLock<std::collections::HashMap<String, f32>> = std::sync::LazyLock::new(|| serde_json::from_str(include_str!("../data/rain.json")).expect("data/rain.json"));
    KNOWN.get(circuit).copied().unwrap_or(0.0)
}

struct Dice(u32);

impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let mixed = (self.0 ^ self.0 >> 15).wrapping_mul(2_654_435_769);
        (mixed >> 8) as f32 / (1u32 << 24) as f32
    }

    fn range(&mut self, low: f32, high: f32) -> f32 {
        mix(low, high, self.roll())
    }
}

#[derive(Clone, Copy)]
struct Shower {
    from: f32,
    to: f32,
    hard: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Weather {
    rain: Vec<f32>,
    water: Vec<f32>,
}

impl Weather {
    pub fn new(sky: Sky, seconds: f32, seed: u32) -> Weather {
        let mut dice = Dice(seed);
        let shower = |from: f32, to: f32, hard: f32| Shower { from: from * seconds, to: to * seconds, hard };
        let always = f32::INFINITY;
        let (wet, showers) = match sky {
            Sky::Dry | Sky::Forecast => return Weather::default(),
            Sky::Rain => {
                let hard = dice.range(0.40, 0.95);
                (hard, vec![shower(-always, always, hard)])
            }
            Sky::Changing => match (dice.roll() * 3.0) as u32 {
                0 => {
                    let from = dice.range(0.18, 0.42);
                    (0.0, vec![shower(from, always, dice.range(0.55, 1.0))])
                }
                1 => {
                    let hard = dice.range(0.45, 0.80);
                    (hard, vec![shower(-always, dice.range(0.05, 0.20), hard)])
                }
                _ => {
                    let from = dice.range(0.15, 0.30);
                    (0.0, vec![shower(from, from + dice.range(0.20, 0.32), dice.range(0.55, 1.0))])
                }
            },
        };
        let pace = |[share, least, most]: [f32; 3]| (seconds * share).clamp(least, most);
        let (filling, drying) = (pace(FILLING), pace(DRYING));
        let gust = dice.range(0.0, 100.0);
        let steps = (seconds * BEYOND / STEP) as usize + 2;
        let mut water = wet;
        let (mut rains, mut waters) = (Vec::with_capacity(steps), Vec::with_capacity(steps));
        for k in 0..steps {
            let t = k as f32 * STEP;
            let sway = 0.85 + 0.15 * (t * 0.021 + gust).sin();
            let rain = showers.iter().map(|shower| shower.hard * smoothstep(shower.from, shower.from + ONSET, t).max((shower.from == f32::NEG_INFINITY) as u32 as f32) * (1.0 - smoothstep(shower.to - ONSET, shower.to, t).min((shower.to != f32::INFINITY) as u32 as f32))).fold(0.0, f32::max) * sway;
            rains.push(rain);
            waters.push(water);
            let way = rain - water;
            water = (water + way * STEP / if way > 0.0 { filling } else { drying }).clamp(0.0, 1.0);
            if rain <= 0.0 && water < DAMP {
                water = 0.0;
            }
        }
        Weather { rain: rains, water: waters }
    }

    pub fn sample(sky: Sky) -> Weather {
        match sky {
            Sky::Rain => Weather::steady(0.7, 0.6),
            Sky::Changing => Weather::steady(0.0, 0.0),
            _ => Weather::default(),
        }
    }

    pub fn at_first(&self) -> Weather {
        if self.is_dry() { Weather::default() } else { Weather::steady(self.rain(0.0), self.water(0.0)) }
    }

    pub fn steady(rain: f32, water: f32) -> Weather {
        Weather { rain: vec![rain], water: vec![water] }
    }

    pub fn is_dry(&self) -> bool {
        self.rain.is_empty()
    }

    fn read(list: &[f32], t: f32) -> f32 {
        let Some(last) = list.last() else { return 0.0 };
        let at = (t / STEP).max(0.0);
        let k = at as usize;
        if k + 1 >= list.len() { *last } else { mix(list[k], list[k + 1], at.fract()) }
    }

    pub fn rain(&self, t: f32) -> f32 {
        Weather::read(&self.rain, t)
    }

    pub fn water(&self, t: f32) -> f32 {
        Weather::read(&self.water, t)
    }

    pub fn starts(&self, t: f32) -> Option<f32> {
        self.next(t, |rain| rain > 0.05)
    }

    pub fn stops(&self, t: f32) -> Option<f32> {
        self.next(t, |rain| rain <= 0.05)
    }

    fn next(&self, t: f32, wanted: impl Fn(f32) -> bool) -> Option<f32> {
        if wanted(self.rain(t)) {
            return None;
        }
        let from = (t / STEP).max(0.0) as usize + 1;
        (from..self.rain.len()).find(|k| wanted(self.rain[*k])).map(|k| (k as f32 * STEP - t).max(0.0))
    }
}
