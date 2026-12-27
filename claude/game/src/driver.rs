use crate::sim::{steer_lock, Car, Controls, Device};
use crate::track::{mix, smoothstep, Located, Track};
use glam::Vec3;

const TURNING_IN_PLACE: (f32, f32) = (7.0, 12.0);
const WHEELBASE: f32 = 3.4;
const DOWNHILL: f32 = 9.81 * 2.0;
const UNDERSTEER: f32 = 0.0006;
const SLIDE_CATCH: f32 = 0.22;
const STRAY: f32 = 0.16;
const LINE_ROOM: f32 = 1.3;
const RETREAT: f32 = 3.0;
const MARK: f32 = 10.0;
const HOLDING: f32 = 0.3;
const BRISK: f32 = 60.0;
const ASIDE: (f32, f32) = (0.6, 3.4);
const ASTRAY: f32 = 3.0;
const REJOINING: (f32, f32) = (1.3, 0.6);
const FLOWING: (f32, f32) = (25.0, 45.0);
pub const SECTORS: usize = 3;

pub fn autopilot(car: &Car, track: &Track) -> Controls {
    let speed = car.velocity.length();
    let located = track.locate(car.position.x, car.position.z, Some(car.track_index()));
    let target = track.at(located.s + speed * 0.45).speed;
    let braking_target = track.at(located.s + speed * 0.20).speed;
    let planned = target - track.at(located.s).speed;
    let mut controls = steer_along(car, track, &located, 0.0);

    controls.brake = if speed < braking_target + 0.6 {
        0.0
    } else {
        ((speed - braking_target) * 0.22).clamp(0.0, 1.0)
    };
    if controls.brake <= 0.0 && speed < target - 0.2 {
        let demand = (target - speed) * 0.30 + planned.max(0.0) * 3.0;
        controls.throttle *= demand.clamp(0.0, (0.28 + speed / 16.0).min(1.0));
    } else {
        controls.throttle = 0.0;
    }
    controls
}

pub fn steer_for(bend: f32, speed: f32) -> f32 {
    (WHEELBASE * bend).atan() * (1.0 + speed * speed * UNDERSTEER) / steer_lock(speed)
}

pub fn bend_for(steer: f32, speed: f32) -> f32 {
    (steer * steer_lock(speed) / (1.0 + speed * speed * UNDERSTEER)).tan() / WHEELBASE
}

pub fn steer_along(car: &Car, track: &Track, place: &Located, shift: f32) -> Controls {
    steer_towards(car, track, place, 0.0, |s| {
        let line = track.at(s).line;
        let room = (track.half_width - LINE_ROOM).max(line.abs());
        (line + shift).clamp(-room, room)
    })
}

pub fn steer_back(car: &Car, track: &Track, place: &Located, free: (f32, f32), kept: f32) -> Controls {
    let off = place.d - track.at(place.s).line;
    let far = smoothstep(ASTRAY, ASTRAY + 1.5, off.abs()) * smoothstep(FLOWING.0, FLOWING.1, car.velocity.length());
    let shift = mix(off.clamp(-ASTRAY, ASTRAY) * 0.8, off - REJOINING.0 * off.signum(), far);
    let shift = mix(shift, off, kept * (1.0 - smoothstep(track.half_width - 1.0, track.half_width, place.d.abs())));
    let calm = mix(ASTRAY, REJOINING.1, far);
    steer_towards(car, track, place, 0.0, |s| {
        let line = track.at(s).line;
        let room = (track.half_width - LINE_ROOM).max(line.abs()).max(place.d.abs().min(track.half_width) * far);
        let between = if free.0 > free.1 { (free.0 + free.1) * 0.5 } else { (line + shift).clamp(free.0, free.1) };
        let wanted = between.clamp(-room, room);
        if s == place.s { wanted.clamp(place.d - calm, place.d + calm) } else { wanted }
    })
}

pub fn steer_aside(car: &Car, track: &Track, place: &Located, free: (f32, f32), share: f32) -> Controls {
    let edge = (track.half_width - LINE_ROOM) * share.signum();
    let pace = (car.velocity.length() / BRISK).clamp(0.15, 1.0);
    steer_towards(car, track, place, 0.0, |s| {
        let line = track.at(s).line;
        let wanted = mix(line, edge, share.abs());
        let wanted = if free.0 > free.1 { (free.0 + free.1) * 0.5 } else { wanted.clamp(free.0, free.1) };
        let calm = if s == place.s { ASIDE.0 } else { ASIDE.1 } * share.abs() * pace;
        wanted.clamp(place.d - calm, place.d + calm)
    })
}

pub fn steer_towards(car: &Car, track: &Track, place: &Located, close: f32, path: impl Fn(f32) -> f32) -> Controls {
    let s = place.s;
    let speed = car.velocity.length();
    let bend = (-10..9).map(|k| track.at(s + k as f32 * 4.0).curvature.abs()).fold(0.0, f32::max);
    let tight = smoothstep(0.010, 0.022, bend).max(close);
    let reach = mix((speed * 0.62).clamp(14.0, 75.0), (speed * 0.34).clamp(6.5, 24.0), tight);
    let ahead = track.at(s + reach);
    let aim = ahead.pos + ahead.right * path(s + reach);
    let mut to_aim = aim - car.position;
    to_aim.y = 0.0;
    let forward = car.forward();
    let right = forward.cross(Vec3::Y).normalize();
    let across = to_aim.normalize_or_zero().dot(right);
    let pursuit = steer_for(2.0 * across / to_aim.length().max(1.0), speed);
    let wanted = 2.0 * across / to_aim.length().max(1.0) * speed;
    let slide = -car.spin.y - wanted;
    let astray = (place.d - path(s)).clamp(-3.0, 3.0);
    let downhill = WHEELBASE * UNDERSTEER * DOWNHILL * track.at(s).bank.sin() / steer_lock(speed);
    let steer = (mix(across * 2.6, pursuit - slide * SLIDE_CATCH, tight) - astray * STRAY - downhill).clamp(-1.0, 1.0);

    let mut throttle = 1.0;
    if speed > 5.0 {
        let drift = car.velocity.normalize().dot(right).clamp(-1.0, 1.0).asin().abs();
        throttle *= 1.0 - smoothstep(0.052, 0.079, drift) * smoothstep(TURNING_IN_PLACE.0, TURNING_IN_PLACE.1, speed);
        throttle *= 1.0 - 0.75 * tight * smoothstep(0.25, 0.75, pursuit.abs());
    }
    Controls { throttle, steer, ..Default::default() }
}

#[derive(Default)]
pub struct Smoother {
    current: Controls,
}

fn approach(value: f32, target: f32, step: f32) -> f32 {
    value + (target - value).clamp(-step, step)
}

pub fn held(before: f32, steer: f32, dt: f32) -> f32 {
    match steer {
        steer if steer.abs() < HOLDING => 0.0,
        steer if steer * before < 0.0 => 0.0,
        steer => before + steer.signum() * dt,
    }
}

impl Smoother {
    pub fn advance(&mut self, target: Controls, dt: f32) -> Controls {
        let returning = target.steer.abs() < 0.01 || target.steer * self.current.steer < 0.0;
        let (steer, pedal) = match target.device {
            Device::Keys => (if returning { 7.0 } else { 4.0 }, 8.0),
            Device::Stick => (12.0, 25.0),
            Device::Wheel => (f32::INFINITY, f32::INFINITY),
        };
        self.current = Controls {
            steer: approach(self.current.steer, target.steer, steer * dt),
            throttle: approach(self.current.throttle, target.throttle, pedal * dt),
            brake: approach(self.current.brake, target.brake, pedal * dt),
            device: target.device,
            boost: target.boost,
            back: target.back,
            held: held(self.current.held, target.steer, dt),
            idle: if target.steer.abs() < 0.01 { self.current.idle + dt } else { 0.0 },
            typed: target.device == Device::Keys,
        };
        self.current
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Split {
    pub seconds: f32,
    pub quickest: bool,
}

pub struct LapTimer {
    pub lap: u32,
    pub current: f32,
    pub last: Option<f32>,
    pub clean: Option<f32>,
    pub best: Option<f32>,
    pub valid: bool,
    progress: f32,
    previous: f32,
    retreat: f32,
    pub sectors: [Option<Split>; SECTORS],
    quickest: [Option<f32>; SECTORS],
    marks: Vec<f32>,
    record: Vec<f32>,
    entered: f32,
}

impl LapTimer {
    pub fn new(s: f32) -> LapTimer {
        LapTimer {
            lap: 0,
            current: 0.0,
            last: None,
            clean: None,
            best: None,
            valid: false,
            progress: 0.0,
            previous: s,
            retreat: 0.0,
            sectors: [None; SECTORS],
            quickest: [None; SECTORS],
            marks: Vec::new(),
            record: Vec::new(),
            entered: 0.0,
        }
    }

    pub fn marks(&self) -> &[f32] {
        &self.record
    }

    pub fn recall(&mut self, marks: Vec<f32>) {
        self.record = marks;
    }

    pub fn goal(&self) -> Option<f32> {
        self.record.last().copied()
    }

    pub fn delta(&self) -> Option<f32> {
        let place = (self.progress / MARK).max(0.0);
        let k = place as usize;
        let (before, after) = (self.record.get(k)?, self.record.get(k + 1)?);
        Some(self.current - mix(*before, *after, place.fract()))
    }

    fn split(&mut self, k: usize) {
        let seconds = self.current - self.entered;
        let quickest = self.valid && self.quickest[k].is_some_and(|best| seconds < best);
        if self.valid {
            self.quickest[k] = Some(self.quickest[k].map_or(seconds, |best| best.min(seconds)));
        }
        if k == 0 {
            self.sectors = [None; SECTORS];
        }
        self.sectors[k] = Some(Split { seconds, quickest });
        self.entered = self.current;
    }

    pub fn advance(&mut self, s: f32, length: f32, dt: f32) {
        let mut delta = s - self.previous;
        if delta < -length * 0.5 {
            delta += length;
        } else if delta > length * 0.5 {
            delta -= length;
        }
        let crossed = delta > 0.0 && s < self.previous;
        self.previous = s;
        self.progress += delta;
        self.current += dt;
        self.retreat = (self.retreat - delta).max(0.0);
        if self.retreat > RETREAT {
            self.valid = false;
        }
        if self.lap > 0 && !crossed {
            while self.marks.len() as f32 * MARK <= self.progress {
                self.marks.push(self.current);
            }
            for k in 1..SECTORS {
                let line = length * k as f32 / SECTORS as f32;
                if self.progress >= line && self.progress - delta < line && self.current > self.entered {
                    self.split(k - 1);
                }
            }
        }
        if crossed {
            if self.lap > 0 && self.sectors[SECTORS - 2].is_some() {
                self.split(SECTORS - 1);
            }
            self.entered = 0.0;
            if self.valid && self.goal().is_none_or(|goal| self.current < goal) && self.progress > length * 0.95 {
                self.marks.push(self.current);
                self.record = std::mem::take(&mut self.marks);
            }
            self.marks.clear();
            self.clean = Some(self.current).filter(|_| self.valid && self.progress > length * 0.95);
            if self.valid && self.progress > length * 0.95 {
                self.last = Some(self.current);
                self.best = Some(self.best.map_or(self.current, |best| best.min(self.current)));
            }
            self.lap += 1;
            self.current = 0.0;
            self.progress = 0.0;
            self.valid = true;
        }
    }
}
