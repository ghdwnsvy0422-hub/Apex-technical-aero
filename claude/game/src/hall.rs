use crate::game::orbit;
use crate::light::Lamp;
use crate::mesh::{material as m, Frame, Mesh};
use crate::pages::framing;
use crate::props::{part, tyre_stack};
use crate::render::{Camera, CarView};
use crate::sim::WHEEL_RADIUS;
use crate::track::Track;
use crate::world::Chunk;
use glam::{Mat4, Vec2, Vec3};
use std::f32::consts::TAU;

pub const HALF: Vec3 = Vec3::new(11.0, 4.7, 10.0);
pub const OWN_TEAM: f32 = 90.0;
const LEVEL: f32 = -400.0;
pub const ROOF: f32 = -250.0;
const APART: f32 = 260.0;
const MIDDLE: f32 = 128.0;
const SWING: f32 = 34.0;
const SWING_SECONDS: f32 = 80.0;
const NEAREST_WALL: f32 = 0.6;

pub fn frame(track: &Track) -> Frame {
    let corner = track.samples.iter().fold(Vec3::MAX, |low, sample| low.min(sample.pos));
    Frame { origin: Vec3::new(corner.x - APART, LEVEL, corner.z), right: Vec3::X, back: Vec3::Z }
}

fn pose(track: &Track) -> Mat4 {
    let Frame { origin, right, back } = frame(track);
    Mat4::from_cols(right.extend(0.0), Vec3::Y.extend(0.0), back.extend(0.0), origin.extend(1.0))
}

pub fn park(track: &Track, car: &CarView) -> CarView {
    let turn = pose(track) * Mat4::from_scale_rotation_translation(Vec3::ONE, car.body.to_scale_rotation_translation().1, car.body.w_axis.truncate()).inverse();
    let mut parked = car.clone();
    parked.body = turn * car.body;
    parked.wheels = car.wheels.map(|wheel| turn * wheel);
    let floor = parked.wheels.iter().map(|wheel| wheel.w_axis.y).sum::<f32>() / 4.0 - WHEEL_RADIUS;
    let settle = Mat4::from_translation(Vec3::Y * (LEVEL - floor));
    parked.body = settle * parked.body;
    parked.wheels = parked.wheels.map(|wheel| settle * wheel);
    parked
}

pub fn camera(track: &Track, size: Vec2, seconds: f32) -> Camera {
    let yaw = MIDDLE + SWING * (seconds * TAU / SWING_SECONDS).sin();
    let (distance, fov) = (8.9, 40.0f32);
    let focus = framing(size, yaw, distance, fov) + Vec3::Y * 0.95;
    let mut camera = orbit(pose(track), yaw, 7.0, distance, focus, fov);
    let Frame { origin, right, back } = frame(track);
    let away = camera.eye - origin;
    let reach = HALF - NEAREST_WALL;
    let place = Vec3::new(away.dot(right), away.y, away.dot(back)).clamp(Vec3::new(-reach.x, 0.5, -reach.z), reach);
    camera.eye = origin + right * place.x + Vec3::Y * place.y + back * place.z;
    camera
}

fn sign(mesh: &mut Mesh, frame: Frame, corners: [Vec3; 4], u: [f32; 2]) {
    let v = OWN_TEAM;
    mesh.quad(corners.map(|c| frame.at(c)), [Vec2::new(u[0], v), Vec2::new(u[1], v), Vec2::new(u[1], v + 0.999), Vec2::new(u[0], v + 0.999)], m::TEAM);
}

pub fn build(track: &Track) -> (Chunk<crate::mesh::Vertex>, Vec<Lamp>) {
    let frame = frame(track);
    let b = Vec3::new;
    let Vec3 { x: w, y: h, z: l } = HALF;
    let mut mesh = Mesh::default();
    let mesh_ref = &mut mesh;
    let walls = [
        [b(-w, 0.0, l), b(w, 0.0, l)],
        [b(w, 0.0, -l), b(-w, 0.0, -l)],
        [b(w, 0.0, l), b(w, 0.0, -l)],
        [b(-w, 0.0, -l), b(-w, 0.0, l)],
    ]
    .map(|[from, to]| [to, from]);
    let strip = |[from, to]: [Vec3; 2], low: f32, high: f32, proud: f32| {
        let inward = -(b(from.x + to.x, 0.0, from.z + to.z) * 0.5).normalize() * proud;
        [from + inward + Vec3::Y * low, to + inward + Vec3::Y * low, to + inward + Vec3::Y * high, from + inward + Vec3::Y * high]
    };
    mesh_ref.panel([b(-w, 0.0, l), b(w, 0.0, l), b(w, 0.0, -l), b(-w, 0.0, -l)].map(|c| frame.at(c)), m::FLOOR);
    mesh_ref.panel([b(-w, h, -l), b(w, h, -l), b(w, h, l), b(-w, h, l)].map(|c| frame.at(c)), m::DARK);
    for wall in walls {
        mesh_ref.panel(strip(wall, 0.0, h, 0.0).map(|c| frame.at(c)), m::WHITE);
        mesh_ref.panel(strip(wall, 0.0, 0.14, 0.03).map(|c| frame.at(c)), m::DARK);
        sign(mesh_ref, frame, strip(wall, 0.14, 1.05, 0.02), [2.0, 3.0]);
        mesh_ref.panel(strip(wall, 1.05, 1.09, 0.03).map(|c| frame.at(c)), m::STEEL);
        mesh_ref.panel(strip(wall, h - 0.5, h - 0.42, 0.05).map(|c| frame.at(c)), m::TUBE);
    }
    for [from, to] in walls {
        let along = (to - from).normalize();
        let middle = (from + to) * 0.5;
        let reach = if along.x.abs() > 0.5 { 5.6 } else { 5.0 };
        sign(mesh_ref, frame, strip([middle - along * reach, middle + along * reach], 2.15, 3.55, 0.06), [0.0, 1.0]);
    }
    for row in 0..4 {
        let z = -6.6 + row as f32 * 4.4;
        for x in [-6.4, 0.0, 6.4] {
            mesh_ref.block(frame, b(x - 2.4, h - 0.22, z - 0.13), b(x + 2.4, h - 0.12, z + 0.13), m::TUBE);
        }
    }
    for x in [-3.2, 3.2] {
        mesh_ref.block(frame, b(x - 0.05, h - 0.42, -l), b(x + 0.05, h - 0.24, l), m::STEEL);
    }
    for (x, face) in [(-w, 1.0), (w, -1.0)] {
        for k in 0..5 {
            let z = -6.4 + k as f32 * 1.9;
            let (x0, x1) = (x.min(x + face * 0.75), x.max(x + face * 0.75));
            mesh_ref.block(frame, b(x0, 0.05, z), b(x1, 1.0, z + 1.8), m::DARK);
            mesh_ref.block(frame, b(x0, 1.0, z - 0.02), b(x1, 1.04, z + 1.82), m::STEEL);
            for level in 0..4 {
                let y = 0.16 + level as f32 * 0.21;
                let front = x + face * 0.755;
                mesh_ref.block(frame, b(front.min(front + face * 0.012), y, z + 0.08), b(front.max(front + face * 0.012), y + 0.17, z + 1.72), m::CLADDING);
                mesh_ref.block(frame, b(front.min(front + face * 0.035), y + 0.13, z + 0.3), b(front.max(front + face * 0.035), y + 0.145, z + 1.5), m::STEEL);
            }
        }
        for k in 0..3 {
            let z = -5.9 + k as f32 * 2.5;
            let near = x + face * 0.10;
            mesh_ref.block(frame, b(near.min(x + face * 0.02), 1.32, z), b(near.max(x + face * 0.02), 2.04, z + 1.3), m::DARK);
            let (a, c) = if face > 0.0 { (z + 1.26, z + 0.04) } else { (z + 0.04, z + 1.26) };
            mesh_ref.panel([b(near + face * 0.004, 1.36, a), b(near + face * 0.004, 1.36, c), b(near + face * 0.004, 2.0, c), b(near + face * 0.004, 2.0, a)].map(|p| frame.at(p)), m::SCREEN);
        }
        for k in 0..6 {
            let at = b(x + face * (0.6 + (k / 3) as f32 * 0.86), 0.02, 5.6 + (k % 3) as f32 * 0.86);
            tyre_stack(mesh_ref, frame, at, 4 - k % 2, (k % 3) as f32);
        }
    }
    for (x0, x1, z0, z1) in [(-2.1, 2.1, -3.55, -3.49), (-2.1, 2.1, 3.19, 3.25), (-2.1, -2.04, -3.55, 3.25), (2.04, 2.1, -3.55, 3.25)] {
        mesh_ref.panel([b(x0, 0.004, z1), b(x1, 0.004, z1), b(x1, 0.004, z0), b(x0, 0.004, z0)].map(|c| frame.at(c)), m::RED);
    }
    let lamps = [(-6.4, -4.6), (6.4, -4.6), (0.0, 0.0), (-6.4, 4.6), (6.4, 4.6), (0.0, -7.6)]
        .into_iter()
        .map(|(x, z)| {
            let target = b(x * 0.25, 0.0, z * 0.25);
            Lamp::new(frame.at(b(x, h - 0.3, z)), frame.at(target), 40.0, Vec3::new(1.0, 0.985, 0.96), 3.4).always()
        })
        .collect();
    (part(&mesh, f32::MAX, |_| true), lamps)
}
