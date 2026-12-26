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
const FRESH: [f32; 5] = [0.0, 1.3, 1.9, 1.0, 1.0];
const FADING: [f32; 5] = [2.4, 1.1, 0.5, 1.0, 0.8];
const WATER: [f32; 5] = [0.0, 0.15, 0.35, 0.65, 1.0];
const SMOOTH: [f32; 5] = [1.0, 0.90, 0.72, 0.56, 0.47];
const GROOVED: [f32; 5] = [0.945, 0.905, 0.83, 0.755, 0.64];
const DEEP: [f32; 5] = [0.88, 0.86, 0.815, 0.76, 0.70];
const CHEWED: f32 = 2.5;
const SOAKED: f32 = 0.9;
const LEAST_GRIP: f32 = 0.55;
const WORN_OUT: f32 = 0.66;
const STEPS: usize = 17;
const BLANKET: f32 = 80.0;
const AMBIENT: f32 = 28.0;
const HEAT_STORE: f32 = 16_000.0;
const STILL_AIR: f32 = 25.0;
const MOVING_AIR: f32 = 1.78;
const FLEXING: f32 = 0.011;
const COLD: f32 = 0.11;
const HOT: f32 = 0.16;
const WARM: [f32; 2] = [35.0, 90.0];
const BAKING: [f32; 2] = [102.0, 165.0];
const SOONER: [[f32; 2]; 5] = [[-4.0, -4.0], [0.0, 0.0], [4.0, 4.0], [-25.0, 14.0], [-35.0, 14.0]];
const BLISTER: f32 = 0.4;
const COMFORT: [f32; 2] = [80.0, 104.0];
const ROLLING_WEAR: f32 = 0.88;
const WORK: f32 = 1.0;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Compound {
    #[default]
    Soft,
    Medium,
    Hard,
    Intermediate,
    Wet,
}

impl Compound {
    pub const ALL: [Compound; 3] = [Compound::Soft, Compound::Medium, Compound::Hard];
    pub const EVERY: [Compound; 5] = [Compound::Soft, Compound::Medium, Compound::Hard, Compound::Intermediate, Compound::Wet];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn nth(index: usize) -> Compound {
        Compound::EVERY[index.min(4)]
    }

    pub fn letter(self) -> &'static str {
        ["S", "M", "H", "I", "W"][self.index()]
    }

    pub fn comfort(self) -> [f32; 2] {
        let [low, high] = SOONER[self.index()];
        [COMFORT[0] + low, COMFORT[1] + high]
    }

    fn baked(self, heat: f32) -> f32 {
        smoothstep(BAKING[0], BAKING[1], heat - SOONER[self.index()][1])
    }

    pub fn is_grooved(self) -> bool {
        self.index() > 2
    }

    pub fn name(self) -> &'static str {
        ["소프트", "미디엄", "하드", "인터미디어트", "웨트"][self.index()]
    }

    pub fn fitting(water: f32) -> Compound {
        [Compound::Medium, Compound::Intermediate, Compound::Wet].into_iter().max_by(|a, b| a.hold(water).total_cmp(&b.hold(water))).unwrap_or_default()
    }

    pub fn suited_to(self, water: f32) -> Compound {
        let right = Compound::fitting(water);
        if right.is_grooved() == self.is_grooved() { self } else { right }
    }

    pub fn chewed(self, water: f32) -> f32 {
        if self.is_grooved() { mix(1.0 + CHEWED, 1.0, smoothstep(0.0, 0.25, water)) } else { 1.0 }
    }

    pub fn hold(self, water: f32) -> f32 {
        let holds = match self {
            Compound::Intermediate => GROOVED,
            Compound::Wet => DEEP,
            _ => SMOOTH,
        };
        let k = (1..4).find(|k| water < WATER[*k]).unwrap_or(4);
        mix(holds[k - 1], holds[k], ((water - WATER[k - 1]) / (WATER[k] - WATER[k - 1])).clamp(0.0, 1.0))
    }
}

#[derive(Debug)]
pub struct Law {
    fresh: [f32; 5],
    fading: [f32; 5],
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

    pub fn practice(ladder: &Ladder) -> Law {
        Law { fading: [0.0; 5], ..Law::new(ladder, NEVER_STOPPING as u32, USUAL_STOP) }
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

pub fn warmth(compound: Compound, heat: f32) -> f32 {
    let cold = COLD * (1.0 - smoothstep(WARM[0], WARM[1], heat - SOONER[compound.index()][0]));
    let hot = HOT * compound.baked(heat);
    1.0 - cold - hot
}

#[derive(Clone, Debug)]
pub struct Tyres {
    pub compound: Compound,
    pub used: [f32; 4],
    pub heat: [f32; 4],
    pub care: f32,
    pub flex: f32,
    law: Option<Arc<Law>>,
    grip: [f32; 4],
}

impl Default for Tyres {
    fn default() -> Tyres {
        Tyres { compound: Compound::Soft, used: [0.0; 4], heat: [BLANKET; 4], care: 1.0, flex: 1.0, law: None, grip: [1.0; 4] }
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

    pub fn lost(&self) -> f32 {
        self.law.as_ref().map_or(0.0, |law| law.loss(self.compound, self.used.iter().sum::<f32>() / 4.0))
    }

    pub fn overall(&self) -> f32 {
        (0..2).map(|axle| (self.grip[axle * 2] + self.grip[axle * 2 + 1]) * 0.5).fold(1.0, f32::min)
    }

    pub fn life(&self) -> f32 {
        1.0 - self.wear()
    }

    pub fn wear(&self) -> f32 {
        self.worn(self.used.iter().sum::<f32>() / 4.0)
    }

    pub fn worn(&self, used: f32) -> f32 {
        match &self.law {
            Some(law) => {
                let k = self.compound.index();
                (law.fading[k] * used / (law.fading[1] * law.lasting).max(1e-3)).min(1.0)
            }
            None => (used / NEVER_STOPPING).min(1.0),
        }
    }

    pub fn work(&mut self, index: usize, load: f32, speed: f32, rubbed: f32, strain: f32, water: f32) {
        let heating = (rubbed + FLEXING * load * speed) * self.flex;
        let cooling = (STILL_AIR + MOVING_AIR * (1.0 + SOAKED * water * !self.compound.is_grooved() as u8 as f32) * speed) * (self.heat[index] - AMBIENT);
        self.heat[index] = (self.heat[index] + (heating - cooling) / HEAT_STORE * TICK).clamp(AMBIENT, 220.0);
        let mut grip = warmth(self.compound, self.heat[index]) * self.compound.hold(water);
        if let Some(law) = &self.law {
            let effort = ROLLING_WEAR + WORK * rubbed / 60_000.0 + 1.5 * (strain - 1.05).max(0.0);
            let chewed = self.compound.chewed(water);
            self.used[index] += speed * TICK / law.length * effort * chewed * self.care * (1.0 + BLISTER * self.compound.baked(self.heat[index]));
            grip *= law.grip(self.compound, self.used[index]);
        }
        self.grip[index] = grip;
    }
}
