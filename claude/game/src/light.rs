use crate::assets::SKY_TURN_TARGET;
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::LazyLock;

const CELL: f32 = 12.0;
const PER_CELL: usize = 7;
const STRIDE: usize = PER_CELL + 1;
const SOFTNESS: f32 = 22.0;
const FAINTEST: f32 = 0.002;

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Time {
    pub name: String,
    pub sky: String,
    pub scale: f32,
    pub tint: [f32; 3],
    pub balance: f32,
    pub ceiling: f32,
    pub disc: f32,
    pub exposure: f32,
    pub lamps: f32,
    pub shimmer: f32,
    pub haze: f32,
    pub contrast: f32,
    pub saturation: f32,
    #[serde(default)]
    pub glow: Option<[f32; 3]>,
    #[serde(default)]
    pub hidden: bool,
    #[serde(skip)]
    pub place: String,
    #[serde(skip)]
    pub air: Option<Air>,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Air {
    pub height: f32,
    pub towards: f32,
    pub evening: f32,
    pub haze: f32,
    pub veil: f32,
    pub lit: bool,
}

impl Air {
    pub fn at(circuit: &str) -> Option<Air> {
        airs().get(circuit).copied()
    }
}

fn airs() -> &'static HashMap<String, Air> {
    static KNOWN: LazyLock<HashMap<String, Air>> = LazyLock::new(|| serde_json::from_str(include_str!("../data/airs.json")).expect("data/airs.json"));
    &KNOWN
}

pub fn times() -> Vec<Time> {
    serde_json::from_str(include_str!("../data/times.json")).expect("data/times.json")
}

pub fn hours() -> Vec<Time> {
    times().into_iter().filter(|time| !time.hidden).collect()
}

impl Time {
    pub fn named(name: &str) -> Result<Time, String> {
        let all = times();
        let known = all.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", ");
        all.into_iter().find(|t| t.name == name).ok_or_else(|| format!("unknown time {name}; choose one of {known}"))
    }

    pub fn over(&self, circuit: &str) -> Time {
        let plain = Time::named(&self.name).unwrap_or_else(|_| self.clone());
        let air = Air::at(circuit);
        Time { haze: plain.haze * air.map_or(1.0, |air| air.haze), place: circuit.into(), air, ..plain }
    }

    pub fn sun(&self) -> (Option<f32>, f32) {
        match self.air {
            Some(air) if self.name == "sunset" => (None, air.evening.to_radians()),
            Some(air) if self.name == "day" => (Some(air.height.to_radians()), air.towards.to_radians()),
            Some(air) => (None, air.towards.to_radians()),
            None => (None, SKY_TURN_TARGET),
        }
    }

    pub fn under(name: &str, dry: bool) -> &str {
        if dry || name == "night" { name } else { "cloudy" }
    }

    pub fn next(&self) -> Time {
        let all = hours();
        let at = all.iter().position(|t| t.name == self.name).unwrap_or(0);
        all[(at + 1) % all.len()].clone()
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Lamp {
    pub pos: [f32; 3],
    pub reach: f32,
    pub aim: [f32; 3],
    pub spare: f32,
    pub colour: [f32; 3],
    pub more: f32,
}

impl Lamp {
    pub fn new(pos: Vec3, target: Vec3, reach: f32, colour: Vec3, brightness: f32) -> Lamp {
        let aim = (target - pos).normalize();
        let mut lamp = Lamp { pos: pos.into(), reach, aim: aim.into(), spare: 0.0, colour: [1.0; 3], more: 0.0 };
        let raw = lamp.light(target, Vec3::Y).x.max(1e-3);
        lamp.colour = (colour * brightness / raw).into();
        lamp
    }

    pub fn narrow(mut self) -> Lamp {
        self.more = 1.0;
        self
    }

    pub fn always(mut self) -> Lamp {
        self.spare = 1.0;
        self
    }

    pub fn light(&self, p: Vec3, normal: Vec3) -> Vec3 {
        let to = Vec3::from(self.pos) - p;
        let distance = to.length();
        let toward = to / distance.max(1e-3);
        let mix = crate::track::mix;
        let beam = crate::track::smoothstep(mix(-0.05, 0.56, self.more), mix(0.80, 0.985, self.more), -toward.dot(Vec3::from(self.aim)));
        let window = (1.0 - (distance / self.reach).powi(4)).max(0.0);
        let fall = window * window / (1.0 + (distance / SOFTNESS).powi(2));
        Vec3::from(self.colour) * beam * fall * normal.dot(toward).max(0.0)
    }
}

pub struct LampGrid {
    pub origin: Vec2,
    pub size: [usize; 2],
    pub cells: Vec<u32>,
}

impl LampGrid {
    pub fn new(lamps: &[Lamp]) -> LampGrid {
        let flat = |lamp: &Lamp| Vec2::new(lamp.pos[0], lamp.pos[2]);
        let (mut low, mut high) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for lamp in lamps {
            low = low.min(flat(lamp) - lamp.reach);
            high = high.max(flat(lamp) + lamp.reach);
        }
        if lamps.is_empty() {
            (low, high) = (Vec2::ZERO, Vec2::ONE);
        }
        let size = ((high - low) / CELL).ceil().as_uvec2().max(glam::UVec2::ONE);
        let size = [size.x as usize, size.y as usize];
        let mut found: Vec<Vec<(f32, u32)>> = vec![Vec::new(); size[0] * size[1]];
        for (index, lamp) in lamps.iter().enumerate() {
            let from = ((flat(lamp) - lamp.reach - low) / CELL).floor().max(Vec2::ZERO).as_uvec2();
            let to = ((flat(lamp) + lamp.reach - low) / CELL).floor().as_uvec2();
            for z in from.y as usize..=(to.y as usize).min(size[1] - 1) {
                for x in from.x as usize..=(to.x as usize).min(size[0] - 1) {
                    let centre = low + Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * CELL;
                    let light = |across: f32, along: f32| {
                        let p = Vec3::new(centre.x + across * CELL * 0.5, lamp.pos[1] - 14.0, centre.y + along * CELL * 0.5);
                        lamp.light(p, (Vec3::from(lamp.pos) - p).normalize()).max_element()
                    };
                    let strength = [(0.0, 0.0), (-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(x, z)| light(x, z)).iter().sum::<f32>() / 5.0;
                    if strength > FAINTEST {
                        found[z * size[0] + x].push((strength, index as u32));
                    }
                }
            }
        }
        let mut cells = vec![0; found.len() * STRIDE];
        for (cell, list) in cells.chunks_mut(STRIDE).zip(&mut found) {
            list.sort_by(|a, b| b.0.total_cmp(&a.0));
            list.truncate(PER_CELL);
            cell[0] = list.len() as u32;
            for (slot, (_, index)) in cell[1..].iter_mut().zip(list.iter()) {
                *slot = *index;
            }
        }
        LampGrid { origin: low, size, cells }
    }

    pub fn near(&self, p: Vec3) -> &[u32] {
        let at = (Vec2::new(p.x, p.z) - self.origin) / CELL;
        if at.min_element() < 0.0 || at.x >= self.size[0] as f32 || at.y >= self.size[1] as f32 {
            return &[];
        }
        let start = (at.y as usize * self.size[0] + at.x as usize) * STRIDE;
        &self.cells[start + 1..start + 1 + self.cells[start] as usize]
    }

    pub fn packed(&self) -> Vec<u32> {
        let head = [self.origin.x.to_bits(), self.origin.y.to_bits(), self.size[0] as u32, self.size[1] as u32];
        head.into_iter().chain(self.cells.iter().copied()).collect()
    }
}

pub fn jitter(frame: usize) -> Vec2 {
    let radical = |base: usize| {
        let (mut index, mut share, mut value) = (frame % 8 + 1, 1.0, 0.0);
        while index > 0 {
            share /= base as f32;
            value += share * (index % base) as f32;
            index /= base;
        }
        value - 0.5
    };
    Vec2::new(radical(2), radical(3))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effects(u32);

impl Default for Effects {
    fn default() -> Effects {
        Effects((1 << Effects::NAMES.len()) - 1)
    }
}

impl Effects {
    pub const NAMES: [&'static str; 8] = ["smooth", "bounce", "blur", "bloom", "lens", "grain", "focus", "adapt"];

    pub fn without(names: &str) -> Result<Effects, String> {
        let mut effects = Effects::default();
        for name in names.split(',').filter(|name| !name.is_empty()) {
            let known = Effects::NAMES.iter().position(|n| *n == name);
            let at = known.ok_or_else(|| format!("unknown effect {name}; choose from {}", Effects::NAMES.join(", ")))?;
            effects.0 &= !(1 << at);
        }
        Ok(effects)
    }

    pub fn bits(self) -> u32 {
        self.0
    }

    pub fn has(self, name: &str) -> bool {
        Effects::NAMES.iter().position(|n| *n == name).is_some_and(|at| self.0 >> at & 1 == 1)
    }
}
