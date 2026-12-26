use crate::mesh::Particle;
use crate::sim::Car;
use crate::track::{mix, value_noise, Surface};
use crate::world::Random;
use glam::Vec3;

const RATE: f32 = 70.0;
const MOST: usize = 3600;
const SMOKING: f32 = 7.0;
const DROPS: usize = 2600;
const CLOUD: Vec3 = Vec3::new(22.0, 12.0, 22.0);
const FALLING: Vec3 = Vec3::new(1.2, -9.0, 0.6);
pub const MIST_RATE: f32 = 26.0;
const MIST_REACH: f32 = 130.0;
pub const MISTY: usize = 2200;
pub const LINGERING: f32 = 1.7;
pub const DAMP: f32 = 0.04;
pub const BREEZE: Vec3 = Vec3::new(1.4, 0.0, 0.6);
pub const JETS: usize = 4;
const JET_REACH: f32 = 28.0;
const SPLASHING: (f32, f32) = (9.0, 50.0);

#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Smoke,
    Dust,
    Spark,
    Stone,
    Turf,
    Flame,
    Mist,
    Rain,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Wet {
    pub water: f32,
    pub rain: f32,
    pub motion: Vec3,
}

pub fn rainfall(eye: Vec3, wet: &Wet, time: f32) -> Vec<Particle> {
    let count = (wet.rain * DROPS as f32) as usize;
    let slip = FALLING - wet.motion;
    let hash = |k: usize, salt: f32| ((k as f32 * 12.989 + salt).sin() * 43_758.547).rem_euclid(1.0);
    (0..count)
        .map(|k| {
            let home = Vec3::new(hash(k, 0.7), hash(k, 3.1), hash(k, 5.9)) * CLOUD;
            let away = (home + FALLING * time - eye).rem_euclid(CLOUD) - CLOUD * 0.5;
            Particle { pos: (eye + away).into(), size: 1.0, velocity: slip.into(), age: 0.0, life: 1.0, alpha: wet.rain, seed: hash(k, 9.3), kind: Kind::Rain as u32 as f32 }
        })
        .collect()
}

pub struct Wash {
    pub contact: Vec3,
    pub forward: Vec3,
    pub velocity: Vec3,
}

impl Wash {
    pub fn parts(&self, away: f32) -> usize {
        match away {
            _ if self.velocity.length() < SPLASHING.0 || away > MIST_REACH => 0,
            _ if away < JET_REACH => JETS,
            _ => 1,
        }
    }

    pub fn puff(&self, water: f32, jet: bool, late: f32, dice: [f32; 7]) -> Particle {
        let speed = self.velocity.length();
        let quick = ((speed - SPLASHING.0) / SPLASHING.1).clamp(0.0, 1.0);
        let strength = (water * 2.2).min(1.0) * quick;
        let [across, high, behind, big, carried, lasting, seed] = dice;
        let (across, behind) = (across * 2.0 - 1.0, behind * 2.0 - 1.0);
        let right = self.forward.cross(Vec3::Y);
        let (low, rise, size, share, life, alpha) = if jet {
            (0.08 + 0.22 * high, 0.6 + high * (1.0 + speed * 0.030), mix(0.08, 0.16, big), mix(0.78, 0.95, carried), mix(0.22, 0.45, lasting), 0.42)
        } else {
            (0.18 + 0.25 * high, 1.2 + high * (1.5 + speed * 0.045), mix(0.22, 0.42, big), mix(0.42, 0.72, carried), mix(0.7, 1.7, lasting), 0.20)
        };
        Particle {
            pos: (self.contact + Vec3::Y * low - self.forward * 0.35 + right * across * if jet { 0.16 } else { 0.25 } - self.velocity * late).into(),
            size,
            velocity: (self.velocity * share + Vec3::new(across * 1.6, rise, behind * 1.6)).into(),
            age: 0.0,
            life,
            alpha: strength * alpha,
            seed,
            kind: Kind::Mist as u32 as f32,
        }
    }
}

pub fn aged(puff: Particle, age: f32) -> Option<Particle> {
    let (wind, start) = (BREEZE + Vec3::Y * 0.25, Vec3::from(puff.velocity));
    let left = (-1.7 * age).exp();
    let pos = Vec3::from(puff.pos) + wind * age + (start - wind) * (1.0 - left) / 1.7;
    let size = puff.size + 2.6 * (1.0 - (-0.7 * age).exp()) / 0.7;
    (age < puff.life).then(|| Particle { pos: pos.into(), size, velocity: (wind + (start - wind) * left).into(), age, ..puff })
}

pub fn thrown(surface: Surface, sliding: f32, speed: f32) -> Vec<(Kind, f32)> {
    let quick = (speed / 45.0).min(1.0);
    match surface {
        Surface::Gravel if speed > 6.0 => vec![(Kind::Dust, 0.35 + 0.65 * quick), (Kind::Stone, quick)],
        Surface::Grass if speed > 6.0 => vec![(Kind::Dust, quick * 0.45), (Kind::Turf, (quick * 0.5 + sliding * 0.04).min(1.0))],
        Surface::Gravel | Surface::Grass => Vec::new(),
        _ if sliding > SMOKING => vec![(Kind::Smoke, ((sliding - SMOKING) / 14.0).min(1.0))],
        _ => Vec::new(),
    }
}

pub fn scrape(compression: f32, speed: f32) -> f32 {
    ((compression - 0.0375) / 0.010).clamp(0.0, 1.0) * ((speed - 45.0) / 25.0).clamp(0.0, 1.0)
}

pub struct Spray {
    random: Random,
    due: f32,
    damp: f32,
    gear: usize,
}

impl Default for Spray {
    fn default() -> Spray {
        Spray { random: Random::new(77), due: 0.0, damp: 0.0, gear: 0 }
    }
}

impl Spray {
    fn scatter(&mut self, low: f32) -> Vec3 {
        Vec3::new(self.random.range(-1.0, 1.0), self.random.range(low, 1.0), self.random.range(-1.0, 1.0))
    }

    fn spark(&mut self, particles: &mut Vec<Particle>, from: Vec3, velocity: Vec3, floor: f32) {
        particles.push(Particle {
            pos: from.into(),
            size: self.random.range(0.7, 1.3),
            velocity: velocity.into(),
            age: 0.0,
            life: self.random.range(0.25, 0.95),
            alpha: floor,
            seed: self.random.next(),
            kind: Kind::Spark as u32 as f32,
        });
    }

    pub fn emit(&mut self, car: &Car, along: f32, particles: &mut Vec<Particle>, dt: f32) {
        self.due += dt * RATE;
        let bursts = self.due.floor();
        self.due -= bursts;
        let speed = car.velocity.length();
        for _ in 0..bursts as usize {
            for wheel in car.wheels.iter().filter(|wheel| wheel.grounded) {
                for (kind, strength) in thrown(wheel.surface, wheel.sliding, speed) {
                    if particles.len() < MOST {
                        let particle = self.throw(car, wheel.contact, kind, strength);
                        particles.push(particle);
                    }
                }
            }
            let low = (car.wheels[2].compression + car.wheels[3].compression) * 0.5;
            let bump = ((value_noise(along * 0.045, 3.0) - 0.52) * 6.0).clamp(0.0, 1.0);
            let kerb = car.wheels.iter().any(|wheel| wheel.surface == Surface::Kerb) as u8 as f32;
            let scraping = (scrape(low, speed) * (bump + kerb).min(1.0)).max((car.scraped * 2.0).min(1.0));
            for _ in 0..(scraping * 9.0) as usize {
                let floor = car.wheels[2].contact.lerp(car.wheels[3].contact, 0.5).y;
                let scatter = self.scatter(0.0);
                let from = car.body_transform().transform_point3(Vec3::new(scatter.x * 0.14, 0.02, 1.2 + scatter.z * 0.2));
                let velocity = car.velocity * self.random.range(0.45, 0.85) + Vec3::new(scatter.x * 2.6, scatter.y * 3.4, scatter.z * 2.6);
                self.spark(particles, from.with_y(floor + 0.02), velocity, floor);
            }
        }
        if car.impact > 3.0 {
            let side = car.rotation * Vec3::X;
            let floor = car.wheels[0].contact.y;
            for _ in 0..14 {
                let scatter = self.scatter(0.0);
                self.spark(particles, car.position + side * scatter.x, car.velocity * 0.7 + scatter * 5.0, floor);
            }
        }
        if car.gear < self.gear && speed > 25.0 {
            for _ in 0..4 {
                let scatter = self.scatter(-1.0);
                particles.push(Particle {
                    pos: car.body_transform().transform_point3(Vec3::new(0.0, 0.52, 2.35) + scatter * 0.03).into(),
                    size: self.random.range(0.07, 0.13),
                    velocity: (car.velocity * 0.96 + car.forward() * -3.0 + scatter * 0.8).into(),
                    age: 0.0,
                    life: self.random.range(0.05, 0.11),
                    alpha: 1.0,
                    seed: self.random.next(),
                    kind: Kind::Flame as u32 as f32,
                });
            }
        }
        self.gear = car.gear;
    }

    pub fn mist<'a>(&mut self, cars: impl Iterator<Item = &'a Car>, eye: Vec3, water: f32, particles: &mut Vec<Particle>, dt: f32) {
        if water < DAMP {
            return;
        }
        self.damp += dt * MIST_RATE;
        let bursts = self.damp.floor();
        self.damp -= bursts;
        for car in cars {
            let away = car.position.distance(eye);
            for wheel in car.wheels.iter().skip(2).filter(|wheel| wheel.grounded) {
                let wash = Wash { contact: wheel.contact, forward: car.forward(), velocity: car.velocity };
                for part in 0..bursts as usize * wash.parts(away) {
                    if particles.len() >= MISTY {
                        return;
                    }
                    let dice = std::array::from_fn(|_| self.random.next());
                    particles.push(wash.puff(water, part % JETS != 0, self.random.next() * dt, dice));
                }
            }
        }
    }

    fn throw(&mut self, car: &Car, contact: Vec3, kind: Kind, strength: f32) -> Particle {
        let scatter = self.scatter(0.1);
        let speed = car.velocity.length();
        let solid = matches!(kind, Kind::Stone | Kind::Turf);
        let (size, life, alpha, drag, lift) = match kind {
            Kind::Stone => (self.random.range(0.006, 0.022), self.random.range(0.5, 1.4), contact.y, 0.55, 0.10),
            Kind::Turf => (self.random.range(0.010, 0.040), self.random.range(0.5, 1.2), contact.y, 0.45, 0.09),
            Kind::Dust => (0.26, self.random.range(1.1, 2.8), strength * 0.44, 0.35, 0.02),
            _ => (0.22, self.random.range(0.9, 2.3), strength * 0.26, 0.35, 0.01),
        };
        let spread = if solid { 1.2 + speed * 0.05 } else { 1.0 };
        let up = Vec3::Y * scatter.y * (0.5 + speed * lift);
        Particle {
            pos: (contact + Vec3::Y * 0.10 + scatter * 0.10).into(),
            size,
            velocity: (car.velocity * drag + Vec3::new(scatter.x, 0.0, scatter.z) * spread + up).into(),
            age: 0.0,
            life,
            alpha,
            seed: self.random.next(),
            kind: kind as u32 as f32,
        }
    }
}
