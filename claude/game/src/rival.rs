use crate::driver::steer_along;
use crate::sim::{cornering, pull, stopping, Car, Controls, TICK};
use crate::track::{mix, smoothstep, Track};
use std::sync::Arc;

pub const HARDEST: f32 = 100.0;
const SLOWEST: f32 = 1.22;
const LIMIT: f32 = 0.95;
const TOP_SPEED: f32 = 99.0;
const LENGTH: f32 = 5.3;
const WIDTH: f32 = 1.95;
const BESIDE: f32 = 2.7;
const APART: f32 = 2.35;
const ROOM: f32 = 1.3;
const DRIFT: f32 = 3.0;
const FORESIGHT: f32 = 0.45;
const OFF_LINE: f32 = 0.05;
const EASY_BRAKING: f32 = 9.0;
const WASH: f32 = 0.05;
const COMMIT: f32 = 1.2;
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

#[derive(Clone, Copy, Debug)]
pub struct Near {
    pub s: f32,
    pub d: f32,
    pub speed: f32,
    pub drift: f32,
}

pub struct Rival {
    pub pace: Arc<Pace>,
    seed: u32,
    corner: u32,
    nerve: f32,
    shift: f32,
    aim: f32,
    wait: f32,
    settled: bool,
}

impl Rival {
    pub fn new(pace: Arc<Pace>, seed: u32) -> Rival {
        Rival { pace, seed, corner: u32::MAX, nerve: 1.0, shift: 0.0, aim: 0.0, wait: 0.0, settled: false }
    }

    pub fn alone(&mut self, car: &Car, track: &Track) -> Controls {
        self.drive(car, track, &[], 0)
    }

    pub fn drive(&mut self, car: &Car, track: &Track, near: &[Near], me: usize) -> Controls {
        let located = track.locate(car.position.x, car.position.z, Some(car.track_index()));
        self.settle(located.s);
        if !self.settled {
            self.settled = true;
            self.shift = located.d - track.at(located.s).line;
        }
        let speed = car.velocity.length();
        let limit = self.look(track, near, me, located.s, located.d, speed);
        let drift = (0.4 + speed * 0.10).min(DRIFT) * TICK;
        self.shift += (self.aim - self.shift).clamp(-drift, drift);
        let care = (1.0 - OFF_LINE * (self.shift.abs() / 4.0).min(1.0)) * (1.0 - WASH * car.tow);
        let pace = &self.pace;
        let target = (pace.at(located.s + speed * 0.12) * self.nerve * care).min(limit);
        let soon = (pace.at(located.s + speed * 0.30) * self.nerve * care).min(limit);
        let mut controls = steer_along(car, track, &located, self.shift);
        if speed - target > 0.4 {
            controls.brake = ((speed - target.min(soon + 1.0)) * 0.35).clamp(0.0, 1.0);
            controls.throttle = 0.0;
        } else {
            let demand = (soon.max(target) - speed) * 0.5 + (soon - target).max(0.0) * 2.0;
            controls.throttle *= demand.clamp(0.0, (0.30 + speed / 16.0).min(1.0));
        }
        controls
    }

    fn look(&mut self, track: &Track, near: &[Near], me: usize, s: f32, d: f32, speed: f32) -> f32 {
        self.wait = (self.wait - TICK).max(0.0);
        let line = track.at(s + speed * 0.5).line;
        let room = track.half_width - ROOM;
        let gap = |other: &Near| (other.s - s + track.length * 1.5).rem_euclid(track.length) - track.length * 0.5;
        let others = || near.iter().enumerate().filter(move |(k, _)| *k != me).map(|(_, o)| (gap(o), o));
        let mut wanted = line + if self.wait > 0.0 { self.aim } else { 0.0 };
        let sight = 14.0 + speed * 0.9;
        let ahead = others()
            .filter(|(g, o)| *g > LENGTH * 0.9 && *g < sight && (o.d - d).abs() < 3.2)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((g, other)) = ahead {
            let closing = speed - other.speed;
            let free = self.pace.at(s + speed * 0.3) * self.nerve;
            let quicker = free > other.speed + 1.5 || other.speed < 8.0;
            if quicker && self.wait <= 0.0 && g < 10.0 + speed * 0.5 + closing.max(0.0) * 2.5 {
                let side = |sign: f32| {
                    let lane = other.d + sign * BESIDE;
                    let taken = others().any(|(h, o)| h > -LENGTH - 2.0 && h < g + LENGTH && (o.d - lane).abs() < BESIDE - 0.3);
                    (lane.abs() <= room && !taken).then_some((lane - d).abs())
                };
                let choice = [-1.0, 1.0]
                    .into_iter()
                    .filter_map(|sign| side(sign).map(|cost| (cost, sign)))
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, sign)) = choice {
                    wanted = other.d + sign * BESIDE;
                    self.wait = COMMIT;
                }
            }
        }
        let mut lane = wanted.clamp(-room.max(line.abs()), room.max(line.abs()));
        for (g, other) in others().filter(|(g, _)| g.abs() < LENGTH + 2.5) {
            if (other.d - d).abs() > WIDTH * 0.8 || g.abs() < LENGTH * 0.8 {
                let soon = other.d + other.drift * FORESIGHT;
                if other.d > d {
                    lane = lane.min(other.d.min(soon) - APART);
                } else {
                    lane = lane.max(other.d.max(soon) + APART);
                }
            }
        }
        let lane = lane.clamp(-room.max(line.abs()), room.max(line.abs()));
        self.aim = lane - line;
        let (left, right) = (d.min(lane) - WIDTH - 0.25, d.max(lane) + WIDTH + 0.25);
        others()
            .filter(|(g, o)| *g > LENGTH * 0.8 && *g < sight * 1.3 && o.d > left && o.d < right)
            .map(|(g, o)| {
                let clear = (o.d - d).abs() > WIDTH + 0.25 && (o.d - lane).abs() > WIDTH + 0.25;
                let slack = g - LENGTH - 0.8;
                let safe = (o.speed.powi(2) + 2.0 * EASY_BRAKING * slack.max(0.0)).sqrt();
                match slack < 1.5 && !clear {
                    true => safe.min(o.speed - 1.0),
                    false => safe,
                }
            })
            .fold(f32::MAX, f32::min)
            .max(0.0)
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
