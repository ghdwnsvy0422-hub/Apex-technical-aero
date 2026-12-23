use crate::driver::{steer_along, steer_towards};
use crate::pits::Lane;
use crate::setup::Tune;
use crate::sim::{cornering, pull_with, stopping, Car, Controls, TICK};
use crate::track::{mix, smoothstep, Located, Track};
use std::sync::Arc;

pub const HARDEST: f32 = 100.0;
const SLOWEST: f32 = 1.22;
pub const LIMIT: f32 = 0.95;
const LOWEST: f32 = 0.24;
const RUNGS: usize = 24;
const TOP_SPEED: f32 = 99.0;
const LENGTH: f32 = 5.3;
const WIDTH: f32 = 1.95;
const BESIDE: f32 = 2.7;
const APART: f32 = 2.35;
const ROOM: f32 = 1.3;
const DRIFT: f32 = 3.0;
const BOOSTING: f32 = 50.0;
const STRAIGHT: f32 = 0.0022;
const FRESH_MOTOR: f32 = 0.84;
const TIRED_MOTOR: f32 = 0.10;
const FORESIGHT: f32 = 0.45;
const OFF_LINE: f32 = 0.05;
const EASY_BRAKING: f32 = 9.0;
const WASH: f32 = 0.05;
const COMMIT: f32 = 1.2;
pub const LAPPED: f32 = 0.6;
const BEND_REACH: usize = 6;

pub struct Pace {
    pub difficulty: f32,
    pub grip: f32,
    pub lap: f32,
    ladder: Arc<Ladder>,
}

pub struct Ladder {
    pub length: f32,
    step: f32,
    rungs: Vec<(Vec<f32>, f32)>,
}

pub struct Course {
    pub length: f32,
    step: f32,
    bend: Vec<f32>,
    climb: Vec<f32>,
}

impl Course {
    pub fn new(track: &Track) -> Course {
        let n = track.samples.len();
        let climb = (0..n)
            .map(|i| {
                let (a, b) = (track.samples[(i + n - 3) % n].pos, track.samples[(i + 3) % n].pos);
                9.81 * (b.y - a.y) / a.distance(b).max(0.1)
            })
            .collect();
        Course { length: track.length, step: track.step, bend: bends(track), climb }
    }

    pub fn ladder(&self, tune: &Tune) -> Ladder {
        let rungs = (0..RUNGS).map(|k| self.plan(mix(LOWEST, LIMIT, k as f32 / (RUNGS - 1) as f32), tune, FRESH_MOTOR)).collect();
        Ladder { length: self.length, step: self.step, rungs }
    }

    pub fn lap(&self, tune: &Tune) -> f32 {
        self.plan(LIMIT, tune, TIRED_MOTOR).1
    }

    pub fn straights(&self, longest: f32) -> usize {
        let n = self.bend.len();
        let Some(corner) = self.bend.iter().position(|k| *k > STRAIGHT) else { return 1 };
        let (mut run, mut found) = (0, 0);
        for i in 1..=n {
            if self.bend[(corner + i) % n] > STRAIGHT {
                found += (run as f32 * self.step > longest) as usize;
                run = 0;
            } else {
                run += 1;
            }
        }
        found
    }

    fn plan(&self, grip: f32, tune: &Tune, motor: f32) -> (Vec<f32>, f32) {
        let (bend, climb, step) = (&self.bend, &self.climb, self.step);
        let n = bend.len();
        let mut speed: Vec<f32> = bend
            .iter()
            .map(|&k| {
                let (mut low, mut high) = (4.0, TOP_SPEED);
                for _ in 0..14 {
                    let v = (low + high) * 0.5;
                    if v * v * k > cornering(v, tune) * grip {
                        high = v;
                    } else {
                        low = v;
                    }
                }
                low
            })
            .collect();
        let spare = |v: f32, k: f32| (1.0 - (v * v * k / (cornering(v, tune) * grip)).min(1.0).powi(2)).sqrt();
        for _ in 0..2 {
            for i in 0..n {
                let (v, next) = (speed[i], (i + 1) % n);
                let gain = pull_with(v, tune, motor).min(cornering(v, tune) * grip * 0.5 * spare(v, bend[i])) - climb[i];
                speed[next] = speed[next].min((v * v + 2.0 * gain * step).max(1.0).sqrt());
            }
            for i in (0..n).rev() {
                let next = (i + 1) % n;
                let v = speed[next];
                let loss = stopping(v, tune) * grip * spare(v, bend[next]).max(0.12) + climb[i];
                speed[i] = speed[i].min((v * v + 2.0 * loss.max(0.5) * step).sqrt());
            }
        }
        let lap = (0..n).map(|i| 2.0 * step / (speed[i] + speed[(i + 1) % n])).sum();
        (speed, lap)
    }
}

impl Ladder {
    pub fn new(track: &Track) -> Ladder {
        Ladder::tuned(track, &Tune::default())
    }

    pub fn tuned(track: &Track, tune: &Tune) -> Ladder {
        Course::new(track).ladder(tune)
    }

    fn between(&self, grip: f32) -> (&(Vec<f32>, f32), &(Vec<f32>, f32), f32) {
        let place = ((grip - LOWEST) / (LIMIT - LOWEST) * (RUNGS - 1) as f32).clamp(0.0, (RUNGS - 1) as f32);
        let k = (place as usize).min(RUNGS - 2);
        (&self.rungs[k], &self.rungs[k + 1], place - k as f32)
    }

    pub fn lap(&self, share: f32) -> f32 {
        let (low, high, t) = self.between(LIMIT * share);
        mix(low.1, high.1, t)
    }

    pub fn speed(&self, s: f32, grip: f32) -> f32 {
        let (low, high, t) = self.between(grip);
        let n = low.0.len();
        let place = s.rem_euclid(n as f32 * self.step) / self.step;
        let i = place as usize % n;
        let j = (i + 1) % n;
        let f = place.fract();
        mix(mix(low.0[i], low.0[j], f), mix(high.0[i], high.0[j], f), t)
    }

    pub fn fastest(&self, s: f32) -> f32 {
        self.speed(s, LIMIT)
    }

    pub fn pace(self: &Arc<Self>, difficulty: f32) -> Pace {
        let difficulty = difficulty.clamp(0.0, HARDEST);
        let wanted = self.lap(1.0) * mix(SLOWEST, 1.0, difficulty / HARDEST);
        let k = (1..RUNGS - 1).find(|k| self.rungs[*k].1 <= wanted).unwrap_or(RUNGS - 1);
        let (slow, fast) = (self.rungs[k - 1].1, self.rungs[k].1);
        let place = (k - 1) as f32 + ((slow - wanted) / (slow - fast).max(1e-4)).clamp(0.0, 1.0);
        Pace { difficulty, grip: mix(LOWEST, LIMIT, place / (RUNGS - 1) as f32), lap: wanted, ladder: self.clone() }
    }
}

impl Pace {
    pub fn new(track: &Track, difficulty: f32) -> Pace {
        Arc::new(Ladder::new(track)).pace(difficulty)
    }

    pub fn at(&self, s: f32) -> f32 {
        self.with(s, 1.0)
    }

    pub fn with(&self, s: f32, share: f32) -> f32 {
        self.ladder.speed(s, self.grip * share)
    }
}

fn done(near: &[Near], me: usize) -> f32 {
    near.get(me).map_or(f32::MIN, |own| own.distance)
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

#[derive(Clone, Copy, Debug)]
pub struct Near {
    pub s: f32,
    pub d: f32,
    pub speed: f32,
    pub drift: f32,
    pub distance: f32,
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
        let limit = self.look(track, near, me, &located, speed, car.pace());
        let drift = (0.4 + speed * 0.10).min(DRIFT) * TICK;
        self.shift += (self.aim - self.shift).clamp(-drift, drift);
        let care = (1.0 - OFF_LINE * (self.shift.abs() / 4.0).min(1.0)) * (1.0 - WASH * car.tow);
        let pace = &self.pace;
        let tyres = car.pace();
        let target = (pace.with(located.s + speed * 0.12, tyres) * self.nerve * care).min(limit);
        let soon = (pace.with(located.s + speed * 0.30, tyres) * self.nerve * care).min(limit);
        let mut controls = steer_along(car, track, &located, self.shift);
        if speed - target > 0.4 {
            controls.brake = ((speed - target.min(soon + 1.0)) * 0.35).clamp(0.0, 1.0);
            controls.throttle = 0.0;
        } else {
            let demand = (soon.max(target) - speed) * 0.5 + (soon - target).max(0.0) * 2.0;
            controls.throttle *= demand.clamp(0.0, (0.30 + speed / 16.0).min(1.0));
            controls.boost = speed > BOOSTING && (car.tow > 0.15 || near.iter().any(|o| (-18.0..0.0).contains(&(o.distance - done(near, me)))));
        }
        controls
    }

    pub fn visit(&mut self, car: &Car, track: &Track, lane: &Lane, stall: Option<usize>, near: &[Near], me: usize) -> Controls {
        let located = track.locate(car.position.x, car.position.z, Some(car.track_index()));
        self.settled = false;
        let along = lane.along(located.s);
        let speed = car.velocity.length();
        let drift = DRIFT * TICK;
        self.shift -= self.shift.clamp(-drift, drift);
        let shift = if along < 0.0 { self.shift } else { 0.0 };
        let path = |s: f32| lane.path(lane.along(s), track.at(s).line, track.half_width, stall) + shift;
        let mut controls = steer_towards(car, track, &located, (along > -20.0) as u8 as f32, path);
        let queue = near
            .iter()
            .enumerate()
            .filter(|(k, _)| *k != me)
            .map(|(_, other)| (lane.along(other.s) - along, other))
            .filter(|(gap, other)| *gap > 0.0 && *gap < 60.0 && (other.d - located.d).abs() < 2.3)
            .map(|(gap, other)| (other.speed.powi(2) + 2.0 * EASY_BRAKING * (gap - LENGTH - 1.5).max(0.0)).sqrt())
            .fold(f32::MAX, f32::min);
        let pace = self.pace.with(located.s + speed * 0.12, car.pace()) * 0.97;
        let target = lane.speed(along + speed * 0.05, stall).min(queue).min(pace);
        if speed > target + 0.1 || target < 0.4 {
            controls.brake = ((speed - target) * 0.35 + if target < 1.0 { 0.4 } else { 0.0 }).clamp(0.0, 1.0);
            controls.throttle = 0.0;
        } else {
            controls.throttle *= ((target - speed) * 0.4).clamp(0.0, (0.25 + speed / 20.0).min(1.0));
        }
        controls
    }

    fn look(&mut self, track: &Track, near: &[Near], me: usize, place: &Located, speed: f32, tyres: f32) -> f32 {
        let (s, d) = (place.s, place.d);
        self.wait = (self.wait - TICK).max(0.0);
        let line = track.at(s + speed * 0.5).line;
        let room = track.half_width - ROOM;
        let gap = |other: &Near| (other.s - s + track.length * 1.5).rem_euclid(track.length) - track.length * 0.5;
        let done = done(near, me);
        let others = || near.iter().enumerate().filter(move |(k, o)| *k != me && (o.distance - done).abs() < track.length * LAPPED).map(|(_, o)| (gap(o), o));
        let mut wanted = line + if self.wait > 0.0 { self.aim } else { 0.0 };
        let sight = 14.0 + speed * 0.9;
        let ahead = others()
            .filter(|(g, o)| *g > LENGTH * 0.9 && *g < sight && (o.d - d).abs() < 3.2)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((g, other)) = ahead {
            let closing = speed - other.speed;
            let free = self.pace.with(s + speed * 0.3, tyres) * self.nerve;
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
                let soon = other.d + (other.drift - near.get(me).map_or(0.0, |own| own.drift)) * FORESIGHT;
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
