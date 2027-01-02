use glam::{Mat4, Vec3};

pub const LEAST: f32 = 0.6;
const STEP: f32 = 0.1;
const TARGET: (f32, f32) = (1.0 / 45.0, 1.3);
const WINDOW: u32 = 90;
const MOSTLY: f32 = 0.6;
const HITCH: f32 = 0.25;
const EASY: f32 = 60.0 / 55.0;
const PATIENCE: u32 = 8;
const LONGEST: u32 = 128;
const STRAINED: u32 = 6;

pub const BLURS: [f32; 3] = [0.0, 0.18, 0.5];
const USUAL_FRAME: f32 = 1.0 / 60.0;

pub fn shutter(strength: u32, seconds: f32) -> f32 {
    BLURS[(strength as usize).min(BLURS.len() - 1)] * (USUAL_FRAME / seconds.max(USUAL_FRAME))
}

pub struct Governor {
    pub share: f32,
    frames: u32,
    slow: u32,
    tired: u32,
    rested: u32,
    patience: u32,
    risen: bool,
    strained: u32,
    usual: f32,
}

impl Default for Governor {
    fn default() -> Governor {
        Governor { share: 1.0, frames: 0, slow: 0, tired: 0, rested: 0, patience: PATIENCE, risen: false, strained: 0, usual: USUAL_FRAME }
    }
}

impl Governor {
    pub fn beside(display: Option<u32>) -> Governor {
        let usual = display.filter(|rate| *rate > 0).map_or(USUAL_FRAME, |rate| 1000.0 / rate as f32);
        Governor { usual: usual.max(USUAL_FRAME), ..Default::default() }
    }

    pub fn is_strained(&self) -> bool {
        self.strained >= STRAINED
    }

    pub fn watch(&mut self, seconds: f32) -> bool {
        if seconds > HITCH {
            return false;
        }
        self.frames += 1;
        self.slow += (seconds > TARGET.0.max(self.usual * TARGET.1)) as u32;
        self.tired += (seconds > self.usual * EASY) as u32;
        if self.frames < WINDOW {
            return false;
        }
        let heavy = self.slow as f32 > self.frames as f32 * MOSTLY;
        let easy = (self.tired as f32) < self.frames as f32 * (1.0 - MOSTLY) * 0.5;
        (self.frames, self.slow, self.tired) = (0, 0, 0);
        self.strained = if heavy && self.share <= LEAST { self.strained + 1 } else { self.strained.saturating_sub(1) };
        self.rested = if easy { self.rested + 1 } else { 0 };
        if heavy && self.share > LEAST {
            self.patience = if self.risen { (self.patience * 2).min(LONGEST) } else { self.patience };
            (self.share, self.rested, self.risen) = ((self.share - STEP).max(LEAST), 0, false);
            return true;
        }
        if self.rested < self.patience || self.share >= 1.0 {
            return false;
        }
        (self.share, self.rested, self.risen) = ((self.share + STEP).min(1.0), 0, true);
        true
    }
}

pub const SLACK: f32 = 16.0;
const KEPT: u32 = 3;

#[derive(Default)]
pub struct Distant {
    kept: Option<(Vec3, Vec3, Mat4)>,
    age: u32,
    lead: u32,
}

impl Distant {
    pub fn after(lead: u32) -> Distant {
        Distant { lead, ..Distant::default() }
    }

    pub fn settle(&mut self, centre: Vec3, sun: Vec3, matrix: &mut Mat4) -> bool {
        match self.kept {
            Some((at, lit, drawn)) if self.age < KEPT && lit == sun && at.distance(centre) < SLACK => {
                self.age += 1;
                *matrix = drawn;
                false
            }
            _ => {
                (self.kept, self.age) = (Some((centre, sun, *matrix)), std::mem::take(&mut self.lead));
                true
            }
        }
    }
}
