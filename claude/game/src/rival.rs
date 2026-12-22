use crate::driver::steer_along;
use crate::sim::{cornering, pull, stopping, Car, Controls};
use crate::track::{mix, smoothstep, Track};
use std::sync::Arc;

pub const HARDEST: f32 = 100.0;
const SLOWEST: f32 = 1.12;
const LIMIT: f32 = 0.88;
const TOP_SPEED: f32 = 95.0;
const BEND_REACH: usize = 6;

pub struct Pace {
    pub difficulty: f32,
    pub grip: f32,
    pub lap: f32,
    speed: Vec<f32>,
    step: f32,
}

impl Pace {
    pub fn new(track: &Track, difficulty: f32) -> Pace {
        let difficulty = difficulty.clamp(0.0, HARDEST);
        let bend = bends(track);
        let (best, fastest) = plan(track, &bend, LIMIT);
        let wanted = fastest * mix(SLOWEST, 1.0, difficulty / HARDEST);
        let (mut low, mut high) = (0.3, LIMIT);
        let mut found = (best, fastest);
        while high - low > 0.002 && difficulty < HARDEST {
            let middle = (low + high) * 0.5;
            found = plan(track, &bend, middle);
            if found.1 > wanted {
                low = middle;
            } else {
                high = middle;
            }
        }
        Pace { difficulty, grip: high, lap: found.1, speed: found.0, step: track.step }
    }

    pub fn at(&self, s: f32) -> f32 {
        let n = self.speed.len();
        let place = s.rem_euclid(n as f32 * self.step) / self.step;
        let i = place as usize % n;
        mix(self.speed[i], self.speed[(i + 1) % n], place.fract())
    }
}

fn bends(track: &Track) -> Vec<f32> {
    let n = track.samples.len();
    let line = |i: usize| track.samples[i % n].line_pos;
    (0..n)
        .map(|i| {
            let (a, b, c) = (line(i + n - BEND_REACH), line(i), line(i + BEND_REACH));
            let (u, v) = (b - a, c - b);
            2.0 * (u.x * v.z - u.z * v.x).abs() / (u.length() * v.length() * (c - a).length()).max(1e-3)
        })
        .collect()
}

fn plan(track: &Track, bend: &[f32], grip: f32) -> (Vec<f32>, f32) {
    let n = bend.len();
    let mut speed: Vec<f32> = bend
        .iter()
        .map(|&k| {
            let (mut low, mut high) = (4.0, TOP_SPEED);
            for _ in 0..14 {
                let v = (low + high) * 0.5;
                if v * v * k > cornering(v) * grip {
                    high = v;
                } else {
                    low = v;
                }
            }
            low
        })
        .collect();
    let climb: Vec<f32> = (0..n)
        .map(|i| {
            let (a, b) = (track.samples[(i + n - 3) % n].pos, track.samples[(i + 3) % n].pos);
            9.81 * (b.y - a.y) / a.distance(b).max(0.1)
        })
        .collect();
    let spare = |v: f32, k: f32| (1.0 - (v * v * k / (cornering(v) * grip)).min(1.0).powi(2)).sqrt();
    for _ in 0..2 {
        for i in 0..n {
            let (v, next) = (speed[i], (i + 1) % n);
            let gain = pull(v).min(cornering(v) * grip * 0.5 * spare(v, bend[i])) - climb[i];
            speed[next] = speed[next].min((v * v + 2.0 * gain * track.step).max(1.0).sqrt());
        }
        for i in (0..n).rev() {
            let next = (i + 1) % n;
            let v = speed[next];
            let loss = stopping(v) * grip * spare(v, bend[next]).max(0.12) + climb[i];
            speed[i] = speed[i].min((v * v + 2.0 * loss.max(0.5) * track.step).sqrt());
        }
    }
    let lap = (0..n).map(|i| 2.0 * track.step / (speed[i] + speed[(i + 1) % n])).sum();
    (speed, lap)
}

pub struct Rival {
    pub pace: Arc<Pace>,
    seed: u32,
    corner: u32,
    nerve: f32,
}

impl Rival {
    pub fn new(pace: Arc<Pace>, seed: u32) -> Rival {
        Rival { pace, seed, corner: u32::MAX, nerve: 1.0 }
    }

    pub fn drive(&mut self, car: &Car, track: &Track) -> Controls {
        let located = track.locate(car.position.x, car.position.z, Some(car.track_index()));
        self.settle(located.s);
        let speed = car.velocity.length();
        let pace = &self.pace;
        let target = pace.at(located.s + speed * 0.12) * self.nerve;
        let soon = pace.at(located.s + speed * 0.30) * self.nerve;
        let brake = ((speed - target.min(soon + 1.0)) * 0.35).clamp(0.0, 1.0);
        let demand = (soon.max(target) - speed) * 0.5 + (soon - target).max(0.0) * 2.0;
        let mut controls = steer_along(car, track, located.s);
        if speed - target > 0.4 {
            controls.brake = brake;
            controls.throttle = 0.0;
        } else {
            controls.brake = 0.0;
            controls.throttle *= demand.clamp(0.0, (0.30 + speed / 16.0).min(1.0));
        }
        controls
    }

    fn settle(&mut self, s: f32) {
        let corner = (s / 250.0) as u32;
        if corner == self.corner {
            return;
        }
        self.corner = corner;
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let luck = (self.seed >> 8) as f32 / (1u32 << 24) as f32;
        let wobble = mix(0.035, 0.006, smoothstep(0.0, HARDEST, self.pace.difficulty));
        self.nerve = 1.0 - luck * luck * wobble;
    }
}
