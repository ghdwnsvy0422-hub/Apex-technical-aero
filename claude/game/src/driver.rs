use crate::sim::{Car, Controls, Device};
use crate::track::{smoothstep, Track};
use glam::Vec3;

pub fn autopilot(car: &Car, track: &Track) -> Controls {
    let speed = car.velocity.length();
    let located = track.locate(car.position.x, car.position.z, Some(car.track_index()));
    let target = track.at(located.s + speed * 0.45).speed;
    let braking_target = track.at(located.s + speed * 0.20).speed;
    let planned = target - track.at(located.s).speed;

    let aim = track.at(located.s + (speed * 0.62).clamp(14.0, 75.0)).line_pos;
    let mut to_aim = aim - car.position;
    to_aim.y = 0.0;
    let forward = car.forward();
    let right = forward.cross(Vec3::Y).normalize();
    let steer = (to_aim.normalize_or_zero().dot(right) * 2.6).clamp(-1.0, 1.0);

    let brake = if speed < braking_target + 0.6 {
        0.0
    } else {
        ((speed - braking_target) * 0.22).clamp(0.0, 1.0)
    };
    let mut throttle = 0.0;
    if brake <= 0.0 && speed < target - 0.2 {
        let demand = (target - speed) * 0.30 + planned.max(0.0) * 3.0;
        throttle = demand.clamp(0.0, (0.28 + speed / 16.0).min(1.0));
    }
    if speed > 5.0 {
        let drift = car.velocity.normalize().dot(right).asin().abs();
        throttle *= 1.0 - smoothstep(0.052, 0.079, drift);
    }
    Controls { throttle, brake, steer, ..Default::default() }
}

#[derive(Default)]
pub struct Smoother {
    current: Controls,
}

fn approach(value: f32, target: f32, step: f32) -> f32 {
    value + (target - value).clamp(-step, step)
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
        };
        self.current
    }
}

pub struct LapTimer {
    pub lap: u32,
    pub current: f32,
    pub last: Option<f32>,
    pub best: Option<f32>,
    pub valid: bool,
    progress: f32,
    previous: f32,
}

impl LapTimer {
    pub fn new(s: f32) -> LapTimer {
        LapTimer {
            lap: 0,
            current: 0.0,
            last: None,
            best: None,
            valid: false,
            progress: 0.0,
            previous: s,
        }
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
        if delta < -0.02 {
            self.valid = false;
        }
        if crossed {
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
