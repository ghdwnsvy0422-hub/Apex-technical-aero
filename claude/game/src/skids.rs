use crate::sim::Wheel;
use crate::track::Surface;
use bytemuck::{Pod, Zeroable};
use glam::Vec3;

pub const CAPACITY: usize = 16384;
const STEP: f32 = 0.24;
const LONGEST: f32 = 3.0;
const HALF_WIDTH: [f32; 4] = [0.135, 0.135, 0.175, 0.175];
const CLEANING: f32 = 45.0;

#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Print {
    Rubber,
    Turf,
    Furrow,
    Soil,
    Guide,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Mark {
    pub from: [f32; 3],
    pub kind: f32,
    pub to: [f32; 3],
    pub along: f32,
    pub sides: [[f32; 3]; 2],
    pub strengths: [f32; 2],
}

pub fn print(surface: Surface, sliding: f32, speed: f32, dirt: f32) -> Option<(Print, f32)> {
    let (kind, strength) = match surface {
        Surface::Gravel => (Print::Furrow, (speed / 6.0).min(1.0) * (0.65 + sliding * 0.05).min(1.0)),
        Surface::Grass => (Print::Turf, (speed / 6.0).min(1.0) * (0.22 + sliding * 0.075).min(1.0)),
        _ => {
            let rubber = ((sliding - 5.5) / 14.0).clamp(0.0, 1.0).powf(0.8) * 0.92;
            if rubber > dirt * 0.8 {
                (Print::Rubber, rubber)
            } else {
                (Print::Soil, dirt * 0.8)
            }
        }
    };
    (strength > 0.03).then_some((kind, strength))
}

#[derive(Clone, Copy)]
struct End {
    place: Vec3,
    side: Vec3,
    strength: f32,
    kind: Print,
    along: f32,
}

#[derive(Clone, Copy, Default)]
struct Tyre {
    end: Option<End>,
    dirt: f32,
    last: Option<Vec3>,
}

#[derive(Default)]
pub struct Skids {
    marks: Vec<Mark>,
    total: u64,
    tyres: Vec<[Tyre; 4]>,
}

impl Skids {
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    pub fn total(&self) -> u64 {
        self.total
    }

    pub fn record(&mut self, car: usize, wheels: &[Wheel; 4], right: Vec3, velocity: Vec3) {
        while self.tyres.len() <= car {
            self.tyres.push(Default::default());
        }
        for (k, wheel) in wheels.iter().enumerate() {
            let tyre = &mut self.tyres[car][k];
            let place = wheel.contact;
            let moved = tyre.last.map_or(0.0, |last| last.distance(place));
            if !wheel.grounded || moved > LONGEST {
                tyre.end = None;
                tyre.last = wheel.grounded.then_some(place);
                continue;
            }
            tyre.last = Some(place);
            tyre.dirt = match wheel.surface {
                Surface::Gravel | Surface::Grass => (tyre.dirt + moved * 0.12).min(1.0),
                _ if tyre.dirt < 0.03 => 0.0,
                _ => tyre.dirt * (-moved / CLEANING).exp(),
            };
            let Some((kind, strength)) = print(wheel.surface, wheel.sliding, velocity.length(), tyre.dirt) else {
                tyre.end = None;
                continue;
            };
            let travel = velocity.normalize_or_zero();
            let slip = right.dot(travel).abs();
            let across = right - travel * right.dot(travel);
            let half = HALF_WIDTH[k] * (1.0 + slip * 0.35);
            let side = across.normalize_or(right) * half;
            let fresh = End { place, side, strength, kind, along: 0.0 };
            let Some(end) = tyre.end.filter(|end| end.kind == kind) else {
                tyre.end = Some(End { strength: 0.0, ..fresh });
                continue;
            };
            let length = end.place.distance(place);
            if length < STEP {
                continue;
            }
            let along = end.along + length;
            let mark = Mark {
                from: end.place.into(),
                kind: kind as u32 as f32,
                to: place.into(),
                along: end.along,
                sides: [end.side.into(), side.into()],
                strengths: [end.strength, strength],
            };
            tyre.end = Some(End { along, ..fresh });
            if self.marks.len() < CAPACITY {
                self.marks.push(mark);
            } else {
                self.marks[(self.total % CAPACITY as u64) as usize] = mark;
            }
            self.total += 1;
        }
    }
}
