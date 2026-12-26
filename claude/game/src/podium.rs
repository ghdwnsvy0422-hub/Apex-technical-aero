use crate::crew::{ground, Works};
use crate::gear::Kit;
use crate::hall;
use crate::limbs::{Foot, Hold, Motion, SPAN};
use crate::mesh::{material as m, Frame, Mesh, Particle};
use crate::opening::{Look, Shot, Still};
use crate::people::Person;
use crate::render::{Camera, CarView, Glass};
use crate::teams::Season;
use crate::track::{mix, smoothstep, Track};
use glam::{Mat4, Vec2, Vec3};
use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

pub const PODIUM: usize = 1902;
pub const CUPS: [usize; 2] = [1903, 1904];
pub const SECONDS: f32 = 13.0;
const CLOSE: f32 = 6.0;
const BESIDE: f32 = 12.0;
const CARS: f32 = 9.5;
const ACROSS: [f32; 3] = [0.0, -1.62, 1.62];
const HEIGHTS: [f32; 3] = [1.10, 0.82, 0.62];
const HALF: f32 = 0.76;
const PARKED: [Vec3; 3] = [Vec3::new(0.0, 0.0, 5.2), Vec3::new(-3.6, 0.0, 4.4), Vec3::new(3.6, 0.0, 4.4)];
const DIGITS: [&[[f32; 4]]; 3] = [
    &[[-0.05, 0.0, 0.05, 0.50], [-0.14, 0.40, -0.05, 0.48]],
    &[[-0.16, 0.42, 0.16, 0.50], [0.07, 0.21, 0.16, 0.50], [-0.16, 0.21, 0.16, 0.29], [-0.16, 0.0, -0.07, 0.29], [-0.16, 0.0, 0.16, 0.08]],
    &[[-0.16, 0.42, 0.16, 0.50], [0.07, 0.0, 0.16, 0.50], [-0.10, 0.21, 0.16, 0.29], [-0.16, 0.0, 0.16, 0.08]],
];
const BRANDS: [[f32; 2]; 5] = [[0.0, 3.0], [5.0, 1.0], [2.0, 6.0], [7.0, 4.0], [11.0, 10.0]];
const SHOWN: f32 = 0.60;
const HANDLE: usize = 22;
const SHOWERS: usize = 420;
const FALL: f32 = 5.5;
const SPARE: [usize; 3] = [11, 25, 14];

pub fn stand() -> Mesh {
    let mut mesh = Mesh::default();
    let frame = Frame { origin: Vec3::ZERO, right: Vec3::X, back: Vec3::Z };
    let kit = Kit { mesh: &mut mesh, frame, team: 0.0 };
    let block = |mesh: &mut Mesh, low: [f32; 3], high: [f32; 3], material: u32| mesh.block(frame, Vec3::from(low), Vec3::from(high), material);
    let mesh = kit.mesh;
    block(mesh, [-3.5, 0.0, -1.7], [3.5, 0.20, 1.15], m::DARK);
    block(mesh, [-3.5, 0.20, 1.10], [3.5, 0.225, 1.15], m::WHITE);
    for (k, (x, high)) in ACROSS.into_iter().zip(HEIGHTS).enumerate() {
        block(mesh, [x - HALF, 0.20, -0.62], [x + HALF, high - 0.04, 0.62], m::DARK);
        block(mesh, [x - HALF - 0.02, high - 0.04, -0.64], [x + HALF + 0.02, high, 0.64], m::STEEL);
        let foot = 0.20 + (high - 0.24 - 0.50 * (high - 0.30) / 0.72) * 0.5;
        let scale = (high - 0.30) / 0.72;
        for [left, low, right, top] in DIGITS[k] {
            block(mesh, [x + left * scale, foot + low * scale, 0.62], [x + right * scale, foot + top * scale, 0.635], m::WHITE);
        }
    }
    block(mesh, [-4.1, 0.0, -1.95], [4.1, 3.70, -1.75], m::DARK);
    for (low, high, material) in [(3.52, 3.60, m::WHITE), (3.30, 3.46, m::RED), (0.40, 0.44, m::WHITE)] {
        block(mesh, [-4.1, low, -1.75], [4.1, high, -1.735], material);
    }
    for (row, pair) in BRANDS.into_iter().enumerate() {
        let low = 0.52 + row as f32 * 0.56;
        for (k, brand) in pair.into_iter().enumerate() {
            let (left, right) = (-4.04 + k as f32 * 4.06, -0.02 + k as f32 * 4.06);
            let corners = [(left, low), (right, low), (right, low + 0.52), (left, low + 0.52)].map(|(x, y)| Vec3::new(x, y, -1.742));
            let (from, to) = (0.5 - SHOWN * 0.5, 0.5 + SHOWN * 0.5);
            mesh.quad(corners, [(from, 0.0), (to, 0.0), (to, 0.999), (from, 0.999)].map(|(u, v)| Vec2::new(u, brand + v)), m::BOARD);
        }
    }
    for x in [-4.25, 4.25] {
        block(mesh, [x - 0.12, 0.0, -2.0], [x + 0.12, 4.0, -1.7], m::STEEL);
    }
    std::mem::take(mesh)
}

fn chance(k: usize, salt: u32) -> f32 {
    let mut value = (k as u32).wrapping_mul(0x9e3779b9) ^ salt.wrapping_mul(0x85ebca6b);
    value = (value ^ value >> 15).wrapping_mul(0x2c1b3c6d);
    value = (value ^ value >> 12).wrapping_mul(0x297a2d39);
    ((value ^ value >> 15) >> 8) as f32 / (1 << 24) as f32
}

fn showers(at: Mat4, clock: f32) -> Vec<Particle> {
    (0..SHOWERS)
        .filter_map(|k| {
            let born = chance(k, 1) * FALL;
            let age = clock - born * 0.6;
            if age <= 0.0 {
                return None;
            }
            let age = age % FALL;
            let sway = (age * (2.0 + 2.0 * chance(k, 2)) + chance(k, 3) * TAU).sin() * 0.35;
            let place = Vec3::new(mix(-5.5, 5.5, chance(k, 4)) + sway, 5.6 - age * mix(0.9, 1.35, chance(k, 5)), mix(-1.2, 6.5, chance(k, 6)) + sway * 0.4);
            (place.y > 0.05).then(|| Particle { pos: at.transform_point3(place).into(), size: mix(0.018, 0.034, chance(k, 7)), velocity: [0.0, -1.0, 0.0], age, life: FALL, alpha: 1.0, seed: chance(k, 8), kind: 8.0 })
        })
        .collect()
}

pub fn cup(gold: bool) -> Mesh {
    let metal = m::TURNED;
    let mut mesh = Mesh::default();
    mesh.drum(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.05, 0.0), 0.062, 20, m::DARK);
    let profile = [(0.05, 0.050), (0.065, 0.030), (0.10, 0.014), (0.16, 0.013), (0.185, 0.024), (0.20, 0.046), (0.24, 0.074), (0.30, 0.092), (0.37, 0.098), (0.385, 0.104)];
    for pair in profile.windows(2) {
        turned(&mut mesh, pair[0], pair[1], metal, false);
    }
    turned(&mut mesh, (0.385, 0.104), (0.25, 0.066), metal, true);
    for side in [-1.0, 1.0] {
        let points: Vec<Vec3> = (0..=HANDLE).map(|k| handle(k as f32 / HANDLE as f32, side)).collect();
        points.windows(2).for_each(|pair| mesh.rod(pair[0], pair[1], 0.0085, 10, metal));
    }
    if gold {
        mesh.vertices.iter_mut().for_each(|vertex| vertex.uv[0] += 8.0);
    }
    mesh
}

fn handle(t: f32, side: f32) -> Vec3 {
    let turn = mix(0.62 * PI, -0.70 * PI, t);
    let from = Vec3::new(0.092, 0.345, 0.0);
    let round = Vec3::new(0.112 + 0.052 * turn.cos(), 0.295 + 0.066 * turn.sin(), 0.0);
    let shape = from.lerp(round, smoothstep(0.0, 0.12, t));
    shape.lerp(Vec3::new(0.055, 0.215, 0.0), smoothstep(0.86, 1.0, t)) * Vec3::new(side, 1.0, 1.0)
}

fn turned(mesh: &mut Mesh, (low, inner): (f32, f32), (high, outer): (f32, f32), metal: u32, hollow: bool) {
    let base = mesh.vertices.len() as u32;
    mesh.rod(Vec3::Y * low.min(high), Vec3::Y * low.max(high), 1.0, 28, metal);
    let (small, large) = if low < high { (inner, outer) } else { (outer, inner) };
    let slope = (small - large) / (high - low).abs();
    for vertex in &mut mesh.vertices[base as usize..] {
        let top = vertex.pos[1] > (low + high) * 0.5;
        let radius = if top { large } else { small };
        let out = Vec3::new(vertex.pos[0], 0.0, vertex.pos[2]).normalize();
        (vertex.pos[0], vertex.pos[2]) = (out.x * radius, out.z * radius);
        vertex.normal = (out.with_y(slope).normalize() * if hollow { -1.0 } else { 1.0 }).into();
    }
    if hollow {
        let first = mesh.indices.iter().rposition(|k| *k < base).map_or(0, |k| k + 1);
        mesh.indices[first..].chunks_mut(3).for_each(|corner| corner.swap(1, 2));
    }
}

fn joy(k: usize, stand: Mat4, clock: f32) -> (Motion, Mat4) {
    let beat = clock * 2.1 + k as f32 * 1.7;
    let lift = smoothstep(0.7 + 0.5 * k as f32, 1.9 + 0.5 * k as f32, clock);
    let sway = beat.sin() * 0.05 * lift;
    let pump = (beat * 1.9).sin() * 0.045 * lift;
    let base = if k == 0 {
        Vec3::new(sway, mix(1.00, 1.84, lift) + pump, mix(0.32, 0.17, lift))
    } else {
        Vec3::new(-0.25 + sway * 0.4, mix(1.02, 1.14, lift) + pump * 0.4, 0.31)
    };
    let world = |v: Vec3| stand.transform_point3(v);
    let way = |v: Vec3| stand.transform_vector3(v);
    let grip = |at: Vec3, along: Vec3, palm: Vec3| Some(Hold { at: world(at), along: way(along.normalize()), palm: way(palm.normalize()), share: 1.0 });
    let holding = |side: f32| grip(base + Vec3::new(side * 0.162, 0.29, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec3::new(-side, 0.0, 0.15));
    let free = grip(Vec3::new(0.34 + (beat * 2.3).sin() * 0.10 * lift, mix(1.02, 1.93, lift) + pump, mix(0.20, 0.14, lift)), Vec3::new(0.10, 1.0, 0.0), Vec3::Z);
    let hands = if k == 0 { [holding(1.0), holding(-1.0)] } else { [free, grip(base + Vec3::new(-0.02, 0.16, 0.0), Vec3::new(1.0, 0.25, 0.6), Vec3::Y)] };
    let feet = [1.0, -1.0].map(|side| Foot { at: world(Vec3::new(side * (SPAN + 0.02), 0.0, 0.0)), pitch: 0.0 });
    let look = Some(world(Vec3::new(sway * 8.0 + (clock * 0.7 + k as f32 * 2.0).sin() * 1.6, 1.5, 7.0)));
    let motion = Motion { clock: clock + k as f32 * 11.0, lean: -0.05 * lift, turn: sway * 0.8, sink: 0.012 * (1.0 - (beat * 1.9).cos()) * lift, feet, hands, look, ..Default::default() };
    (motion, stand * Mat4::from_translation(base) * Mat4::from_rotation_z(-sway * 0.8))
}

pub fn faces(first: &[CarView; 3]) -> [usize; 3] {
    static SEASON: LazyLock<Season> = LazyLock::new(|| Season::load().expect("data/teams.json"));
    let mut taken = Vec::new();
    first.each_ref().map(|car| {
        let own = SEASON.teams.get(car.team).and_then(|team| team.drivers.get(car.driver % 2)).map_or(SPARE[0], |driver| driver.face);
        let face = std::iter::once(own).chain(SPARE).find(|face| !taken.contains(face)).unwrap_or(own);
        taken.push(face);
        face
    })
}

pub fn view(clock: f32) -> usize {
    (clock >= CLOSE) as usize + (clock >= CARS) as usize
}

pub fn place(track: &Track) -> Mat4 {
    let side = track.lane.map_or(1.0, |lane| lane.sign());
    let line = track.length - 26.0;
    let s = track.pit.as_ref().map_or(line, |pit| {
        let wide = pit.garages as f32 * pit.bay_m;
        let along = (line - pit.building_at_m + track.length * 0.5).rem_euclid(track.length) - track.length * 0.5;
        (pit.building_at_m + along.clamp(BESIDE, (wide - BESIDE).max(BESIDE))).rem_euclid(track.length)
    });
    let edge = track.at(s).barrier[(side > 0.0) as usize].min(9.5);
    let road = ground(track, s, side * (edge - 2.4));
    road * Mat4::from_rotation_y(-side * PI * 0.5)
}

pub fn still(track: &Track, first: &[CarView; 3], clock: f32) -> Still {
    let at = place(track);
    let floor = |spot: Vec3| {
        let there = at.transform_point3(spot);
        let height = track.ground(there.x, there.z, None).0;
        Mat4::from_translation(Vec3::Y * (height - there.y)) * at * Mat4::from_translation(spot)
    };
    let cars = PARKED.iter().zip(first).enumerate().map(|(k, (spot, car))| {
        let turned = floor(*spot) * Mat4::from_rotation_y(PI + [0.0, -0.22, 0.22][k]);
        CarView { heat: 0.0, braking: 0.0, speed: 0.0, spin: 0.0, turn: 0.0, lights: 0.0, ghost: false, left: true, ..hall::place(turned, car) }
    });
    let faces = faces(first);
    let mut works = Works { props: vec![(PODIUM, at)], ..Default::default() };
    for (k, car) in first.iter().enumerate() {
        let stand = at * Mat4::from_translation(Vec3::new(ACROSS[k], HEIGHTS[k], 0.02));
        let ahead = at.transform_vector3(Vec3::Z);
        works.people.push(Person::driver(Frame { origin: stand.w_axis.truncate(), right: -ahead, back: Vec3::new(ahead.z, 0.0, -ahead.x) }, car.team, faces[k], k));
        let (motion, trophy) = joy(k, stand, clock);
        works.motions.push(motion);
        works.props.push((CUPS[(k > 0) as usize], trophy));
    }
    let (eye, target, wide) = if view(clock) == 0 {
        let t = smoothstep(0.0, CLOSE, clock);
        (Vec3::new(mix(-4.6, 2.2, t), mix(1.5, 2.3, t), mix(11.2, 9.6, t)), Vec3::new(0.0, 1.75, 0.0), mix(46.0, 40.0, t))
    } else if view(clock) == 1 {
        let t = (clock - CLOSE) / (CARS - CLOSE);
        (Vec3::new(mix(1.5, 0.5, t), 1.95, 3.1), Vec3::new(0.10, HEIGHTS[0] + 1.25, 0.0), mix(48.0, 45.0, t))
    } else {
        let t = smoothstep(CARS, SECONDS, clock);
        (Vec3::new(mix(7.4, 6.2, t), mix(0.9, 1.5, t), mix(8.2, 9.8, t)), Vec3::new(0.15, 1.45, 1.0), mix(50.0, 53.0, t))
    };
    let (eye, target) = (at.transform_point3(eye), at.transform_point3(target));
    let least = track.ground(eye.x, eye.z, None).0 + 0.5;
    let eye = eye.with_y(eye.y.max(least));
    let glass = Glass { flare: 1.0, distance: eye.distance(target), blur: 5.0, ..Default::default() };
    Still { shot: Shot::Grid, camera: Camera { eye, target, up: Vec3::Y, fov: f32::to_radians(wide) }, cars: cars.collect(), look: Look::default(), glass, fresh: false, place: None, title: 0.0, since: clock, swing: 0.0, indoors: false, works, particles: showers(at, clock), air: None }
}
