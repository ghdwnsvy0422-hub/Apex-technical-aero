use glam::{Mat4, Vec3};

pub const LEAST: f32 = 0.6;
const STEP: f32 = 0.1;
const TARGET: f32 = 1.0 / 45.0;
const WINDOW: u32 = 90;
const MOSTLY: f32 = 0.6;
const HITCH: f32 = 0.25;

pub const BLURS: [f32; 3] = [0.0, 0.18, 0.5];
const USUAL_FRAME: f32 = 1.0 / 60.0;

pub fn shutter(strength: u32, seconds: f32) -> f32 {
    BLURS[(strength as usize).min(BLURS.len() - 1)] * (USUAL_FRAME / seconds.max(USUAL_FRAME))
}

pub struct Governor {
    pub share: f32,
    frames: u32,
    slow: u32,
}

impl Default for Governor {
    fn default() -> Governor {
        Governor { share: 1.0, frames: 0, slow: 0 }
    }
}

impl Governor {
    pub fn watch(&mut self, seconds: f32) -> bool {
        if seconds > HITCH {
            return false;
        }
        self.frames += 1;
        self.slow += (seconds > TARGET) as u32;
        if self.frames < WINDOW {
            return false;
        }
        let heavy = self.slow as f32 > self.frames as f32 * MOSTLY;
        (self.frames, self.slow) = (0, 0);
        if !heavy || self.share <= LEAST {
            return false;
        }
        self.share = (self.share - STEP).max(LEAST);
        true
    }
}

pub const SLACK: f32 = 16.0;
const KEPT: u32 = 3;

#[derive(Default)]
pub struct Distant {
    kept: Option<(Vec3, Vec3, Mat4)>,
    age: u32,
}

impl Distant {
    pub fn settle(&mut self, centre: Vec3, sun: Vec3, matrix: &mut Mat4) -> bool {
        match self.kept {
            Some((at, lit, drawn)) if self.age < KEPT && lit == sun && at.distance(centre) < SLACK => {
                self.age += 1;
                *matrix = drawn;
                false
            }
            _ => {
                (self.kept, self.age) = (Some((centre, sun, *matrix)), 0);
                true
            }
        }
    }
}
