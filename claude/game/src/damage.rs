pub const WORST: u8 = 2;
const NOSE: f32 = -1.6;
const WING_HITS: [f32; 2] = [4.5, 11.0];
const SUSPENSION_HITS: [f32; 2] = [8.0, 15.0];
const FRONT_LOSS: [f32; 3] = [1.0, 0.90, 0.80];
const WING_GRIP: [f32; 3] = [1.0, 0.965, 0.925];
const SUSPENSION_GRIP: [f32; 3] = [1.0, 0.98, 0.95];
const PULL: [f32; 3] = [0.0, 0.003, 0.007];
const WING_REPAIR: [f32; 3] = [0.0, 3.5, 4.5];
const SUSPENSION_REPAIR: [f32; 3] = [0.0, 3.0, 6.0];

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Damage {
    pub wing: u8,
    pub suspension: u8,
    pub side: f32,
    pub corner: f32,
}

fn level(closing: f32, limits: [f32; 2]) -> u8 {
    limits.iter().filter(|limit| closing > **limit).count() as u8
}

impl Damage {
    pub fn hit(&mut self, x: f32, z: f32, closing: f32) {
        if z < NOSE {
            let broken = level(closing, WING_HITS);
            if broken > self.wing {
                self.wing = broken;
                self.corner = if x < 0.0 { -1.0 } else { 1.0 };
            }
        }
        let broken = level(closing, SUSPENSION_HITS);
        if broken > self.suspension {
            self.suspension = broken;
            self.side = if x < 0.0 { -1.0 } else { 1.0 };
        }
    }

    pub fn front(&self) -> f32 {
        FRONT_LOSS[self.wing as usize]
    }

    pub fn hold(&self) -> f32 {
        SUSPENSION_GRIP[self.suspension as usize]
    }

    pub fn pace(&self) -> f32 {
        WING_GRIP[self.wing as usize] * self.hold()
    }

    pub fn pull(&self) -> f32 {
        PULL[self.suspension as usize] * self.side
    }

    pub fn repair(&self) -> f32 {
        WING_REPAIR[self.wing as usize] + SUSPENSION_REPAIR[self.suspension as usize]
    }

    pub fn is_serious(&self) -> bool {
        self.wing.max(self.suspension) == WORST
    }
}
