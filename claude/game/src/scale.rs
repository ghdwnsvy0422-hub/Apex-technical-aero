pub const LEAST: f32 = 0.5;
const STEP: f32 = 0.1;
const TARGET: f32 = 1.0 / 54.0;
const WINDOW: u32 = 90;
const MOSTLY: f32 = 0.6;
const HITCH: f32 = 0.25;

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
