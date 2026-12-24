use crate::course::{Pit, GARAGE};
use crate::rival::Ladder;
use crate::setup::Tune;
use crate::sim::pull;
use crate::track::{mix, smoothstep, Track};

pub const STALLS: usize = 22;
pub const SERVICE: f32 = 2.3;
pub const TOLERANCE: f32 = 0.35;
pub const REACH: f32 = 3.0;
const TEAMS: usize = 11;
const BAYS: usize = 4;
const LONGEST_MERGE: f32 = 140.0;
const SHORTEST_MERGE: f32 = 55.0;
const APRON: f32 = 12.0;
const HUG: f32 = 90.0;
const SWING: f32 = 20.0;
const STRAIGHT: f32 = 5.0;
const EDGE: f32 = 1.7;
const FAST_LANE: f32 = 8.4;
const STALL: f32 = 14.4;
const GARAGES: f32 = 16.2;
const BEHIND: f32 = 400.0;
const ENTRY_BRAKING: f32 = 16.0;
const STALL_BRAKING: f32 = 9.0;
const MERGING: f32 = 15.0;

#[derive(Clone, Copy, Debug)]
pub struct Lane {
    pub side: usize,
    pub wall: f32,
    pub outer: f32,
    pub limit: f32,
    pub walled: (f32, f32),
    pub limited: (f32, f32),
    pub end: f32,
    pub building: (f32, f32),
    from: f32,
    length: f32,
    first: f32,
}

impl Lane {
    pub fn new(pit: &Pit, wall: f32, length: f32) -> Lane {
        let end = pit.to_m - pit.from_m;
        let building = pit.building_at_m - pit.from_m;
        let (start, stop) = (building - APRON, building + pit.garages as f32 * GARAGE + APRON);
        let walled = (start.clamp(SHORTEST_MERGE, LONGEST_MERGE), end - (end - stop).clamp(SHORTEST_MERGE, LONGEST_MERGE));
        let spare = pit.garages as usize - TEAMS * BAYS;
        let first = building + if pit.side.index() == 1 { spare as f32 * GARAGE } else { 0.0 };
        Lane {
            side: pit.side.index(),
            wall,
            outer: wall + GARAGES,
            limit: pit.lane_speed_kph / 3.6,
            walled,
            limited: (start.max(walled.0), stop.min(walled.1)),
            end,
            building: (building, building + pit.garages as f32 * GARAGE),
            from: pit.from_m,
            length,
            first,
        }
    }

    pub fn sign(&self) -> f32 {
        if self.side == 1 { 1.0 } else { -1.0 }
    }

    pub fn along(&self, s: f32) -> f32 {
        (s - self.from + BEHIND).rem_euclid(self.length) - BEHIND
    }

    pub fn at(&self, along: f32) -> f32 {
        (along + self.from).rem_euclid(self.length)
    }

    pub fn is_walled(&self, along: f32) -> bool {
        along > self.walled.0 && along < self.walled.1
    }

    pub fn holds(&self, s: f32, d: f32) -> bool {
        let along = self.along(s);
        d * self.sign() > self.wall && along > 0.0 && along < self.end
    }

    pub fn encloses(&self, s: f32, d: f32) -> bool {
        d * self.sign() > self.wall && self.is_walled(self.along(s))
    }

    pub fn is_limited(&self, s: f32, d: f32) -> bool {
        let along = self.along(s);
        d * self.sign() > self.wall && along > self.limited.0 && along < self.limited.1
    }

    pub fn stall(&self, stall: usize) -> (f32, f32) {
        let (team, seat) = (stall / 2 % TEAMS, stall % 2);
        let place = if self.side == 1 { TEAMS - 1 - team } else { team };
        let at = |bay: f32| self.first + bay * GARAGE;
        let (low, high) = (at(1.0), at((TEAMS * BAYS) as f32 - 1.0));
        let (from, to) = (low.max(self.walled.0 + SWING + 4.0), high.min(self.walled.1 - SWING * 0.5 - 4.0));
        let along = at((place * BAYS) as f32 + 1.0 + 2.0 * seat as f32);
        (mix(from, to, (along - low) / (high - low)), self.sign() * (self.wall + STALL))
    }

    pub fn path(&self, along: f32, line: f32, half: f32, stall: Option<usize>) -> f32 {
        let edge = self.sign() * (half - EDGE);
        let lane = self.sign() * (self.wall + FAST_LANE);
        if along < 0.0 {
            return mix(line, edge, smoothstep(-HUG, 0.0, along));
        }
        if along > self.end {
            return mix(edge, line, smoothstep(self.end, self.end + HUG * 2.0, along));
        }
        let inside = smoothstep(0.0, self.walled.0, along) * (1.0 - smoothstep(self.walled.1, self.end, along));
        let base = mix(edge, lane, inside);
        let Some((place, d)) = stall.map(|stall| self.stall(stall)) else { return base };
        let near = smoothstep(place - SWING, place - 3.0, along) * (1.0 - smoothstep(place + STRAIGHT, place + STRAIGHT + SWING, along));
        mix(base, d, near)
    }

    pub fn speed(&self, along: f32, stall: Option<usize>) -> f32 {
        let across = self.wall + FAST_LANE;
        let gentle = |long: f32| (MERGING * long * long / (6.0 * across)).sqrt();
        let braking = |to: f32, at: f32, rate: f32| (to * to + 2.0 * rate * (at - along).max(0.0)).sqrt();
        let mut speed = f32::MAX;
        if along < self.walled.0 {
            speed = speed.min(braking(gentle(self.walled.0), 0.0, ENTRY_BRAKING));
        }
        if along < self.limited.1 {
            speed = speed.min(braking(self.limit - 0.4, self.limited.0, ENTRY_BRAKING));
        } else if along < self.end {
            speed = speed.min(gentle(self.end - self.walled.1));
        }
        if let Some((place, _)) = stall.map(|stall| self.stall(stall)) {
            if along < place + REACH {
                speed = speed.min(braking(0.0, place, STALL_BRAKING));
            }
        }
        speed
    }

    pub fn loss(&self, ladder: &Ladder) -> f32 {
        let step = 2.0;
        let count = ((self.end + HUG + BEHIND) / step) as usize;
        let race = |along: f32| ladder.fastest(self.at(along));
        let mut speed = race(-HUG);
        let mut lost = 0.0;
        for k in 0..count {
            let along = -HUG + k as f32 * step;
            let free = race(along);
            speed = (speed * speed + 2.0 * pull(speed, &Tune::default()) * step).max(1.0).sqrt().min(free).min(self.speed(along, None));
            lost += step / speed - step / free;
        }
        lost + self.limit * 0.5 * (1.0 / STALL_BRAKING + 1.0 / 11.0) + SERVICE
    }
}

pub fn loss(track: &Track, ladder: &Ladder) -> f32 {
    track.lane.map_or(20.0, |lane| lane.loss(ladder))
}
