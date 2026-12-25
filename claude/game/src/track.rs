use glam::{Vec2, Vec3};
use crate::tarmac::Tarmac;
use crate::city::City;
use crate::course::{Course, Pit, Surroundings};
use crate::pits::Lane;
use crate::overpass::{self, Crossing};
use crate::scene::Scene;
use crate::screens::Screens;
use std::f32::consts::PI;
use std::sync::{Arc, OnceLock};
pub use crate::course::KERB_WIDTH;

const DUNE_FOOT: (f32, f32) = (-1.0, 30.0);
const OVER: f32 = 1.35;
const LEAVING: f32 = 20.0;
const LANE_ROOM: f32 = 5.0;
const PIT_GAP: f32 = 3.7;
const STREET_PIT_GAP: f32 = 2.4;
const STEEPEST: f32 = 0.16;
const MERGE_ROOM: f32 = 3.5;
const ELSEWHERE: f32 = 6.0;
const SLIDING: f32 = 0.6;
const BANK_WALL: f32 = 4.2;
const BANK_SLOPE: f32 = 1.5;
const HOUSE_BACK: f32 = 40.0;
const PIT_REACH: f32 = 40.6;
const OPEN_REACH: f32 = 9.0;
pub const STRIP: f32 = 42.0;
pub const GARAGE_DOOR: f32 = 17.0;
const HOUSE_DEPTH: f32 = 14.0;
const STREET_ROOM: f32 = 2.4;
const STREET_ESCAPE: f32 = 3.0;
const GRAVITY: f32 = 9.81;
const LATERAL_G: f32 = 2.3;
const BRAKING_G: f32 = 2.1;
const TOP_SPEED: f32 = 86.0;
const LINE_STAGES: [(usize, usize); 4] = [(24, 4000), (12, 3000), (6, 2000), (3, 1500)];
const KERBED: f32 = 0.0022;
const CRAMPED: f32 = 1.0 / 16.0;
const EASING: ([usize; 4], usize, usize, usize) = ([20, 12, 6, 3], 3, 45, 60);
const CLEAN_MARGIN: f32 = 1.2;
const LINE_MARGIN: f32 = 0.6;
const STREET_GRIP: f32 = 14.0;
const STREET_DOWNFORCE: f32 = 0.0040;
const PASSING_DROP: f32 = 85.0 / 3.6;
const PASSING_RUN: f32 = 150.0;

#[derive(Clone, Copy, Default, Debug)]
pub struct Sample {
    pub pos: Vec3,
    pub tangent: Vec3,
    pub right: Vec3,
    pub bank: f32,
    pub curvature: f32,
    pub line: f32,
    pub line_pos: Vec3,
    pub speed: f32,
    pub braking: f32,
    pub kerb: [f32; 2],
    pub runoff: [f32; 2],
    pub barrier: [f32; 2],
    pub pit: f32,
    pub reach: [f32; 2],
    pub lift: [f32; 2],
    pub rim: [f32; 2],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Surface {
    Road,
    Kerb,
    Asphalt,
    Gravel,
    Grass,
}

pub const KERB_PITCH: f32 = 0.5;
const KERB_RIDGE: f32 = 0.014;
const ROAD_BUMPS: f32 = 0.006;
const STREET_BUMPS: f32 = 0.013;
const LOOSE_BUMPS: f32 = 0.035;

impl Surface {
    pub fn grip(self) -> f32 {
        match self {
            Surface::Road => 1.0,
            Surface::Kerb => 0.93,
            Surface::Asphalt => 0.95,
            Surface::Gravel => 0.5,
            Surface::Grass => 0.55,
        }
    }

    pub fn slippery(self, water: f32) -> f32 {
        match self {
            Surface::Road | Surface::Asphalt => 1.0,
            Surface::Kerb => 1.0 - 0.22 * water,
            Surface::Gravel | Surface::Grass => 1.0 - 0.30 * water,
        }
    }

    pub fn drag(self) -> f32 {
        match self {
            Surface::Gravel => 0.22,
            Surface::Grass => 0.05,
            _ => 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Located {
    pub index: usize,
    pub blend: f32,
    pub s: f32,
    pub d: f32,
}

#[derive(Clone)]
pub struct Track {
    pub id: String,
    pub name: String,
    pub street: bool,
    pub rough: f32,
    pub surroundings: Surroundings,
    pub city: Option<Arc<City>>,
    pub scene: Option<Arc<Scene>>,
    pub pit: Option<Pit>,
    pub pit_wall: f32,
    pub pit_side: usize,
    pub lane: Option<Lane>,
    pub surveyed: bool,
    pub seaward: usize,
    pub half_width: f32,
    pub samples: Vec<Sample>,
    pub crossings: Vec<Crossing>,
    pub length: f32,
    pub step: f32,
    pub screens: OnceLock<Screens>,
}

pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn blur(values: &mut [f32], radius: usize, passes: usize) {
    let n = values.len();
    for _ in 0..passes {
        let source = values.to_vec();
        for (i, value) in values.iter_mut().enumerate() {
            let total: f32 = (0..=2 * radius)
                .map(|k| source[(i + n + k - radius) % n])
                .sum();
            *value = total / (2 * radius + 1) as f32;
        }
    }
}

impl Track {
    pub fn aurora() -> Track {
        Track::named("aurora_speedway").expect("bundled track is valid")
    }

    pub fn named(name: &str) -> Result<Track, String> {
        Course::named(name).map(Track::new)
    }

    pub fn new(course: Course) -> Track {
        let walk = course.walk();
        let (mut points, mut banks, end) = (walk.points, walk.banks, walk.end);
        let street = course.is_street();
        let surveyed = course.is_surveyed();
        let fine = street || surveyed;
        let count = points.len();
        let gap = points[0] - end;
        for (i, point) in points.iter_mut().enumerate() {
            *point += gap * (i as f32 / count as f32);
        }
        for axis in 0..3 {
            let mut column: Vec<f32> = points.iter().map(|p| p[axis]).collect();
            if axis == 1 {
                blur(&mut column, if course.is_surveyed() { 6 } else { 30 }, 3);
            } else {
                blur(&mut column, if fine { 2 } else { 7 }, 2);
            }
            for (point, value) in points.iter_mut().zip(column) {
                point[axis] = value;
            }
        }
        blur(&mut banks, 12, 2);

        let mut samples = vec![Sample::default(); count];
        let mut length = 0.0;
        for i in 0..count {
            let previous = points[(i + count - 1) % count];
            let next = points[(i + 1) % count];
            let mut flat = next - previous;
            flat.y = 0.0;
            let tangent = flat.normalize();
            samples[i].pos = points[i];
            samples[i].tangent = tangent;
            samples[i].right = Vec3::new(-tangent.z, 0.0, tangent.x);
            samples[i].bank = banks[i];
            length += Vec2::new(next.x - points[i].x, next.z - points[i].z).length();
        }
        let step = length / count as f32;
        let mut curvature: Vec<f32> = (0..count)
            .map(|i| {
                let a = samples[(i + count - 1) % count].tangent;
                let b = samples[(i + 1) % count].tangent;
                (a.x * b.z - a.z * b.x).clamp(-1.0, 1.0).asin() / (2.0 * step)
            })
            .collect();
        blur(&mut curvature, if fine { 2 } else { 4 }, 2);
        for (sample, k) in samples.iter_mut().zip(curvature) {
            sample.curvature = k;
        }
        let crossings = if surveyed && !street { overpass::find(&samples, step) } else { Vec::new() };
        let mut track = Track {
            city: City::named(&course.id).map(Arc::new),
            scene: None,
            rough: Tarmac::of(&course.id).rough,
            id: course.id,
            name: course.name,
            street,
            surroundings: course.surroundings,
            pit_side: course.pit.as_ref().map_or(1, |pit| pit.side.index()),
            surveyed,
            lane: None,
            pit: course.pit,
            pit_wall: course.width_m * 0.5 + if street { STREET_PIT_GAP } else { PIT_GAP },
            seaward: 0,
            half_width: course.width_m * 0.5,
            samples,
            crossings,
            length,
            step,
            screens: OnceLock::new(),
        };
        track.lane = track.pit.as_ref().map(|pit| Lane::new(pit, track.pit_wall, track.length));
        track.seaward = track.sea_side();
        track.plan_line();
        track.plan_speed();
        track.plan_edges();
        Scene::settle(&mut track);
        track
    }

    fn fine(&self) -> bool {
        self.street || self.surveyed
    }

    fn plan_line(&mut self) {
        let count = self.samples.len();
        let limits = self.line_limits();
        let mut fine = vec![0.0f32; count];
        for (stride, rounds) in LINE_STAGES {
            let coarse: Vec<usize> = (0..count / stride).map(|k| k * count / (count / stride)).collect();
            let mut offsets: Vec<f32> = coarse.iter().map(|&i| fine[i]).collect();
            self.straighten(&coarse, &mut offsets, &limits, rounds);
            let n = coarse.len();
            for k in 0..n {
                let (from, to) = (coarse[k], if k + 1 < n { coarse[k + 1] } else { count });
                for (i, value) in fine[from..to].iter_mut().enumerate() {
                    let t = i as f32 / (to - from) as f32;
                    let (p, q) = (offsets[(k + n - 1) % n], offsets[(k + 2) % n]);
                    let (a, b) = (offsets[k], offsets[(k + 1) % n]);
                    let bow = t * (1.0 - t) * ((1.0 - t) * (2.0 * a - p - b) + t * (2.0 * b - a - q)) * 0.25;
                    let limit = limits[from + i];
                    *value = (mix(a, b, t) + bow).clamp(-limit, limit);
                }
            }
        }
        blur(&mut fine, 2, 1);
        self.ease(&mut fine, &limits);
        for (sample, offset) in self.samples.iter_mut().zip(fine) {
            sample.line = offset;
            sample.line_pos = sample.pos + sample.right * offset;
        }
    }

    fn ease(&self, fine: &mut [f32], limits: &[f32]) {
        let n = fine.len();
        let (widths, reach, margin, rounds) = EASING;
        let bent = |i: usize, fine: &[f32]| {
            let place = |k: usize| {
                let sample = &self.samples[k % n];
                Vec2::new(sample.pos.x, sample.pos.z) + Vec2::new(sample.right.x, sample.right.z) * fine[k % n]
            };
            let (a, b, c) = (place(i + n - reach), place(i), place(i + reach));
            let (u, v) = (b - a, c - b);
            let length = u.length() + v.length();
            (2.0 * u.perp_dot(v).abs() / (u.length() * v.length() * (c - a).length()).max(1e-3), length)
        };
        let cramped: Vec<bool> = (0..n).map(|i| bent(i, fine).0 > CRAMPED).collect();
        let open: Vec<usize> = (0..n).filter(|i| (0..=2 * margin).any(|k| cramped[(i + n + k - margin) % n])).collect();
        if open.is_empty() {
            return;
        }
        for width in widths {
            let effort = |i: usize, fine: &[f32]| (0..=2 * (width + reach)).map(|k| bent(i + n + k - width - reach, fine)).map(|(bend, length)| bend * bend * length).sum::<f32>();
            let mut push = 1.0;
            for _ in 0..rounds {
                let mut eased = false;
                for &i in &open {
                    let kept: Vec<f32> = (0..=2 * width).map(|k| fine[(i + n + k - width) % n]).collect();
                    let before = effort(i, fine);
                    let better = [push, -push].into_iter().any(|by| {
                        for (k, own) in kept.iter().enumerate() {
                            let at = (i + n + k - width) % n;
                            let share = 0.5 + 0.5 * (PI * (k as f32 - width as f32) / (width as f32 + 1.0)).cos();
                            fine[at] = (own + by * share).clamp(-limits[at], limits[at]);
                        }
                        effort(i, fine) < before * 0.9999
                    });
                    if !better {
                        (0..=2 * width).for_each(|k| fine[(i + n + k - width) % n] = kept[k]);
                    }
                    eased |= better;
                }
                if !eased {
                    push *= 0.5;
                    if push < 0.02 {
                        break;
                    }
                }
            }
        }
    }

    fn line_limits(&self) -> Vec<f32> {
        let n = self.samples.len();
        let mut limits: Vec<f32> = (0..n)
            .map(|i| {
                let kerbed = (0..31).any(|k| self.samples[(i + n + k - 15) % n].curvature.abs() > KERBED);
                let sliding = smoothstep(2.0, 12.0, self.samples[i].bank.abs().to_degrees()) * SLIDING;
                self.half_width - if kerbed { LINE_MARGIN } else { CLEAN_MARGIN } - sliding
            })
            .collect();
        blur(&mut limits, 8, 1);
        limits
    }

    fn straighten(&self, coarse: &[usize], offsets: &mut [f32], limits: &[f32], rounds: usize) {
        let n = coarse.len();
        let place = |k: usize, offsets: &[f32]| {
            let sample = &self.samples[coarse[k % n]];
            (sample.pos + sample.right * offsets[k % n]) * Vec3::new(1.0, 0.0, 1.0)
        };
        for _ in 0..rounds {
            for i in 0..n {
                let near = place(i + n - 1, offsets) + place(i + 1, offsets);
                let far = place(i + n - 2, offsets) + place(i + 2, offsets);
                let smooth = (near * 4.0 - far) / 6.0;
                let sample = &self.samples[coarse[i]];
                let wanted = (smooth - sample.pos).dot(sample.right);
                let limit = limits[coarse[i]];
                offsets[i] = (offsets[i] + (wanted - offsets[i]) * 1.3).clamp(-limit, limit);
            }
        }
    }

    fn plan_speed(&mut self) {
        let n = self.samples.len();
        let bend: Vec<f32> = (0..n)
            .map(|i| {
                let reach = 6;
                let a = self.samples[(i + n - reach) % n].line_pos;
                let b = self.samples[i].line_pos;
                let c = self.samples[(i + reach) % n].line_pos;
                let (u, v) = (b - a, c - b);
                let cross = u.x * v.z - u.z * v.x;
                2.0 * cross.abs() / (u.length() * v.length() * (c - a).length()).max(1e-3)
            })
            .collect();
        let street = self.fine();
        let limit = |v: f32| if street { (STREET_GRIP + STREET_DOWNFORCE * v * v).min(2.6 * GRAVITY) } else { LATERAL_G * GRAVITY };
        let fastest = |k: f32| {
            let steady = if street { STREET_GRIP / (k - STREET_DOWNFORCE).max(1e-5) } else { f32::MAX };
            steady.min(limit(TOP_SPEED) / k).sqrt().min(TOP_SPEED)
        };
        let mut speed: Vec<f32> = bend
            .iter()
            .map(|k| fastest(k.max(1e-5)))
            .collect();
        for _ in 0..2 {
            for i in 0..n {
                let next = (i + 1) % n;
                let v = speed[i];
                let spare = (1.0 - (v * v * bend[i] / limit(v)).min(1.0).powi(2)).sqrt();
                let engine = (11.0 - v * 0.122).max(0.3);
                let gain = engine.min(BRAKING_G * GRAVITY * spare);
                speed[next] = speed[next].min((v * v + 2.0 * gain * self.step).sqrt());
            }
            for i in (0..n).rev() {
                let next = (i + 1) % n;
                let v = speed[next];
                let spare = (1.0 - (v * v * bend[next] / limit(v)).min(1.0).powi(2)).sqrt();
                let loss = BRAKING_G * GRAVITY * spare.max(0.15);
                speed[i] = speed[i].min((v * v + 2.0 * loss * self.step).sqrt());
            }
        }
        let mut braking: Vec<f32> = (0..n)
            .map(|i| {
                let next = speed[(i + 1) % n];
                let loss = (speed[i] * speed[i] - next * next) / (2.0 * self.step);
                (loss / (BRAKING_G * GRAVITY)).clamp(0.0, 1.0)
            })
            .collect();
        blur(&mut braking, 8, 1);
        for i in 0..n {
            self.samples[i].speed = speed[i];
            self.samples[i].braking = braking[i];
        }
    }

    fn plan_edges(&mut self) {
        let n = self.samples.len();
        let limit = self.half_width - LINE_MARGIN;
        let reach = (if self.street { 24.0 } else { 90.0 } / self.step) as usize;
        let (near, far) = if self.street { (self.half_width + STREET_ROOM, self.half_width + STREET_ROOM + STREET_ESCAPE) } else { (13.5, 34.0) };
        let sharp = if self.street { 0.012 } else { 0.0026 };
        let bridge: Vec<f32> = (0..n).map(|i| self.bridge_share(i as f32 * self.step)).collect();
        for side in 0..2 {
            let sign = if side == 0 { -1.0 } else { 1.0 };
            let mut kerb: Vec<f32> = (0..n)
                .map(|i| {
                    let near = (0..40).any(|k| self.samples[(i + n + k - 20) % n].curvature.abs() > KERBED);
                    let close = self.samples[i].line * sign > limit * 0.62;
                    (near && close) as u32 as f32
                })
                .collect();
            blur(&mut kerb, 5, 1);
            let mut runoff: Vec<f32> = (0..n)
                .map(|i| {
                    (0..=reach + 15).any(|k| {
                        let k = self.samples[(i + n + k - reach) % n].curvature;
                        k * sign < -sharp
                    }) as u32 as f32
                })
                .collect();
            blur(&mut runoff, 16, 2);
            for i in 0..n {
                let s = i as f32 * self.step;
                let sample = &mut self.samples[i];
                sample.kerb[side] = smoothstep(0.0, 1.0, kerb[i]);
                sample.runoff[side] = runoff[i];
                sample.barrier[side] = mix(near, far, runoff[i]);
                sample.runoff[side] = mix(runoff[i], 0.5, bridge[i]);
                if let (true, Some(pit)) = (side == self.pit_side, &self.pit) {
                    let from = (s - pit.from_m + 60.0).rem_euclid(self.length) - 60.0;
                    let long = pit.to_m - pit.from_m;
                    let share = smoothstep(-20.0, 20.0, from) * (1.0 - smoothstep(long - 20.0, long + 20.0, from));
                    sample.barrier[side] = mix(sample.barrier[side], self.pit_wall, share);
                    sample.runoff[side] *= 1.0 - share;
                    sample.pit = smoothstep(0.1, 1.0, share);
                }
            }
        }
        if self.street || self.surveyed {
            self.share_room();
        } else {
            self.open_pits();
            self.samples.iter_mut().for_each(|sample| sample.reach = [STRIP; 2]);
            self.set_rims((45.0 / self.step) as usize);
            self.join_banks();
        }
    }

    fn share_room(&mut self) {
        let n = self.samples.len();
        let apart = (45.0 / self.step) as usize;
        let least = self.half_width + KERB_WIDTH + 0.25;
        let spread = (12.0 / self.step) as usize;
        for side in 0..2 {
            let sign = if side == 0 { -1.0 } else { 1.0 };
            let neighbours: Vec<Option<(f32, usize, usize)>> = (0..n).map(|i| self.neighbour(i, sign, apart)).collect();
            let limit: Vec<f32> = (0..n)
                .map(|i| {
                    let mut room = neighbours[i].map_or(f32::MAX, |(away, other, facing)| {
                        let drop = (self.samples[i].pos.y - self.samples[other].pos.y).abs();
                        let bank = if self.street { 0.0 } else { (drop - 1.0).max(0.0) * BANK_SLOPE };
                        if let (false, Some(lane)) = (self.street, self.lane.filter(|lane| lane.side == facing && self.lane_open(lane, other) > 0.0)) {
                            return away - lane.outer - 1.0 - bank.min(8.0);
                        }
                        if away < 2.0 * STRIP { (away - bank.min(away * 0.4)) * 0.5 - 0.35 } else { f32::MAX }
                    });
                    let climb = (self.samples[(i + 4) % n].pos.y - self.samples[(i + n - 4) % n].pos.y).abs() / (8.0 * self.step);
                    room = room.min(self.bend_room(i, sign) * (1.0 - 1.0 / (STEEPEST / climb.max(0.001)).max(1.5)).min(0.85)).min(self.own_room(i, side));
                    room = room.min(self.bridge_room(i as f32 * self.step));
                    let steep = smoothstep(2.0, 10.0, -(self.samples[i].bank * sign).to_degrees());
                    if steep > 0.0 && !self.street {
                        room = room.min(mix(STRIP, self.half_width + BANK_WALL, steep));
                    }
                    room.min(self.dry_room(i, sign) - 0.6).min(self.built_room(i, sign) - 0.9)
                })
                .collect();
            let mut barrier: Vec<f32> = (0..n)
                .map(|i| (0..=2 * spread).map(|k| limit[(i + n + k - spread) % n]).fold(self.samples[i].barrier[side], f32::min).max(least))
                .collect();
            blur(&mut barrier, spread / 2, 1);
            for (sample, room) in self.samples.iter_mut().zip(barrier) {
                sample.barrier[side] = room;
            }
        }
        self.open_pits();
        self.close_pits(apart, least);
        self.set_rims(apart);
        for side in 0..2 {
            let sign = if side == 0 { -1.0 } else { 1.0 };
            let mut reach: Vec<f32> = (0..n)
                .map(|i| {
                    let sample = &self.samples[i];
                    let pit = self.pit_share(sample, side);
                    let own = sample.barrier[side] + 0.4;
                    let open = if self.street { sample.barrier[side] + OPEN_REACH } else { STRIP };
                    let wanted = mix(open, if self.street { PIT_REACH } else { STRIP }, pit);
                    let mut reach = wanted.min(self.bend_room(i, sign) * 0.92).min(self.dry_room(i, sign) - 0.1).min(self.divide(i, sign));
                    if let Some((away, other, facing)) = self.neighbour(i, sign, apart) {
                        let theirs = &self.samples[other];
                        let their_pit = self.pit_share(theirs, facing);
                        let share = if pit > 0.0 || their_pit > 0.0 { away - mix(theirs.barrier[facing] + 0.4, PIT_REACH, their_pit) } else { away * 0.5 + self.lap_over(sample) };
                        reach = reach.min(share);
                    }
                    reach.max(own)
                })
                .collect();
            self.trim_flaps(side, &mut reach);
            for (sample, reach) in self.samples.iter_mut().zip(reach) {
                sample.reach[side] = reach;
            }
        }
        if !self.street {
            self.join_banks();
        }
    }

    fn set_rims(&mut self, apart: usize) {
        for sample in &mut self.samples {
            sample.rim = sample.barrier;
        }
        let Some(lane) = self.lane.filter(|_| !self.street) else { return };
        let n = self.samples.len();
        let mut rim: Vec<f32> = (0..n)
            .map(|i| {
                let along = lane.along(i as f32 * self.step);
                let barrier = self.samples[i].barrier[lane.side];
                if !(0.0..lane.end).contains(&along) {
                    return barrier;
                }
                let built = (lane.building.0 - 12.0..lane.building.1 + 12.0).contains(&along);
                let wanted = if built { HOUSE_BACK } else { lane.outer };
                let room = self.neighbour(i, lane.sign(), apart).map_or(f32::MAX, |(away, other, facing)| {
                    let theirs = &self.samples[other];
                    away - theirs.barrier[facing] * (1.0 + theirs.bank.abs().tan() * BANK_SLOPE) - 2.0
                });
                wanted.min(room).max(lane.outer)
            })
            .collect();
        let before = rim.clone();
        blur(&mut rim, 3, 1);
        for (i, sample) in self.samples.iter_mut().enumerate() {
            sample.rim[lane.side] = if before[i] <= lane.outer { before[i] } else { rim[i] };
        }
    }

    fn join_banks(&mut self) {
        let lifts: Vec<[f32; 2]> = (0..self.samples.len())
            .map(|i| {
                let sample = &self.samples[i];
                [0, 1].map(|side| {
                    let d = if side == 0 { -sample.reach[0] } else { sample.reach[1] };
                    let edge = sample.pos + sample.right * d;
                    self.between(edge.x, edge.z, sample, d) - self.profile(sample, d).0
                })
            })
            .collect();
        for (sample, lift) in self.samples.iter_mut().zip(lifts) {
            sample.lift = lift;
        }
    }

    fn between(&self, x: f32, z: f32, sample: &Sample, d: f32) -> f32 {
        let bare = |sample: &Sample, d: f32| self.profile(&Sample { lift: [0.0; 2], ..*sample }, d).0;
        let own = bare(sample, d);
        let here = d.abs() - sample.rim[(d > 0.0) as usize] - 0.4;
        let share = self.crossing_distance(x, z).map_or(1.0, |away| smoothstep(170.0, 240.0, away)) * smoothstep(0.0, 2.0, here);
        if share <= 0.0 {
            return own;
        }
        let far = (d.abs() + here * 4.0 + 20.0).powi(2);
        let (mut sum, mut total) = (0.0, 0.0);
        for other in self.samples.iter().step_by(2) {
            let toward = Vec2::new(x - other.pos.x, z - other.pos.z);
            let square = toward.length_squared();
            if square > far {
                continue;
            }
            let side = toward.dot(Vec2::new(other.right.x, other.right.z)) > 0.0;
            let away = square.sqrt();
            let past = (away - other.rim[side as usize] - 0.4).max(0.0);
            let weight = (past + 0.5).powi(-3);
            sum += weight * bare(other, if side { away } else { -away });
            total += weight;
        }
        if total > 0.0 { mix(own, sum / total, share) } else { own }
    }

    fn close_pits(&mut self, apart: usize, least: f32) {
        let Some(lane) = self.lane.filter(|_| !self.street) else { return };
        for i in 0..self.samples.len() {
            let past = lane.along(i as f32 * self.step) - lane.end;
            if !(0.0..30.0).contains(&past) {
                continue;
            }
            if let Some((away, other, facing)) = self.neighbour(i, lane.sign(), apart) {
                let barrier = &self.samples[i].barrier[lane.side];
                self.samples[i].barrier[lane.side] = barrier.min(away - self.samples[other].barrier[facing] - 1.0).max(least);
            }
        }
    }

    fn lane_open(&self, lane: &Lane, i: usize) -> f32 {
        let along = lane.along(i as f32 * self.step);
        smoothstep(-30.0, 0.0, along) * (1.0 - smoothstep(lane.end, lane.end + 30.0, along))
    }

    fn open_pits(&mut self) {
        let Some(lane) = self.lane else { return };
        let n = self.samples.len();
        let spread = (12.0 / self.step) as usize;
        let before: Vec<f32> = self.samples.iter().map(|sample| sample.barrier[lane.side]).collect();
        let merging: Vec<bool> = (0..n).map(|i| self.lane_open(&lane, i) > 0.0 && !lane.is_walled(lane.along(i as f32 * self.step))).collect();
        merging.iter().enumerate().filter(|(_, merging)| **merging).for_each(|(i, _)| self.samples[i].barrier[lane.side] = self.samples[i].barrier[lane.side].max(lane.outer));
        let own: Vec<f32> = (0..n).map(|i| if merging[i] { self.own_room(i, lane.side) } else { f32::MAX }).collect();
        for i in 0..n {
            let along = lane.along(i as f32 * self.step);
            let open = self.lane_open(&lane, i);
            let needed = lane.path(along, 0.0, self.half_width, None).abs() + MERGE_ROOM;
            let outer = (0..=2 * spread).map(|k| own[(i + n + k - spread) % n]).fold(lane.outer, f32::min).max(needed);
            let sample = &mut self.samples[i];
            let barrier = &mut sample.barrier[lane.side];
            *barrier = if lane.is_walled(along) { lane.wall } else { mix(before[i], outer, open) };
        }
    }

    pub fn is_outside(&self, place: &Located) -> bool {
        let beside = self.lane.is_some_and(|lane| {
            let along = lane.along(place.s);
            lane.encloses(place.s, place.d) || (-LEAVING..lane.end + LEAVING).contains(&along) && (place.d - lane.path(along, 0.0, self.half_width, None)).abs() < LANE_ROOM
        });
        !beside && place.d.abs() > self.half_width + OVER
    }

    pub fn bounds(&self, s: f32, d: f32) -> (f32, f32) {
        self.bounds_from(&self.at(s), s, d)
    }

    pub fn bounds_from(&self, sample: &Sample, s: f32, d: f32) -> (f32, f32) {
        let mut barrier = sample.barrier;
        let Some(lane) = &self.lane else { return (-barrier[0], barrier[1]) };
        let along = lane.along(s);
        let walled = lane.is_walled(along);
        if walled && d * lane.sign() > lane.wall {
            return if lane.side == 1 { (lane.wall, lane.outer) } else { (-lane.outer, -lane.wall) };
        }
        if along > 0.0 && along < lane.end {
            let clear = if along < lane.walled.0 { along.min(lane.walled.0 - self.step) } else { along.max(lane.walled.1 + self.step) };
            barrier[lane.side] = if walled { lane.wall } else { self.at(s + clear - along).barrier[lane.side] };
        }
        (-barrier[0], barrier[1])
    }

    fn neighbour(&self, i: usize, sign: f32, apart: usize) -> Option<(f32, usize, usize)> {
        let n = self.samples.len();
        let sample = &self.samples[i];
        (i + apart..n + i - apart)
            .filter(|k| !self.cross_over(i, k % n))
            .filter_map(|k| {
                let other = &self.samples[k % n];
                let toward = (other.pos - sample.pos) * Vec3::new(1.0, 0.0, 1.0);
                let away = toward.length();
                let facing = (-toward.dot(other.right) > 0.0) as usize;
                (away < 90.0 && toward.dot(sample.right) * sign > away * 0.5).then_some((away, k % n, facing))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    fn bend_room(&self, i: usize, sign: f32) -> f32 {
        let n = self.samples.len();
        let tightest = (0..9).map(|k| self.samples[(i + n + k - 4) % n].curvature * sign).fold(1e-4, f32::max);
        1.0 / tightest
    }

    fn own_room(&self, i: usize, side: usize) -> f32 {
        let sample = &self.samples[i];
        let sign = if side == 0 { -1.0 } else { 1.0 };
        let n = self.samples.len() as f32;
        let mut away = self.half_width;
        while away < sample.barrier[side] + 1.0 {
            let p = sample.pos + sample.right * sign * away;
            let moved = (self.locate(p.x, p.z, Some(i)).index as f32 - i as f32).abs();
            if moved.min(n - moved) * self.step > ELSEWHERE {
                return away - 1.5;
            }
            away += 0.5;
        }
        f32::MAX
    }

    fn dry_room(&self, i: usize, sign: f32) -> f32 {
        let Some(city) = &self.city else { return f32::MAX };
        let sample = &self.samples[i];
        (12..90)
            .map(|k| k as f32 * 0.5)
            .find(|d| {
                let p = sample.pos + sample.right * sign * *d;
                city.sea(p.x, p.z) > -0.3
            })
            .unwrap_or(f32::MAX)
    }

    fn built_room(&self, i: usize, sign: f32) -> f32 {
        let Some(city) = &self.city else { return f32::MAX };
        let sample = &self.samples[i];
        (12..30)
            .map(|k| k as f32 * 0.5)
            .find(|d| {
                let p = sample.pos + sample.right * sign * *d;
                let p = Vec2::new(p.x, p.z);
                city.blocks_near(p).any(|block| !block.over && block.holds(p))
            })
            .unwrap_or(f32::MAX)
    }

    pub fn beside(&self, index: usize, d: f32) -> f32 {
        let sample = &self.samples[index];
        let Some(city) = &self.city else { return self.verge(sample, d) };
        let p = sample.pos + sample.right * d;
        self.city_height(city, sample, index as f32 * self.step, d, p.x, p.z)
    }

    fn sea_side(&self) -> usize {
        let (Some(city), Some(tunnel)) = (&self.city, self.surroundings.tunnel) else { return 0 };
        let middle = self.at((tunnel.from_m + tunnel.to_m) * 0.5);
        let probe = |sign: f32| {
            let p = middle.pos + middle.right * sign * 30.0;
            city.sea(p.x, p.z)
        };
        (probe(1.0) > probe(-1.0)) as usize
    }

    pub fn in_tunnel(&self, s: f32, margin: f32) -> bool {
        self.surroundings.tunnel.is_some_and(|t| s > t.from_m - margin && s < t.to_m + margin)
    }

    fn city_height(&self, city: &City, sample: &Sample, s: f32, signed: f32, x: f32, z: f32) -> f32 {
        let side = (signed >= 0.0) as usize;
        let (base, _) = self.profile(sample, signed);
        let edge = sample.barrier[side];
        let mut raw = city.height(x, z).max(0.9);
        if side == self.seaward && self.in_tunnel(s, 20.0) && signed.abs() < 90.0 {
            raw = raw.min(base - 1.0).max(0.9);
        }
        if self.pit_share(sample, side) > 0.5 {
            return mix(base, raw, smoothstep(PIT_REACH, PIT_REACH + 6.0, signed.abs()));
        }
        mix(base, raw, smoothstep(edge + 1.0, edge + OPEN_REACH, signed.abs()))
    }

    pub fn sand(&self) -> f32 {
        smoothstep(0.5, 0.85, self.surroundings.dry)
    }

    pub fn grid_offset(&self) -> f32 {
        if self.street { 2.4 } else { 3.2 }
    }

    pub fn passing_places(&self) -> Vec<f32> {
        let n = self.samples.len();
        let speed = |i: usize| self.samples[i % n].speed;
        let mut found = Vec::new();
        let start = (0..n).min_by(|a, b| speed(*a).total_cmp(&speed(*b))).unwrap_or(0);
        let (mut slow, mut fast) = (start, start);
        for i in start..=start + n {
            if speed(i) > speed(fast) {
                fast = i;
            }
            let dropped = speed(fast) - speed(i) > PASSING_DROP;
            let turned = speed(i + 1) > speed(i);
            if dropped && turned {
                if (fast - slow) as f32 * self.step > PASSING_RUN {
                    found.push((fast % n) as f32 * self.step);
                }
            }
            if turned && speed(i) < speed(fast) {
                (slow, fast) = (i, i);
            }
        }
        found
    }

    pub fn sample_at(&self, s: f32) -> (usize, f32) {
        let x = s.rem_euclid(self.length) / self.step;
        let index = (x as usize).min(self.samples.len() - 1);
        (index, (x - index as f32).clamp(0.0, 1.0))
    }

    pub fn closing(&self, index: usize, side: usize) -> f32 {
        let next = &self.samples[(index + 1) % self.samples.len()];
        ((next.barrier[side] - self.samples[index].barrier[side]) / self.step).min(0.0) * -1.0
    }

    pub fn interpolated(&self, index: usize, t: f32) -> Sample {
        let a = &self.samples[index];
        let b = &self.samples[(index + 1) % self.samples.len()];
        let pair = |x: [f32; 2], y: [f32; 2]| [mix(x[0], y[0], t), mix(x[1], y[1], t)];
        Sample {
            pos: a.pos.lerp(b.pos, t),
            tangent: a.tangent.lerp(b.tangent, t).normalize(),
            right: a.right.lerp(b.right, t).normalize(),
            bank: mix(a.bank, b.bank, t),
            curvature: mix(a.curvature, b.curvature, t),
            line: mix(a.line, b.line, t),
            line_pos: a.line_pos.lerp(b.line_pos, t),
            speed: mix(a.speed, b.speed, t),
            braking: mix(a.braking, b.braking, t),
            kerb: pair(a.kerb, b.kerb),
            runoff: pair(a.runoff, b.runoff),
            barrier: pair(a.barrier, b.barrier),
            pit: mix(a.pit, b.pit, t),
            reach: pair(a.reach, b.reach),
            lift: pair(a.lift, b.lift),
            rim: pair(a.rim, b.rim),
        }
    }

    pub fn at(&self, s: f32) -> Sample {
        let (index, t) = self.sample_at(s);
        self.interpolated(index, t)
    }

    pub fn locate(&self, x: f32, z: f32, hint: Option<usize>) -> Located {
        let n = self.samples.len();
        let Some(hint) = hint else {
            let rough = (0..n)
                .step_by(6)
                .min_by(|a, b| self.apart(*a, x, z).total_cmp(&self.apart(*b, x, z)))
                .unwrap();
            return self.seek(x, z, rough, 6);
        };
        self.seek(x, z, hint, 30)
    }

    fn apart(&self, i: usize, x: f32, z: f32) -> f32 {
        let p = self.samples[i].pos;
        (p.x - x).powi(2) + (p.z - z).powi(2)
    }

    pub fn garage_floor(&self, x: f32, z: f32, room: f32) -> Option<f32> {
        let pit = self.pit.as_ref()?;
        let sign = if self.pit_side == 1 { 1.0 } else { -1.0 };
        let half = pit.bay_m * 0.5;
        let front = self.pit_wall + GARAGE_DOOR;
        (0..pit.garages)
            .filter_map(|bay| {
                let sample = self.at(pit.building_at_m + (bay as f32 * 2.0 + 1.0) * half);
                let away = Vec3::new(x - sample.pos.x, 0.0, z - sample.pos.z);
                let (along, depth) = (away.dot(sample.tangent), away.dot(sample.right) * sign - front);
                let near = along.abs() < half + room && depth > -room && depth < HOUSE_DEPTH + room;
                near.then(|| (along.abs(), self.profile(&sample, sign * front).0 + sample.tangent.y * along))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, height)| height)
    }

    pub fn off_road(&self, x: f32, z: f32, room: f32) -> bool {
        let found = self.locate(x, z, None);
        let sample = self.interpolated(found.index, found.blend);
        let away = Vec2::new(x - sample.pos.x, z - sample.pos.z).length();
        away > sample.barrier[(found.d > 0.0) as usize].max(if self.street { 0.0 } else { sample.rim[(found.d > 0.0) as usize].min(self.pit_wall + 16.2) }) + room
    }

    pub fn under_strip(&self, x: f32, z: f32, margin: f32) -> bool {
        let found = self.locate(x, z, None);
        !self.street && found.d.abs() < self.interpolated(found.index, found.blend).reach[(found.d > 0.0) as usize] - margin
    }

    pub fn seek(&self, x: f32, z: f32, middle: usize, reach: usize) -> Located {
        let n = self.samples.len();
        let nearest = (0..=2 * reach)
            .map(|k| (middle + n + k - reach) % n)
            .min_by(|a, b| self.apart(*a, x, z).total_cmp(&self.apart(*b, x, z)))
            .unwrap();
        let offset = Vec3::new(x, 0.0, z) - self.samples[nearest].pos * Vec3::new(1.0, 0.0, 1.0);
        let along = offset.dot(self.samples[nearest].tangent) / self.step;
        let (index, blend) = if along < 0.0 {
            ((nearest + n - 1) % n, (1.0 + along).clamp(0.0, 1.0))
        } else {
            (nearest, along.clamp(0.0, 1.0))
        };
        let sample = self.interpolated(index, blend);
        let d = (Vec3::new(x, 0.0, z) - sample.pos * Vec3::new(1.0, 0.0, 1.0)).dot(sample.right);
        Located {
            index,
            blend,
            s: (index as f32 + blend) * self.step,
            d,
        }
    }

    pub fn profile(&self, sample: &Sample, d: f32) -> (f32, Surface) {
        let a = d.abs();
        let side = (d > 0.0) as usize;
        let sign = if d > 0.0 { 1.0 } else { -1.0 };
        let half = self.half_width;
        let slope = -sample.bank.tan();
        let kerb_edge = half + KERB_WIDTH;
        let tilt = if a <= kerb_edge {
            d * slope
        } else {
            let t = ((a - kerb_edge) / 16.0).min(1.0);
            let wall = sample.barrier[side].max(kerb_edge) + 1.0;
            sign * slope * (kerb_edge + 16.0 * (t - 0.5 * t * t)) * (1.0 - smoothstep(wall, sample.reach[side].clamp(wall + 16.0, wall + 55.0), a))
        };
        let crown = -0.012 * a.min(kerb_edge);
        let mut height = sample.pos.y + tilt + crown;
        if a <= half {
            return (height, Surface::Road);
        }
        let kerb = sample.kerb[side];
        let lip = if self.street { 0.035 } else { 0.055 };
        if a <= kerb_edge {
            let t = (a - half) / KERB_WIDTH;
            height += kerb * lip * (t * std::f32::consts::PI * 0.62).sin();
            let surface = if kerb > 0.3 {
                Surface::Kerb
            } else if self.street {
                Surface::Asphalt
            } else {
                self.outer_surface(sample, side, a)
            };
            return (height, surface);
        }
        let past = a - kerb_edge;
        height += kerb * lip * 0.93 * (1.0 - smoothstep(0.0, 0.5, past));
        if self.street {
            return (height - 0.006 * past.min(12.0), Surface::Asphalt);
        }
        height -= 0.015 * past.min(12.0);
        let barrier = sample.barrier[side];
        height += 1.6 * smoothstep(barrier + 1.5, barrier + 14.0, a) * (1.0 - self.pit_share(sample, side));
        height += sample.lift[side] * smoothstep(sample.rim[side] + 0.4, sample.reach[side].max(sample.rim[side] + 0.5), a);
        (height, self.outer_surface(sample, side, a))
    }

    pub fn pit_share(&self, sample: &Sample, side: usize) -> f32 {
        if side == self.pit_side {
            sample.pit
        } else {
            0.0
        }
    }

    fn outer_surface(&self, sample: &Sample, side: usize, a: f32) -> Surface {
        if self.pit_share(sample, side) > 0.5 {
            let paved = if self.street { 46.0 } else { sample.rim[side] + 0.5 };
            return if a < paved { Surface::Asphalt } else { Surface::Grass };
        }
        if sample.runoff[side] < 0.35 || a > sample.barrier[side] {
            return Surface::Grass;
        }
        if self.surroundings.runoff.paved || a < self.half_width + 6.5 {
            Surface::Asphalt
        } else {
            Surface::Gravel
        }
    }

    pub fn ground(&self, x: f32, z: f32, hint: Option<usize>) -> (f32, Vec3, Surface, Located) {
        let located = self.locate(x, z, hint);
        let sample = self.interpolated(located.index, located.blend);
        let (height, surface) = self.profile(&sample, located.d);
        let reach = 0.25;
        let (left, _) = self.profile(&sample, located.d - reach);
        let (right, _) = self.profile(&sample, located.d + reach);
        let next = self.samples[(located.index + 1) % self.samples.len()].pos.y;
        let climb = (next - self.samples[located.index].pos.y) / self.step / (1.0 - located.d * sample.curvature).max(0.15);
        let across = (right - left) / (2.0 * reach);
        let normal = (Vec3::Y - sample.right * across - sample.tangent * climb).normalize();
        (height, normal, surface, located)
    }

    pub fn bump(&self, at: &Located, surface: Surface) -> f32 {
        let wave = |pitch: f32, seed: f32| value_noise(at.s / pitch, at.d * 0.6 + seed) - 0.5;
        let road = if self.street { STREET_BUMPS } else { ROAD_BUMPS };
        match surface {
            Surface::Road => road * (wave(9.0, 0.0) + 0.5 * wave(2.2, 31.0)),
            Surface::Asphalt => 1.5 * road * (wave(9.0, 0.0) + 0.5 * wave(2.2, 31.0)),
            Surface::Kerb => KERB_RIDGE * 0.5 * (at.s / KERB_PITCH * std::f32::consts::TAU).sin(),
            Surface::Gravel | Surface::Grass => LOOSE_BUMPS * (wave(5.0, 57.0) + 0.5 * wave(1.6, 83.0)),
        }
    }

    fn dune(&self, p: Vec2, away: f32) -> f32 {
        if self.surroundings.dunes <= 0.0 {
            return 0.0;
        }
        let behind = |sample: &Sample| {
            let off = p - Vec2::new(sample.pos.x, sample.pos.z);
            off.length() - sample.barrier[(off.dot(Vec2::new(sample.right.x, sample.right.z)) > 0.0) as usize]
        };
        let widest = 60.0;
        let room = if away > widest + DUNE_FOOT.1 { f32::MAX } else { self.samples.iter().step_by((8.0 / self.step).max(1.0) as usize).map(behind).fold(f32::MAX, f32::min) };
        let bent = p + Vec2::new(value_noise(p.x * 0.017 + 5.0, p.y * 0.017), value_noise(p.x * 0.017, p.y * 0.017 + 11.0)) * 46.0;
        let crest = |scale: f32, shift: f32| 1.0 - (2.0 * value_noise(bent.x * scale + shift, bent.y * scale * 0.7 + shift) - 1.0).abs();
        let ridge = crest(0.0125, 3.0).powi(2) * 0.72 + crest(0.031, 19.0).powi(2) * 0.28;
        self.surroundings.dunes * ridge * smoothstep(DUNE_FOOT.0, DUNE_FOOT.1, room.min(away - STRIP))
    }

    pub fn terrain_height(&self, x: f32, z: f32) -> (f32, f32) {
        let located = self.locate(x, z, None);
        let sample = self.interpolated(located.index, located.blend);
        let nearest = Vec2::new(x - sample.pos.x, z - sample.pos.z).length();
        let signed = if located.d >= 0.0 { nearest } else { -nearest };
        if let Some(city) = &self.city {
            return (self.city_height(city, &sample, located.s, signed, x, z), nearest);
        }
        let base = self.between(x, z, &sample, signed);
        if let Some(scene) = &self.scene {
            let p = Vec2::new(x, z);
            let uneven = (value_noise(x * 0.021, z * 0.021) - 0.5) * 1.6 * smoothstep(60.0, 160.0, nearest) + self.dune(p, nearest);
            let land = self.shaped_ground(x, z, scene.land(p, base, nearest) + uneven);
            return (scene.shaped(p, land, nearest), nearest);
        }
        let rise = smoothstep(60.0, 420.0, nearest);
        let far = smoothstep(350.0, 1500.0, nearest);
        let rolling = value_noise(x * 0.0042, z * 0.0042) * 9.0 + value_noise(x * 0.013, z * 0.013) * 2.2;
        let hills = value_noise(x * 0.0011 + 7.3, z * 0.0011 + 2.1) * 120.0
            + value_noise(x * 0.0035, z * 0.0035) * 28.0;
        (self.shaped_ground(x, z, base + rolling * rise + hills.max(0.0) * far), nearest)
    }
}

fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xff_ffff) as f32 / 0xff_ffff as f32
}

pub fn value_noise(x: f32, y: f32) -> f32 {
    let (xi, yi) = (x.floor(), y.floor());
    let (fx, fy) = (x - xi, y - yi);
    let (u, v) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (i, j) = (xi as i32, yi as i32);
    let top = mix(hash(i, j), hash(i + 1, j), u);
    let bottom = mix(hash(i, j + 1), hash(i + 1, j + 1), u);
    mix(top, bottom, v)
}
