use crate::rival::{Ladder, Near, Pace, Rival};
use crate::sim::{collide, Car, Controls, TICK};
use crate::track::{smoothstep, Track};
use std::sync::Arc;

pub const SLOT: f32 = 8.0;
pub const FRONT_ROW: f32 = 12.0;
const LIGHTS: f32 = 5.0;
const LAST_CALL: f32 = 60.0;
const SPREAD: f32 = 0.8;
const TOW_REACH: f32 = 70.0;
const STUCK_SECONDS: f32 = 6.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Grid,
    Green,
    Over,
}

pub struct Racer {
    pub car: Car,
    pub rival: Option<Rival>,
    pub distance: f32,
    pub finish: Option<f32>,
    pub rescues: usize,
    pub s: f32,
    pub d: f32,
    slow: f32,
    drift: f32,
}

pub struct Race {
    pub racers: Vec<Racer>,
    pub player: Option<usize>,
    pub laps: u32,
    pub clock: f32,
    pub bump: f32,
    hold: f32,
    ended: Option<f32>,
    seed: u32,
}

pub fn slot(track: &Track, place: usize) -> (f32, f32) {
    let side = if place % 2 == 0 { -1.0 } else { 1.0 };
    (track.length - FRONT_ROW - place as f32 * SLOT, side * track.grid_offset())
}

fn tow(track: &Track, near: &[Near], me: usize) -> f32 {
    let own = near[me];
    near.iter()
        .enumerate()
        .filter(|(k, _)| *k != me)
        .map(|(_, other)| {
            let gap = (other.s - own.s).rem_euclid(track.length);
            let share = 1.0 - smoothstep(6.0, TOW_REACH, gap);
            let aligned = 1.0 - smoothstep(0.9, 2.2, (other.d - own.d).abs());
            share * aligned * smoothstep(20.0, 55.0, other.speed)
        })
        .fold(0.0, f32::max)
}

fn paces(track: &Track, difficulty: f32, count: usize) -> Vec<Arc<Pace>> {
    let ladder = Arc::new(Ladder::new(track));
    (0..count).map(|k| Arc::new(ladder.pace(difficulty - k as f32 * SPREAD))).collect()
}

impl Race {
    pub fn new(track: &Track, count: usize, player: Option<usize>, difficulty: f32, laps: u32, seed: u32) -> Race {
        let mut racers: Vec<Racer> = (0..count)
            .map(|place| {
                let (s, d) = slot(track, place);
                Racer {
                    car: Car::on_grid(track, s, d),
                    rival: None,
                    distance: s - track.length,
                    finish: None,
                    rescues: 0,
                    s,
                    d,
                    slow: 0.0,
                    drift: 0.0,
                }
            })
            .collect();
        let paces = paces(track, difficulty, count);
        for (place, racer) in racers.iter_mut().enumerate() {
            if Some(place) != player {
                let rank = (place * 5 + seed as usize * 3 + 2) % count;
                racer.rival = Some(Rival::new(paces[rank].clone(), seed.wrapping_mul(977) + place as u32));
            }
        }
        let hold = LIGHTS + 0.4 + (seed.wrapping_mul(2_654_435_769) >> 24) as f32 / 256.0 * 1.6;
        Race { racers, player, laps, clock: 0.0, bump: 0.0, hold, ended: None, seed }
    }

    pub fn again(&self, track: &Track, difficulty: f32) -> Race {
        Race::new(track, self.racers.len(), self.player, difficulty, self.laps, self.seed.wrapping_add(1))
    }

    pub fn set_difficulty(&mut self, track: &Track, difficulty: f32) {
        let paces = paces(track, difficulty, self.racers.len());
        let rivals = self.racers.iter_mut().filter_map(|r| r.rival.as_mut());
        for (rival, pace) in rivals.zip(paces) {
            rival.pace = pace;
        }
    }

    pub fn phase(&self) -> Phase {
        match self.ended {
            _ if self.clock < self.hold => Phase::Grid,
            Some(since) if self.clock > since + LAST_CALL || self.racers.iter().all(|r| r.finish.is_some()) => Phase::Over,
            _ => Phase::Green,
        }
    }

    pub fn lights(&self) -> f32 {
        if self.phase() == Phase::Grid { (self.clock / LIGHTS * 5.0).floor().min(5.0) } else { 0.0 }
    }

    pub fn order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.racers.len()).collect();
        order.sort_by(|&a, &b| {
            let (a, b) = (&self.racers[a], &self.racers[b]);
            match (a.finish, b.finish) {
                (Some(x), Some(y)) => x.total_cmp(&y),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => b.distance.total_cmp(&a.distance),
            }
        });
        order
    }

    pub fn green(&self) -> f32 {
        self.clock - self.hold
    }

    pub fn step(&mut self, track: &Track, player: Controls) {
        self.clock += TICK;
        self.bump = 0.0;
        let grid = self.phase() == Phase::Grid;
        let near: Vec<Near> = self
            .racers
            .iter()
            .map(|r| Near { s: r.s, d: r.d, speed: r.car.velocity.length(), drift: r.drift })
            .collect();
        for (k, racer) in self.racers.iter_mut().enumerate() {
            racer.car.tow = tow(track, &near, k);
            racer.car.controls = match &mut racer.rival {
                _ if grid => Controls { brake: 1.0, throttle: 0.0, ..player },
                Some(rival) => rival.drive(&racer.car, track, &near, k),
                None => player,
            };
            racer.car.step(track);
        }
        for k in 1..self.racers.len() {
            let (before, rest) = self.racers.split_at_mut(k);
            for other in before {
                self.bump = self.bump.max(collide(&mut other.car, &mut rest[0].car));
            }
        }
        let length = track.length;
        let goal = length * self.laps as f32;
        for racer in &mut self.racers {
            let place = track.locate(racer.car.position.x, racer.car.position.z, Some(racer.car.track_index()));
            let moved = (place.s - racer.s + length * 1.5).rem_euclid(length) - length * 0.5;
            racer.distance += moved;
            racer.drift += ((place.d - racer.d) / TICK - racer.drift) * 0.05;
            (racer.s, racer.d) = (place.s, place.d);
            if racer.distance >= goal && racer.finish.is_none() {
                let late = (racer.distance - goal) / racer.car.velocity.length().max(1.0);
                racer.finish = Some(self.clock - self.hold - late);
                self.ended.get_or_insert(self.clock);
            }
            racer.slow = if grid || racer.rival.is_none() || racer.car.velocity.length() > 3.0 { 0.0 } else { racer.slow + TICK };
            if racer.car.needs_rescue() || racer.slow > STUCK_SECONDS {
                racer.car = Car::on_grid(track, racer.s, track.at(racer.s).line);
                racer.rescues += 1;
                racer.slow = 0.0;
            }
        }
    }
}
