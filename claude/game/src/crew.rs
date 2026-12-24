use crate::gear::Kit;
use crate::mesh::{Frame, Mesh};
use crate::people::{Head, Person, Pose, Who};
use crate::pits::{Lane, SERVICE};
use crate::race::Racer;
use crate::render::CarView;
use crate::sim::{Car, FRONT_AXLE_Z, REAR_AXLE_Z, TRACK_WIDTH};
use crate::track::{mix, smoothstep, Track};
use glam::{Mat4, Vec2, Vec3};

pub const GUN: usize = 1900;
pub const JACK: usize = 1901;
pub const MOST: usize = 3;
pub const EACH: usize = 18;
const READY: f32 = 170.0;
const GONE: f32 = 120.0;
const SEEN: f32 = 170.0;
const LIFT: f32 = 0.075;
const UP: [f32; 2] = [0.12, 0.34];
const DOWN: [f32; 2] = [0.34, 0.12];
const LOOSE: f32 = 0.46;
const OFF: f32 = 0.92;
const ON: f32 = 1.38;
const TIGHT: f32 = 1.80;
const HELD: Vec3 = Vec3::new(1.52, 0.56, 0.62);
const FRONT_JACK: f32 = -2.72;
const REAR_JACK: f32 = 2.36;
const HANDLE: f32 = 1.55;

#[derive(Default)]
pub struct Works {
    pub people: Vec<Person>,
    pub wheels: Vec<(usize, Mat4, f32)>,
    pub guns: Vec<Mat4>,
    pub jacks: Vec<Mat4>,
}

pub fn tools() -> [(usize, Mesh); 2] {
    let frame = Frame { origin: Vec3::ZERO, right: Vec3::X, back: Vec3::Z };
    let made = |build: &dyn Fn(&mut Kit)| {
        let mut mesh = Mesh::default();
        build(&mut Kit { mesh: &mut mesh, frame, team: 0.0 });
        mesh
    };
    [(GUN, made(&|kit| kit.wheel_gun(frame, Vec3::ZERO))), (JACK, made(&|kit| kit.jack(frame)))]
}

fn ground(track: &Track, s: f32, d: f32) -> Mat4 {
    let sample = track.at(s);
    let place = sample.pos + sample.right * d;
    let height = track.ground(place.x, place.z, Some(track.sample_at(s).0)).0;
    Mat4::from_cols(sample.right.extend(0.0), Vec3::Y.extend(0.0), (-sample.tangent).with_y(0.0).normalize().extend(0.0), place.with_y(height).extend(1.0))
}

fn axle(k: usize) -> (f32, f32) {
    let side = if k % 2 == 0 { -1.0 } else { 1.0 };
    (side, if k < 2 { FRONT_AXLE_Z } else { REAR_AXLE_Z })
}

fn elapsed(racer: &Racer) -> Option<(f32, f32)> {
    racer.service.map(|left| (racer.work - left, racer.work))
}

fn lift(t: f32, total: f32) -> f32 {
    smoothstep(UP[0], UP[1], t) * (1.0 - smoothstep(total - DOWN[0], total - DOWN[1], t)) * LIFT
}

fn swap(t: f32) -> (f32, f32) {
    (smoothstep(LOOSE, OFF, t), smoothstep(OFF, ON, t))
}

pub fn handle(view: &mut CarView, racer: &Racer) {
    let Some((t, total)) = elapsed(racer) else { return };
    let rise = Mat4::from_translation(Vec3::Y * lift(t, total));
    view.body = rise * view.body;
    let across = view.body.x_axis.truncate();
    let back = view.body.z_axis.truncate();
    let (off, on) = swap(t);
    for k in 0..4 {
        let (side, _) = axle(k);
        let away = if on > 0.0 { 1.0 - on } else { off };
        let way = if on > 0.0 { 1.0 } else { -1.0 } * if k < 2 { 1.0 } else { -1.0 };
        let half = TRACK_WIDTH[k / 2] * 0.5;
        let shift = across * side * (HELD.x - half) * smoothstep(0.0, 0.55, away) + back * HELD.z * way * smoothstep(0.25, 1.0, away) + Vec3::Y * (HELD.y - 0.36) * smoothstep(0.35, 1.0, away);
        view.wheels[k] = Mat4::from_translation(shift) * rise * view.wheels[k];
    }
    if on > 0.0 || t >= OFF {
        view.compound = racer.coming.unwrap_or(racer.car.tyres.compound).index() as f32;
        view.worn = if racer.coming.is_some() { 0.0 } else { view.worn };
    }
}

pub fn is_wanted(racer: &Racer, lane: &Lane) -> bool {
    let away = lane.along(racer.s) - lane.stall(racer.stall).0;
    let inside = lane.encloses(racer.s, racer.d);
    if racer.served && racer.service.is_none() { inside && away < GONE } else { inside || (racer.pitting || racer.call.is_some()) && away > -READY && away < 0.0 }
}

pub fn gang(works: &mut Works, track: &Track, lane: &Lane, racer: &Racer, team: usize, eye: Vec3) {
    let (along, d) = lane.stall(racer.stall);
    let (stall, about) = (ground(track, lane.at(along), d), lane.along(racer.s) - along);
    if stall.w_axis.truncate().distance(eye) > SEEN {
        return;
    }
    let work = elapsed(racer);
    let place = if work.is_some() { flat(&racer.car, &stall) } else { stall };
    let (t, total) = work.unwrap_or(if racer.served { (SERVICE, SERVICE) } else { (-1.0, SERVICE) });
    let garage = lane.sign();
    let done = racer.served && racer.service.is_none() || t > total - DOWN[1];
    let back = |side: f32| if done { 0.35 + if side == garage { 0.0 } else { 0.85 * smoothstep(0.2, 2.6, about) } } else { 0.0 };
    let mut person = |x: f32, z: f32, facing: Vec2, tone: f32, pose: Pose| {
        let who = Who { head: Head::Helmet, ..Who::crew((tone + team as f32 * 0.137 + racer.stall as f32 * 0.071).fract(), team as f32) };
        let ahead = (place.x_axis.truncate() * facing.x + place.z_axis.truncate() * facing.y).normalize();
        let frame = Frame { origin: place.transform_point3(Vec3::new(x, 0.0, z)), right: -ahead, back: Vec3::new(ahead.z, 0.0, -ahead.x) };
        works.people.push(Person::new(frame, &who, &pose));
    };
    for k in 0..4 {
        let (side, z) = axle(k);
        let way = if k < 2 { 1.0 } else { -1.0 };
        let tone = k as f32 * 0.23;
        let retreat = back(side);
        person(side * (1.66 + retreat), z, Vec2::new(-side, 0.0), tone, Pose::crouching());
        person(side * (2.02 + retreat), z - way * HELD.z, Vec2::new(-side, way * 0.25), tone + 0.07, Pose::holding(0.95));
        person(side * (2.02 + retreat), z + way * HELD.z, Vec2::new(-side, -way * 0.25), tone + 0.15, Pose::holding(0.95));
    }
    let clear = if done { 1.0 } else { smoothstep(total - DOWN[1], total + 0.1, t) };
    let front = Vec2::new(mix(0.0, garage * 2.3, clear), FRONT_JACK - HANDLE - 0.42);
    let rear = Vec2::new(mix(garage * 2.4, 0.0, smoothstep(-0.05, 0.12, t)), REAR_JACK + HANDLE + 0.42);
    person(front.x, front.y, Vec2::new(0.0, 1.0), 0.33, Pose::holding(0.95));
    person(rear.x, rear.y, Vec2::new(0.0, -1.0), 0.61, Pose::holding(0.95));
    for (side, tone) in [(-1.0, 0.44), (1.0, 0.82)] {
        person(side * (1.38 + back(side) + 0.5 * (1.0 - smoothstep(-0.05, 0.25, t))), -0.15, Vec2::new(-side, 0.1), tone, Pose::holding(0.95));
    }
    person(garage * 3.1, -3.4, Vec2::new(-garage, 0.8), 0.91, Pose::working(0.1));

    let compound = racer.coming.or(racer.call).or(racer.plan.first().map(|(_, compound)| *compound)).unwrap_or(racer.car.tyres.compound).index() as f32;
    let old = racer.shed.unwrap_or(racer.car.tyres.compound).index() as f32;
    let swapped = done || t >= OFF;
    for k in 0..4 {
        let (side, z) = axle(k);
        let way = if k < 2 { 1.0 } else { -1.0 } * if swapped { -1.0 } else { 1.0 };
        let spot = Mat4::from_translation(Vec3::new(side * (HELD.x + back(side)), HELD.y, z + way * HELD.z));
        works.wheels.push((k, place * spot, if swapped { old } else { compound }));
        let press = [(UP[0], LOOSE), (ON, TIGHT)].iter().map(|(from, to)| smoothstep(from - 0.12, *from, t) * (1.0 - smoothstep(*to, to + 0.12, t))).fold(0.0, f32::max);
        let reach = mix(1.44, 1.12, press) + back(side);
        let hub = Vec3::new(side * reach, mix(0.46, 0.37, press) + lift(t, total), z);
        works.guns.push(place * Mat4::from_translation(hub) * Mat4::from_rotation_y(if side > 0.0 { 0.0 } else { std::f32::consts::PI }));
    }
    let quarter = std::f32::consts::FRAC_PI_2;
    works.jacks.push(place * Mat4::from_translation(Vec3::new(front.x, 0.0, FRONT_JACK - 0.25 * clear)) * Mat4::from_rotation_y(quarter));
    works.jacks.push(place * Mat4::from_translation(Vec3::new(rear.x, 0.0, REAR_JACK)) * Mat4::from_rotation_y(-quarter));
}

fn flat(car: &Car, stall: &Mat4) -> Mat4 {
    let body = car.body_transform();
    let back = body.z_axis.truncate().with_y(0.0).normalize();
    let right = Vec3::Y.cross(back);
    let spot = body.w_axis.truncate().with_y(stall.w_axis.y);
    Mat4::from_cols(right.extend(0.0), Vec3::Y.extend(0.0), back.extend(0.0), spot.extend(1.0))
}
