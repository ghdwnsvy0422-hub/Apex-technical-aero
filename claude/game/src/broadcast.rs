use crate::track::Track;
use glam::Vec3;

const SPACING: f32 = 170.0;
const EARLY: f32 = 40.0;
const PLACES: [f32; 9] = [70.0, 45.0, 95.0, 20.0, 120.0, 145.0, 0.0, 170.0, -25.0];
const HEIGHTS: [f32; 4] = [1.9, 3.6, 6.0, 10.0];
const WHEEL: f32 = 0.25;
const BLADES: f32 = 0.12;
const RAIL: f32 = 1.2;
const STRIDE: f32 = 5.0;
const LOOKS: usize = 14;
const COMFORT: f32 = 7.0;
const ELBOW: f32 = 0.9;
const CROWDED: f32 = 6.0;
const LIFT: Vec3 = Vec3::new(0.0, 0.35, 0.0);

pub fn segment(track: &Track, s: f32) -> usize {
    ((s.rem_euclid(track.length) + EARLY) / SPACING) as usize
}

pub fn sees(track: &Track, eye: Vec3, target: Vec3) -> bool {
    let steps = (eye.distance(target) / STRIDE).ceil() as usize;
    (1..steps).all(|step| {
        let point = eye.lerp(target, step as f32 / steps as f32);
        let (ground, _, _, at) = track.ground(point.x, point.z, None);
        let beyond = at.d.abs() > track.at(at.s).barrier[(at.d > 0.0) as usize];
        point.y > ground + BLADES && !(beyond && (track.street || point.y < ground + RAIL))
    })
}

pub fn post(track: &Track, segment: usize) -> Vec3 {
    let start = segment as f32 * SPACING - EARLY;
    let cars: Vec<Vec3> = (0..LOOKS)
        .map(|k| {
            let sample = track.at(start + SPACING * (k as f32 + 0.5) / LOOKS as f32);
            sample.pos + sample.right * sample.line + Vec3::Y * WHEEL
        })
        .collect();
    let mut best = (f32::MAX, Vec3::ZERO);
    for (rank, place) in PLACES.into_iter().enumerate() {
        let sample = track.at(start + place);
        let outside = (sample.curvature <= 0.0) as usize;
        for side in [outside, 1 - outside] {
            let sign = if side == 0 { -1.0 } else { 1.0 };
            let d = sign * (sample.barrier[side] - 1.0).min(14.0);
            let (floor, _) = track.profile(&sample, d);
            let spot = (sample.pos + sample.right * d).with_y(floor);
            for height in HEIGHTS {
                let eye = spot + Vec3::Y * height;
                let near = cars.iter().map(|car| car.distance(eye)).fold(f32::MAX, f32::min);
                let base = (COMFORT - near).max(0.0) + rank as f32 * 0.3 + (side != outside) as u8 as f32 * 0.5 + (height - HEIGHTS[0]) * 0.25;
                if base >= best.0 {
                    continue;
                }
                let screens = track.screens.get();
                let crowded = screens.is_some_and(|screens| screens.crowd(eye, ELBOW)) as u8 as f32 * CROWDED;
                let hidden = cars.iter().filter(|car| !sees(track, eye, **car) || screens.is_some_and(|screens| screens.hide(eye, **car + LIFT))).count() as f32;
                let cost = base + crowded + hidden * 3.0;
                if cost < best.0 {
                    best = (cost, eye);
                }
            }
        }
    }
    best.1
}
