use super::recording::{between, decoded};
use super::scene::{Crowd, Cues};
use super::tone::{Decay, Ease, Hiss, Wave};
use std::f32::consts::{FRAC_PI_4, PI};
use std::sync::LazyLock;

const GUN_RATE: f32 = 44_100.0;
const CROWD_RATE: f32 = 22_050.0;
const LIGHT_NOTE: f32 = 740.0;
const GO_NOTE: f32 = 1480.0;
const LIGHT_SECONDS: f32 = 0.16;
const GO_SECONDS: f32 = 0.60;
const BEEP: f32 = 0.13;
const GUNS: [(f32, f32, f32); 4] = [(0.0, 1.0, -0.7), (0.045, 1.09, 0.7), (0.080, 0.94, -0.5), (0.120, 1.04, 0.5)];
const GUN: f32 = 0.42;
const JACK: f32 = 0.22;
const SPREAD: f64 = 0.37;

static CALM: LazyLock<Vec<f32>> = LazyLock::new(|| decoded(include_bytes!("../../data/sound/crowd_calm.pcm")));
static CHEER: LazyLock<Vec<f32>> = LazyLock::new(|| decoded(include_bytes!("../../data/sound/crowd_cheer.pcm")));
static WHEEL_GUN: LazyLock<Vec<f32>> = LazyLock::new(|| decoded(include_bytes!("../../data/sound/wheel_gun.pcm")));

pub fn sides(side: f32) -> [f32; 2] {
    let (right, left) = ((side.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4).sin_cos();
    [left, right]
}

struct Beep {
    left: f32,
    note: f32,
    wave: Wave,
    level: Ease,
}

impl Beep {
    fn new(rate: f32, note: f32) -> Beep {
        Beep { left: 0.0, note: note / rate, wave: Wave::new(0.0), level: Ease::new(rate, 0.006) }
    }

    fn next(&mut self) -> f32 {
        self.left = (self.left - 1.0).max(0.0);
        let level = self.level.to((self.left > 0.0) as u8 as f32);
        if level < 1e-5 {
            return 0.0;
        }
        let turn = self.wave.turn(self.note) * 2.0 * PI;
        (turn.sin() + 0.22 * (2.0 * turn).sin() + 0.10 * (3.0 * turn).sin()) * level * BEEP
    }
}

pub struct Signals {
    rate: f32,
    cues: Option<Cues>,
    light: Beep,
    go: Beep,
    guns: [f64; 4],
    samples: &'static [f32],
    thud: Wave,
    knock: Decay,
    air: Decay,
    hiss: Hiss,
    clank: Hiss,
}

impl Signals {
    pub fn new(rate: f32) -> Signals {
        Signals {
            rate,
            cues: None,
            light: Beep::new(rate, LIGHT_NOTE),
            go: Beep::new(rate, GO_NOTE),
            guns: [f64::MAX; 4],
            samples: &WHEEL_GUN,
            thud: Wave::new(0.0),
            knock: Decay::new(rate, 0.002, 0.050),
            air: Decay::new(rate, 0.006, 0.130),
            hiss: Hiss::new(rate, 401, 5200.0, 0.6),
            clank: Hiss::new(rate, 402, 1900.0, 2.5),
        }
    }

    pub fn hear(&mut self, cues: &Cues) {
        let Some(before) = self.cues.replace(*cues) else { return };
        if cues.light != before.light {
            self.light.left = LIGHT_SECONDS * self.rate;
        }
        if cues.go != before.go {
            self.go.left = GO_SECONDS * self.rate;
        }
        if cues.jack != before.jack {
            self.knock.strike(1.0);
            self.air.strike(1.0);
        }
        if cues.gun != before.gun {
            self.guns = GUNS.map(|(late, _, _)| 1.0 - late as f64 * GUN_RATE as f64);
        }
    }

    pub fn miss(&mut self, cues: &Cues) {
        for beep in [&mut self.light, &mut self.go] {
            beep.left = 0.0;
            beep.level.set(0.0);
        }
        self.guns = [f64::MAX; 4];
        self.knock.clear();
        self.air.clear();
        self.cues = Some(*cues);
    }

    pub fn next(&mut self) -> ([f32; 2], f32) {
        let mut pit = [0.0; 2];
        for (place, (_, pitch, side)) in self.guns.iter_mut().zip(GUNS) {
            if *place > self.samples.len() as f64 - 3.0 {
                continue;
            }
            if *place >= 1.0 {
                let sound = between(self.samples, *place) * GUN;
                pit.iter_mut().zip(sides(side)).for_each(|(total, gain)| *total += sound * gain);
            }
            *place += (GUN_RATE / self.rate * pitch) as f64;
        }
        let (knock, air) = (self.knock.next(), self.air.next());
        if knock + air > 1e-6 {
            let jack = (self.thud.sine(68.0 / self.rate) * knock + 0.35 * self.clank.next() * knock + 0.30 * self.hiss.next() * air) * JACK;
            pit.iter_mut().for_each(|total| *total += jack);
        }
        (pit, self.light.next() + self.go.next())
    }
}

struct Bed {
    samples: &'static [f32],
    place: f64,
}

impl Bed {
    fn new(samples: &'static [f32], share: f64) -> Bed {
        Bed { samples, place: share }
    }

    fn next(&mut self, step: f64) -> f32 {
        let count = (self.samples.len() - 4) as f64;
        self.place = (self.place + step / count).fract();
        let other = (self.place + 0.5).fract();
        let (first, second) = (self.place as f32 * PI).sin_cos();
        between(self.samples, 1.0 + self.place * count) * first + between(self.samples, 1.0 + other * count) * second.abs()
    }
}

pub struct Stands {
    step: f64,
    crowd: Crowd,
    level: Ease,
    side: Ease,
    thrill: Ease,
    calm: [Bed; 2],
    cheer: [Bed; 2],
}

impl Stands {
    pub fn new(rate: f32) -> Stands {
        Stands {
            step: (CROWD_RATE / rate) as f64,
            crowd: Crowd::default(),
            level: Ease::new(rate, 0.12),
            side: Ease::new(rate, 0.12),
            thrill: Ease::new(rate, 0.30),
            calm: [Bed::new(&CALM, 0.1), Bed::new(&CALM, 0.1 + SPREAD)],
            cheer: [Bed::new(&CHEER, 0.2), Bed::new(&CHEER, 0.2 + SPREAD)],
        }
    }

    pub fn hear(&mut self, crowd: &Crowd) {
        self.crowd = *crowd;
    }

    pub fn next(&mut self) -> [f32; 2] {
        let level = self.level.to(self.crowd.level);
        let (side, thrill) = (self.side.to(self.crowd.side), self.thrill.to(self.crowd.thrill));
        if level < 1e-5 {
            return [0.0; 2];
        }
        let gains = sides(side * 0.6);
        std::array::from_fn(|k| {
            let calm = self.calm[k].next(self.step);
            let cheer = if thrill > 1e-4 { self.cheer[k].next(self.step) } else { 0.0 };
            level * gains[k] * (calm * (1.0 - 0.6 * thrill) + 2.2 * cheer * thrill)
        })
    }
}
