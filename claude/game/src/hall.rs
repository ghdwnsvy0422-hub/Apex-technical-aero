use crate::game::orbit;
use crate::gear::Kit;
use crate::light::Lamp;
use crate::mesh::{material as m, Frame, Mesh};
use crate::pages::framing;
use crate::people::{Head, Pose};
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

fn furnish(kit: &mut Kit) {
    let b = Vec3::new;
    let Vec3 { x: w, z: l, .. } = HALF;
    kit.light_ring(kit.frame, 3.75, 2.3, 3.9);
    kit.boom(kit.at(b(0.0, 0.0, 3.55), 0.0), 3.05, 2.5);
    for (k, z) in [-5.0, -1.7, 1.6].into_iter().enumerate() {
        kit.cabinet(kit.at(b(-w + 0.42, 0.0, z), std::f32::consts::PI), 3 - k % 2);
        kit.cabinet(kit.at(b(w - 0.42, 0.0, z), 0.0), 3 - k % 2);
    }
    for (k, x) in [-6.4, -4.4].into_iter().enumerate() {
        kit.tyre_trolley(kit.at(b(x, 0.0, 6.0 + 0.4 * k as f32), 1.75 + 0.2 * k as f32), k as f32);
    }
    kit.spare_nose(kit.at(b(-6.3, 0.0, 1.9), 3.5));
    kit.jack(kit.at(b(0.0, 0.0, 2.85), std::f32::consts::FRAC_PI_2));
    kit.fan(kit.at(b(-2.25, 0.0, 0.35), std::f32::consts::PI), b(-1.15, 0.46, 0.1));
    kit.desk(kit.at(b(1.2, 0.0, l - 1.3), -std::f32::consts::FRAC_PI_2), 4);
    kit.extinguisher(kit.at(b(-w + 0.35, 0.0, 3.6), 0.0));
    kit.extinguisher(kit.at(b(w - 0.35, 0.0, 3.6), 0.0));

    let seat = |k: f32| b(1.2 + 1.65 - k * 1.1, 0.52, l - 1.3 - 0.78);
    kit.person(seat(0.0), Vec2::Y, 0.12, Head::Headset, Pose::driving_desk());
    kit.person(seat(1.0), Vec2::Y, 0.55, Head::Headset, Pose::driving_desk());
    kit.person(seat(3.0), Vec2::Y, 0.31, Head::Headset, Pose::driving_desk());
    kit.person(b(-1.62, 0.0, -1.78), Vec2::new(1.0, 0.05), 0.62, Head::Helmet, Pose::crouching());
    kit.person(b(-1.72, 0.0, 1.62), Vec2::new(1.0, -0.1), 0.47, Head::Cap, Pose::crouching());
    kit.person(b(-3.15, 0.0, -0.55), Vec2::new(1.0, 0.15), 0.27, Head::Headset, Pose::standing(0.29));
    kit.person(b(-2.6, 0.0, 3.3), Vec2::new(0.75, -0.65), 0.68, Head::Headset, Pose::standing(0.79));
    kit.person(b(-9.55, 0.0, -1.1), Vec2::new(-1.0, 0.1), 0.18, Head::Cap, Pose::holding(1.08));
    kit.person(b(-5.2, 0.0, 4.6), Vec2::new(0.1, 1.0), 0.41, Head::Cap, Pose::holding(1.15));
    kit.wheel_gun(kit.at(b(-1.98, 0.42, -1.62), std::f32::consts::PI), Vec3::ZERO);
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
        for k in 0..3 {
            let z = -5.9 + k as f32 * 2.5;
            let near = x + face * 0.10;
            mesh_ref.block(frame, b(near.min(x + face * 0.02), 1.32, z), b(near.max(x + face * 0.02), 2.04, z + 1.3), m::DARK);
            let (a, c) = if face > 0.0 { (z + 1.26, z + 0.04) } else { (z + 0.04, z + 1.26) };
            mesh_ref.panel([b(near + face * 0.004, 1.36, a), b(near + face * 0.004, 1.36, c), b(near + face * 0.004, 2.0, c), b(near + face * 0.004, 2.0, a)].map(|p| frame.at(p)), m::SCREEN);
        }
        for k in 0..6 {
            let at = b(x + face * (0.6 + (k / 3) as f32 * 0.86), 0.02, 7.0 + (k % 3) as f32 * 0.86);
            tyre_stack(mesh_ref, frame, at, 4 - k % 2, (k % 3) as f32);
        }
    }
    furnish(&mut Kit { mesh: mesh_ref, frame, team: OWN_TEAM });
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
