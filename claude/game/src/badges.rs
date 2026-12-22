use crate::track::smoothstep;
use glam::Vec2;

pub const NAMES: [&str; 7] = ["star", "rings", "hp", "wings", "swoosh", "shield", "crest"];
const SPLIT: usize = 4;
const RING_GAP: f32 = 1.5;

pub struct Badge {
    half_width: f32,
    covers: fn(Vec2) -> bool,
}

pub fn find(name: &str) -> Option<Badge> {
    let (half_width, covers): (f32, fn(Vec2) -> bool) = match name {
        "star" => (1.0, star),
        "rings" => (RING_GAP * 1.5 + 1.0, rings),
        "hp" => (1.0, hp),
        "wings" => (3.2, wings),
        "swoosh" => (1.7, swoosh),
        "shield" => (0.78, shield),
        "crest" => (1.25, crest),
        _ => return None,
    };
    Some(Badge { half_width, covers })
}

pub fn draw(badge: Badge, size: usize) -> (usize, Vec<u8>) {
    let half = size as f32 * 0.5;
    let width = (badge.half_width * size as f32).ceil() as usize;
    let share = 255.0 / (SPLIT * SPLIT) as f32;
    let pixels = (0..width * size)
        .map(|k| {
            let corner = Vec2::new((k % width) as f32, (k / width) as f32);
            let hits = (0..SPLIT * SPLIT)
                .filter(|i| {
                    let inner = (Vec2::new((i % SPLIT) as f32, (i / SPLIT) as f32) + 0.5) / SPLIT as f32;
                    let at = (corner + inner - Vec2::new(width as f32 * 0.5, half)) / half;
                    (badge.covers)(Vec2::new(at.x, -at.y))
                })
                .count();
            (hits as f32 * share) as u8
        })
        .collect();
    (width, pixels)
}

fn ring(at: Vec2, outer: f32, thick: f32) -> bool {
    (outer - thick..outer).contains(&at.length())
}

fn star(at: Vec2) -> bool {
    let arm = |degrees: f32| {
        let along = Vec2::from_angle(degrees.to_radians());
        let (reach, aside) = (at.dot(along), at.perp_dot(along).abs());
        reach > -0.05 && reach < 0.92 && aside < 0.17 * (1.0 - reach / 0.95)
    };
    ring(at, 1.0, 0.09) || [90.0, 210.0, 330.0].into_iter().any(arm)
}

fn rings(at: Vec2) -> bool {
    (0..4).any(|k| ring(at - Vec2::new((k as f32 - 1.5) * RING_GAP, 0.0), 1.0, 0.17))
}

fn hp(at: Vec2) -> bool {
    let lean = Vec2::new(at.x - at.y * 0.34, at.y);
    let bar = |x: f32, low: f32, high: f32| (lean.x - x).abs() < 0.085 && (low..high).contains(&lean.y);
    let beam = |left: f32, right: f32, y: f32| (left..right).contains(&lean.x) && (lean.y - y).abs() < 0.085;
    let h = bar(-0.46, -0.45, 1.0) || beam(-0.46, -0.14, 0.33) || bar(-0.10, -0.45, 0.33);
    let p = bar(0.16, -1.0, 0.415) || beam(0.16, 0.50, 0.33) || beam(0.16, 0.50, -0.365) || bar(0.52, -0.38, 0.35);
    at.length() < 1.0 && !h && !p
}

fn wings(at: Vec2) -> bool {
    let x = at.x.abs();
    let plate = x < 0.95 && at.y.abs() < 0.30;
    let writing = x < 0.80 && at.y.abs() < 0.15;
    let feather = |k: usize| {
        let k = k as f32;
        let middle = 0.42 - k * 0.24 + 0.05 * (x - 1.0) + 0.10 * (x - 1.0).max(0.0).powi(2) * (1.0 - k * 0.2);
        let reach = 3.15 - k * 0.48;
        x > 1.0 && x < reach && (at.y - middle).abs() < 0.085 * (1.0 - smoothstep(reach - 0.5, reach, x) * 0.8)
    };
    plate && !writing || (0..5).any(feather)
}

fn swoosh(at: Vec2) -> bool {
    let outside = (at - Vec2::new(0.10, -0.55)) / Vec2::new(1.58, 1.45);
    let inside = (at - Vec2::new(-0.38, -0.95)) / Vec2::new(1.62, 1.35);
    outside.length() < 1.0 && inside.length() > 1.0 && at.y > -0.95
}

fn shield(at: Vec2) -> bool {
    let wide = 0.76 * if at.y > 0.0 { 1.0 } else { (1.0 - (-at.y).powf(2.4)).max(0.0) };
    at.y < 0.96 && at.x.abs() < wide && !(0.62..0.70).contains(&at.y)
}

fn crest(at: Vec2) -> bool {
    let wide = |y: f32| 1.20 * (1.0 - ((0.75 - y) / 1.75).max(0.0).powf(2.2)).max(0.0);
    let inside = at.y < 0.85 && at.x.abs() < wide(at.y);
    let gap = |v: f32| v.abs() < 0.045;
    inside && !gap(at.x) && !gap(at.y - 0.02) && !gap(at.x.abs() - 0.60)
}
