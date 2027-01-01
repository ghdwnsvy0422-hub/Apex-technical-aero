use crate::driver::{bend_for, steer_aside, steer_back, steer_for, steer_towards};
use crate::rival::{Ladder, TOP_SPEED};
use crate::sim::{useful_steer, Car, Controls, Device};
use crate::skids::{Mark, Print};
use crate::track::{mix, smoothstep, Located, Track};
use glam::Vec3;
use serde::{Deserialize, Serialize};

const UNDER: f32 = 0.98;
pub const TRUSTED: (u32, u32) = (12, 60);
pub const STAGES: u32 = (TRUSTED.1 - TRUSTED.0) / STAGE + 1;
const STAGE: u32 = 12;
const GAINED: u32 = 4;
const DOUBTED: u32 = 8;
const STRAYED: (f32, f32) = (0.8, 3.0);
const KEEPING_UP: f32 = 1.08;
const SPARE: (f32, f32) = (0.924, 1.06);
const MARKED: f32 = 0.78;
const GUIDANCE: f32 = 0.78;
const WAITING: f32 = 0.25;
const HELD: (f32, f32) = (0.3, 0.6);
const MINDED: (f32, f32, f32) = (2.2, 0.6, 1.0);
const ASTRAY: (f32, f32) = (3.5, 7.0);
const TURNING: (f32, f32) = (0.002, 0.006);
const CROSSING: f32 = 2.4;
const PULLING: (f32, f32) = (30.0, 60.0);
const BENT: (f32, f32) = (0.0006, 0.0025);
const EASING: f32 = 0.35;
const FOLLOWING: f32 = 0.8;
const SETTLED: (f32, f32) = (6.0, 14.0);
const TYPED_TURN: f32 = 0.6;
const TYPED_PULL: (f32, f32, f32) = (14.0, 0.5, 0.35);
const HELD_ROAD: (f32, f32) = (0.55, 0.85);
const TYPED_ACROSS: (f32, f32) = (6.0, 0.3);
const TYPED_ASIDE: (f32, f32, f32) = (7.0, 0.45, 1.6);
const TYPED_LAG: f32 = 0.2;
const HOT_REAR: (f32, f32) = (95.0, 130.0);
const TYPED_ROOM: f32 = 0.6;
const CARRIED: f32 = 0.8;
const SWINGING: (f32, f32) = (0.08, 0.2);
const MERGING: f32 = 150.0;
const NEARLY: f32 = 0.5;
const CALMING: (f32, f32) = (0.35, 0.7);
const THUMBED: f32 = 1.0;
const THUMBED_HOT: (f32, f32) = (0.8, 1.6);
const KEPT: (f32, f32, f32) = (0.7, 0.25, 12.0);
const KERB: f32 = 0.4;
const QUICK: (f32, f32) = (25.0, 45.0);
const GENTLE: (f32, f32, f32) = (0.6, 20.0, 60.0);
const CATCHING: (f32, f32) = (0.07, 4.0);
const CATCHING_HOT: f32 = 2.0;
const SLIPPING: (f32, f32) = (0.05, 0.16);
const LOOSE: [(f32, f32, f32); 3] = [(0.8, 0.1, 0.4), (0.7, 0.4, 1.0), (0.0, 0.5, 1.2)];
const EARLY: f32 = 1.7;
const SOON: f32 = 0.45;
const SLOWED: (f32, f32, f32) = (0.9, 5.0, 0.22);
const STOPPING: (f32, f32, f32) = (20.0, 0.0052, 50.0);
const CALLED: (f32, f32) = (2.0, 22.0);
const RELEASED: f32 = 0.9;
const APART: f32 = 1.5;
const CREEPING: f32 = 12.0;
const OPEN: (f32, f32) = (50.0, 0.002);
pub const PRESSED: f32 = 0.08;
pub const GUIDES: usize = 96;
pub const FREE: (f32, f32) = (f32::MIN, f32::MAX);
const DASH: f32 = 2.6;
const SPACING: f32 = 4.0;
const NEAREST: f32 = 5.0;
const SHORTEST: f32 = 70.0;
const SIGHT: f32 = 3.6;
const HALF_WIDTH: f32 = 0.30;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Aids {
    pub brake: bool,
    pub steer: bool,
    pub grip: bool,
    pub line: bool,
    pub gears: bool,
    pub keys: bool,
    pub lead: u32,
    pub pits: bool,
    pub auto: bool,
    pub trust: u32,
}

impl Default for Aids {
    fn default() -> Aids {
        Aids { brake: true, steer: false, grip: true, line: true, gears: true, keys: true, lead: 1, pits: true, auto: false, trust: TRUSTED.0 }
    }
}

impl Aids {
    pub fn stage(&self) -> u32 {
        (self.trust.clamp(TRUSTED.0, TRUSTED.1) - TRUSTED.0) / STAGE + 1
    }

    pub fn is_like(&self, other: &Aids) -> bool {
        Aids { auto: self.auto, trust: self.trust, ..*other } == *self
    }

    pub fn learn(&mut self, strayed: f32, lap: Option<f32>, own: f32) {
        self.trust = match strayed {
            astray if astray > STRAYED.1 => self.trust.saturating_sub(DOUBTED),
            astray if astray < STRAYED.0 && lap.is_some_and(|lap| lap < own * KEEPING_UP) => self.trust + GAINED,
            _ => self.trust,
        }
        .clamp(TRUSTED.0, TRUSTED.1);
    }

    pub fn all() -> Aids {
        Aids { brake: true, steer: true, grip: true, line: true, gears: true, keys: true, lead: 1, pits: true, auto: false, trust: TRUSTED.0 }
    }

    pub fn expert() -> Aids {
        Aids { keys: true, lead: 0, ..Aids::none() }
    }

    pub fn none() -> Aids {
        Aids { brake: false, steer: false, grip: false, line: false, gears: false, keys: false, lead: 1, pits: false, auto: false, trust: TRUSTED.0 }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Said {
    #[default]
    Quiet,
    Ready,
    Soon,
    Press,
    Hold,
    Release,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Call {
    pub soon: bool,
    pub now: bool,
    pub still: bool,
    pub spared: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Cue {
    pub said: Said,
    pub rung: u32,
    calling: bool,
    since: f32,
    dark: f32,
    begun: f32,
}

impl Default for Cue {
    fn default() -> Cue {
        Cue { said: Said::Quiet, rung: 0, calling: false, since: 0.0, dark: APART, begun: 0.0 }
    }
}

impl Cue {
    pub fn follow(&mut self, call: Call, pressed: bool, dt: f32) {
        self.begun = if call.now { self.begun + dt } else { 0.0 };
        self.calling = !call.spared && if self.calling { call.still } else { call.now };
        let said = match (self.calling, pressed) {
            (true, true) => Said::Hold,
            (true, false) => Said::Press,
            (false, true) if self.said == Said::Hold || self.said == Said::Release && self.since < RELEASED => Said::Release,
            _ if call.spared && call.soon && (!call.now || self.said == Said::Soon && self.begun < WAITING) => Said::Soon,
            _ if !call.spared && call.soon && self.dark >= APART => Said::Ready,
            _ => Said::Quiet,
        };
        self.since = if said == self.said { self.since + dt } else { 0.0 };
        self.said = said;
        if self.calling && self.dark >= APART {
            self.rung += 1;
        }
        self.dark = if self.calling { 0.0 } else { self.dark + dt };
    }
}

pub fn trusted(car: &Car, ladder: &Ladder, aids: &Aids) -> f32 {
    let share = if aids.brake { ladder.grip(aids.trust.clamp(TRUSTED.0, TRUSTED.1) as f32) * mix(SPARE.0, SPARE.1, smoothstep(15.0, 60.0, car.velocity.length())) } else { crate::rival::LIMIT * MARKED };
    car.pace() * share
}

fn bound(track: &Track, ladder: &Ladder, s: f32, speed: f32, grip: f32) -> f32 {
    let most = ladder.most(s, grip);
    match speed > OPEN.0 {
        true if most > TOP_SPEED - 0.5 => f32::MAX,
        true if (0..5).all(|k| track.at(s + speed * 0.15 * k as f32).curvature.abs() < OPEN.1) => most,
        _ => ladder.speed(s, grip),
    }
}

fn excess(car: &Car, ladder: &Ladder, track: &Track, s: f32, grip: f32, limit: &impl Fn(f32) -> f32, reach: f32) -> f32 {
    let speed = car.velocity.length();
    if speed < CREEPING || car.velocity.dot(track.at(s).tangent) < 0.0 {
        return f32::MIN;
    }
    [0.0, 0.5, 1.0].map(|share| {
        let ahead = s + speed * share * reach;
        speed - bound(track, ladder, ahead, speed, grip).min(limit(ahead))
    }).into_iter().fold(f32::MIN, f32::max)
}

pub fn slowing(car: &Car, ladder: &Ladder, track: &Track, s: f32, grip: f32, limit: impl Fn(f32) -> f32) -> f32 {
    smoothstep(CALLED.0, CALLED.1, excess(car, ladder, track, s, grip, &limit, EARLY))
}

pub fn call(car: &Car, ladder: &Ladder, track: &Track, s: f32, aids: &Aids, limit: impl Fn(f32) -> f32) -> Call {
    let grip = trusted(car, ladder, aids);
    let over = |reach: f32| excess(car, ladder, track, s, grip, &limit, reach);
    let speed = car.velocity.length();
    let shed = if car.controls.brake > PRESSED { (STOPPING.0 + speed * speed * STOPPING.1).min(STOPPING.2) * car.pace() * SLOWED.2 } else { 0.0 };
    Call { soon: over(EARLY) > CALLED.0, now: over(SOON) > CALLED.0, still: over(SLOWED.0) - shed > -SLOWED.1, spared: aids.brake }
}

fn turned_in(car: &Car, track: &Track, place: &Located, leaving: bool) -> f32 {
    let speed = car.velocity.length();
    let across = car.velocity.dot(track.at(place.s).right);
    let there = place.d + across * KEPT.0;
    if leaving || speed < QUICK.0 || there * across <= 0.0 {
        return 0.0;
    }
    let beyond = (there.abs() - track.half_width + KERB).max(0.0) * there.signum();
    let back = (beyond / (KEPT.0 * KEPT.1)).clamp(-KEPT.2, KEPT.2);
    steer_for(back / (speed * speed), speed) * smoothstep(QUICK.0, QUICK.1, speed)
}

fn hot_rear(car: &Car) -> f32 {
    smoothstep(HOT_REAR.0, HOT_REAR.1, car.tyres.heat[2].max(car.tyres.heat[3]))
}

pub fn help(car: &Car, track: &Track, ladder: &Ladder, aids: &Aids, wanted: Controls, limit: Option<f32>) -> Controls {
    help_beside(car, track, ladder, aids, wanted, limit, FREE)
}

pub fn help_beside(car: &Car, track: &Track, ladder: &Ladder, aids: &Aids, wanted: Controls, limit: Option<f32>, free: (f32, f32)) -> Controls {
    let mut given = wanted;
    let typed = aids.keys && wanted.device == Device::Keys;
    let thumbed = aids.keys && wanted.device == Device::Stick;
    if !aids.brake && !aids.steer && !typed && !thumbed {
        return given;
    }
    let place = track.locate(car.position.x, car.position.z, Some(car.track_index()));
    let speed = car.velocity.length();
    let beside = track.lane.filter(|lane| !aids.pits && (-MERGING..lane.end).contains(&lane.along(place.s))).map(|lane| lane.sign());
    let leaving = beside.is_some_and(|side| side * wanted.steer > 0.0 || side * place.d > track.half_width - NEARLY);
    if typed && speed > SETTLED.0 {
        let here = track.at(place.s);
        let along = steer_towards(car, track, &place, 0.0, |s| {
            if leaving {
                return place.d;
            }
            let moved = track.at(s).line - here.line;
            let carried = CARRIED * smoothstep(SWINGING.0, SWINGING.1, (moved / (s - place.s).max(1.0)).abs());
            (place.d + moved * carried).clamp(-track.half_width, track.half_width).clamp(free.0.min(place.d), free.1.max(place.d))
        }).steer;
        let (left, right) = useful_steer(car);
        let sample = track.at(place.s + speed * 0.1);
        let room = if leaving { f32::MAX } else { (track.half_width - place.d * wanted.steer.signum()).max(0.0) / TYPED_ROOM };
        let (most, share, turn) = if leaving { TYPED_ASIDE } else { (TYPED_ACROSS.0, TYPED_ACROSS.1, TYPED_TURN) };
        let across = wanted.steer * most.min(speed * share).min(room);
        let hot = hot_rear(car);
        let hardest = TYPED_PULL.0 * mix(mix(TYPED_PULL.1, 1.0, smoothstep(HELD_ROAD.0, HELD_ROAD.1, car.pace())), TYPED_PULL.2, hot);
        let pull = ((across - car.velocity.dot(here.right)) / TYPED_LAG).clamp(-hardest, hardest);
        let (loose, soon, late) = LOOSE[(aids.lead as usize).min(LOOSE.len() - 1)];
        let bend = (pull / speed).clamp(-turn, turn) / speed - sample.curvature * loose * smoothstep(soon, late, wanted.idle);
        let turning = -car.spin.y - (sample.curvature + bend) * speed;
        let eased = (along * FOLLOWING + steer_for(bend, speed) - turning * mix(CALMING.0, CALMING.1, hot)).clamp(left.min(0.0), right.max(0.0)).clamp(-1.0, 1.0);
        let facing = car.forward().dot(track.at(place.s).right.cross(Vec3::NEG_Y));
        let sliding = car.wheels[2].slip_angle.abs().max(car.wheels[3].slip_angle.abs());
        given.brake *= 1.0 - 0.8 * smoothstep(SLIPPING.0, SLIPPING.1, sliding);
        let tail = (car.wheels[2].slip_angle + car.wheels[3].slip_angle) * 0.5;
        let eased = (eased - (tail - tail.clamp(-CATCHING.0, CATCHING.0)) * CATCHING.1 * mix(1.0, CATCHING_HOT, hot)).clamp(-1.0, 1.0);
        given.steer = mix(wanted.steer, eased, smoothstep(SETTLED.0, SETTLED.1, speed) * smoothstep(0.35, 0.7, facing));
    }
    if thumbed && speed > SETTLED.0 {
        let (left, right) = useful_steer(car);
        let hot = hot_rear(car);
        let gentle = mix(GENTLE.0 * mix(1.0, THUMBED_HOT.0, hot), 1.0, wanted.steer.abs().powi(3));
        let own = wanted.steer * mix(1.0, gentle, smoothstep(GENTLE.1, GENTLE.2, speed));
        let own = (own - turned_in(car, track, &place, leaving)).clamp(-1.0, 1.0);
        let expected = bend_for(own, speed) * speed;
        let turning = -car.spin.y - expected;
        let tail = (car.wheels[2].slip_angle + car.wheels[3].slip_angle) * 0.5;
        let calm = (own - turning * THUMBED * mix(1.0, THUMBED_HOT.1, hot)).clamp(left.min(0.0), right.max(0.0));
        let calm = (calm - (tail - tail.clamp(-CATCHING.0, CATCHING.0)) * CATCHING.1).clamp(-1.0, 1.0);
        given.steer = mix(wanted.steer, calm, smoothstep(SETTLED.0, SETTLED.1, speed));
        given.brake *= 1.0 - 0.8 * smoothstep(SLIPPING.0, SLIPPING.1, car.wheels[2].slip_angle.abs().max(car.wheels[3].slip_angle.abs()));
    }
    if aids.steer && speed > 3.0 {
        let near = (0..5).map(|k| track.at(place.s + speed * 0.25 * k as f32).curvature.abs()).fold(0.0, f32::max);
        let minded = mix(MINDED.0, MINDED.1, smoothstep(ASTRAY.0, ASTRAY.1, (place.d - track.at(place.s).line).abs()));
        let recent = if wanted.steer.abs() > 0.01 { 1.0 } else if wanted.idle > 0.0 { 1.0 - smoothstep(minded, minded + MINDED.2, wanted.idle) } else { 0.0 };
        let kept = recent * (1.0 - smoothstep(TURNING.0, TURNING.1, near));
        let guidance = mix(1.0, GUIDANCE, wanted.steer.abs().min(1.0));
        let led = mix(wanted.steer, steer_back(car, track, &place, free, kept).steer, guidance);
        let bend = (0..14).map(|k| track.at(place.s + speed * 0.25 * k as f32).curvature.abs()).fold(0.0, f32::max);
        let facing = car.forward().dot(track.at(place.s).right.cross(Vec3::NEG_Y));
        let chosen = (1.0 - smoothstep(BENT.0, BENT.1, bend)) * smoothstep(0.15, 0.8, wanted.steer.abs()) * smoothstep(0.6, 0.9, facing) * smoothstep(HELD.0, HELD.1, wanted.held.abs()) * smoothstep(PULLING.0, PULLING.1, speed);
        let aside = if chosen > 0.0 { steer_aside(car, track, &place, free, wanted.steer.clamp(-1.0, 1.0)).steer } else { led };
        let most = steer_for((TYPED_TURN / speed).min(CROSSING / (speed * speed)), speed);
        given.steer = (led + ((aside - led) * chosen).clamp(-most, most) - turned_in(car, track, &place, leaving)).clamp(-1.0, 1.0);
    }
    if aids.brake {
        let grip = trusted(car, ladder, aids);
        let safe = [0.10, 0.30].map(|ahead| bound(track, ladder, place.s + speed * ahead, speed, grip)).into_iter().fold(limit.unwrap_or(f32::MAX) * UNDER, f32::min);
        let over = speed - safe;
        if over > 0.0 {
            given.throttle = 0.0;
            given.brake = wanted.brake.max((over * EASING).clamp(0.0, 1.0));
        } else {
            given.throttle = wanted.throttle.min((-over * 0.5 + 0.5).clamp(0.0, 1.0));
        }
    }
    given
}

pub fn guide(track: &Track, ladder: &Ladder, s: f32, speed: f32, grip: f32, limit: impl Fn(f32) -> f32) -> Vec<Mark> {
    let sight = (speed * SIGHT).clamp(SHORTEST, GUIDES as f32 * SPACING);
    let first = ((s + NEAREST) / SPACING).ceil();
    let count = ((sight / SPACING) as usize).min(GUIDES);
    let spot = |s: f32| -> (Vec3, Vec3) {
        let sample = track.at(s);
        let place = sample.pos + sample.right * sample.line;
        (Vec3::new(place.x, track.ground(place.x, place.z, None).0, place.z), sample.right * HALF_WIDTH)
    };
    (0..count)
        .map(|k| {
            let from = (first + k as f32) * SPACING;
            let away = from - s;
            let ((a, left), (b, right)) = (spot(from), spot(from + DASH));
            let shown = smoothstep(sight, sight * 0.6, away) * smoothstep(NEAREST - 1.0, NEAREST + 8.0, away) * 0.85;
            let over = speed - bound(track, ladder, from, speed, grip).min(limit(from));
            Mark {
                from: a.into(),
                kind: Print::Guide as u32 as f32,
                to: b.into(),
                along: smoothstep(-1.0, 9.0, over),
                sides: [left.into(), right.into()],
                strengths: [shown; 2],
            }
        })
        .collect()
}
