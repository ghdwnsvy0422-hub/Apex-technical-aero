const DUST_REACH: f32 = 48_000.0;
const SPLASH_REACH: f32 = 60.0;
const SHED_REACH: f32 = 9_000.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Soil {
    pub dust: f32,
    pub mud: f32,
}

impl Soil {
    pub fn gather(&mut self, metres: f32, loose: f32) {
        self.dust += (1.0 - self.dust) * (metres / DUST_REACH).min(1.0);
        self.mud += (1.0 - self.mud) * (loose * metres / SPLASH_REACH).min(1.0) - self.mud * (metres / SHED_REACH).min(1.0);
    }
}
