use crate::rival::Ladder;
use crate::sim::TICK;
use crate::track::{mix, smoothstep};
use std::sync::Arc;

const FEWEST: f32 = 4.0;
const NEVER_STOPPING: f32 = 5.0;
const USUAL_STOP: f32 = 10.0;
const LONG: [f32; 2] = [10.0, 24.0];
const HARSHER: f32 = 0.56;
const GENTLER: f32 = 1.2;
const CLOSER: f32 = 0.75;
const STINT: f32 = 0.6;
const FRESH: [f32; 3] = [0.0, 1.3, 1.9];
const FADING: [f32; 3] = [2.4, 1.1, 0.5];
const LEAST_GRIP: f32 = 0.55;
const WORN_OUT: f32 = 0.66;
const STEPS: usize = 17;
const BLANKET: f32 = 80.0;
const AMBIENT: f32 = 28.0;
const HEAT_STORE: f32 = 16_000.0;
const STILL_AIR: f32 = 25.0;
const MOVING_AIR: f32 = 1.78;
const FLEXING: f32 = 0.011;
const COLD: f32 = 0.12;
const HOT: f32 = 0.16;
const ROLLING_WEAR: f32 = 0.88;
const WORK: f32 = 1.0;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Compound {
    #[default]
    Soft,
    Medium,
    Hard,
}

impl Compound {
    pub const ALL: [Compound; 3] = [Compound::Soft, Compound::Medium, Compound::Hard];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn nth(index: usize) -> Compound {
        Compound::ALL[index.min(2)]
    }

    pub fn letter(self) -> &'static str {
        ["S", "M", "H"][self.index()]
    }
}

#[derive(Debug)]
pub struct Law {
    fresh: [f32; 3],
    fading: [f32; 3],
    lasting: f32,
    lost: [f32; STEPS],
    length: f32,
}

impl Law {
    pub fn new(ladder: &Ladder, laps: u32, stop: f32) -> Law {
        let laps = (laps as f32).max(FEWEST);
        let long = smoothstep(LONG[0], LONG[1], laps);
        let harsh = mix(1.0, (stop * (HARSHER - GENTLER / laps)).max(1.0), long);
        let lasting = laps * mix(1.0, STINT, long);
        let stretch = NEVER_STOPPING / laps * harsh * mix(1.0, CLOSER, long);
        let pairs = |n: f32| n * (n - 1.0) * 0.5;
        let single = pairs(NEVER_STOPPING) / pairs(laps) * harsh;
        let worst = FRESH[1] * stretch + FADING[1] * single * (lasting - 0.5);
        let scale = (stop / USUAL_STOP).min(1.0).min((ladder.lap(WORN_OUT) - ladder.lap(1.0)) / worst);
        let best = ladder.lap(1.0);
        Law {
            fresh: FRESH.map(|loss| loss * scale * stretch),
            fading: FADING.map(|loss| loss * single * scale),
            lasting,
            lost: std::array::from_fn(|k| ladder.lap(share(k)) - best),
            length: ladder.length,
        }
    }

    pub fn loss(&self, compound: Compound, used: f32) -> f32 {
        let k = compound.index();
        self.fresh[k] + self.fading[k] * (used - 0.5).max(0.0)
    }

    pub fn grip(&self, compound: Compound, used: f32) -> f32 {
        let loss = self.loss(compound, used);
        let Some(k) = (1..STEPS).find(|k| self.lost[*k] >= loss) else { return LEAST_GRIP };
        let (low, high) = (self.lost[k - 1], self.lost[k]);
        mix(share(k - 1), share(k), (loss - low) / (high - low).max(1e-4))
    }
}

fn share(step: usize) -> f32 {
    mix(1.0, LEAST_GRIP, step as f32 / (STEPS - 1) as f32)
}

pub fn warmth(heat: f32) -> f32 {
    let cold = COLD * (1.0 - smoothstep(35.0, 82.0, heat));
    let hot = HOT * smoothstep(128.0, 175.0, heat);
    1.0 - cold - hot
}

#[derive(Clone, Debug)]
pub struct Tyres {
    pub compound: Compound,
    pub used: [f32; 4],
    pub heat: [f32; 4],
    pub care: f32,
    law: Option<Arc<Law>>,
    grip: [f32; 4],
}

impl Default for Tyres {
    fn default() -> Tyres {
        Tyres { compound: Compound::Soft, used: [0.0; 4], heat: [BLANKET; 4], care: 1.0, law: None, grip: [1.0; 4] }
    }
}

impl Tyres {
    pub fn new(compound: Compound, law: Arc<Law>) -> Tyres {
        Tyres { compound, law: Some(law), ..Default::default() }
    }

    pub fn swapped(&self, compound: Compound) -> Tyres {
        Tyres { compound, law: self.law.clone(), ..Default::default() }
    }

    pub fn grip(&self, index: usize) -> f32 {
        self.grip[index]
    }

    pub fn overall(&self) -> f32 {
        (0..2).map(|axle| (self.grip[axle * 2] + self.grip[axle * 2 + 1]) * 0.5).fold(1.0, f32::min)
    }

    pub fn life(&self) -> f32 {
        1.0 - self.wear()
    }

    pub fn wear(&self) -> f32 {
        let used = self.used.iter().sum::<f32>() / 4.0;
        match &self.law {
            Some(law) => {
                let k = self.compound.index();
                (law.fading[k] * used / (law.fading[1] * law.lasting).max(1e-3)).min(1.0)
            }
            None => (used / NEVER_STOPPING).min(1.0),
        }
    }

    pub fn work(&mut self, index: usize, load: f32, speed: f32, rubbed: f32, strain: f32) {
        let heating = rubbed + FLEXING * load * speed;
        let cooling = (STILL_AIR + MOVING_AIR * speed) * (self.heat[index] - AMBIENT);
        self.heat[index] = (self.heat[index] + (heating - cooling) / HEAT_STORE * TICK).clamp(AMBIENT, 220.0);
        let mut grip = warmth(self.heat[index]);
        if let Some(law) = &self.law {
            let effort = ROLLING_WEAR + WORK * rubbed / 60_000.0 + 1.5 * (strain - 1.05).max(0.0);
            self.used[index] += speed * TICK / law.length * effort * self.care;
            grip *= law.grip(self.compound, self.used[index]);
        }
        self.grip[index] = grip;
    }
}
