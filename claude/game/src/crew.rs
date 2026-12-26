use crate::gear::Kit;
use crate::limbs::{Foot, Hold, Motion, SPAN};
use crate::mesh::{Frame, Mesh};
use crate::people::{Head, Person, Who};
use crate::pits::{Lane, SERVICE};
use crate::podium::{self, PODIUM};
use crate::race::Racer;
use crate::render::CarView;
use crate::sim::{FRONT_AXLE_Z, REAR_AXLE_Z, TRACK_WIDTH, WHEEL_RADIUS};
use crate::track::{mix, smoothstep, Track};
use crate::tyres::Compound;
use glam::{Mat4, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const GUN: usize = 1900;
pub const JACK: usize = 1901;
pub const MOST: usize = 3;
pub const EACH: usize = 18;
const READY: f32 = 170.0;
pub const SEEN: f32 = 170.0;
const LIFT: f32 = 0.075;
const UP: [f32; 2] = [0.34, 0.50];
const DOWN: [f32; 2] = [0.34, 0.12];
const LOOSE: f32 = 0.52;
const OFF: f32 = 0.92;
const ON: f32 = 1.38;
const TIGHT: f32 = 1.80;
const PULLED: f32 = 0.42;
const SPREAD: f32 = 0.80;
const OUTER: f32 = 0.27;
const LOW: f32 = 0.52;
const CARRIED: f32 = 0.92;
const FRONT_JACK: f32 = -2.72;
const REAR_JACK: f32 = 2.02;
const HANDLE: f32 = 1.55;
const RAISED: f32 = 0.18;
const BEHIND_BAR: f32 = 0.28;
const SETTLED: f32 = 0.6;
const AFTER: f32 = 7.5;
const COMING: [f32; 2] = [-6.4, -2.7];
const DOOR: f32 = 4.4;
const STRIDE: f32 = 1.3;
const PIECES: usize = 8;
const HURRY: f32 = 22.0;

#[derive(Default)]
pub struct Works {
    pub people: Vec<Person>,
    pub motions: Vec<Motion>,
    pub wheels: Vec<(usize, Mat4, f32)>,
    pub guns: Vec<Mat4>,
    pub jacks: Vec<Mat4>,
    pub props: Vec<(usize, Mat4)>,
}

pub fn tools() -> [(usize, Mesh); 5] {
    let frame = Frame { origin: Vec3::ZERO, right: Vec3::X, back: Vec3::Z };
    let made = |build: &dyn Fn(&mut Kit)| {
        let mut mesh = Mesh::default();
        build(&mut Kit { mesh: &mut mesh, frame, team: 0.0 });
        mesh
    };
    [(GUN, made(&|kit| kit.wheel_gun(frame, Vec3::ZERO))), (JACK, made(&|kit| kit.jack(frame))), (PODIUM, podium::stand()), (podium::CUPS[0], podium::cup(true)), (podium::CUPS[1], podium::cup(false))]
}

pub(crate) fn ground(track: &Track, s: f32, d: f32) -> Mat4 {
    let sample = track.at(s);
    let place = sample.pos + sample.right * d;
    let height = track.ground(place.x, place.z, Some(track.sample_at(s).0)).0;
    Mat4::from_cols(sample.right.extend(0.0), Vec3::Y.extend(0.0), (-sample.tangent).with_y(0.0).normalize().extend(0.0), place.with_y(height).extend(1.0))
}

fn axle(k: usize) -> (f32, f32) {
    let side = if k % 2 == 0 { -1.0 } else { 1.0 };
    (side, if k < 2 { FRONT_AXLE_Z } else { REAR_AXLE_Z })
}

#[derive(Clone, Copy, Debug)]
pub struct Visit {
    stall: usize,
    s: f32,
    d: f32,
    body: Mat4,
    service: Option<f32>,
    work: f32,
    crewed: f32,
    gone: f32,
    served: bool,
    called: bool,
    fitted: Compound,
    coming: Option<Compound>,
    shed: Option<Compound>,
    next: Option<Compound>,
}

impl From<&Racer> for Visit {
    fn from(racer: &Racer) -> Visit {
        Visit {
            stall: racer.stall,
            s: racer.s,
            d: racer.d,
            body: racer.car.body_transform(),
            service: racer.service,
            work: racer.work,
            crewed: racer.crewed,
            gone: racer.gone,
            served: racer.served,
            called: racer.pitting || racer.call.is_some(),
            fitted: racer.car.tyres.compound,
            coming: racer.coming,
            shed: racer.shed,
            next: racer.call.or(racer.plan.first().map(|(_, compound)| *compound)),
        }
    }
}

impl Visit {
    pub fn stall(&self) -> usize {
        self.stall
    }

    pub fn is_working(&self) -> bool {
        self.service.is_some()
    }

    pub fn later(&self, body: Mat4, along: f32, seconds: f32) -> Visit {
        let moving = if self.crewed > 0.0 { seconds } else { 0.0 };
        Visit { body, s: self.s + along, service: self.service.map(|left| left - seconds), crewed: self.crewed + moving, gone: self.gone + if self.service.is_none() { moving } else { 0.0 }, ..*self }
    }
}

fn elapsed(visit: &Visit) -> Option<(f32, f32)> {
    visit.service.map(|left| (visit.work - left, visit.work))
}

fn lift(t: f32, total: f32) -> f32 {
    smoothstep(UP[0], UP[1], t) * (1.0 - smoothstep(total - DOWN[0], total - DOWN[1], t)) * LIFT
}

fn bump(from: f32, top: f32, last: f32, to: f32, t: f32) -> f32 {
    smoothstep(from, top, t) * (1.0 - smoothstep(last, to, t))
}

fn pulled(out: f32, across: f32) -> Vec3 {
    Vec3::new(PULLED * out + OUTER * across, (LOW - WHEEL_RADIUS) * across, SPREAD * across)
}

fn old_wheel(t: f32) -> Vec3 {
    pulled(smoothstep(LOOSE, LOOSE + 0.28, t), smoothstep(LOOSE + 0.16, OFF + 0.13, t)) * Vec3::new(1.0, 1.0, -1.0)
}

fn new_wheel(t: f32) -> Vec3 {
    pulled(1.0 - smoothstep(ON - 0.26, ON, t), 1.0 - smoothstep(OFF - 0.20, ON - 0.16, t))
}

pub fn handle(view: &mut CarView, visit: &Visit) {
    let Some((t, total)) = elapsed(visit) else { return };
    let rise = Mat4::from_translation(Vec3::Y * lift(t, total));
    view.body = rise * view.body;
    let across = view.body.x_axis.truncate();
    let back = view.body.z_axis.truncate();
    let away = if t < OFF { old_wheel(t) } else { new_wheel(t) };
    for k in 0..4 {
        let way = if k < 2 { 1.0 } else { -1.0 };
        let shift = across * axle(k).0 * away.x + Vec3::Y * away.y + back * way * away.z;
        view.wheels[k] = Mat4::from_translation(shift) * rise * view.wheels[k];
    }
    if t >= OFF {
        view.compound = visit.coming.unwrap_or(visit.fitted).index() as f32;
        view.worn = if visit.coming.is_some() { 0.0 } else { view.worn };
    }
}

fn is_leaving(visit: &Visit) -> bool {
    visit.service.is_none() && visit.gone > 0.0 && visit.gone < AFTER
}

pub fn is_wanted(visit: &Visit, lane: &Lane) -> bool {
    let away = lane.along(visit.s) - lane.stall(visit.stall).0;
    visit.service.is_some() || is_leaving(visit) || !visit.served && (lane.encloses(visit.s, visit.d) || visit.called && away > -READY && away < 0.0)
}

fn angle(of: Vec2) -> f32 {
    of.x.atan2(-of.y)
}

fn heading(angle: f32) -> Vec2 {
    Vec2::new(angle.sin(), -angle.cos())
}

fn between(from: Vec2, to: Vec2) -> f32 {
    (angle(to) - angle(from) + PI).rem_euclid(TAU) - PI
}

fn veer(from: Vec2, to: Vec2, share: f32) -> Vec2 {
    heading(angle(from) + between(from, to) * share)
}

#[derive(Clone, Copy)]
struct Mark {
    at: f32,
    spot: Vec2,
    round: Option<Vec2>,
}

fn step(at: f32, spot: Vec2) -> Mark {
    Mark { at, spot, round: None }
}

fn walk(at: f32, round: Vec2, spot: Vec2) -> Mark {
    Mark { at, spot, round: Some(round) }
}

struct Path(Vec<Mark>);

struct Going {
    spot: Vec2,
    way: Vec2,
    middle: Vec2,
    walked: f32,
    moving: f32,
}

fn curved(pair: &[Mark], part: f32) -> Vec2 {
    let (a, b) = (pair[0].spot, pair[1].spot);
    let round = pair[1].round.unwrap_or((a + b) * 0.5);
    a.lerp(round, part).lerp(round.lerp(b, part), part)
}

fn length(pair: &[Mark], part: f32) -> f32 {
    (0..PIECES).map(|k| curved(pair, part * k as f32 / PIECES as f32).distance(curved(pair, part * (k + 1) as f32 / PIECES as f32))).sum()
}

impl Path {
    fn at(&self, clock: f32) -> Going {
        let mut going = Going { spot: self.0[0].spot, way: Vec2::ZERO, middle: Vec2::ZERO, walked: 0.0, moving: 0.0 };
        for pair in self.0.windows(2).take_while(|pair| clock > pair[0].at) {
            let part = smoothstep(pair[0].at, pair[1].at, clock);
            going.spot = curved(pair, part);
            going.walked += length(pair, part);
            let way = |part: f32| (curved(pair, (part + 0.02).min(1.0)) - curved(pair, (part - 0.02).max(0.0))).normalize_or_zero();
            (going.way, going.middle) = (way(part), way(0.5));
            going.moving = if pair[1].round.is_some() { bump(0.0, 0.16, 0.80, 1.0, part) } else { 0.0 };
        }
        going
    }

    fn along(&self, walked: f32) -> Vec2 {
        let mut left = walked.max(0.0);
        for pair in self.0.windows(2) {
            let whole = length(pair, 1.0);
            if left <= whole && whole > 0.0 {
                let mut part = left / whole;
                (0..3).for_each(|_| part = (part + (left - length(pair, part)) / whole).clamp(0.0, 1.0));
                return curved(pair, part);
            }
            left -= whole;
        }
        self.0[self.0.len() - 1].spot
    }
}

struct Body {
    spot: Vec2,
    ahead: Vec2,
    motion: Motion,
}

impl Body {
    fn walking(path: &Path, clock: f32, facing: Vec2) -> Body {
        let going = path.at(clock);
        let ahead = if going.moving > 0.0 { heading(angle(facing) + (between(facing, going.middle) + between(going.middle, going.way)) * going.moving) } else { facing.normalize() };
        let left = Vec2::new(ahead.y, -ahead.x);
        let quick = going.moving;
        let mut motion = Motion { swing: (going.walked / STRIDE * TAU).cos() * 0.42 * quick, lean: 0.07 * quick, sink: 0.02 * quick, ..Default::default() };
        for (side, foot) in motion.feet.iter_mut().enumerate() {
            let late = side as f32 * 0.5;
            let cycle = going.walked / STRIDE + late;
            let (count, part) = (cycle.floor() - late, cycle.fract());
            let step = smoothstep(0.5, 1.0, part);
            let planted = path.along((count + 0.25 + step) * STRIDE);
            let off = (part > 0.5) as u32 as f32;
            let spot = planted + left * SPAN * if side == 0 { 1.0 } else { -1.0 };
            let up = ((part - 0.5).max(0.0) * TAU).sin() * off;
            *foot = Foot { at: Vec3::new(spot.x, up * mix(0.05, 0.12, quick), spot.y), pitch: up * 0.45 * quick };
        }
        Body { spot: going.spot, ahead, motion }
    }

    fn right(&self) -> Vec2 {
        Vec2::new(-self.ahead.y, self.ahead.x)
    }

    fn at(&self, ahead: f32, up: f32, right: f32) -> Vec3 {
        let spot = self.spot + self.ahead * ahead + self.right() * right;
        Vec3::new(spot.x, up, spot.y)
    }

    fn way(&self, ahead: f32, up: f32, right: f32) -> Vec3 {
        let way = self.ahead * ahead + self.right() * right;
        Vec3::new(way.x, up, way.y)
    }

    fn hold(&mut self, side: usize, at: Vec3, along: Vec3, palm: Vec3, share: f32) {
        self.motion.hands[side] = Some(Hold { at, along, palm, share });
    }
}

struct Gang<'a> {
    works: &'a mut Works,
    place: Mat4,
    clock: f32,
    team: usize,
    stall: usize,
}

impl Gang<'_> {
    fn add(&mut self, body: Body, tone: f32) {
        let who = Who { head: Head::Helmet, ..Who::crew((tone + self.team as f32 * 0.137 + self.stall as f32 * 0.071).fract(), self.team as f32) };
        let world = |v: Vec2| self.place.transform_vector3(Vec3::new(v.x, 0.0, v.y)).normalize();
        let ahead = world(body.ahead);
        let frame = Frame { origin: self.place.transform_point3(Vec3::new(body.spot.x, 0.0, body.spot.y)), right: -ahead, back: Vec3::new(ahead.z, 0.0, -ahead.x) };
        let mut motion = body.motion;
        motion.clock = self.clock + tone * 37.0;
        motion.feet.iter_mut().for_each(|foot| foot.at = self.place.transform_point3(foot.at));
        for hold in motion.hands.iter_mut().flatten() {
            *hold = Hold { at: self.place.transform_point3(hold.at), along: self.place.transform_vector3(hold.along), palm: self.place.transform_vector3(hold.palm), ..*hold };
        }
        motion.look = motion.look.map(|spot| self.place.transform_point3(spot));
        self.works.people.push(Person::led(frame, &who, self.works.people.len()));
        self.works.motions.push(motion);
    }
}

fn shifted(stall: &Mat4, car: &Mat4, aside: f32, along: f32, turned: f32) -> Mat4 {
    let off = stall.inverse().transform_point3(car.w_axis.truncate());
    let turn = stall.x_axis.lerp(car.x_axis, turned).truncate().normalize();
    let spot = stall.transform_point3(Vec3::new(off.x * aside, 0.0, off.z * along));
    Mat4::from_cols(turn.extend(0.0), stall.y_axis, turn.cross(Vec3::Y).extend(0.0), spot.extend(1.0))
}

fn hub(k: usize) -> (f32, f32, f32, f32) {
    let (side, z) = axle(k);
    (side, z, TRACK_WIDTH[k / 2] * 0.5, if k < 2 { 1.0 } else { -1.0 })
}

pub fn gang(works: &mut Works, track: &Track, lane: &Lane, visit: &Visit, team: usize, eye: Vec3) {
    let (along, d) = lane.stall(visit.stall);
    let stall = ground(track, lane.at(along), d);
    if stall.w_axis.truncate().distance(eye) > SEEN {
        return;
    }
    let total = if visit.crewed > 0.0 { visit.work } else { SERVICE };
    let end = total + SETTLED;
    let left = is_leaving(visit);
    let clock = if visit.service.is_some() {
        visit.crewed.min(end)
    } else if left {
        (visit.crewed - visit.gone).min(end) + visit.gone
    } else {
        ((lane.along(visit.s) - along) / HURRY).min(0.0)
    };
    let about = lane.along(visit.s) - along;
    let settled = if visit.service.is_some() { 1.0 - smoothstep(TIGHT - 0.12, total, clock) } else if left || visit.served { 0.0 } else { smoothstep(-9.0, -0.4, about) };
    let docked = if visit.service.is_some() { smoothstep(0.0, 0.46, clock) } else { 0.0 };
    let place = shifted(&stall, &flat(&visit.body, &stall), settled, settled * docked, settled * docked);
    let garage = lane.sign();
    let rise = lift(clock, total);
    let new = visit.coming.or(visit.next).unwrap_or(visit.fitted).index() as f32;
    let old = if visit.crewed > 0.0 { visit.shed } else { None }.unwrap_or(visit.fitted).index() as f32;
    let mut gang = Gang { works, place, clock, team, stall: visit.stall };
    let home = |z: f32| Vec2::new(garage * DOOR, z.clamp(-2.3, 2.3));
    let leave = |side: f32| end + if side == garage { 0.1 } else { 1.5 };
    let near = |side: f32| if side == garage { 0.25 } else { 0.95 };
    let ready = 1.0 - smoothstep(COMING[1] - 0.2, COMING[1] + 0.7, clock);
    let risen = |from: f32| smoothstep(from, from + 0.6, clock);

    for k in 0..4 {
        let (side, z, half, way) = hub(k);
        let far = side != garage;
        let (go, back) = (leave(side), near(side));
        let route = |steps: &[Mark], first: Vec2, last: Vec2| {
            let corner = |spot: Vec2| if far { Vec2::new(spot.x * 0.9, mix(spot.y, home(z).y, 0.75)) } else { (spot + home(z)) * 0.5 };
            let mut marks = vec![step(COMING[0] - if far { 0.0 } else { -1.6 }, home(z)), walk(COMING[1], corner(first), first)];
            marks.extend_from_slice(steps);
            marks.extend([step(go, last), walk(go + if far { 3.8 } else { 1.8 }, corner(last), home(z))]);
            Path(marks)
        };

        let post = Vec2::new(side * (half + 1.10), z);
        let rest = post + Vec2::new(side * back, 0.0);
        let mut body = Body::walking(&route(&[step(TIGHT + 0.10, post), step(end, rest)], post, rest), clock, Vec2::new(-side, 0.0));
        let low = (1.0 - ready) * (1.0 - risen(TIGHT + 0.12));
        let press = bump(0.08, 0.22, LOOSE - 0.02, LOOSE + 0.10, clock).max(bump(ON - 0.14, ON, TIGHT, TIGHT + 0.12, clock));
        let shake = press * (clock * 190.0).sin() * 0.004;
        let working = Vec3::new(side * (half + mix(0.86, 0.30, press)), mix(0.56, WHEEL_RADIUS + 0.01 + rise, press) + shake, z);
        let gun = body.at(0.34, 0.98, 0.10).lerp(working, low);
        body.motion.stoop = low;
        body.motion.lean += low * mix(0.02, 0.45, press);
        let facing = angle(body.ahead);
        let (nose, across) = (body.way(1.0, 0.0, 0.0), body.way(0.0, 0.0, 1.0));
        body.hold(1, gun - nose * 0.075 - Vec3::Y * 0.09, nose - Vec3::Y * 0.35, -across, 1.0);
        let signal = bump(TIGHT + 0.06, TIGHT + 0.28, end + 0.2, end + 0.7, clock);
        let under = gun + nose * 0.05 - Vec3::Y * 0.055;
        let up = body.at(0.12, 1.95 - 0.55 * low, -0.30);
        let (along, palm) = ((nose * 0.5 + across * 0.8).lerp(Vec3::Y, signal), Vec3::Y.lerp(nose, signal));
        body.hold(0, under.lerp(up, signal), along, palm, 1.0);
        body.motion.look = Some(Vec3::new(side * half, 0.45, z).lerp(Vec3::new(0.0, 1.0, FRONT_JACK - 2.0), signal)).filter(|_| ready < 0.5 && clock < end + 0.4);
        gang.add(body, k as f32 * 0.23);
        gang.works.guns.push(place * Mat4::from_translation(gun) * Mat4::from_rotation_y(-facing - FRAC_PI_2));

        for (which, sign) in [(false, -1.0), (true, 1.0)] {
            let away = |t: f32| if which { new_wheel(t) } else { old_wheel(t) };
            let centre = |t: f32| {
                let away = away(t);
                Vec3::new(side * (half + away.x), WHEEL_RADIUS + away.y + if away.x < PULLED * 0.5 { lift(t, total) } else { 0.0 }, z + way * away.z)
            };
            let stand = |t: f32| {
                let (hub, away) = (centre(t), away(t));
                let near = 1.0 - smoothstep(0.0, SPREAD, away.z.abs());
                Vec2::new(side * (half + PULLED + mix(OUTER + 0.55, 0.20, near)), hub.z + sign * way * mix(0.0, 0.60, near))
            };
            let first = stand(0.0) + if which { Vec2::ZERO } else { Vec2::new(side * 0.45, 0.0) };
            let mut steps: Vec<Mark> = if which { [0.72, 0.95, 1.20].map(|t| step(t, stand(t))).to_vec() } else { [0.0, 0.28, LOOSE + 0.02, 0.78, 1.06].map(|t| step(t, if t > 0.0 { stand(t) } else { first })).to_vec() };
            let last = steps[steps.len() - 1].spot;
            let calm = if which { ON + 0.12 } else { 1.10 };
            let rest = last + Vec2::new(side * back, sign * way * if which { 0.25 } else { 0.0 });
            steps.extend([step(calm, last), step(end - 0.15, rest)]);
            let path = route(&steps, first, rest);
            let touching = if which { 1.0 - smoothstep(ON, ON + 0.28, clock) } else { smoothstep(0.20, LOOSE - 0.04, clock) };
            let carrying = if which { ready } else { smoothstep(1.10, 1.75, clock) };
            let hub = centre(clock);
            let sight = Vec2::new(hub.x, hub.z);
            let here = path.at(clock).spot;
            let turned = if which { smoothstep(ON + 0.05, ON + 0.5, clock) } else { smoothstep(0.95, 1.5, clock) };
            let toward = veer((sight - here).normalize_or(Vec2::new(-side, 0.0)), Vec2::new(-side, 0.0), mix(0.35, 1.0, turned.max(ready)));
            let mut body = Body::walking(&path, clock, toward);
            let up = if which { risen(ON + 0.10) } else { smoothstep(0.95, 1.6, clock) };
            let low = (1.0 - ready) * (1.0 - up);
            let near = 1.0 - smoothstep(0.0, SPREAD, away(clock).z.abs());
            body.motion.stoop = low * mix(0.42, 0.60, near);
            body.motion.lean += low * mix(0.38, 0.62, near);
            let carried = body.at(0.44, CARRIED, 0.0);
            let spot = hub.lerp(carried, carrying);
            let turn = angle(veer(Vec2::new(-side, 0.0), body.ahead, carrying)) - angle(Vec2::new(-side, 0.0));
            let axle = heading(angle(Vec2::new(-side, 0.0)) + turn);
            let edge = Vec2::new(-axle.y, axle.x);
            let onto = Vec3::new(axle.x, 0.0, axle.y);
            for hand in 0..2 {
                let right = if hand == 1 { 1.0 } else { -1.0 };
                let close = edge.y * right * sign * way > 0.0;
                let tilt = if close { -0.12 } else { mix(0.05, 1.15, near * (1.0 - carrying)) };
                let out = Vec3::new(edge.x * right * tilt.cos(), tilt.sin(), edge.y * right * tilt.cos());
                let at = spot + out * (WHEEL_RADIUS + 0.02) - onto * 0.03;
                body.hold(hand, at, onto, -out, touching);
            }
            body.motion.look = Some(spot).filter(|_| ready < 0.5 && clock < end);
            gang.add(body, k as f32 * 0.23 + if which { 0.15 } else { 0.07 });
            if which == (clock < OFF) {
                gang.works.wheels.push((k, place * Mat4::from_translation(spot) * Mat4::from_rotation_y(-turn), if which { new } else { old }));
            }
        }
    }

    for (front, tone) in [(true, 0.33), (false, 0.61)] {
        let (z, face) = if front { (FRONT_JACK, 1.0) } else { (REAR_JACK, -1.0) };
        let aside = garage * if front { 2.3 } else { 1.38 };
        let foot = z - face * (HANDLE + BEHIND_BAR);
        let (middle, beside) = (Vec2::new(0.0, foot), Vec2::new(aside, foot));
        let gone = if front { Vec2::new(aside, foot - 0.3) } else { middle };
        let corner = |spot: Vec2| Vec2::new(mix(spot.x, home(foot).x, 0.6), foot);
        let first = if front { middle } else { beside };
        let mut path = vec![step(COMING[0], home(foot)), walk(COMING[1], corner(first), first)];
        path.extend(if front { [step(total - 0.24, middle), step(total + 0.34, gone)] } else { [step(-0.05, beside), step(0.42, middle)] });
        path.extend([step(end + 1.0, gone), walk(end + if front { 2.4 } else { 3.6 }, corner(gone), home(foot))]);
        let mut body = Body::walking(&Path(path), clock, Vec2::new(0.0, face));
        if (-0.2..end + 0.9).contains(&clock) {
            body.ahead = Vec2::new(0.0, face);
        }
        let press = if clock < 0.0 { 0.0 } else { rise / LIFT };
        body.motion.lean += mix(0.10, 0.42, press) * (1.0 - body.motion.lean * 4.0).max(0.4);
        body.motion.sink += 0.06 * press;
        let ahead = body.way(1.0, 0.0, 0.0);
        let tilt = RAISED * (1.0 - press);
        let root = body.at(HANDLE + BEHIND_BAR, 0.0, 0.0);
        let turn = Mat4::from_rotation_y(-angle(body.ahead) + FRAC_PI_2 + PI);
        let pivot = Vec3::new(0.05, 0.07, 0.0);
        let jack = Mat4::from_translation(root) * turn * Mat4::from_translation(pivot) * Mat4::from_rotation_z(tilt) * Mat4::from_translation(-pivot);
        for hand in 0..2 {
            let across = if hand == 1 { 1.0 } else { -1.0 };
            let bar = jack.transform_point3(Vec3::new(1.55, 1.02, 0.0)) + body.way(0.0, 0.0, across * 0.18);
            body.hold(hand, bar, ahead, Vec3::NEG_Y - ahead * 0.2, 1.0);
        }
        body.motion.look = Some(Vec3::new(0.0, 0.5, z)).filter(|_| (COMING[1]..end).contains(&clock));
        gang.add(body, tone);
        gang.works.jacks.push(place * jack);
    }

    for (side, tone) in [(-1.0, 0.44), (1.0, 0.82)] {
        let far = side != garage;
        let (wait, post) = (Vec2::new(side * 1.95, -0.15), Vec2::new(side * 1.30, -0.15));
        let rest = Vec2::new(side * (2.0 + near(side) * 0.7), -0.15);
        let go = leave(side);
        let corner = |spot: Vec2| Vec2::new(spot.x * 0.5 + home(0.0).x * 0.5, if far { -0.6 } else { 0.0 });
        let path = vec![
            step(COMING[0], home(0.0)),
            walk(COMING[1], corner(wait), wait),
            step(0.0, wait),
            step(0.30, post),
            step(TIGHT + 0.12, post),
            step(total + 0.25, rest),
            step(go, rest),
            walk(go + if far { 3.6 } else { 1.8 }, corner(rest), home(0.0)),
        ];
        let mut body = Body::walking(&Path(path), clock, Vec2::new(-side, 0.0));
        let share = bump(0.0, 0.46, TIGHT - 0.2, TIGHT + 0.26, clock);
        body.motion.lean += 0.55 * share;
        body.motion.sink += 0.08 * share;
        for hand in 0..2 {
            let across = if hand == 1 { 0.17 } else { -0.17 };
            let at = Vec3::new(side * 0.56, 0.80 + rise, -0.15) + body.way(0.0, 0.0, across);
            let along = body.way(0.8, 0.5, 0.0);
            body.hold(hand, at, along, body.way(0.6, -0.8, 0.0), share);
        }
        body.motion.look = Some(Vec3::new(0.0, 0.7, FRONT_AXLE_Z)).filter(|_| (COMING[1]..end).contains(&clock));
        gang.add(body, tone);
    }

    gang.place = stall;
    let post = Vec2::new(garage * 2.9, -3.5);
    let mut body = Body::walking(&Path(vec![step(COMING[0], home(-2.3)), walk(COMING[1] - 1.0, (home(-2.3) + post) * 0.5, post), step(end + 2.6, post), walk(end + 4.4, (home(-2.3) + post) * 0.5, home(-2.3))]), clock, Vec2::new(-garage, 0.7));
    let stop = bump(COMING[1] - 1.0, COMING[1] - 0.5, end + 1.2, end + 2.0, clock);
    let go = if left { smoothstep(0.0, 0.25, visit.gone) } else { 0.0 };
    let hand = if garage > 0.0 { 1 } else { 0 };
    let across = if hand == 1 { 1.0 } else { -1.0 };
    let (halt, wave) = (body.at(0.50, 1.50, 0.12 * across), body.at(0.25, 1.25, 0.62 * across));
    let palm = body.way(1.0, 0.0, 0.0).lerp(body.way(0.2, 0.0, -across), go);
    body.hold(hand, halt.lerp(wave, go), Vec3::Y.lerp(body.way(0.3, 0.1, across), go), palm, stop);
    body.motion.look = Some(Vec3::new(0.0, 0.8, 0.0)).filter(|_| (COMING[1]..end + 1.0).contains(&clock));
    gang.add(body, 0.91);
}

fn flat(body: &Mat4, stall: &Mat4) -> Mat4 {
    let back = body.z_axis.truncate().with_y(0.0).normalize();
    let right = Vec3::Y.cross(back);
    let spot = body.w_axis.truncate().with_y(stall.w_axis.y);
    Mat4::from_cols(right.extend(0.0), Vec3::Y.extend(0.0), back.extend(0.0), spot.extend(1.0))
}
