use crate::track::Track;
use glam::{Vec2, Vec3, Vec4};

pub const PAIRS: usize = 32;
pub const POINTS: usize = PAIRS * 2;
pub const DOTS: usize = 24;
const MIDDLE: Vec2 = Vec2::new(0.42, 0.25);
const ROOM: Vec2 = Vec2::new(0.66, 0.38);

#[derive(Clone, Copy, Debug)]
pub struct Outline {
    pub points: [Vec4; PAIRS],
    centre: Vec2,
    scale: f32,
}

impl Outline {
    pub fn new(track: &Track) -> Outline {
        let count = track.samples.len();
        let places: Vec<Vec2> = (0..POINTS).map(|k| track.samples[k * count / POINTS].pos).map(|p| Vec2::new(p.x, -p.z)).collect();
        let low = places.iter().copied().reduce(Vec2::min).unwrap_or_default();
        let high = places.iter().copied().reduce(Vec2::max).unwrap_or_default();
        let mut outline = Outline { points: [Vec4::ZERO; PAIRS], centre: (low + high) * 0.5, scale: (ROOM / (high - low).max(Vec2::ONE)).min_element() };
        for (pair, two) in outline.points.iter_mut().zip(places.chunks_exact(2)) {
            let (a, b) = ((two[0] - outline.centre) * outline.scale + MIDDLE, (two[1] - outline.centre) * outline.scale + MIDDLE);
            *pair = Vec4::new(a.x, a.y, b.x, b.y);
        }
        outline
    }

    pub fn place(&self, p: Vec3) -> Vec2 {
        (Vec2::new(p.x, -p.z) - self.centre) * self.scale + MIDDLE
    }

    pub fn dots(&self, cars: impl Iterator<Item = (Vec3, usize)>) -> [Vec4; DOTS] {
        let mut dots = [Vec4::ZERO; DOTS];
        for (dot, (p, team)) in dots.iter_mut().zip(cars) {
            *dot = self.place(p).extend(team as f32).extend(1.0);
        }
        dots
    }
}
