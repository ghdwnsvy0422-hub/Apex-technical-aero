use crate::pits::Lane;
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
const AT_WORK: f32 = 12.0;
const PIT_SPACING: f32 = 90.0;
const AT_THE_BOX: [f32; 6] = [9.0, 11.5, -9.0, 7.0, 14.0, -12.0];
const DOWN_THE_LANE: [f32; 6] = [30.0, 15.0, 45.0, 0.0, -30.0, 60.0];
const PIT_ACROSS: [f32; 4] = [0.8, 1.6, 2.4, 0.2];
const PIT_HEIGHTS: [f32; 4] = [2.2, 3.0, 1.7, 4.2];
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

pub fn pit_shot(lane: &Lane, along: f32, stall: usize) -> i32 {
    let past = along - lane.stall(stall).0;
    if past.abs() < AT_WORK { 0 } else { past.signum() as i32 * (1 + ((past.abs() - AT_WORK) / PIT_SPACING) as i32) }
}

pub fn pit_post(track: &Track, lane: &Lane, shot: i32, stall: usize) -> Vec3 {
    let (work, d) = lane.stall(stall);
    let point = |along: f32, d: f32| {
        let sample = track.at(lane.at(along));
        let spot = sample.pos + sample.right * d;
        spot.with_y(track.ground(spot.x, spot.z, None).0)
    };
    let start = work + shot.signum() as f32 * (AT_WORK + (shot.abs() as f32 - 0.5) * PIT_SPACING);
    let cars: Vec<Vec3> = if shot == 0 {
        [-2.4, 0.0, 2.4].map(|along| point(work + along, d)).to_vec()
    } else {
        (0..LOOKS).map(|k| start + ((k as f32 + 0.5) / LOOKS as f32 - 0.5) * PIT_SPACING).map(|along| point(along, lane.path(along, 0.0, track.half_width, Some(stall)))).collect()
    };
    let clear = |eye: Vec3, car: Vec3| {
        let steps = (eye.distance(car) / 2.0).ceil() as usize;
        (1..steps).all(|step| {
            let point = eye.lerp(car, step as f32 / steps as f32);
            point.y > track.ground(point.x, point.z, None).0 + BLADES
        })
    };
    let mut best = (f32::MAX, Vec3::ZERO);
    for (rank, ahead) in (if shot == 0 { AT_THE_BOX } else { DOWN_THE_LANE }).into_iter().enumerate() {
        for (row, off) in PIT_ACROSS.into_iter().enumerate() {
            for height in PIT_HEIGHTS {
                let eye = point(start + ahead, lane.sign() * (lane.wall + off)) + Vec3::Y * height;
                let screens = track.screens.get();
                let crowded = screens.is_some_and(|screens| screens.crowd(eye, ELBOW)) as u8 as f32 * CROWDED;
                let hidden = cars.iter().filter(|car| !clear(eye, **car + Vec3::Y * WHEEL) || screens.is_some_and(|screens| screens.hide(eye, **car + Vec3::Y * WHEEL + LIFT))).count() as f32;
                let cost = crowded + hidden * 3.0 + rank as f32 * 0.3 + row as f32 * 0.2 + height * 0.1;
                if cost < best.0 {
                    best = (cost, eye);
                }
            }
        }
    }
    best.1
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
