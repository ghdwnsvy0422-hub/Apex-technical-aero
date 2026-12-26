use crate::course::{Face, Gate, House, Roof, Trim};
use crate::light::Lamp;
use crate::gear::Kit;
use crate::people::{fan, figure, Person, Pose, Who};
use crate::logos::Ground;
use crate::mesh::{material as m, Bounds, Frame, Mesh};
use crate::street::Berth;
use crate::track::GARAGE_DOOR;
use crate::track::{mix, value_noise, Sample, Track};
use crate::world::{Chunk, Random};
use crate::render::CarView;
use crate::sim::Car;
use glam::{Mat4, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI};

const SAG: f32 = 0.03;
const GROUND_FLOOR: f32 = 4.6;
const STOREY: f32 = 3.7;
const DROPPED: f32 = 1.2;
const PARKED: f32 = 39.0;
const OASIS: f32 = 140.0;
const PALMS: usize = 240;
const BOARD_COUNT: u32 = 16;
const POST_GAP: f32 = 34.0;
const MAST: f32 = 17.0;
const SIGN_GAP: f32 = 40.0;
const SIGN_HUES: [[f32; 3]; 6] = [[1.0, 0.10, 0.46], [0.08, 0.52, 1.0], [1.0, 0.46, 0.08], [0.50, 0.14, 1.0], [1.0, 0.13, 0.08], [0.10, 0.95, 0.60]];

struct Props<'a> {
    track: &'a Track,
    meshes: Vec<Mesh>,
    masts: Vec<Mesh>,
    lit: bool,
    random: Random,
    edge: Option<f32>,
    footings: Vec<Berth>,
    bays: Vec<CarView>,
    relief: Option<&'a crate::world::Relief>,
}

impl Props<'_> {
    fn bucket(&mut self, s: f32) -> &mut Mesh {
        let size = self.track.length / self.meshes.len() as f32;
        let index = (s.rem_euclid(self.track.length) / size) as usize;
        let last = self.meshes.len() - 1;
        &mut self.meshes[index.min(last)]
    }

    fn mast(&mut self, s: f32) -> &mut Mesh {
        if self.lit {
            return self.bucket(s);
        }
        let last = self.masts.len() - 1;
        &mut self.masts[((s.rem_euclid(self.track.length) / 600.0) as usize).min(last)]
    }

    fn frame(&self, s: f32, d: f32) -> Frame {
        let sample = self.track.at(s);
        let (height, _) = self.track.profile(&sample, d);
        let mut origin = sample.pos + sample.right * d;
        origin.y = height + 0.02;
        Frame { origin, right: sample.right, back: -sample.tangent }
    }

    fn pit_frame(&self, s: f32, d: f32) -> Frame {
        if self.track.pit_side == 1 {
            return self.frame(s, d);
        }
        let frame = self.frame(s, -d);
        Frame { right: -frame.right, back: -frame.back, ..frame }
    }

    fn wall_point(&self, s: f32, side: usize, extra: f32) -> (Vec3, Sample) {
        let sample = self.track.at(s);
        let sign = if side == 0 { -1.0 } else { 1.0 };
        let d = sign * (self.edge.unwrap_or(sample.barrier[side]) + extra);
        let height = self.track.verge(&sample, d);
        let mut p = sample.pos + sample.right * d;
        p.y = height;
        (p, sample)
    }

    fn ribbon(&mut self, s0: f32, s1: f32, side: usize, profile: &[(f32, f32)], material: u32, u: f32) {
        if self.is_bent(s0, s1, side) {
            let middle = (s0 + s1) * 0.5;
            self.ribbon(s0, middle, side, profile, material, u);
            self.ribbon(middle, s1, side, profile, material, u + middle - s0);
            return;
        }
        let (a, first) = self.wall_point(s0, side, 0.0);
        let (b, second) = self.wall_point(s1, side, 0.0);
        let sign = if side == 0 { -1.0 } else { 1.0 };
        let length = a.distance(b);
        let mesh = self.bucket(s0);
        let mut v = 0.0;
        for pair in profile.windows(2) {
            let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
            let place = |p: Vec3, sample: &Sample, x: f32, y: f32| p + sample.right * sign * x + Vec3::Y * y;
            let step = (x1 - x0).hypot(y1 - y0);
            let mut corners = [
                place(a, &first, x0, y0),
                place(b, &second, x0, y0),
                place(b, &second, x1, y1),
                place(a, &first, x1, y1),
            ];
            let mut uv = [
                Vec2::new(u, v),
                Vec2::new(u + length, v),
                Vec2::new(u + length, v + step),
                Vec2::new(u, v + step),
            ];
            if side == 0 {
                corners.reverse();
                uv.reverse();
            }
            mesh.quad(corners, uv, material);
            v += step;
        }
    }

    fn panel_length(&self) -> f32 {
        self.track.length / (self.track.length / 4.0).floor()
    }

    fn is_bent(&self, s0: f32, s1: f32, side: usize) -> bool {
        if s1 - s0 < 1.5 {
            return false;
        }
        let [a, middle, b] = [s0, (s0 + s1) * 0.5, s1].map(|s| self.wall_point(s, side, 0.0).0);
        self.track.street && s1 - s0 > 2.5 || middle.distance(a.lerp(b, 0.5)) > SAG
    }

    fn panel(&self, s: f32, side: usize) -> (f32, f32) {
        let step = self.panel_length();
        let (mut a, mut b) = ((s / step).floor() * step, ((s / step).floor() + 1.0) * step);
        while self.is_bent(a, b, side) {
            let middle = (a + b) * 0.5;
            if s < middle { b = middle } else { a = middle }
        }
        (a, b)
    }

    fn wall_line(&self, s: f32, side: usize, extra: f32) -> Vec3 {
        let (a, b) = self.panel(s, side);
        self.wall_point(a, side, extra).0.lerp(self.wall_point(b, side, extra).0, (s - a) / (b - a))
    }

    fn outside_the_lane(&self, s: f32, step: f32, side: usize) -> Option<(f32, f32)> {
        let Some(lane) = self.track.lane.filter(|lane| lane.side == side) else { return Some((s, step)) };
        let along = lane.along(s);
        if (0.0..lane.end).contains(&along) {
            let inside = lane.end - along;
            return (inside < step).then(|| (s + inside, step - inside));
        }
        Some((s, if along < 0.0 { step.min(-along) } else { step }))
    }

    fn barriers(&mut self) {
        let step = self.panel_length();
        let count = (self.track.length / step).round() as usize;
        for side in 0..2 {
            let sign = if side == 0 { -1.0 } else { 1.0 };
            for i in 0..count {
                let Some((s, step)) = self.outside_the_lane(i as f32 * step, step, side) else { continue };
                let sample = self.track.at(s);
                let pit = self.track.pit_share(&sample, side) > 0.5;
                let straight = !(900.0..=self.track.length - 260.0).contains(&s);
                let bridge = self.track.bridge_share(s) > 0.0;
                let u = s;
                if sample.runoff[side] > 0.55 {
                    let belt = [(0.0, 0.0), (-0.02, 0.5), (0.0, 1.0), (0.10, 1.06), (0.9, 1.06), (0.98, 0.0)];
                    self.ribbon(s, s + step, side, &belt, m::BELT, u);
                    self.fence_section(s, step, side, 1.6, u);
                } else if straight || pit || bridge {
                    let wall = [(0.0, 0.0), (0.02, 0.30), (0.10, 0.42), (0.14, 1.05), (0.36, 1.05), (0.40, 0.0)];
                    self.ribbon(s, s + step, side, &wall, m::CONCRETE, u);
                    if !bridge || self.track.on_bridge(s) {
                        self.fence_section(s, step, side, 0.25, u);
                    }
                } else {
                    for level in 0..3 {
                        let y = 0.16 + level as f32 * 0.32;
                        let beam = [
                            (0.02, y), (-0.035, y + 0.035), (-0.055, y + 0.075), (-0.035, y + 0.115), (0.015, y + 0.135),
                            (0.015, y + 0.165), (-0.035, y + 0.185), (-0.055, y + 0.225), (-0.035, y + 0.265), (0.02, y + 0.30),
                        ];
                        self.ribbon(s, s + step, side, &beam, m::GALVANISED, u);
                    }
                    for k in 0..2 {
                        let at = s + k as f32 * step * 0.5;
                        let (p, sample) = self.wall_point(at, side, 0.07);
                        let frame = Frame { origin: p, right: sample.right * sign, back: -sample.tangent };
                        self.bucket(at).block(frame, Vec3::new(-0.025, -0.3, -0.05), Vec3::new(0.06, 1.16, 0.05), m::STEEL);
                    }
                    let near = (0..30).any(|k| {
                        let probe = self.track.at(s + (k as f32 - 15.0) * 6.0);
                        probe.runoff[side] > 0.55
                    });
                    if near {
                        self.fence_section(s, step, side, 0.5, u);
                    }
                }
            }
        }
    }

    fn fence_section(&mut self, s: f32, step: f32, side: usize, back: f32, u: f32) {
        let sign = if side == 0 { -1.0 } else { 1.0 };
        let (a, first) = self.wall_point(s, side, back);
        let (b, second) = self.wall_point(s + step, side, back);
        let (low, high) = (0.9, 3.7);
        let bend = 0.65;
        let mesh = self.bucket(s);
        let top_a = a + Vec3::Y * high;
        let top_b = b + Vec3::Y * high;
        let lean_a = top_a - first.right * sign * bend + Vec3::Y * 0.55;
        let lean_b = top_b - second.right * sign * bend + Vec3::Y * 0.55;
        let length = a.distance(b);
        let toward = |p: Vec3, sample: &Sample| p - sample.right * sign * 0.05;
        let uv = |v0: f32, v1: f32| [Vec2::new(u, v0), Vec2::new(u + length, v0), Vec2::new(u + length, v1), Vec2::new(u, v1)];
        mesh.quad([toward(a + Vec3::Y * low, &first), toward(b + Vec3::Y * low, &second), toward(top_b, &second), toward(top_a, &first)], uv(low, high), m::FENCE);
        mesh.quad([toward(top_a, &first), toward(top_b, &second), toward(lean_b, &second), toward(lean_a, &first)], uv(high, high + 0.85), m::FENCE);
        mesh.rod(a - Vec3::Y * 0.4, top_a, 0.045, 6, m::STEEL);
        mesh.rod(top_a, lean_a, 0.04, 6, m::STEEL);
        for y in [1.3, 2.1, 2.9, 3.7] {
            mesh.rod(a + Vec3::Y * y, b + Vec3::Y * y, 0.011, 4, m::STEEL);
        }
        mesh.rod(lean_a, lean_b, 0.011, 4, m::STEEL);
    }

    fn stretch(&mut self, from: f32, to: f32, mut draw: impl FnMut(&mut Self, f32, f32)) {
        let Some(lane) = self.track.lane else { return };
        let count = ((to - from) / 4.0).ceil().max(1.0) as usize;
        let step = (to - from) / count as f32;
        for k in 0..count {
            draw(self, lane.at(from + k as f32 * step), step);
        }
    }

    fn pit_lane(&mut self) {
        let Some(lane) = self.track.lane else { return };
        let wall = [(0.0, 0.0), (0.02, 0.30), (0.10, 0.42), (0.14, 1.05), (0.36, 1.05), (0.40, 0.0)];
        self.edge = Some(lane.wall);
        self.stretch(lane.walled.0, lane.walled.1, |props, s, step| {
            props.ribbon(s, s + step, lane.side, &wall, m::CONCRETE, s);
            props.pit_rail(s, step, s);
        });
        for (along, away) in [(lane.walled.0, -1.0), (lane.walled.1, 1.0)] {
            let frame = self.pit_frame(lane.at(along), lane.wall + 0.2);
            let forward = if lane.side == 1 { -away } else { away };
            let mesh = self.bucket(lane.at(along));
            mesh.block(frame, Vec3::new(-0.2, 0.0, -0.06), Vec3::new(0.2, 1.05, 0.06), m::RED);
            for k in 0..3 {
                for side in 0..if k == 2 { 1 } else { 2 } {
                    let x = if k == 2 { 0.0 } else { side as f32 * 0.74 - 0.37 };
                    tyre_stack(mesh, frame, Vec3::new(x, 0.0, forward * (0.46 + k as f32 * 0.70)), 3, (k + side) as f32 * 0.5);
                }
            }
        }
        let building = lane.building;
        self.edge = Some(lane.outer + 0.1);
        for (from, to) in [(0.0, building.0 - 0.4), (building.1 + 0.4, lane.end)] {
            if to - from > 3.0 {
                self.stretch(from, to, |props, s, step| {
                    props.ribbon(s, s + step, lane.side, &wall, m::CONCRETE, s);
                    props.fence_section(s, step, lane.side, 0.25, s);
                });
            }
        }
        self.edge = None;
        for along in [lane.limited.0, lane.limited.1] {
            let frame = self.pit_frame(lane.at(along), lane.wall + 0.6);
            self.paint(frame, lane.at(along), [0.0, lane.outer - lane.wall - 1.0], [-0.2, 0.2]);
        }
        for stall in 0..crate::pits::STALLS {
            let (along, d) = lane.stall(stall);
            let s = lane.at(along);
            let frame = self.pit_frame(s, d.abs());
            let (wide, long, line) = (1.45, 3.3, 0.06);
            for x in [-wide, wide] {
                self.paint(frame, s, [x - line, x + line], [-long, long]);
            }
            for z in [-long, long] {
                self.paint(frame, s, [-wide, wide], [z - line, z + line]);
            }
        }
    }

    fn paint(&mut self, frame: Frame, s: f32, x: [f32; 2], z: [f32; 2]) {
        let p = |x: f32, z: f32| {
            let mut at = frame.at(Vec3::new(x, 0.0, z));
            let hint = self.track.sample_at(s).0;
            at.y = self.track.ground(at.x, at.z, Some(hint)).0 + 0.035;
            at
        };
        let corners = [p(x[0], z[1]), p(x[1], z[1]), p(x[1], z[0]), p(x[0], z[0])];
        self.bucket(s).panel(corners, m::WHITE);
    }

    fn pit_rail(&mut self, s: f32, step: f32, u: f32) {
        let side = self.track.pit_side;
        let (a, first) = self.wall_point(s, side, 0.25);
        let (b, second) = self.wall_point(s + step, side, 0.25);
        let mesh = self.bucket(s);
        let length = a.distance(b);
        let uv = [Vec2::new(u, 1.0), Vec2::new(u + length, 1.0), Vec2::new(u + length, 2.0), Vec2::new(u, 2.0)];
        let (near, far) = (a - first.right * 0.05, b - second.right * 0.05);
        mesh.quad([near + Vec3::Y * 1.05, far + Vec3::Y * 1.05, far + Vec3::Y * 2.0, near + Vec3::Y * 2.0], uv, m::FENCE);
        mesh.rod(a + Vec3::Y * 1.0, a + Vec3::Y * 2.0, 0.03, 6, m::STEEL);
        mesh.rod(a + Vec3::Y * 2.0, b + Vec3::Y * 2.0, 0.025, 6, m::STEEL);
    }

    fn boards(&mut self) {
        let mut s = 30.0;
        let mut kind = 0u32;
        while s < self.track.length - 20.0 {
            for side in 0..2 {
                let sample = self.track.at(s + 6.0);
                if self.track.pit_share(&sample, side) > 0.2 {
                    continue;
                }
                let zone = value_noise(s * 0.006 + side as f32 * 40.0, 3.0);
                let corner = sample.runoff[side] > 0.55;
                if zone < 0.42 && !corner && s > 700.0 {
                    continue;
                }
                let offset = if self.track.street { -0.19 } else { -0.13 };
                let (low, high) = if corner { (0.08, 0.98) } else { (0.10, 0.98) };
                let joints = std::iter::successors(Some(s), |at| Some(self.panel(at + 0.05, side).1).filter(|at| *at < s + 11.95));
                let cuts: Vec<f32> = joints.chain([s + 12.0]).collect();
                for pair in cuts.windows(2) {
                    let [a, b] = [pair[0] + 1e-3, pair[1] - 1e-3].map(|at| self.wall_line(at, side, offset));
                    let mut corners = [
                        a + Vec3::Y * low,
                        b + Vec3::Y * low,
                        b + Vec3::Y * high,
                        a + Vec3::Y * high,
                    ];
                    let (u0, u1) = ((pair[0] - s) / 12.0, (pair[1] - s) / 12.0);
                    let base = kind as f32;
                    let mut uv = [
                        Vec2::new(u0, base), Vec2::new(u1, base), Vec2::new(u1, base + 0.999), Vec2::new(u0, base + 0.999),
                    ];
                    if side == 0 {
                        corners.reverse();
                        uv.reverse();
                    } else {
                        for t in &mut uv {
                            t.x = 1.0 - t.x;
                        }
                    }
                    self.bucket(s).quad(corners, uv, m::BOARD);
                }
                kind = (kind + 1) % BOARD_COUNT;
            }
            s += 12.6;
        }
    }

    fn grandstand(&mut self, s0: f32, length: f32, side: usize, gap: f32, rows: usize) {
        let track = self.track;
        let sign = if side == 0 { -1.0 } else { 1.0 };
        let bays = (length / 6.0).round() as usize;
        let bay = length / bays as f32;
        let reach = sign * stand_reach(track, s0, length, side, gap);
        let trim = track.pit.as_ref().map_or(Trim::Red, |pit| pit.house.trim);
        let place = |s: f32, x: f32, y: f32| {
            let sample = track.at(s);
            let (height, _) = track.profile(&sample, reach);
            let p = sample.pos + sample.right * (reach + sign * x);
            Vec3::new(p.x, height + y, p.z)
        };
        let depth = rows as f32 * 0.82;
        let rise = 0.44;
        let front = 2.2;
        let top = front + rows as f32 * rise;
        let back = depth + 0.4;
        let roof = stand_roof(rows);
        for i in 0..bays {
            let s = s0 + i as f32 * bay;
            let e = s + bay;
            let sample = track.at(s + bay * 0.5);
            let slab = |mesh: &mut Mesh, x: [f32; 2], y: [f32; 2], z: [f32; 2], material: u32| {
                mesh.solid([
                    place(z[1], x[0], y[0]), place(z[1], x[1], y[0]), place(z[1], x[1], y[1]), place(z[1], x[0], y[1]),
                    place(z[0], x[0], y[0]), place(z[0], x[1], y[0]), place(z[0], x[1], y[1]), place(z[0], x[0], y[1]),
                ], material);
            };
            let width = (place(s, depth * 0.5, 0.0) - place(e, depth * 0.5, 0.0)).with_y(0.0).length();
            let (seats, unit) = (seats(width), bay / width);
            let aisle = seats / 2;
            let steps = (0.30 + aisle as f32 * 0.54) * unit;
            let mut people = Vec::new();
            for row in 0..rows {
                for seat in 0..seats {
                    if self.random.next() < 0.86 && seat != aisle {
                        people.push((row, seat, self.random.next(), self.random.next(), self.random.next()));
                    }
                }
            }
            let mesh = self.bucket(s);
            slab(mesh, [-0.25, 0.0], [-0.5, front + 0.9], [s, e], m::CLADDING);
            slab(mesh, [-0.31, -0.19], [front + 0.9, front + 0.96], [s, e], m::STEEL);
            let brand = ((i / 3) as f32 + rows as f32) % BOARD_COUNT as f32;
            let share = |k: usize| (k % 3) as f32 / 3.0;
            let (mut u0, mut u1) = (share(i), share(i) + 1.0 / 3.0);
            if side == 1 {
                (u0, u1) = (1.0 - u0, 1.0 - u1);
            }
            mesh.quad(
                [place(s, -0.29, front - 0.35), place(e, -0.29, front - 0.35), place(e, -0.29, front + 0.60), place(s, -0.29, front + 0.60)],
                [Vec2::new(u0, brand), Vec2::new(u1, brand), Vec2::new(u1, brand + 0.999), Vec2::new(u0, brand + 0.999)],
                m::BOARD,
            );
            for row in 0..rows {
                let x = row as f32 * 0.82;
                let y = front + row as f32 * rise;
                slab(mesh, [x, x + 0.86], [y - 0.5, y], [s, e], m::CONCRETE);
                for (z0, z1) in [(0.09, steps - 0.27 * unit), (steps + 0.27 * unit, bay - 0.05)] {
                    let turn = |z: f32| (z / unit - 0.30) / 0.54 + 0.5;
                    chairs(mesh, |z, x, y| place(s + z, x, y), [x + 0.40, x + 0.81], [y + 0.43, y + 0.80], [z0, z1], [turn(z0), turn(z1)]);
                }
                slab(mesh, [x + 0.02, x + 0.41], [y, y + rise * 0.5], [s + steps - 0.24 * unit, s + steps + 0.24 * unit], m::CONCRETE);
            }
            for x in [0.3, depth * 0.55] {
                let y = front + x / 0.82 * rise;
                mesh.rod(place(s + 3.06, x, y), place(s + 3.06, x, y + 1.0), 0.025, 6, m::STEEL);
                mesh.rod(place(s + 3.06, x, y + 1.0), place(s + 3.06, x + depth * 0.4, y + 1.0 + depth * 0.4 / 0.82 * rise), 0.025, 6, m::STEEL);
            }
            for (row, seat, colour, tone, pose) in people {
                let z = (0.30 + seat as f32 * 0.54) * unit;
                let seat_place = place(s + z, row as f32 * 0.82 + 0.60, front + row as f32 * rise + 0.43);
                let frame = Frame { origin: seat_place, right: sample.right * sign, back: -sample.tangent };
                fan(mesh, frame, &Who::public(colour, tone), pose);
            }
            slab(mesh, [back, back + 0.2], [-0.5, top + 1.6], [s, e], m::CLADDING);
            stand_rear(mesh, |z, x, y| place(s, back + 0.2 + x, y).lerp(place(e, back + 0.2 + x, y), z), i, top, tone(trim), side == 1);
            for x in [depth * 0.35, depth * 0.75] {
                mesh.rod(place(s, x, -0.5), place(s, x, front + x / 0.82 * rise - 0.5), 0.14, 8, m::CONCRETE);
            }
            mesh.rod(place(s, back, -0.5), place(s, back, roof + 0.9), 0.16, 10, m::WHITE);
            mesh.rod(place(s, back, roof), place(s, -0.8, roof + 1.5), 0.10, 8, m::WHITE);
            mesh.rod(place(s, back, roof - 1.6), place(s, depth * 0.45, roof + 0.75), 0.08, 8, m::WHITE);
            for x in [0.2, depth * 0.33, depth * 0.66] {
                let y = mix(roof + 1.45, roof, (x + 0.8) / (back + 0.8));
                mesh.rod(place(s, x, y), place(e, x, y), 0.05, 6, m::WHITE);
            }
            let sheet = |low: f32| [place(e, back + 0.8, roof + low), place(s, back + 0.8, roof + low), place(s, -1.2, roof + low + 1.65), place(e, -1.2, roof + low + 1.65)];
            mesh.panel(sheet(0.05), m::ROOF);
            mesh.panel(sheet(-0.04), m::WHITE);
            let first = mesh.vertices.len();
            slab(mesh, [-1.30, -1.20], [roof + 1.35, roof + 2.0], [s, e], m::STUCCO);
            toned(mesh, first, tone(trim));
            if i % 2 == 0 {
                slab(mesh, [0.6, 0.9], [roof + 1.05, roof + 1.15], [s + 2.0, s + 4.0], m::LAMP);
            }
        }
        for (far, s, inward) in [(false, s0, 0.12), (true, s0 + length, -0.12)] {
            let mesh = self.bucket(s);
            let at = |k: f32, x: f32, y: f32| place(s - inward * k, x, y);
            let tread = |x: f32| front + (x / 0.82).floor().clamp(0.0, rows as f32 - 1.0) * rise;
            for row in 0..rows {
                let x = row as f32 * 0.82;
                let y = tread(x + 0.1);
                mesh.solid([
                    at(1.0, x, y - 0.7), at(1.0, x + 0.82, y - 0.7), at(1.0, x + 0.82, y + 1.0), at(1.0, x, y + 1.0),
                    at(0.4, x, y - 0.7), at(0.4, x + 0.82, y - 0.7), at(0.4, x + 0.82, y + 1.0), at(0.4, x, y + 1.0),
                ], m::CLADDING);
            }
            let posts = (depth / 2.4).round().max(2.0) as usize;
            let post = |k: usize| 0.1 + (depth - 0.2) * k as f32 / posts as f32;
            for k in 0..=posts {
                let (x, high) = (post(k), tread(post(k) - 0.05) - 0.6);
                mesh.rod(at(1.0, x, -0.5), at(1.0, x, high), 0.055, 6, m::STEEL);
                if k == posts { continue; }
                let next = post(k + 1);
                for level in 1..=(high / 2.0) as usize {
                    mesh.rod(at(1.0, x, level as f32 * 2.0), at(1.0, next, level as f32 * 2.0), 0.04, 6, m::STEEL);
                }
                let (low, up) = if k % 2 == 0 { (x, next) } else { (next, x) };
                mesh.rod(at(1.0, low, -0.3), at(1.0, up, high), 0.032, 6, m::STEEL);
            }
            let (near, away, low) = (0.25, depth - 0.25, 0.75);
            let brand = ((rows + far as usize * 3 + side) as u32 % BOARD_COUNT) as f32;
            let (u0, u1) = if (side == 0) != far { (1.0, 0.0) } else { (0.0, 1.0) };
            let tall = (depth / 14.0).clamp(0.9, 1.3);
            mesh.quad([at(1.6, near, low), at(1.6, away, low), at(1.6, away, low + tall), at(1.6, near, low + tall)], [Vec2::new(u0, brand), Vec2::new(u1, brand), Vec2::new(u1, brand + 0.999), Vec2::new(u0, brand + 0.999)], m::BOARD);
        }
    }

    fn garage(&mut self, frame: Frame, s: f32, half: f32, team: Option<usize>, slot: usize) {
        let b = Vec3::new;
        let (near, far) = (0.52, 9.0);
        let Some(team) = team else {
            let mesh = self.bucket(s);
            mesh.panel([frame.at(b(0.30, 0.0, half)), frame.at(b(0.30, 0.0, 0.45 - half)), frame.at(b(0.30, 3.5, 0.45 - half)), frame.at(b(0.30, 3.5, half))], m::ROOF);
            return;
        };
        let own = team as f32;
        let crew: Vec<[f32; 4]> = (0..4).map(|_| [self.random.next(), self.random.next(), self.random.next(), self.random.next()]).collect();
        let mesh = self.bucket(s);
        let low = 0.03;
        let (open, shut) = (0.45 - half, half - 0.62);
        let mut kit = Kit { mesh: &mut *mesh, frame, team: own };
        let long = far - near - 0.99;
        for k in 0..3 {
            let bay = long / 3.0;
            let x = near + 0.6 + bay * (k as f32 + 0.5);
            for (z, turn, tools) in [(open, -FRAC_PI_2, true), (shut, FRAC_PI_2, false)] {
                let place = kit.at(b(x, low, z), turn);
                if tools {
                    kit.plain_bay(place, bay, k);
                } else {
                    kit.slab(place, b(-0.04, 0.0, -bay * 0.5), b(0.0, 1.985, bay * 0.5), Ground::Dark);
                }
                kit.wall_panel(place, bay, 1.985, 3.36, if k % 2 == 1 { 0.70 } else { 0.0 });
            }
        }
        kit.wall_panel(kit.at(b(far, low, -0.085), 0.0), 2.0 * half - 1.08, 0.0, 3.36, 0.46);
        let long = (far - near) * 0.36;
        kit.pod(kit.at(b(near + long + 0.5, 0.0, 0.2), FRAC_PI_2), 3.06, 1.6, long, false);
        mesh.panel([b(near, 3.49, shut), b(far, 3.49, shut), b(far, 3.49, open), b(near, 3.49, open)].map(|c| frame.at(c)), m::INTERIOR);
        mesh.panel([b(near, low, shut), b(far, low, shut), b(far, low, open), b(near, low, open)].map(|c| frame.at(c)), m::FLOOR);
        mesh.block(frame, b(near - 0.02, -0.5, open), b(near, low, shut), m::CONCRETE);
        if slot % 2 == 0 {
            for k in 0..6 {
                let (x, z) = (2.0 + (k % 3) as f32 * 0.82, half - 1.06 - (k / 3) as f32 * 0.82);
                tyre_stack(mesh, frame, b(x, 0.05, z), if k % 2 == 0 { 4 } else { 3 }, (k % 3) as f32);
            }
        }
        let boom = 3.05;
        mesh.rod(frame.at(b(0.4, boom, 0.0)), frame.at(b(-6.4, boom + 0.15, 0.0)), 0.05, 8, m::DARK);
        mesh.rod(frame.at(b(-1.6, 4.3, 0.0)), frame.at(b(-5.2, boom + 0.12, 0.0)), 0.015, 5, m::STEEL);
        for x in [-6.2, -2.4] {
            mesh.block(frame, b(x - 0.09, boom + 0.02, -1.15), b(x + 0.09, boom + 0.16, 1.15), m::DARK);
        }
        for (x, z) in [(-6.2, -1.05), (-6.2, 1.05), (-2.4, -1.05), (-2.4, 1.05)] {
            let stowed = x < -4.0;
            let gun = if stowed { b(x + 0.10, boom - 0.34, z) } else { b(x, 1.62, z) };
            let hang = if stowed { b(x + 0.20, boom - 0.30, z) } else { gun + b(0.02, 0.05, 0.0) };
            let slack = if stowed { 1.05 } else { 0.16 };
            let from = b(x - 0.05, boom + 0.02, z);
            let turn = |k: usize| {
                let t = k as f32 / 16.0;
                let dip = (t * std::f32::consts::PI).sin();
                let aside = if stowed { b(0.0, -slack * dip, 0.10 * dip) } else { b(0.0, 0.0, slack * (t * std::f32::consts::TAU).sin()) };
                frame.at(from.lerp(hang, t) + aside)
            };
            for k in 0..16 {
                mesh.rod(turn(k), turn(k + 1), 0.010, 5, m::DARK);
            }
            if stowed {
                mesh.rod(frame.at(b(x + 0.10, boom + 0.02, z)), frame.at(b(x + 0.10, boom - 0.30, z)), 0.008, 5, m::STEEL);
            }
            Kit { mesh: &mut *mesh, frame, team: team as f32 }.wheel_gun(frame, gun);
        }
        let mut kit = Kit { mesh, frame, team: team as f32 };
        match slot {
            0 => kit.tyre_trolley(kit.at(b(1.7, 0.03, 0.45 - half + 1.3), 1.45), 1.0),
            1 => kit.jack(kit.at(b(0.95, 0.03, -1.7), 0.3)),
            2 => kit.spare_nose(kit.at(b(2.4, 0.03, half - 1.7), 0.2)),
            _ => kit.tyre_trolley(kit.at(b(1.7, 0.03, half - 1.45), -1.45), 0.0),
        }
        kit.extinguisher(kit.at(b(0.75, 0.03, half - 0.78), 0.0));
        for (k, [x, z, tone, turn]) in crew.into_iter().enumerate() {
            let bench = open + 1.02;
            let posts = match slot % 2 {
                1 => [(3.05, 1.42, FRAC_PI_2), (5.75, 1.50, FRAC_PI_2), (4.6, bench, FRAC_PI_2)],
                _ if slot == 2 => [(3.4, bench, FRAC_PI_2), (5.6, bench, FRAC_PI_2), (6.2, 0.6, PI)],
                _ => [(5.0, bench, FRAC_PI_2), (6.4, bench, FRAC_PI_2), (4.9, 0.9, 0.0)],
            };
            let at = if k == 3 { b(1.25 + x * 0.4, 0.03, 0.9 + z * 1.1) } else { b(posts[k].0 + (x - 0.5) * 0.4, 0.03, posts[k].1 + (z - 0.5) * 0.12) };
            let turn = if k == 3 { (turn - 0.5) * 1.2 } else { posts[k].2 + (turn - 0.5) * 0.5 };
            let pose = if k == 3 { Pose::working(tone * 7.3) } else { Pose::busy(tone * 7.3) };
            figure(kit.mesh, turned(frame, at, turn), &Who::crew(tone, team as f32), &pose);
        }
        if slot % 2 == 1 {
            let place = Mat4::from_cols((-frame.back).extend(0.0), Vec3::Y.extend(0.0), frame.right.extend(0.0), frame.at(b(4.25, low, -0.09)).extend(1.0));
            let car = Car::on_grid(self.track, 0.0, 0.0);
            self.bays.push(crate::hall::place(place, &crate::game::standing(&car, (team, slot / 2), (team + slot / 2) % 3)));
        }
    }

    fn pit_building(&mut self) {
        let track = self.track;
        let Some(pit) = &track.pit else { return };
        let teams = crate::teams::Season::load().map(|season| season.teams.len()).unwrap_or(11);
        let bay = pit.bay_m;
        let bays = pit.garages;
        let house = pit.house;
        let top = GROUND_FLOOR + house.floors as f32 * STOREY;
        let yards: Vec<f32> = (0..bays).map(|i| self.yard(pit.building_at_m + if track.pit_side == 1 { i } else { bays - 1 - i } as f32 * bay)).collect();
        for i in 0..bays {
            let s = pit.building_at_m + if track.pit_side == 1 { i } else { bays - 1 - i } as f32 * bay;
            let half = bay * 0.5;
            let mut frame = self.pit_frame(s + half, self.track.pit_wall + GARAGE_DOOR);
            frame.origin.y += self.sunk(frame, s, half);
            let b = Vec3::new;
            let spare = bays - teams * 4;
            let team = (i >= spare).then(|| teams - 1 - (i - spare) / 4);
            let slot = i % 4;
            self.garage(frame, s, half, team, slot);
            let guests: Vec<[f32; 4]> = (0..7).map(|_| [self.random.next(), self.random.next(), self.random.next(), self.random.next()]).collect();
            let mesh = self.bucket(s);
            mesh.block(frame, b(0.0, -0.5, -half), b(0.5, 3.5, 0.45 - half), m::CLADDING);
            if team.is_some() {
                mesh.block(frame, b(0.0, -0.5, half - 0.62), b(0.5, 3.5, half), m::CLADDING);
            }
            mesh.block(frame, b(0.0, 3.5, -half), b(0.5, 4.35, half), m::CLADDING);
            let fascia = [b(-0.03, 3.52, half), b(-0.03, 3.52, -half), b(-0.03, 4.33, -half), b(-0.03, 4.33, half)].map(|c| frame.at(c));
            match team {
                Some(team) => mesh.emblem([fascia[1], fascia[0], fascia[3], fascia[2]], Ground::Wall, team as f32, 0.84),
                None => {
                    let (u1, u0) = (1.0 - slot as f32 * 0.25, 0.75 - slot as f32 * 0.25);
                    mesh.quad(fascia, [Vec2::new(u1, 9.0), Vec2::new(u0, 9.0), Vec2::new(u0, 9.999), Vec2::new(u1, 9.999)], m::BOARD);
                }
            }
            for level in 0..house.floors {
                let y = GROUND_FLOOR + level as f32 * STOREY;
                mesh.block(frame, b(-2.4, y - 0.25, -half), b(13.9, y, half), m::CONCRETE);
                mesh.panel([b(0.4, y, half), b(0.4, y, -half), b(0.4, y + 3.45, -half), b(0.4, y + 3.45, half)].map(|c| frame.at(c)), m::GLASS);
                let glazed = mesh.vertices.len() - 4;
                let look = 100.0 + ((i / 2 * 7 + level as usize * 5) % 16) as f32 * 16.0;
                mesh.vertices[glazed..].iter_mut().for_each(|vertex| vertex.uv[0] += look);
                mesh.panel([b(-2.38, y - 0.262, -half), b(0.4, y - 0.262, -half), b(0.4, y - 0.262, half), b(-2.38, y - 0.262, half)].map(|c| frame.at(c)), m::WHITE);
                mesh.block(frame, b(-2.46, y - 0.30, -half), b(-2.40, y + 0.06, half), m::WHITE);
                for z in [-0.28, 0.16] {
                    mesh.block(frame, b(1.7, y + 0.70, z * bay - 0.5), b(2.5, y + 0.75, z * bay + 0.5), m::WHITE);
                    mesh.block(frame, b(2.05, y, z * bay - 0.05), b(2.15, y + 0.70, z * bay + 0.05), m::DARK);
                    mesh.block(frame, b(3.6, y, z * bay - 0.8), b(4.3, y + 0.45, z * bay + 0.8), m::DARK);
                }
                if let Some(team) = team.filter(|_| level == 0 && slot == 1) {
                    mesh.emblem([b(-2.42, y + 0.14, -bay * 0.42), b(-2.42, y + 0.14, bay * 0.42), b(-2.42, y + 0.96, bay * 0.42), b(-2.42, y + 0.96, -bay * 0.42)].map(|c| frame.at(c)), Ground::Wall, team as f32, 0.86);
                }
                mesh.panel([b(5.0, y, half), b(5.0, y, -half), b(5.0, y + 3.45, -half), b(5.0, y + 3.45, half)].map(|c| frame.at(c)), m::INTERIOR);
                mesh.panel([b(0.5, y + 3.40, half), b(5.0, y + 3.40, half), b(5.0, y + 3.40, -half), b(0.5, y + 3.40, -half)].map(|c| frame.at(c)), m::LAMP);
                for k in 0..3 {
                    let z = -half + k as f32 * bay / 3.0;
                    mesh.block(frame, b(0.30, y, z - 0.04), b(0.44, y + 3.45, z + 0.04), m::DARK);
                }
                if house.face != Face::Bands {
                    mesh.panel([b(-2.35, y + 0.1, half), b(-2.35, y + 0.1, -half), b(-2.35, y + 1.0, -half), b(-2.35, y + 1.0, half)].map(|c| frame.at(c)), m::GLASS);
                }
                pit_face(mesh, frame, house, y, half);
                mesh.rod(frame.at(b(-2.35, y + 1.05, half)), frame.at(b(-2.35, y + 1.05, -half)), 0.03, 6, m::STEEL);
                mesh.rod(frame.at(b(-2.35, y, -half)), frame.at(b(-2.35, y + 1.05, -half)), 0.025, 6, m::STEEL);
            }
            for [x, z, tone, turn] in guests {
                let (level, z) = ((tone * 7.0).fract() * house.floors as f32, (z - 0.5) * bay * 0.9);
                let y = GROUND_FLOOR + level.floor() * STOREY;
                let at = if turn < 0.6 { b(-1.9 + x * 0.5, y, z) } else { b(1.0 + x * 3.4, y, z) };
                bystander(mesh, turned(frame, at, (turn - 0.3) * 1.5), Vec2::new(tone, x), turn);
            }
            pit_roof(mesh, frame, house, top, half, [i as f32 / bays as f32, (i + 1) as f32 / bays as f32]);
            if i % 5 == 2 && house.roof == Roof::Flat {
                mesh.block(frame, b(5.0, top + 0.35, -1.4), b(8.4, top + 1.6, 1.4), m::CLADDING);
                mesh.block(frame, b(5.3, top + 1.6, -1.0), b(8.1, top + 1.75, 1.0), m::DARK);
            }
            let rear = [b(14.0, -0.5, -half), b(14.0, -0.5, half), b(14.0, top, half), b(14.0, top, -half)].map(|c| frame.at(c));
            if track.street {
                let (u, floors) = ((12.0 * 4.0 + 1.0) * 64.0 + (i % 16) as f32 * 2.0, (house.floors + 2) as f32);
                let level = |y: f32| floors * 128.0 + 8.0 + y / 3.05;
                mesh.quad(rear, [Vec2::new(u + 2.0, level(-0.5)), Vec2::new(u, level(-0.5)), Vec2::new(u, level(top)), Vec2::new(u + 2.0, level(top))], m::FACADE);
            } else {
                mesh.panel(rear, m::CLADDING);
                pit_rear(mesh, frame, house, half, i);
            }
            if i == 0 || i + 1 == bays {
                let (z0, z1) = if i == 0 { (half, half + 0.1) } else { (-half - 0.1, -half) };
                mesh.block(frame, b(0.0, -0.5, z0), b(14.0, top, z1), m::CLADDING);
            }
            let deck = |x: f32, z: f32| frame.at(b(x, 0.06, z));
            let yard = if track.street { 14.6 } else { yards[i] };
            mesh.panel([deck(14.0, half), deck(yard, half), deck(yard, -half), deck(14.0, -half)], m::PAVING);
            if i % 4 == 1 && track.lane.is_some_and(|lane| (lane.walled.0 + 4.0..lane.walled.1 - 4.0).contains(&lane.along(s + bay * 0.5))) {
                let stand = self.pit_frame(s + bay * 0.5, self.track.pit_wall + 1.6);
                self.pit_wall_desk(stand, s, team);
            }
            if i % 2 == 0 && !track.street && yards[i] >= PARKED && yards[(i + 1).min(bays - 1)] >= PARKED {
                if let Some(team) = team {
                    let lorry = Frame { origin: frame.at(b(24.0, 0.06, (i % 4) as f32 * 0.4)), ..frame };
                    self.lorry(lorry, s, team);
                }
            }
        }
    }

    fn sunk(&self, frame: Frame, s: f32, half: f32) -> f32 {
        let track = self.track;
        let sign = if track.pit_side == 1 { 1.0 } else { -1.0 };
        let mut deepest = 0.0f32;
        for k in 0..=4 {
            let z = (k as f32 / 2.0 - 1.0) * half;
            for depth in 0..=9 {
                let p = frame.at(Vec3::new(depth as f32, 0.0, z));
                let along = s + half - z * sign;
                let ground = track.verge(&track.at(along), sign * (track.pit_wall + GARAGE_DOOR + depth as f32));
                deepest = deepest.max(ground - p.y);
            }
        }
        deepest
    }

    fn yard(&self, s: f32) -> f32 {
        let bay = self.track.pit.as_ref().map_or(crate::course::GARAGE, |pit| pit.bay_m);
        let frame = self.pit_frame(s + bay * 0.5, self.track.pit_wall + GARAGE_DOOR);
        let clear = |back: f32| {
            [-0.5, 0.5].iter().all(|z| {
                let p = frame.at(Vec3::new(back, 0.0, z * bay));
                self.track.off_road(p.x, p.z, 1.5) && (self.track.terrain_height(p.x, p.z).0 - p.y).abs() < DROPPED
            })
        };
        (15..=62).map(|k| k as f32).take_while(|back| clear(*back)).last().unwrap_or(14.6)
    }

    fn pit_wall_desk(&mut self, stand: Frame, s: f32, team: Option<usize>) {
        let b = Vec3::new;
        let tones: Vec<f32> = (0..5).map(|_| self.random.next()).collect();
        let mesh = self.bucket(s);
        let row = team.unwrap_or(0) as f32;
        let coloured = |mesh: &mut Mesh, low: Vec3, high: Vec3, ground: Ground| match team {
            Some(_) => mesh.slab(stand, low, high, ground, row),
            None => mesh.block(stand, low, high, m::CLADDING),
        };
        let sign = |mesh: &mut Mesh, corners: [Vec3; 4], share: f32| match team {
            Some(_) => mesh.emblem(corners.map(|c| stand.at(c)), Ground::Wall, row, share),
            None => mesh.panel(corners.map(|c| stand.at(c)), m::DARK),
        };
        mesh.block(stand, b(-0.5, 0.0, -2.45), b(1.15, 0.10, 2.45), m::DARK);
        coloured(mesh, b(-0.46, 0.10, -2.40), b(1.10, 0.34, 2.40), Ground::Wall);
        mesh.block(stand, b(-0.48, 0.34, -2.42), b(1.12, 0.37, 2.42), m::STEEL);
        coloured(mesh, b(-0.56, 0.37, -2.40), b(-0.40, 1.92, 2.40), Ground::Dark);
        coloured(mesh, b(-0.585, 1.88, -2.44), b(-0.36, 1.96, 2.44), Ground::Trim);
        sign(mesh, [b(-0.567, 1.22, 2.36), b(-0.567, 1.22, -2.36), b(-0.567, 1.84, -2.36), b(-0.567, 1.84, 2.36)], 0.80);
        mesh.block(stand, b(-0.40, 1.05, -2.30), b(0.14, 1.09, 2.30), m::DARK);
        mesh.block(stand, b(0.10, 1.03, -2.31), b(0.17, 1.10, 2.31), m::STEEL);
        let screen = |mesh: &mut Mesh, x: f32, y: [f32; 2], z: f32, half: f32, lean: f32, shown: usize| {
            mesh.block(stand, b(x - 0.035, y[0], z - half), b(x - 0.012, y[1], z + half), m::DARK);
            let first = mesh.vertices.len();
            mesh.panel([b(x, y[0] + 0.02, z - half + 0.02), b(x, y[0] + 0.02, z + half - 0.02), b(x + lean, y[1] - 0.02, z + half - 0.02), b(x + lean, y[1] - 0.02, z - half + 0.02)].map(|c| stand.at(c)), m::SCREEN);
            mesh.vertices[first..].iter_mut().for_each(|vertex| vertex.uv[0] += 8.0 * (shown % 4 + 4) as f32);
        };
        for k in 0..5 {
            let z = -1.95 + k as f32 * 0.96;
            screen(mesh, -0.33, [1.30, 1.78], z, 0.43, 0.0, k);
            screen(mesh, -0.08, [2.26, 2.62], z, 0.36, 0.04, k * 3 + 1);
            mesh.block(stand, b(-0.22, 1.09, z - 0.20), b(-0.05, 1.105, z + 0.20), m::STEEL);
            mesh.drum(stand.at(b(0.02, 1.09, z + 0.33)), stand.at(b(0.02, 1.28, z + 0.33)), 0.032, 8, m::WHITE);
            mesh.drum(stand.at(b(0.55, 0.37, z)), stand.at(b(0.55, 0.40, z)), 0.20, 12, m::STEEL);
            mesh.rod(stand.at(b(0.55, 0.40, z)), stand.at(b(0.55, 1.01, z)), 0.028, 6, m::STEEL);
            mesh.drum(stand.at(b(0.55, 1.01, z)), stand.at(b(0.55, 1.08, z)), 0.19, 12, m::DARK);
        }
        mesh.rod(stand.at(b(0.30, 0.66, -2.3)), stand.at(b(0.30, 0.66, 2.3)), 0.02, 6, m::STEEL);
        for (k, tone) in tones.into_iter().enumerate() {
            let seat = Frame { origin: stand.at(b(0.52, 1.08, -1.95 + k as f32 * 0.96)), ..stand };
            let who = if team.is_some() { Who::crew(tone * 0.69, row) } else { Who::public(tone, tone) };
            figure(mesh, seat, &who, &Pose::driving_desk());
        }
        coloured(mesh, b(-0.85, 2.74, -2.75), b(1.45, 2.98, 2.75), Ground::Wall);
        coloured(mesh, b(-0.88, 2.70, -2.78), b(1.48, 2.74, 2.78), Ground::Trim);
        mesh.block(stand, b(-0.80, 2.67, -2.70), b(1.40, 2.70, 2.70), m::WHITE);
        sign(mesh, [b(1.457, 2.75, -2.7), b(1.457, 2.75, 2.7), b(1.457, 2.97, 2.7), b(1.457, 2.97, -2.7)], 0.86);
        sign(mesh, [b(-0.857, 2.75, 2.7), b(-0.857, 2.75, -2.7), b(-0.857, 2.97, -2.7), b(-0.857, 2.97, 2.7)], 0.86);
        for z in [-2.55, 2.55] {
            mesh.rod(stand.at(b(-0.5, 0.0, z)), stand.at(b(-0.5, 2.70, z)), 0.045, 8, m::STEEL);
            mesh.rod(stand.at(b(1.0, 0.0, z)), stand.at(b(1.0, 2.70, z)), 0.045, 8, m::STEEL);
        }
        for (z, tall) in [(2.0, 5.6), (1.6, 4.4), (-1.9, 3.9)] {
            mesh.rod(stand.at(b(0.2, 2.98, z)), stand.at(b(0.2, tall, z)), 0.02, 6, m::STEEL);
        }
        mesh.drum(stand.at(b(0.5, 2.98, -1.2)), stand.at(b(0.5, 3.12, -1.2)), 0.22, 12, m::WHITE);
    }

    fn lorry(&mut self, frame: Frame, s: f32, team: usize) {
        let b = Vec3::new;
        let mesh = self.bucket(s);
        let own = team as f32;
        let sheet = |mesh: &mut Mesh, corners: [Vec3; 4], ground: Ground| mesh.sheet(corners.map(|c| frame.at(c)), ground, own);
        let (x0, x1, wide) = (0.0, 13.6, 1.27);
        for side in [-1.0f32, 1.0] {
            let z = side * wide;
            sheet(mesh, [b(x0, 1.0, z), b(x1, 1.0, z), b(x1, 1.25, z), b(x0, 1.25, z)], Ground::Trim);
            let (near, far) = if side > 0.0 { (x0, x1) } else { (x1, x0) };
            mesh.emblem([b(near, 1.25, z), b(far, 1.25, z), b(far, 4.0, z), b(near, 4.0, z)].map(|c| frame.at(c)), Ground::Wall, own, 0.72);
        }
        for x in [x0, x1] {
            sheet(mesh, [b(x, 1.0, -wide), b(x, 1.0, wide), b(x, 4.0, wide), b(x, 4.0, -wide)], Ground::Wall);
        }
        mesh.panel([b(x0, 4.0, wide), b(x1, 4.0, wide), b(x1, 4.0, -wide), b(x0, 4.0, -wide)].map(|c| frame.at(c)), m::WHITE);
        mesh.block(frame, b(0.4, 0.75, -1.1), b(13.4, 0.98, 1.1), m::DARK);
        sheet(mesh, [b(14.3, 0.7, 1.24), b(16.4, 0.7, 1.24), b(16.2, 3.6, 1.24), b(14.3, 3.6, 1.24)], Ground::Wall);
        sheet(mesh, [b(14.3, 0.7, -1.24), b(16.4, 0.7, -1.24), b(16.2, 3.6, -1.24), b(14.3, 3.6, -1.24)], Ground::Wall);
        sheet(mesh, [b(16.4, 0.7, -1.24), b(16.4, 0.7, 1.24), b(16.2, 3.6, 1.24), b(16.2, 3.6, -1.24)], Ground::Wall);
        sheet(mesh, [b(14.3, 0.7, -1.24), b(14.3, 0.7, 1.24), b(14.3, 3.6, 1.24), b(14.3, 3.6, -1.24)], Ground::Wall);
        sheet(mesh, [b(14.3, 3.6, -1.24), b(16.2, 3.6, -1.24), b(16.2, 3.6, 1.24), b(14.3, 3.6, 1.24)], Ground::Wall);
        mesh.block(frame, b(16.25, 1.95, -1.1), b(16.42, 3.0, 1.1), m::DARK);
        for x in [1.6, 2.9, 4.2, 14.9] {
            for z in [-1.12, 0.82] {
                mesh.drum(frame.at(b(x, 0.51, z)), frame.at(b(x, 0.51, z + 0.30)), 0.51, 14, m::DARK);
            }
        }
    }

    fn big_screen(&mut self, s: f32, side: usize, back: f32) {
        let (p, sample) = self.wall_point(s, side, back);
        let sign = if side == 0 { -1.0 } else { 1.0 };
        let inward = (-sample.right * sign - sample.tangent * 0.7).normalize();
        let frame = Frame { origin: p, right: -inward, back: inward.cross(Vec3::Y) };
        let mesh = self.bucket(s);
        let b = Vec3::new;
        mesh.block(frame, b(0.1, 4.0, -5.0), b(0.9, 9.7, 5.0), m::DARK);
        mesh.quad(
            [b(0.08, 4.15, -4.85), b(0.08, 4.15, 4.85), b(0.08, 9.55, 4.85), b(0.08, 9.55, -4.85)].map(|c| frame.at(c)),
            [Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)],
            m::BIG_SCREEN,
        );
        for z in [-3.6, 3.6] {
            for x in [0.3, 2.2] {
                mesh.rod(frame.at(b(x, -0.8, z)), frame.at(b(0.5, 9.4, z)), 0.10, 8, m::STEEL);
            }
            for k in 0..4 {
                let y = k as f32;
                mesh.rod(frame.at(b(0.3, y, z)), frame.at(b(2.1 - y * 0.17, y + 1.0, z)), 0.04, 6, m::STEEL);
            }
        }
        mesh.block(frame, b(-0.4, -0.6, -4.4), b(2.8, 0.5, 4.4), m::CONCRETE);
    }

    fn lamp_side(&self, s: f32) -> usize {
        let sample = self.track.at(s);
        (sample.barrier[1] < sample.barrier[0]) as usize
    }

    fn lamp_place(&self, wanted: f32) -> f32 {
        if !self.track.quiet_at(wanted) {
            return wanted;
        }
        let free = |s: &f32| {
            let (foot, _) = self.wall_point(*s, self.lamp_side(*s), 2.1);
            !self.track.roads_block(foot.x, foot.z, 1.9)
        };
        (0..60u32).map(|k| wanted + k.div_ceil(2) as f32 * if k % 2 == 0 { 1.0 } else { -1.0 }).find(free).unwrap_or(wanted)
    }

    fn footing(&mut self, s: f32, frame: Frame, x: [f32; 2], half: f32) {
        let Some(city) = &self.track.city else { return };
        let wet = [-half, half].iter().any(|z| {
            let p = frame.at(Vec3::new(x[1], 0.0, *z));
            city.sea(p.x, p.z) > 0.0
        });
        if wet {
            let bed = -frame.origin.y - 3.0;
            let centre = frame.at(Vec3::X * (x[0] + x[1]) * 0.5);
            self.footings.push(Berth { centre: Vec2::new(centre.x, centre.z), ahead: Vec2::new(frame.right.x, frame.right.z).normalize(), length: x[1] - x[0], beam: half * 2.0 });
            let mesh = self.bucket(s);
            mesh.block(frame, Vec3::new(x[0], bed, -half), Vec3::new(x[1], -0.02, half), m::CONCRETE);
            mesh.block(frame, Vec3::new(x[0], -0.02, -half - 0.12), Vec3::new(x[1] + 0.12, 0.14, half + 0.12), m::CONCRETE);
        }
    }

    fn stand_lamps(&self) -> Vec<Lamp> {
        let track = self.track;
        let mut lamps = Vec::new();
        for stand in track.surroundings.stands.iter().filter(|stand| !stand.open) {
            let side = stand.side.index();
            let sign = if side == 0 { -1.0 } else { 1.0 };
            let reach = stand_reach(track, stand.at_m, stand.length_m, side, stand.gap_m);
            let count = (stand.length_m / 20.0).ceil();
            for k in 0..count as usize {
                let sample = track.at(stand.at_m + (k as f32 + 0.5) * stand.length_m / count);
                let floor = track.profile(&sample, sign * reach).0;
                let spot = |x: f32, y: f32| (sample.pos + sample.right * sign * (reach + x)).with_y(floor + y);
                let rows = stand.rows as f32;
                let target = spot(rows * 0.82 * 0.6, 2.6 + rows * 0.44 * 0.6);
                lamps.push(Lamp::new(spot(0.8, stand_roof(stand.rows) + 1.0), target, 34.0, Vec3::new(1.0, 0.97, 0.90), 0.30));
            }
        }
        lamps
    }

    fn sign_lamps(&mut self) -> Vec<Lamp> {
        let track = self.track;
        let count = if track.surroundings.neon { (track.length / SIGN_GAP) as usize } else { 0 };
        let mut lamps = Vec::new();
        for k in 0..count {
            let middle = (k as f32 + 0.5) * track.length / count as f32;
            let places = [k % 2, 1 - k % 2].into_iter().flat_map(|side| (0..25).map(move |j| (middle + if j % 2 == 0 { 1.5 } else { -1.5 } * (j as f32 / 2.0).ceil(), side)));
            let hue = (value_noise(k as f32 * 0.41, 3.0) * 11.99) as usize % SIGN_HUES.len();
            let Some((s, side)) = places.into_iter().find(|(s, side)| self.sign_fits(*s, *side)) else { continue };
            let (foot, sample) = self.wall_point(s, side, 3.0);
            let toward = sample.right * if side == 0 { 1.0 } else { -1.0 };
            self.neon_sign(s, foot, toward, hue);
            lamps.push(Lamp::new(foot + Vec3::Y * 6.5 + toward * 0.3, foot + toward * 8.0, 40.0, Vec3::from(SIGN_HUES[hue]), 0.50));
        }
        lamps
    }

    fn sign_fits(&self, s: f32, side: usize) -> bool {
        let track = self.track;
        let (foot, sample) = self.wall_point(s, side, 3.0);
        let stood = track.surroundings.stands.iter().any(|stand| stand.side.index() == side && (s - stand.at_m + 6.0).rem_euclid(track.length) < stand.length_m + 12.0);
        !stood && track.pit_share(&sample, side) <= 0.0 && !track.roads_block(foot.x, foot.z, 2.6)
    }

    fn neon_sign(&mut self, s: f32, foot: Vec3, toward: Vec3, hue: usize) {
        let frame = Frame { origin: foot, right: toward.cross(Vec3::Y), back: toward };
        let mesh = self.bucket(s);
        for x in [-1.7, 1.7] {
            mesh.rod(frame.at(Vec3::new(x, -0.6, -0.14)), frame.at(Vec3::new(x, 7.0, -0.14)), 0.09, 8, m::DARK);
        }
        mesh.block(frame, Vec3::new(-2.4, 5.4, -0.12), Vec3::new(2.4, 7.4, 0.12), m::DARK);
        let at = |x: f32, y: f32| frame.at(Vec3::new(x, y, 0.125));
        let uv = |x: f32, y: f32| Vec2::new(hue as f32 * 8.0 + x, y);
        mesh.quad([at(-2.4, 5.4), at(2.4, 5.4), at(2.4, 7.4), at(-2.4, 7.4)], [uv(0.0, 0.0), uv(4.8, 0.0), uv(4.8, 2.0), uv(0.0, 2.0)], m::NEON);
    }

    fn floodlights(&mut self) -> Vec<Lamp> {
        let track = self.track;
        let count = (track.length / POST_GAP).round() as usize;
        let gap = track.length / count as f32;
        let mut lamps = self.stand_lamps();
        lamps.extend(self.sign_lamps());
        for i in 0..count {
            let s = self.lamp_place((i as f32 + 0.5) * gap);
            let sample = track.at(s);
            let stand = track.surroundings.stands.iter().filter(|stand| !stand.open).find(|stand| (s - stand.at_m).rem_euclid(track.length) < stand.length_m);
            let side = match stand {
                Some(stand) => stand.side.index(),
                None if track.pit_share(&sample, 1) > 0.0 => 0,
                None if track.pit_share(&sample, 0) > 0.0 => 1,
                None => self.lamp_side(s),
            };
            let sign = if side == 0 { -1.0 } else { 1.0 };
            let head = match stand {
                Some(stand) => {
                    let reach = stand_reach(track, stand.at_m, stand.length_m, side, stand.gap_m);
                    let (height, _) = track.profile(&sample, sign * reach);
                    (sample.pos + sample.right * sign * (reach - 1.7)).with_y(height + stand_roof(stand.rows) + 1.5)
                }
                None => {
                    let (foot, sample) = self.wall_point(s, side, 2.1);
                    let top = foot + Vec3::Y * MAST;
                    self.footing(s, Frame { origin: foot, right: sample.right * sign, back: -sample.tangent }, [-1.5, 0.7], 0.7);
                    let mesh = self.mast(s);
                    mesh.rod(foot - Vec3::Y * 0.6, foot + Vec3::Y * 0.5, 0.30, 10, m::CONCRETE);
                    mesh.rod(foot, top, 0.14, 10, m::STEEL);
                    top
                }
            };
            let (height, _) = track.profile(&sample, 0.0);
            let target = (sample.pos - sample.right * sign * 1.0).with_y(height);
            let lamp = Lamp::new(head, target, 78.0, Vec3::new(1.03, 1.0, 0.95), 0.94).narrow();
            let aim = Vec3::from(lamp.aim);
            let along = aim.cross(Vec3::Y).normalize();
            let lift = along.cross(aim);
            let mesh = self.mast(s);
            mesh.rod(head - along * 1.9 - lift * 0.05, head + along * 1.9 - lift * 0.05, 0.05, 8, m::STEEL);
            for k in 0..6 {
                let (u, v) = ((k % 3) as f32 * 1.2 - 1.2, (k / 3) as f32 * 0.72 - 0.36);
                let at = |x: f32, y: f32, z: f32| head + along * (u + x) + lift * (v + y) + aim * z;
                mesh.solid([
                    at(-0.5, -0.3, 0.02), at(0.5, -0.3, 0.02), at(0.5, 0.3, 0.02), at(-0.5, 0.3, 0.02),
                    at(-0.4, -0.22, 0.24), at(0.4, -0.22, 0.24), at(0.4, 0.22, 0.24), at(-0.4, 0.22, 0.24),
                ], m::DARK);
                let corners = [at(-0.38, -0.2, 0.26), at(0.38, -0.2, 0.26), at(0.38, 0.2, 0.26), at(-0.38, 0.2, 0.26)];
                mesh.quad(corners, [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y], m::FLOODLIGHT);
            }
            lamps.push(lamp);
        }
        lamps
    }

    fn onlookers(&mut self) {
        let track = self.track;
        let count = (track.length / 9.0) as usize;
        for i in 0..count {
            let s = i as f32 * 9.0;
            for side in 0..2 {
                let sample = track.at(s);
                if sample.runoff[side] < 0.8 || track.pit_share(&sample, side) > 0.0 || in_front_of_stand(track, s, side) || track.quiet_at(s) {
                    continue;
                }
                let crowd = (value_noise(s * 0.021, side as f32 * 9.0) * 14.0) as usize;
                for _ in 0..crowd {
                    let (back, along) = (7.0 + self.random.next().powi(2) * 9.0, s + self.random.next() * 9.0);
                    let (mut p, sample) = self.wall_point(along, side, back);
                    if let Some(height) = self.relief.and_then(|relief| relief.lowest(p.x, p.z, 0.18)) {
                        p.y = height;
                    }
                    let spot = Vec2::new(p.x, p.z);
                    let dry = track.city.as_ref().is_none_or(|city| city.sea(p.x, p.z) < -0.7 && city.clear(spot, 0.4));
                    if !track.off_road(p.x, p.z, 1.0) || !dry || track.scene.as_ref().is_some_and(|scene| !scene.free(spot, 0.4)) {
                        continue;
                    }
                    let sign = if side == 0 { -1.0 } else { 1.0 };
                    let frame = Frame { origin: p, right: sample.right * sign, back: -sample.tangent };
                    let (turn, tone, shade) = (self.random.range(-0.7, 0.7), self.random.next(), self.random.next());
                    bystander(self.bucket(s), turned(frame, Vec3::ZERO, turn), Vec2::new(tone, shade), turn.abs());
                }
            }
        }
    }

    fn oasis(&mut self) {
        let lush = crate::world::Grove::at(&self.track.id).map_or(0.0, |grove| grove.palms);
        let desert = self.track.sand() >= 0.5;
        if self.track.street || !desert && lush == 0.0 {
            return;
        }
        let track = self.track;
        let mut random = Random::new(29);
        let mut stood: Vec<Vec2> = Vec::new();
        for i in 0..(track.length / 11.0) as usize {
            let s = i as f32 * 11.0;
            let sample = track.at(s);
            for (side, sign) in [(0, -1.0), (1, 1.0)] {
                let row = value_noise(s * 0.004, 7.0 + side as f32 * 31.0) > if desert { 0.56 } else { 1.0 - 0.7 * lush };
                let stray = random.next() < if desert { 0.10 } else { 0.2 * lush };
                let away = if row { 9.0 } else { random.range(12.0, 60.0) };
                let p = sample.pos + sample.right * sign * (sample.barrier[side] + away);
                let foot = Vec2::new(p.x, p.z);
                if !(row || stray) || stood.iter().any(|other| other.distance(foot) < 8.0) {
                    continue;
                }
                let Some((height, _)) = crate::world::open_ground(track, p.x, p.z, 5.0) else { continue };
                stood.push(foot);
                crate::street::palm(self.bucket(s), &mut random, foot, height);
            }
        }
        if !desert {
            return;
        }
        let planted = track.scene.iter().flat_map(|scene| &scene.trees);
        let near = planted.filter_map(|foot| {
            let (height, beyond) = crate::world::open_ground(track, foot.x, foot.y, 4.0)?;
            (beyond < OASIS).then(|| (*foot, height))
        });
        for (foot, height) in near.collect::<Vec<_>>().into_iter().step_by(2).take(PALMS) {
            if stood.iter().all(|other| other.distance(foot) > 5.0) {
                stood.push(foot);
                let s = track.locate(foot.x, foot.y, None).s;
                crate::street::palm(self.bucket(s), &mut random, foot, height);
            }
        }
    }

    fn gantry(&mut self, s: f32, start: bool) {
        let half = self.track.half_width;
        let frame = self.frame(s, 0.0);
        let (gate, trim) = self.track.pit.as_ref().map_or((Gate::Truss, Trim::White), |pit| (pit.house.gate, pit.house.trim));
        let pit_side = self.track.pit_side;
        let beside = self.track.lane.filter(|lane| (-20.0..lane.end + 20.0).contains(&lane.along(s))).map(|lane| lane.outer - half + 1.0);
        let mesh = self.bucket(s);
        let b = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        let close = |side: usize| match beside {
            _ if start && pit_side == side => 4.4,
            Some(room) if pit_side == side => room,
            _ => 6.8,
        };
        let left = -half - close(0);
        let right = half + close(1);
        let first = mesh.vertices.len();
        match gate {
            Gate::Truss => truss(mesh, frame, left, right),
            Gate::Beam => {
                for x in [left, right] {
                    mesh.block(frame, b(x - 0.5, -0.5, -0.75), b(x + 0.5, 8.6, 0.75), m::STUCCO);
                }
                mesh.block(frame, b(left, 5.7, -0.55), b(right, 8.2, 0.55), m::STUCCO);
                mesh.block(frame, b(left - 0.5, 8.6, -0.95), b(right + 0.5, 8.85, 0.95), m::STUCCO);
            }
            Gate::Arch => {
                let rise = |t: f32, low: f32, high: f32| low + (high - low) * (1.0 - (t * 2.0 - 1.0).powi(2));
                let steps = 28;
                for k in 0..steps {
                    let [t0, t1] = [k, k + 1].map(|k| k as f32 / steps as f32);
                    let at = |t: f32, z: f32, high: f32| frame.at(b(mix(left, right, t), rise(t, 7.6, high), z));
                    for z in [-0.7, 0.7] {
                        mesh.rod(at(t0, z, 11.4), at(t1, z, 11.4), 0.16, 10, m::STUCCO);
                        mesh.rod(at(t0, z, 11.4), frame.at(b(mix(left, right, t0), 7.7, z * 0.6)), 0.03, 5, m::STUCCO);
                    }
                    mesh.rod(at(t0, -0.7, 11.4), at(t0, 0.7, 11.4), 0.06, 6, m::STUCCO);
                }
                for x in [left, right] {
                    for z in [-0.7, 0.7] {
                        mesh.rod(frame.at(b(x, -0.5, z)), frame.at(b(x, 7.6, z)), 0.18, 12, m::STUCCO);
                    }
                }
                mesh.block(frame, b(left, 5.75, -0.4), b(right, 5.95, 0.4), m::STUCCO);
            }
        }
        toned(mesh, first, tone(trim));
        for (z, flip) in [(0.62, false), (-0.62, true)] {
            let (x0, x1) = if flip { (right - 1.0, left + 1.0) } else { (left + 1.0, right - 1.0) };
            mesh.quad(
                [frame.at(b(x0, 6.0, z)), frame.at(b(x1, 6.0, z)), frame.at(b(x1, 7.9, z)), frame.at(b(x0, 7.9, z))],
                [Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(1.0, 0.999), Vec2::new(0.0, 0.999)],
                m::SIGN,
            );
        }
        mesh.block(frame, b(left + 0.9, 5.95, -0.60), b(right - 0.9, 7.95, 0.60), m::DARK);
        if start {
            for k in 0..5 {
                let x = (k as f32 - 2.0) * 0.86 - 1.2;
                mesh.block(frame, b(x - 0.24, 4.56, 0.35), b(x + 0.24, 5.88, 0.55), m::DARK);
                for row in 0..4 {
                    let (y, r) = (4.74 + row as f32 * 0.32, 0.14);
                    let uv = Vec2::new(k as f32, row as f32) * 2.0;
                    mesh.quad(
                        [b(x - r, y - r, 0.58), b(x + r, y - r, 0.58), b(x + r, y + r, 0.58), b(x - r, y + r, 0.58)].map(|p| frame.at(p)),
                        [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y].map(|corner| uv + corner),
                        m::RED_LAMP,
                    );
                    let rim = |t: f32| b(x - (t * PI).cos() * (r + 0.02), y + (t * PI).sin() * (r + 0.02), 0.0);
                    for part in 0..8 {
                        let [t0, t1] = [part, part + 1].map(|part| rim(part as f32 / 8.0));
                        let deep = |p: Vec3, z: f32| frame.at(b(p.x, p.y, z));
                        for corners in [[deep(t0, 0.55), deep(t1, 0.55), deep(t1, 0.80), deep(t0, 0.80)], [deep(t0, 0.80), deep(t1, 0.80), deep(t1, 0.55), deep(t0, 0.55)]] {
                            mesh.quad(corners, [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y], m::DARK);
                        }
                    }
                }
            }
        }
    }

    fn markers(&mut self) {
        let count = self.track.samples.len();
        let mut last = -500.0f32;
        for i in 1..count {
            let before = self.track.samples[i - 1].curvature.abs();
            let here = self.track.samples[i].curvature;
            let s = i as f32 * self.track.step;
            if before < 0.0028 && here.abs() >= 0.0028 && s - last > 200.0 {
                last = s;
                let side = (here < 0.0) as usize;
                let sign = if side == 0 { -1.0 } else { 1.0 };
                for (k, distance) in [50.0f32, 100.0, 150.0].into_iter().enumerate() {
                    let at = s - distance;
                    if self.track.quiet_at(at) && self.track.at(at).barrier[side] < self.track.half_width + 5.4 {
                        continue;
                    }
                    let frame = self.frame(at, sign * (self.track.half_width + 4.6));
                    let mesh = self.bucket(at);
                    let b = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
                    mesh.block(frame, b(-0.42, 0.55, -0.03), b(0.42, 1.55, 0.0), m::DARK);
                    mesh.quad(
                        [frame.at(b(-0.42, 0.55, 0.012)), frame.at(b(0.42, 0.55, 0.012)), frame.at(b(0.42, 1.55, 0.012)), frame.at(b(-0.42, 1.55, 0.012))],
                        [Vec2::new(k as f32 / 4.0, 1.0), Vec2::new((k + 1) as f32 / 4.0, 1.0), Vec2::new((k + 1) as f32 / 4.0, 1.999), Vec2::new(k as f32 / 4.0, 1.999)],
                        m::SIGN,
                    );
                    for x in [-0.3, 0.3] {
                        mesh.rod(frame.at(b(x, -0.1, -0.02)), frame.at(b(x, 0.6, -0.02)), 0.02, 6, m::STEEL);
                    }
                }
            }
        }
        let mut s = 120.0;
        while s < self.track.length {
            let side = ((s / 160.0) as usize) % 2;
            let sample = self.track.at(s);
            if self.track.pit_share(&sample, side) < 0.2 && !self.track.quiet_at(s) {
                let (p, sample) = self.wall_point(s, side, 1.6);
                let sign = if side == 0 { -1.0 } else { 1.0 };
                let frame = Frame { origin: p, right: sample.right * sign, back: -sample.tangent };
                let far = frame.at(Vec3::new(4.2, 0.0, 0.0));
                if !self.track.off_road(far.x, far.z, 0.3) {
                    s += 160.0;
                    continue;
                }
                self.footing(s, frame, [-1.0, 4.7], 1.4);
                let mesh = self.bucket(s);
                let b = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
                mesh.block(frame, b(0.8, -0.3, -1.1), b(2.8, 0.9, 1.1), m::DARK);
                mesh.block(frame, b(0.8, 0.9, -1.1), b(2.8, 1.0, 1.1), m::WHITE);
                for (x, z) in [(0.85, -1.05), (0.85, 1.05), (2.75, -1.05), (2.75, 1.05)] {
                    mesh.rod(frame.at(b(x, 1.0, z)), frame.at(b(x, 3.1, z)), 0.035, 6, m::STEEL);
                }
                mesh.block(frame, b(0.5, 3.1, -1.4), b(3.1, 3.22, 1.4), m::RED);
                bystander(mesh, turned(frame, b(1.35, 1.0, 0.1), 0.2), Vec2::new(0.07, 0.5), [0.053, 0.419, 0.60, 0.723][(s / 160.0) as usize % 4]);
                mesh.rod(frame.at(b(4.2, -0.5, 0.0)), frame.at(b(4.2, 13.0, 0.0)), 0.13, 8, m::STEEL);
                mesh.block(frame, b(3.3, 12.8, -1.2), b(3.6, 13.6, 1.2), m::DARK);
                mesh.block(frame, b(3.26, 12.9, -1.1), b(3.30, 13.5, 1.1), m::LAMP);
            }
            s += 160.0;
        }
    }
}

fn tone(trim: Trim) -> [f32; 2] {
    [trim as u32 as f32 + 0.5, 8.0]
}

fn truss(mesh: &mut Mesh, frame: Frame, left: f32, right: f32) {
    let b = Vec3::new;
    for x in [left, right] {
        for z in [-0.45, 0.45] {
            mesh.rod(frame.at(b(x, -0.5, z)), frame.at(b(x, 7.6, z)), 0.11, 10, m::WHITE);
        }
        for k in 0..7 {
            let y = k as f32;
            mesh.rod(frame.at(b(x, y, -0.45)), frame.at(b(x, y + 1.0, 0.45)), 0.04, 6, m::WHITE);
        }
    }
    for (y, z) in [(5.9, -0.45), (5.9, 0.45), (7.5, -0.45), (7.5, 0.45)] {
        mesh.rod(frame.at(b(left, y, z)), frame.at(b(right, y, z)), 0.08, 8, m::WHITE);
    }
    let bays = 18;
    for k in 0..bays {
        let x0 = mix(left, right, k as f32 / bays as f32);
        let x1 = mix(left, right, (k + 1) as f32 / bays as f32);
        for z in [-0.45, 0.45] {
            mesh.rod(frame.at(b(x0, 5.9, z)), frame.at(b(x1, 7.5, z)), 0.035, 6, m::WHITE);
        }
    }
}

fn roof_height(roof: Roof, x: f32, z: f32, t: f32) -> f32 {
    match roof {
        Roof::Flat => 0.35,
        Roof::Wave => 1.9 + 1.25 * (t * 5.0 * std::f32::consts::TAU).sin() + (5.0 - x) * 0.05,
        Roof::Sail => 0.5 + 6.2 * (-Vec2::new((x - 5.0) * 0.62, z).length() * 0.42).exp(),
        Roof::Pitched => 0.5 + 3.4 * (1.0 - (x - 5.0).abs() / 11.0),
        Roof::Blade => 0.6 + ((9.0 - x) / 14.5).max(0.0).powi(2) * 3.6,
    }
}

fn stand_rear(mesh: &mut Mesh, at: impl Fn(f32, f32, f32) -> Vec3, i: usize, top: f32, colour: [f32; 2], flipped: bool) {
    let wall = |mesh: &mut Mesh, x: f32, z: [f32; 2], y: [f32; 2], material: u32| {
        let corners = [at(z[1], x, y[0]), at(z[0], x, y[0]), at(z[0], x, y[1]), at(z[1], x, y[1])];
        mesh.panel(if flipped { [corners[1], corners[0], corners[3], corners[2]] } else { corners }, material);
    };
    let slab = |mesh: &mut Mesh, x: [f32; 2], z: [f32; 2], y: [f32; 2], material: u32| {
        mesh.solid([
            at(z[1], x[0], y[0]), at(z[1], x[1], y[0]), at(z[1], x[1], y[1]), at(z[1], x[0], y[1]),
            at(z[0], x[0], y[0]), at(z[0], x[1], y[0]), at(z[0], x[1], y[1]), at(z[0], x[0], y[1]),
        ], material);
    };
    let first = mesh.vertices.len();
    slab(mesh, [0.0, 0.10], [0.05, 1.0], [top + 1.1, top + 1.6], m::STUCCO);
    toned(mesh, first, colour);
    slab(mesh, [0.0, 0.22], [0.0, 0.05], [-0.5, top + 1.63], m::STEEL);
    if i % 4 == 1 {
        wall(mesh, 0.02, [0.12, 0.92], [0.0, 2.5], m::DARK);
        slab(mesh, [0.0, 1.5], [0.06, 0.98], [2.62, 2.74], m::WHITE);
    } else if i % 4 == 3 {
        wall(mesh, 0.02, [0.12, 0.92], [1.0, 2.4], m::GLASS);
        slab(mesh, [0.0, 0.35], [0.10, 0.94], [0.90, 1.0], m::STEEL);
        let awning = mesh.vertices.len();
        slab(mesh, [0.0, 1.3], [0.08, 0.96], [2.52, 2.60], m::STUCCO);
        toned(mesh, awning, colour);
    }
    if top > 5.4 {
        wall(mesh, 0.02, [0.08, 0.97], [3.5, (top - 0.2).min(5.0)], m::GLASS);
        slab(mesh, [0.0, 0.10], [0.05, 1.0], [3.36, 3.46], m::STEEL);
    }
}

fn pit_face(mesh: &mut Mesh, frame: Frame, house: House, y: f32, half: f32) {
    let b = Vec3::new;
    let first = mesh.vertices.len();
    match house.face {
        Face::Glass => {}
        Face::Fins => {
            const FINS: usize = 7;
            for k in 0..FINS {
                let z = mix(-half, half, (k as f32 + 0.5) / FINS as f32);
                mesh.block(frame, b(-2.86, y + 0.06, z - 0.045), b(-2.48, y + STOREY - 0.30, z + 0.045), m::STUCCO);
            }
            toned(mesh, first, tone(house.trim));
        }
        Face::Bands => {
            mesh.block(frame, b(-2.46, y + 0.06, -half), b(-2.30, y + 1.0, half), m::STUCCO);
            mesh.block(frame, b(-2.62, y + STOREY - 0.72, -half), b(-2.20, y + STOREY - 0.30, half), m::STUCCO);
            toned(mesh, first, tone(Trim::White));
            let line = mesh.vertices.len();
            mesh.block(frame, b(-2.49, y + 0.42, -half), b(-2.46, y + 0.60, half), m::STUCCO);
            toned(mesh, line, tone(house.trim));
        }
        Face::Frames => {
            for z in [-half, half - 0.24] {
                mesh.block(frame, b(-3.05, y - 0.30, z), b(-2.40, y + STOREY - 0.30, z + 0.24), m::STUCCO);
            }
            mesh.block(frame, b(-3.05, y + STOREY - 0.62, 0.24 - half), b(-2.40, y + STOREY - 0.30, half - 0.24), m::STUCCO);
            toned(mesh, first, tone(Trim::White));
            let line = mesh.vertices.len();
            mesh.block(frame, b(-3.07, y - 0.30, -0.07 - half), b(-3.05, y + STOREY - 0.30, 0.31 - half), m::STUCCO);
            toned(mesh, line, tone(house.trim));
        }
    }
}

fn pit_rear(mesh: &mut Mesh, frame: Frame, house: House, half: f32, i: usize) {
    let b = Vec3::new;
    let wall = |mesh: &mut Mesh, x: f32, y: [f32; 2], z: [f32; 2], material: u32| mesh.panel([b(x, y[0], z[0]), b(x, y[0], z[1]), b(x, y[1], z[1]), b(x, y[1], z[0])].map(|c| frame.at(c)), material);
    let plinth = mesh.vertices.len();
    mesh.block(frame, b(13.98, -0.5, -half), b(14.08, 0.45, half), m::STUCCO);
    toned(mesh, plinth, tone(Trim::Black));
    if i % 4 == 3 {
        wall(mesh, 14.03, [0.10, 2.25], [-1.6, -0.6], m::DARK);
        mesh.block(frame, b(13.98, 2.45, -1.9), b(15.1, 2.55, 0.2), m::DARK);
        wall(mesh, 14.03, [1.2, 2.25], [0.4, half - 0.5], m::GLASS);
    } else {
        wall(mesh, 14.03, [0.10, 3.05], [-1.75, 1.75], m::ROOF);
        mesh.block(frame, b(13.98, 3.05, -1.85), b(14.22, 3.35, 1.85), m::WHITE);
        for z in [-1.85, 1.75] {
            mesh.block(frame, b(13.98, 0.0, z), b(14.12, 3.05, z + 0.10), m::WHITE);
        }
    }
    mesh.block(frame, b(13.98, 3.72, -0.16), b(14.26, 3.84, 0.16), m::LAMP);
    for level in 0..house.floors {
        let y = GROUND_FLOOR + level as f32 * STOREY;
        let line = mesh.vertices.len();
        mesh.block(frame, b(13.98, y - 0.25, -half), b(14.14, y + 0.02, half), m::STUCCO);
        toned(mesh, line, tone(house.trim));
        let first = mesh.vertices.len();
        wall(mesh, 14.03, [y + 0.95, y + 2.65], [-half + 0.35, half - 0.35], m::GLASS);
        let look = 100.0 + ((i / 2 * 5 + level as usize * 3 + 1) % 16) as f32 * 16.0;
        mesh.vertices[first..].iter_mut().for_each(|vertex| vertex.uv[0] += look);
        mesh.block(frame, b(13.98, y + 0.85, -half + 0.28), b(14.16, y + 0.95, half - 0.28), m::WHITE);
        for z in [-half + 0.28, -0.04, half - 0.36] {
            mesh.block(frame, b(13.98, y + 0.95, z), b(14.10, y + 2.65, z + 0.08), m::WHITE);
        }
    }
    if i % 6 == 2 {
        mesh.rod(frame.at(b(14.12, 0.0, half - 0.12)), frame.at(b(14.12, GROUND_FLOOR + house.floors as f32 * STOREY, half - 0.12)), 0.07, 8, m::STEEL);
    }
}

fn pit_roof(mesh: &mut Mesh, frame: Frame, house: House, top: f32, half: f32, share: [f32; 2]) {
    let b = Vec3::new;
    mesh.block(frame, b(-3.6, top, -half), b(14.0, top + 0.35, half), m::WHITE);
    let first = mesh.vertices.len();
    if house.roof == Roof::Flat {
        mesh.block(frame, b(-3.70, top - 0.1, -half), b(-3.60, top + 0.45, half), m::STUCCO);
        toned(mesh, first, tone(house.trim));
        return;
    }
    const DEPTH: f32 = 0.32;
    let (front, back) = (-5.5, 15.0);
    let (across, along) = (12, 4);
    let height = |x: f32, z: f32| top + roof_height(house.roof, x, z, mix(share[1], share[0], (z + half) / (half * 2.0)));
    let normal = |x: f32, z: f32| {
        let e = 0.05;
        let slope = |dx: f32, dz: f32| (height(x + dx, z + dz) - height(x - dx, z - dz)) / (e * 2.0);
        frame.turn(b(-slope(e, 0.0), 1.0, -slope(0.0, e)).normalize())
    };
    let xs: Vec<f32> = (0..=across).map(|k| mix(front, back, k as f32 / across as f32)).collect();
    let zs: Vec<f32> = (0..=along).map(|k| mix(-half, half, k as f32 / along as f32)).collect();
    for x in xs.windows(2) {
        for z in zs.windows(2) {
            let ring = [(x[0], z[1]), (x[1], z[1]), (x[1], z[0]), (x[0], z[0])];
            for (under, order) in [(false, [0, 1, 2, 3]), (true, [3, 2, 1, 0])] {
                let from = mesh.vertices.len();
                let drop = if under { DEPTH } else { 0.0 };
                mesh.panel(order.map(|k: usize| frame.at(b(ring[k].0, height(ring[k].0, ring[k].1) - drop, ring[k].1))), m::WHITE);
                for (vertex, k) in mesh.vertices[from..].iter_mut().zip(order) {
                    let up = normal(ring[k].0, ring[k].1);
                    vertex.normal = if under { -up } else { up }.into();
                }
            }
        }
    }
    for z in zs.windows(2) {
        for (x, [a, c]) in [(front, [z[1], z[0]]), (back, [z[0], z[1]])] {
            let from = mesh.vertices.len();
            let out = if x == front { -0.04 } else { 0.04 };
            mesh.panel([b(x + out, height(x, a) - DEPTH - 0.1, a), b(x + out, height(x, c) - DEPTH - 0.1, c), b(x + out, height(x, c) + 0.06, c), b(x + out, height(x, a) + 0.06, a)].map(|c| frame.at(c)), m::STUCCO);
            toned(mesh, from, tone(house.trim));
        }
    }
    let from = mesh.vertices.len();
    for (x, thick) in [(-3.2, 0.09), (13.4, 0.12)] {
        for z in [-half, 0.0] {
            mesh.rod(frame.at(b(x, top, z)), frame.at(b(x, height(x, z) - 0.1, z)), thick, 8, m::STUCCO);
        }
    }
    toned(mesh, from, tone(house.trim));
    if house.roof == Roof::Sail {
        mesh.rod(frame.at(b(5.0, top, 0.0)), frame.at(b(5.0, height(5.0, 0.0) + 2.2, 0.0)), 0.14, 10, m::WHITE);
    }
}

pub fn seats(width: f32) -> usize {
    ((width - 0.5) / 0.54).round().clamp(5.0, 60.0) as usize
}

pub fn stand_reach(track: &Track, start: f32, length: f32, side: usize, gap: f32) -> f32 {
    let probes = 40;
    let wall = (0..=probes).map(|k| track.at(start + length * k as f32 / probes as f32).barrier[side]).fold(0.0, f32::max);
    wall + gap
}

fn stand_roof(rows: usize) -> f32 {
    6.4 + rows as f32 * 0.44
}

pub fn in_front_of_stand(track: &Track, s: f32, side: usize) -> bool {
    track.surroundings.stands.iter().any(|stand| {
        stand.side.index() == side && ((s - stand.at_m).rem_euclid(track.length) < stand.length_m + 20.0 || (stand.at_m - s).rem_euclid(track.length) < 20.0)
    })
}

pub(crate) fn turned(frame: Frame, at: Vec3, angle: f32) -> Frame {
    let (sin, cos) = angle.sin_cos();
    Frame { origin: frame.at(at), right: frame.right * cos + frame.back * sin, back: frame.back * cos - frame.right * sin }
}

pub(crate) fn toned(mesh: &mut Mesh, first: usize, uv: [f32; 2]) {
    mesh.vertices[first..].iter_mut().for_each(|v| v.uv = uv);
}

pub(crate) fn chairs(mesh: &mut Mesh, place: impl Fn(f32, f32, f32) -> Vec3, x: [f32; 2], y: [f32; 2], z: [f32; 2], turn: [f32; 2]) {
    let deep = 0.035;
    let away = (place(z[0], x[1], y[0]) - place(z[0], x[0], y[0])).normalize();
    let mut face = |low: [f32; 2], high: [f32; 2], v: [f32; 2], out: Vec3| {
        let corners = [place(z[0], low[0], low[1]), place(z[1], low[0], low[1]), place(z[1], high[0], high[1]), place(z[0], high[0], high[1])];
        let uv = [Vec2::new(turn[0], v[0]), Vec2::new(turn[1], v[0]), Vec2::new(turn[1], v[1]), Vec2::new(turn[0], v[1])];
        let order = if (corners[1] - corners[0]).cross(corners[2] - corners[0]).dot(out) < 0.0 { [3, 2, 1, 0] } else { [0, 1, 2, 3] };
        mesh.quad(order.map(|k| corners[k]), order.map(|k| uv[k]), m::SEAT);
    };
    face([x[1], y[0]], [x[0], y[0]], [0.0, 1.0], Vec3::Y);
    face([x[0], y[0] - deep], [x[0], y[0]], [-2.0, -2.0], -away);
    face([x[1] - deep, y[0]], [x[1], y[1]], [0.0, 1.0], -away);
    face([x[1] + deep, y[0] - 0.05], [x[1] + deep, y[1]], [0.0, 1.0], away);
    face([x[1], y[1]], [x[1] + deep, y[1]], [-2.0, -2.0], Vec3::Y);
}

fn bystander(mesh: &mut Mesh, frame: Frame, uv: Vec2, pose: f32) {
    let who = Who::dressed(uv);
    let pick = pose * 1.37 + uv.x * 3.1;
    figure(mesh, frame, &who, &if who.crew.is_some() { Pose::working(pick) } else { Pose::standing(pick) });
}

pub(crate) fn tyre_stack(mesh: &mut Mesh, frame: Frame, at: Vec3, count: usize, compound: f32) {
    let first = mesh.vertices.len();
    let top = at + Vec3::Y * 0.36 * count as f32;
    mesh.drum(frame.at(at), frame.at(top), 0.36, 14, m::TYRES);
    for vertex in &mut mesh.vertices[first..] {
        vertex.uv[0] += compound * 10.0;
    }
}

pub(crate) fn part(mesh: &Mesh, reach: f32, wanted: impl Fn(u32) -> bool) -> Chunk<crate::mesh::Vertex> {
    let mut places = vec![u32::MAX; mesh.vertices.len()];
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for index in mesh.indices.chunks(3).filter(|t| wanted(mesh.vertices[t[0] as usize].material)).flatten() {
        let place = &mut places[*index as usize];
        if *place == u32::MAX {
            *place = vertices.len() as u32;
            vertices.push(mesh.vertices[*index as usize]);
        }
        indices.push(*place);
    }
    Chunk { bounds: Bounds::around(vertices.iter().map(|v| &v.pos)), vertices, indices, from: 0.0, reach, after_dark: false }
}

type Built = (Vec<Chunk<crate::mesh::Vertex>>, Vec<Lamp>, Vec<Berth>, Vec<CarView>, Vec<Person>);

pub fn build(track: &Track) -> Built {
    build_on(track, None)
}

pub fn build_on(track: &Track, relief: Option<&crate::world::Relief>) -> Built {
    let mut props = Props {
        track,
        meshes: vec![Mesh::default(); (track.length / 60.0) as usize],
        masts: vec![Mesh::default(); (track.length / 600.0) as usize + 1],
        lit: crate::light::Air::at(&track.id).is_none_or(|air| air.lit),
        random: Random::new(11),
        edge: None,
        footings: Vec::new(),
        bays: Vec::new(),
        relief,
    };
    props.barriers();
    props.pit_lane();
    props.boards();
    for stand in track.surroundings.stands.iter().filter(|stand| !stand.open) {
        props.grandstand(stand.at_m, stand.length_m, stand.side.index(), stand.gap_m, stand.rows);
    }
    props.pit_building();
    props.gantry(4.0, true);
    for at in &track.surroundings.gantries_m {
        props.gantry(*at, false);
    }
    props.markers();
    for screen in &track.surroundings.screens {
        props.big_screen(screen.at_m, screen.side.index(), screen.back_m);
    }
    props.onlookers();
    props.oasis();
    let lamps = props.floodlights();
    props.meshes.extend(crate::overpass::build(track));
    let people = props.meshes.iter().flat_map(|mesh| mesh.people.iter().copied()).collect();
    let whole = |mesh: &Mesh| part(mesh, f32::MAX, |_| true);
    let masts = props.masts.iter().map(|mesh| Chunk { after_dark: true, ..whole(mesh) });
    let chunks = props.meshes.iter().map(whole).chain(masts).filter(|chunk| !chunk.indices.is_empty()).collect();
    (chunks, lamps, props.footings, props.bays, people)
}

