use super::recording::Recording;
use super::scene::{Ear, Source, OWN};
use super::tone::{pulse, smooth, Ease, Filter, Hiss, Noise, Wander, Wave};
use glam::Vec3;
use std::f32::consts::FRAC_PI_4;

pub const TUNE_EVERY: usize = 32;
pub const SPEED_OF_SOUND: f32 = 343.0;
const FIRINGS_PER_TURN: f32 = 3.0;
const LIMIT: f32 = 15_000.0;
const POOL: usize = 18;
const REFERENCE: f32 = 9.0;
const CORE: f32 = 1.6;
const JUMP: f32 = 15.0;
const CATCH_UP: f32 = 0.030;
const HEAD: f32 = 1.2;
const WIDEST: f32 = 0.65;
const CLEAR: f32 = 8000.0;
const CLEAR_AT: f32 = 30.0;
const BRIGHTEST: f32 = 19_000.0;
const BODY: f32 = 0.9;
const AIR: f32 = 1.6;
const ENGINE: f32 = 1.35;
const ROAR: f32 = 0.066;
const RASP: f32 = 0.34;
const RASP_WIDTH: f32 = 0.07;
const RASP_FROM: f32 = 750.0;
const RASP_REACH: f32 = 45.0;
const CYLINDERS: [f32; 6] = [1.11, 0.87, 1.14, 0.91, 1.09, 0.85];
const JITTER: f32 = 0.006;
const CUT_SECONDS: f32 = 0.045;
const BLIP_SECONDS: f32 = 0.070;
const STUTTER: f32 = 22.0;
const STUTTER_CUT: f32 = 0.42;
const SILENT: f32 = 1e-4;

#[derive(Clone, Copy, Default)]
struct Ramp {
    value: f32,
    step: f32,
}

impl Ramp {
    fn aim(&mut self, target: f32, steps: f32) {
        self.step = (target - self.value) / steps;
    }

    fn next(&mut self) -> f32 {
        self.value += self.step;
        self.value
    }
}

#[derive(Clone, Copy)]
pub struct Heard {
    pub gains: [f32; 2],
    pub ratio: f32,
    pub toward: f32,
    pub clear: f32,
}

impl Heard {
    pub fn at(place: Vec3, source: &Source, ear: &Ear) -> Heard {
        let distance = place.length();
        let away = place / distance.max(1e-3);
        let ratio = (SPEED_OF_SOUND + ear.velocity.dot(away)) / (SPEED_OF_SOUND + source.velocity.dot(away)).max(80.0);
        let closing = (ear.velocity - source.velocity).dot(away);
        let facing = -source.facing.dot(away);
        let toward = smooth(-1.0, 1.0, (closing / 25.0).clamp(-1.5, 1.5) + facing * 0.6);
        let loud = REFERENCE / (distance * distance + CORE * CORE).sqrt() * (1.0 - 0.15 * (1.0 + facing));
        let side = away.dot(ear.right) * distance / (distance + HEAD) * WIDEST;
        let (right, left) = ((side + 1.0) * FRAC_PI_4).sin_cos();
        let clear = (CLEAR * (CLEAR_AT / distance.max(1.0)).sqrt()).min(BRIGHTEST);
        Heard { gains: [left * loud, right * loud], ratio, toward, clear }
    }
}

struct Fire {
    noise: Noise,
    age: f32,
    interval: f32,
    cylinder: usize,
    strength: f32,
}

impl Fire {
    fn next(&mut self, pace: f32) -> f32 {
        self.age += pace;
        if self.age >= self.interval {
            self.age -= self.interval;
            self.interval = 1.0 + JITTER * self.noise.next();
            self.cylinder = (self.cylinder + 1) % CYLINDERS.len();
            self.strength = CYLINDERS[self.cylinder] * (1.0 + 0.25 * self.noise.next());
        }
        self.strength * pulse(self.age, RASP_WIDTH)
    }
}

struct Voice {
    rate: f32,
    source: Source,
    held: bool,
    place: Vec3,
    error: Vec3,
    fresh: bool,
    recording: Recording,
    revs: Ease,
    load: Ease,
    gate: Ease,
    presence: Ease,
    speed: Ease,
    gains: [Ramp; 2],
    ratio: Ramp,
    toward: Ramp,
    shade: Filter,
    body: Filter,
    air: Filter,
    roar: Hiss,
    sway: Wander,
    beat: Wave,
    fire: Fire,
    crisp: Filter,
    near: Ramp,
    cut: f32,
    blip: f32,
}

impl Voice {
    fn new(rate: f32, index: usize) -> Voice {
        let seed = 300 + index as u32 * 9;
        Voice {
            rate,
            source: Source::default(),
            held: false,
            place: Vec3::ZERO,
            error: Vec3::ZERO,
            fresh: true,
            recording: Recording::passing(rate, seed),
            revs: Ease::new(rate, 0.022),
            load: Ease::new(rate, 0.030),
            gate: Ease::new(rate, 0.007),
            presence: Ease::new(rate, 0.060),
            speed: Ease::new(rate, 0.060),
            gains: Default::default(),
            ratio: Ramp { value: 1.0, step: 0.0 },
            toward: Ramp::default(),
            shade: Filter::new(rate, CLEAR, 0.7),
            body: Filter::new(rate, 170.0, 0.8),
            air: Filter::new(rate, 3000.0, 0.6),
            roar: Hiss::new(rate, seed + 2, 1300.0, 0.35),
            sway: Wander::new(rate / TUNE_EVERY as f32, seed + 3, 5.0),
            beat: Wave::new(index as f32 * 0.21),
            fire: Fire { noise: Noise::new(seed + 5), age: 0.0, interval: 1.0, cylinder: index % CYLINDERS.len(), strength: 1.0 },
            crisp: Filter::new(rate, RASP_FROM, 0.8),
            near: Ramp::default(),
            cut: 0.0,
            blip: 0.0,
        }
    }

    fn is_free(&self) -> bool {
        !self.held && self.presence.value() < SILENT
    }

    fn follows(&self, source: &Source) -> bool {
        self.held && self.source.car == source.car && self.place.distance(source.place) < JUMP
    }

    fn start(&mut self, source: &Source) {
        self.source = *source;
        self.held = true;
        self.place = source.place;
        self.error = Vec3::ZERO;
        self.fresh = true;
        (self.cut, self.blip) = (0.0, 0.0);
        self.revs.set(source.rpm);
        self.load.set(source.throttle);
        self.gate.set(1.0);
        self.presence.set(0.0);
        self.speed.set(source.velocity.length());
    }

    fn update(&mut self, source: &Source) {
        if source.gear > self.source.gear {
            (self.cut, self.blip) = (CUT_SECONDS * self.rate, 0.0);
        } else if source.gear < self.source.gear {
            (self.cut, self.blip) = (0.0, BLIP_SECONDS * self.rate);
        }
        self.source = *source;
        self.error = source.place - self.place;
    }

    fn tune(&mut self, ear: &Ear) {
        let samples = TUNE_EVERY as f32;
        if self.is_free() {
            return;
        }
        let seconds = samples / self.rate;
        let caught = self.error * (1.0 - (-seconds / CATCH_UP).exp());
        self.error -= caught;
        self.place += caught + (self.source.velocity - ear.velocity) * seconds;
        let heard = Heard::at(self.place, &self.source, ear);
        let near = RASP_REACH / (RASP_REACH + self.place.length()) * (1.3 - 0.4 * heard.toward);
        if std::mem::take(&mut self.fresh) {
            self.near.value = near;
            (self.ratio.value, self.toward.value) = (heard.ratio, heard.toward);
            self.gains.iter_mut().zip(heard.gains).for_each(|(gain, value)| gain.value = value);
        }
        let far = smooth(20.0, 250.0, self.place.length());
        let sway = (1.0 + 0.22 * far * self.sway.next()).clamp(0.4, 1.6);
        self.gains.iter_mut().zip(heard.gains).for_each(|(gain, value)| gain.aim(value * sway, samples));
        self.ratio.aim(heard.ratio, samples);
        self.toward.aim(heard.toward, samples);
        self.near.aim(near, samples);
        let (load, revs) = (self.load.value(), self.revs.value() / LIMIT);
        let choke = 2200.0 + 1800.0 * revs + load * 15_000.0;
        self.shade.tune(1.0 / (heard.clear.powi(-2) + choke.powi(-2)).sqrt(), 0.7);
        self.roar.tune(1300.0 * heard.ratio, 0.35);
    }

    fn next(&mut self) -> f32 {
        self.cut = (self.cut - 1.0).max(0.0);
        self.blip = (self.blip - 1.0).max(0.0);
        let limited = self.source.limited;
        let closed = self.cut > 0.0 || (limited && self.beat.turn(STUTTER / self.rate) < STUTTER_CUT);
        let least = if limited || self.blip > 0.0 { 0.7 } else { 0.0 };
        let load = self.load.to(self.source.throttle.max(least)) * self.gate.to(if closed { 0.0 } else { 1.0 });
        let rpm = self.revs.to(self.source.rpm);
        let quick = self.speed.to(self.source.velocity.length()) / 85.0;
        let presence = self.presence.to(self.held as u8 as f32);
        let firing = rpm / 60.0 * FIRINGS_PER_TURN * self.ratio.next();
        let toward = self.toward.next();
        let taped = self.recording.blend(firing, toward);
        let taped = taped + BODY * self.body.run(taped).band + AIR * self.air.run(taped).high;
        let rasp = self.crisp.run(self.fire.next(firing / self.rate)).high * self.near.next() * RASP;
        let engine = (taped + rasp) * (rpm / 2500.0).min(1.0) * (0.50 + 0.50 * rpm / LIMIT) * (0.30 + 0.70 * load) * ENGINE;
        let roar = self.roar.wide() * quick * quick * (1.7 - 1.2 * toward) * ROAR;
        self.shade.run(engine + roar).low * presence
    }
}

pub struct Field {
    voices: [Voice; POOL],
    ear: Ear,
}

impl Field {
    pub fn new(rate: f32) -> Field {
        Field { voices: std::array::from_fn(|k| Voice::new(rate, k)), ear: Ear::default() }
    }

    pub fn hear(&mut self, sources: &[Source], ear: &Ear) {
        self.ear = *ear;
        for voice in &mut self.voices {
            match sources.iter().find(|source| source.car.is_some() && voice.follows(source)) {
                Some(source) => voice.update(source),
                None => voice.held = false,
            }
        }
        for source in sources.iter().filter(|source| source.car.is_some()) {
            if !self.voices.iter().any(|voice| voice.held && voice.source.car == source.car) {
                if let Some(voice) = self.voices.iter_mut().find(|voice| voice.is_free()) {
                    voice.start(source);
                }
            }
        }
    }

    pub fn tune(&mut self) {
        self.voices.iter_mut().for_each(|voice| voice.tune(&self.ear));
    }

    pub fn next(&mut self) -> [[f32; 2]; 2] {
        let mut total = [[0.0; 2]; 2];
        for voice in self.voices.iter_mut().filter(|voice| !voice.is_free()) {
            let sound = voice.next();
            let bus = &mut total[(voice.source.car == Some(OWN)) as usize];
            bus.iter_mut().zip(&mut voice.gains).for_each(|(side, gain)| *side += sound * gain.next());
        }
        total
    }
}
