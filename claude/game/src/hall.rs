use crate::game::orbit;
use crate::gear::Kit;
use crate::light::Lamp;
use crate::logos::Ground;
use crate::menu::Item;
use crate::mesh::{material as m, Frame, Mesh};
use crate::pages::framing;
use crate::people::{Head, Person, Pose};
use crate::props::part;
use crate::render::{Camera, CarView};
use crate::sim::{wheel_centre, WHEEL_RADIUS};
use crate::track::Track;
use crate::world::Chunk;
use glam::{Mat4, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const LOW: Vec3 = Vec3::new(-5.4, 0.0, -10.0);
pub const HIGH: Vec3 = Vec3::new(11.0, 4.7, 8.0);
const BAY: f32 = 2.3;
const PANELS: f32 = 3.25;
pub const OWN_TEAM: f32 = 90.0;
const LEVEL: f32 = -400.0;
pub const ROOF: f32 = -250.0;
const APART: f32 = 260.0;
const MIDDLE: f32 = 128.0;
const SWING: f32 = 34.0;
const SWING_SECONDS: f32 = 80.0;
const NEAREST_WALL: f32 = 0.6;
pub const STAND: Vec3 = Vec3::new(5.0, 0.0, 3.7);
const BARED: usize = 1;
const FLOOR: f32 = 0.086;
const EDGE: Vec2 = Vec2::new(0.70, -0.30);
const PULLED: Vec3 = Vec3::new(0.75, 0.0, 1.35);

pub fn frame(track: &Track) -> Frame {
    let corner = track.samples.iter().fold(Vec3::MAX, |low, sample| low.min(sample.pos));
    Frame { origin: Vec3::new(corner.x - APART, LEVEL, corner.z), right: Vec3::X, back: Vec3::Z }
}

fn pose(track: &Track) -> Mat4 {
    let Frame { origin, right, back } = frame(track);
    Mat4::from_cols(right.extend(0.0), Vec3::Y.extend(0.0), back.extend(0.0), origin.extend(1.0))
}

pub fn park(track: &Track, car: &CarView, look: Look) -> CarView {
    let mut parked = place(pose(track), car);
    let off = look.bare * look.bare * (3.0 - 2.0 * look.bare);
    let slide = pose(track).transform_vector3(Vec3::new(PULLED.x * (off * 2.0).min(1.0), 0.0, PULLED.z * (off * 2.0 - 1.0).max(0.0)));
    parked.wheels[BARED] = Mat4::from_translation(slide) * parked.wheels[BARED];
    parked
}

pub fn place(at: Mat4, car: &CarView) -> CarView {
    let turn = at * Mat4::from_scale_rotation_translation(Vec3::ONE, car.body.to_scale_rotation_translation().1, car.body.w_axis.truncate()).inverse();
    let mut parked = car.clone();
    parked.body = turn * car.body;
    parked.wheels = car.wheels.map(|wheel| turn * wheel);
    let floor = parked.wheels.iter().map(|wheel| wheel.w_axis.y).sum::<f32>() / 4.0 - WHEEL_RADIUS;
    let settle = Mat4::from_translation(Vec3::Y * (at.w_axis.y - floor));
    parked.body = settle * parked.body;
    parked.wheels = parked.wheels.map(|wheel| settle * wheel);
    parked
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    yaw: f32,
    pitch: f32,
    distance: f32,
    height: f32,
    along: f32,
    aside: f32,
    bare: f32,
    swing: f32,
}

impl Default for Look {
    fn default() -> Look {
        Look { yaw: MIDDLE, pitch: 7.0, distance: 8.9, height: 0.95, along: 0.0, aside: 0.0, bare: 0.0, swing: SWING }
    }
}

impl Look {
    pub fn at(item: Option<Item>) -> Look {
        let near = |yaw, pitch, distance, height, along| Look { yaw, pitch, distance, height, along, aside: 0.0, bare: 0.0, swing: 7.0 };
        match item {
            Some(Item::Aero | Item::Wing) => near(50.0, 14.0, 2.9, 0.88, 2.0),
            Some(Item::Gearbox | Item::Ratio) => Look { aside: STAND.x, ..near(64.0, 15.0, 2.9, 0.74, STAND.z + 0.50) },
            Some(Item::Suspension | Item::Balance | Item::Pressure) => Look { bare: 1.0, ..near(146.0, 21.0, 2.9, 0.33, -1.80) },
            Some(Item::Height) => Look { swing: 3.0, ..near(104.0, 2.0, 2.7, 0.14, -0.42) },
            Some(Item::Energy) => Look { aside: STAND.x, ..near(110.0, 17.0, 3.1, 0.78, STAND.z - 0.35) },
            _ => Look::default(),
        }
    }

    pub fn towards(self, goal: Look, share: f32) -> Look {
        let go = |from: f32, to: f32| from + (to - from) * share;
        Look { yaw: go(self.yaw, goal.yaw), pitch: go(self.pitch, goal.pitch), distance: go(self.distance, goal.distance), height: go(self.height, goal.height), along: go(self.along, goal.along), aside: go(self.aside, goal.aside), bare: go(self.bare, goal.bare), swing: go(self.swing, goal.swing) }
    }
}

pub fn camera(track: &Track, size: Vec2, seconds: f32, look: Look) -> Camera {
    let yaw = look.yaw + look.swing * (seconds * TAU / SWING_SECONDS).sin();
    let fov = 40.0f32;
    let focus = framing(size, yaw, look.distance, fov) + Vec3::new(look.aside, look.height, look.along);
    let mut camera = orbit(pose(track), yaw, look.pitch, look.distance, focus, fov);
    let Frame { origin, right, back } = frame(track);
    let away = camera.eye - origin;
    let place = Vec3::new(away.dot(right), away.y, away.dot(back)).clamp(LOW + NEAREST_WALL, HIGH - NEAREST_WALL);
    camera.eye = origin + right * place.x + Vec3::Y * place.y + back * place.z;
    camera
}

pub fn gap(camera: &Camera, car: &CarView, size: Vec2) -> ([Vec2; 2], f32) {
    let ground = car.wheels.iter().map(|wheel| wheel.w_axis.y).sum::<f32>() / 4.0 - WHEEL_RADIUS;
    let edge = [-1.0, 1.0].map(|side| car.body.transform_point3(Vec3::new(side * EDGE.x, FLOOR, EDGE.y)));
    let near = if edge[0].distance(camera.eye) < edge[1].distance(camera.eye) { edge[0] } else { edge[1] };
    let view = Mat4::perspective_infinite_reverse_rh(camera.fov, size.x / size.y, 0.1) * Mat4::look_at_rh(camera.eye, camera.target, camera.up);
    let ends = [near.y, ground].map(|y| {
        let seen = view.project_point3(near.with_y(y));
        Vec2::new(0.5 + seen.x * 0.5, 0.5 - seen.y * 0.5) * size
    });
    (ends, near.y - ground)
}

fn furnish(kit: &mut Kit) {
    let b = Vec3::new;
    let (left, back, right) = (LOW.x, HIGH.z, HIGH.x);
    for k in 0..7 {
        let z = back - 0.62 - BAY * (k as f32 + 0.5);
        for (x, turn) in [(left, PI), (right, 0.0)] {
            let frame = kit.at(b(x, 0.0, z), turn);
            if k < 6 {
                kit.tool_bay(frame, BAY, k + 1);
            }
            kit.wall_panel(frame, BAY, 1.985, PANELS, if k % 2 == 0 { 0.74 } else { 0.0 });
        }
    }
    for x in [left + 0.2, right - 0.2] {
        kit.truss(kit.at(b(x, PANELS + 0.12, (LOW.z + HIGH.z) * 0.5), 0.0), HIGH.z - LOW.z - 0.2);
    }
    let across = (right - left) / 6.0;
    for k in 0..6 {
        let frame = kit.at(b(left + across * (k as f32 + 0.5), 0.0, back), FRAC_PI_2);
        kit.wall_panel(frame, across, if k == 4 { 2.2 } else { 0.0 }, PANELS, if k == 4 { 0.0 } else { 0.42 * (k % 5 == 0) as u32 as f32 });
    }
    kit.pod(kit.at(b(0.0, 0.0, -0.3), 0.0), 3.02, 1.9, 3.3, true);
    kit.boom(kit.at(b(0.0, 0.0, 3.35), 0.0), 2.86, 1.7);
    kit.island(kit.at(b(1.4, 0.0, back - 2.35), -FRAC_PI_2), 4);
    kit.blankets(kit.at(b(left + 0.75, 0.0, -8.0), PI), 1.0);
    kit.tyre_trolley(kit.at(b(-3.7, 0.0, 5.3), 1.75), 0.0);
    kit.spare_nose(kit.at(b(-3.4, 0.0, 3.3), 3.5));
    kit.power_unit(kit.at(STAND, 0.0));
    kit.bare_hub(kit.at(wheel_centre(BARED), 0.0));
    kit.jack(kit.at(b(0.0, 0.0, 2.85), FRAC_PI_2));
    kit.fan(kit.at(b(-2.25, 0.0, 0.35), PI), b(-1.15, 0.46, 0.1));
    kit.extinguisher(kit.at(b(left + 0.95, 0.0, -6.15), 0.0));
    kit.extinguisher(kit.at(b(right - 0.35, 0.0, -9.2), 0.0));

    let seat = |k: f32| b(1.4 + 1.65 - k * 1.1, 0.52, back - 2.35 - 0.78);
    kit.person(seat(0.0), Vec2::Y, 0.12, Head::Headset, Pose::driving_desk());
    kit.person(seat(1.0), Vec2::Y, 0.55, Head::Headset, Pose::driving_desk());
    kit.person(seat(3.0), Vec2::Y, 0.31, Head::Headset, Pose::driving_desk());
    kit.person(b(-1.62, 0.0, -1.78), Vec2::new(1.0, 0.05), 0.62, Head::Helmet, Pose::crouching());
    kit.person(b(-1.72, 0.0, 1.62), Vec2::new(1.0, -0.1), 0.47, Head::Cap, Pose::crouching());
    kit.person(b(-3.05, 0.0, -0.55), Vec2::new(1.0, 0.15), 0.27, Head::Headset, Pose::standing(0.29));
    kit.person(b(-2.5, 0.0, 4.3), Vec2::new(0.75, -0.65), 0.68, Head::Headset, Pose::standing(0.79));
    kit.person(b(left + 1.02, 0.0, -2.2), Vec2::new(-1.0, 0.1), 0.18, Head::Cap, Pose::holding(1.08));
    kit.person(b(left + 1.55, 0.0, -7.2), Vec2::new(-1.0, -0.2), 0.41, Head::Cap, Pose::holding(1.15));
    kit.wheel_gun(kit.at(b(-1.98, 0.42, -1.62), PI), Vec3::ZERO);
}

pub fn staff(track: &Track) -> Vec<Person> {
    let mut mesh = Mesh::default();
    furnish(&mut Kit { mesh: &mut mesh, frame: frame(track), team: OWN_TEAM });
    mesh.people
}

pub fn build(track: &Track) -> (Chunk<crate::mesh::Vertex>, Vec<Lamp>) {
    let frame = frame(track);
    let b = Vec3::new;
    let (Vec3 { x: x0, z: z0, .. }, Vec3 { x: x1, y: h, z: z1 }) = (LOW, HIGH);
    let mut mesh = Mesh::default();
    mesh.panel([b(x0, 0.0, z1), b(x1, 0.0, z1), b(x1, 0.0, z0), b(x0, 0.0, z0)].map(|c| frame.at(c)), m::FLOOR);
    mesh.panel([b(x0, h, z0), b(x1, h, z0), b(x1, h, z1), b(x0, h, z1)].map(|c| frame.at(c)), m::DARK);
    for [from, to] in [[b(x1, 0.0, z1), b(x0, 0.0, z1)], [b(x0, 0.0, z0), b(x1, 0.0, z0)], [b(x1, 0.0, z0), b(x1, 0.0, z1)], [b(x0, 0.0, z1), b(x0, 0.0, z0)]] {
        mesh.panel([from, to, to + Vec3::Y * h, from + Vec3::Y * h].map(|c| frame.at(c)), m::DARK);
    }
    mesh.panel([b(x0 + 1.4, 0.4, z0 + 0.02), b(x1 - 1.4, 0.4, z0 + 0.02), b(x1 - 1.4, 2.6, z0 + 0.02), b(x0 + 1.4, 2.6, z0 + 0.02)].map(|c| frame.at(c)), m::ROOF);
    mesh.slab(frame, b(x0, 3.5, z0), b(x1, h, z0 + 0.3), Ground::Wall, OWN_TEAM);
    for x in [-3.2, 4.6, 8.4] {
        mesh.block(frame, b(x - 0.12, h - 0.35, z0), b(x + 0.12, h, z1), m::DARK);
    }
    for (x, z) in [(6.6, -4.4), (6.6, 0.0), (6.6, 4.4), (0.0, 5.7)] {
        mesh.block(frame, b(x - 1.4, 3.30, z - 0.14), b(x + 1.4, 3.38, z + 0.14), m::TUBE);
    }
    let (near, far) = (2.75, 4.35);
    mesh.sheet([b(far, 0.003, z1), b(far, 0.003, z0), b(near, 0.003, z0), b(near, 0.003, z1)].map(|c| frame.at(c)), Ground::Wall, OWN_TEAM);
    mesh.emblem([b(far, 0.005, 1.6), b(far, 0.005, -3.4), b(near, 0.005, -3.4), b(near, 0.005, 1.6)].map(|c| frame.at(c)), Ground::Wall, OWN_TEAM, 0.86);
    let line = |mesh: &mut Mesh, x: [f32; 2], z: [f32; 2]| {
        mesh.sheet([b(x[0], 0.004, z[1]), b(x[1], 0.004, z[1]), b(x[1], 0.004, z[0]), b(x[0], 0.004, z[0])].map(|c| frame.at(c)), Ground::Trim, OWN_TEAM);
    };
    for (x, z) in [([-2.1, 2.1], [-3.58, -3.50]), ([-2.1, -2.02], [-3.50, 3.25]), ([2.02, 2.1], [-3.50, 3.25]), ([x0 + 0.95, x0 + 1.01], [z0 + 0.5, z1 - 0.5])] {
        line(&mut mesh, x, z);
    }
    furnish(&mut Kit { mesh: &mut mesh, frame, team: OWN_TEAM });
    let lamps = [(-3.4, -5.6), (6.4, -4.6), (0.0, 0.0), (-3.4, 4.0), (6.4, 4.0), (0.0, -7.6)]
        .into_iter()
        .map(|(x, z)| {
            let target = b(x * 0.25, 0.0, z * 0.25);
            Lamp::new(frame.at(b(x, h - 0.3, z)), frame.at(target), 40.0, Vec3::new(1.0, 0.985, 0.96), 3.4).always()
        })
        .collect();
    (part(&mesh, f32::MAX, |_| true), lamps)
}
