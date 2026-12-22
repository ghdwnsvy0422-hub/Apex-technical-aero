use std::f32::consts::{PI, TAU};

const UNIFORM: f32 = 0.577;

pub fn smooth(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn pulse(x: f32, peak: f32) -> f32 {
    let t = x / peak;
    t * t * t * (3.0 - 3.0 * t).exp()
}

pub struct Noise(u32);

impl Noise {
    pub fn new(seed: u32) -> Noise {
        Noise(seed.wrapping_mul(2_654_435_761) | 1)
    }

    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as i32 as f32 / i32::MAX as f32
    }
}

#[derive(Clone, Copy)]
pub struct Glide {
    pub value: f32,
    share: f32,
}

impl Glide {
    pub fn new(rate: f32, seconds: f32) -> Glide {
        Glide { value: 0.0, share: 1.0 - (-1.0 / (rate * seconds)).exp() }
    }

    pub fn to(&mut self, target: f32) -> f32 {
        self.value += (target - self.value) * self.share;
        if self.value.abs() < 1e-12 {
            self.value = 0.0;
        }
        self.value
    }
}

#[derive(Clone, Copy)]
pub struct Ease([Glide; 2]);

impl Ease {
    pub fn new(rate: f32, seconds: f32) -> Ease {
        Ease([Glide::new(rate, seconds * 0.5); 2])
    }

    pub fn to(&mut self, target: f32) -> f32 {
        let first = self.0[0].to(target);
        self.0[1].to(first)
    }

    pub fn set(&mut self, value: f32) {
        self.0.iter_mut().for_each(|glide| glide.value = value);
    }

    pub fn value(&self) -> f32 {
        self.0[1].value
    }
}

pub struct Wander {
    noise: Noise,
    glide: Glide,
    gain: f32,
}

impl Wander {
    pub fn new(rate: f32, seed: u32, hertz: f32) -> Wander {
        let glide = Glide::new(rate, 1.0 / (TAU * hertz));
        Wander { noise: Noise::new(seed), gain: 1.0 / (UNIFORM * (glide.share / (2.0 - glide.share)).sqrt()), glide }
    }

    pub fn next(&mut self) -> f32 {
        self.glide.to(self.noise.next()) * self.gain
    }
}

pub struct Bands {
    pub low: f32,
    pub band: f32,
    pub high: f32,
}

pub struct Filter {
    rate: f32,
    stores: [f32; 2],
    slope: f32,
    loss: f32,
    scale: f32,
}

impl Filter {
    pub fn new(rate: f32, hertz: f32, sharpness: f32) -> Filter {
        let mut filter = Filter { rate, stores: [0.0; 2], slope: 0.0, loss: 0.0, scale: 0.0 };
        filter.tune(hertz, sharpness);
        filter
    }

    pub fn tune(&mut self, hertz: f32, sharpness: f32) {
        self.slope = (PI * (hertz / self.rate).min(0.45)).tan();
        self.loss = 1.0 / sharpness;
        self.scale = 1.0 / (1.0 + self.slope * (self.slope + self.loss));
    }

    pub fn run(&mut self, input: f32) -> Bands {
        let lift = input - self.stores[1];
        let band = self.scale * (self.stores[0] + self.slope * lift);
        let low = self.stores[1] + self.slope * band;
        self.stores = [2.0 * band - self.stores[0], 2.0 * low - self.stores[1]].map(|store| if store.abs() < 1e-15 { 0.0 } else { store });
        Bands { low, band: band * self.loss, high: input - self.loss * band - low }
    }
}

pub struct Hiss {
    noise: Noise,
    filter: Filter,
    gain: f32,
}

impl Hiss {
    pub fn new(rate: f32, seed: u32, hertz: f32, sharpness: f32) -> Hiss {
        let mut hiss = Hiss { noise: Noise::new(seed), filter: Filter::new(rate, hertz, sharpness), gain: 0.0 };
        hiss.tune(hertz, sharpness);
        hiss
    }

    pub fn tune(&mut self, hertz: f32, sharpness: f32) {
        self.filter.tune(hertz, sharpness);
        self.gain = 1.0 / (UNIFORM * (PI * hertz / sharpness / self.filter.rate).min(1.0).sqrt());
    }

    pub fn next(&mut self) -> f32 {
        self.filter.run(self.noise.next()).band * self.gain
    }

    pub fn wide(&mut self) -> f32 {
        let bands = self.filter.run(self.noise.next());
        bands.band + bands.high
    }
}

pub struct Decay {
    level: f32,
    rise: Glide,
    keep: f32,
}

impl Decay {
    pub fn new(rate: f32, attack: f32, seconds: f32) -> Decay {
        Decay { level: 0.0, rise: Glide::new(rate, attack), keep: (-1.0 / (rate * seconds)).exp() }
    }

    pub fn strike(&mut self, strength: f32) {
        self.level = self.level.max(strength);
    }

    pub fn clear(&mut self) {
        (self.level, self.rise.value) = (0.0, 0.0);
    }

    pub fn next(&mut self) -> f32 {
        self.level *= self.keep;
        if self.level < 1e-7 {
            self.level = 0.0;
        }
        self.rise.to(self.level)
    }
}

pub struct Wave(f32);

impl Wave {
    pub fn new(start: f32) -> Wave {
        Wave(start.fract())
    }

    pub fn turn(&mut self, share: f32) -> f32 {
        self.0 = (self.0 + share).fract();
        self.0
    }

    pub fn sine(&mut self, share: f32) -> f32 {
        (self.turn(share) * TAU).sin()
    }
}
