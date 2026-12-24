use crate::logos::Ground;
use crate::mesh::{material as m, Frame, Mesh};
use crate::people::{figure, Head, Pose, Who};
use crate::props::turned;
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

const PLAIN: f32 = 2.5;

pub struct Kit<'a> {
    pub mesh: &'a mut Mesh,
    pub frame: Frame,
    pub team: f32,
}

fn b(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

impl Kit<'_> {
    pub fn at(&self, place: Vec3, turn: f32) -> Frame {
        turned(self.frame, place, turn)
    }

    pub(crate) fn painted(&mut self, frame: Frame, low: Vec3, high: Vec3) {
        let first = self.mesh.vertices.len();
        self.mesh.block(frame, low, high, m::TEAM);
        self.mesh.vertices[first..].iter_mut().for_each(|v| v.uv = [PLAIN, self.team + 0.5]);
    }

    pub(crate) fn rod(&mut self, frame: Frame, a: Vec3, c: Vec3, radius: f32, material: u32) {
        self.mesh.rod(frame.at(a), frame.at(c), radius, 8, material);
    }

    fn cable(&mut self, frame: Frame, points: &[Vec3], radius: f32, material: u32) {
        let last = points.len() - 1;
        let point = |i: isize| points[i.clamp(0, last as isize) as usize];
        let steps = 6;
        let mut before = points[0];
        for i in 0..last as isize {
            let [p, q, r, s] = [point(i - 1), point(i), point(i + 1), point(i + 2)];
            for k in 1..=steps {
                let t = k as f32 / steps as f32;
                let next = 0.5 * (q * 2.0 + (r - p) * t + (p * 2.0 - q * 5.0 + r * 4.0 - s) * t * t + (q * 3.0 - p - r * 3.0 + s) * t * t * t);
                self.mesh.rod(frame.at(before), frame.at(next), radius, 6, material);
                before = next;
            }
        }
    }

    pub fn person(&mut self, place: Vec3, facing: Vec2, tone: f32, head: Head, pose: Pose) {
        let who = Who { head, ..Who::crew(tone, self.team) };
        let frame = turned(self.frame, place, (-facing.y).atan2(-facing.x));
        figure(self.mesh, frame, &who, &pose);
    }

    pub fn wheel_gun(&mut self, frame: Frame, at: Vec3) {
        self.rod(frame, at + b(0.10, 0.0, 0.0), at - b(0.16, 0.0, 0.0), 0.045, m::DARK);
        self.rod(frame, at - b(0.16, 0.0, 0.0), at - b(0.24, 0.0, 0.0), 0.030, m::STEEL);
        self.rod(frame, at + b(0.05, -0.02, 0.0), at + b(0.08, -0.17, 0.0), 0.020, m::DARK);
        self.painted(frame, at + b(-0.06, 0.035, -0.03), at + b(0.07, 0.055, 0.03));
    }

    pub fn slab(&mut self, frame: Frame, low: Vec3, high: Vec3, ground: Ground) {
        self.mesh.slab(frame, low, high, ground, self.team);
    }

    fn facing(&self, frame: Frame, x: f32, low: Vec2, high: Vec2) -> [Vec3; 4] {
        [b(x, low.y, low.x), b(x, low.y, high.x), b(x, high.y, high.x), b(x, high.y, low.x)].map(|c| frame.at(c))
    }

    fn screen(&mut self, frame: Frame, x: f32, low: Vec2, high: Vec2) {
        self.mesh.block(frame, b(x, low.y, low.x), b(x + 0.035, high.y, high.x), m::DARK);
        let face = self.facing(frame, x - 0.012, low + 0.018, high - 0.018);
        let first = self.mesh.vertices.len();
        self.mesh.panel(face, m::SCREEN);
        let place = face[0];
        let shown = ((place.x * 1.7 + place.z * 2.3 + place.y * 5.1).floor() as i32).rem_euclid(4) as f32;
        self.mesh.vertices[first..].iter_mut().for_each(|vertex| vertex.uv[0] += shown * 8.0);
    }

    fn headset(&mut self, frame: Frame, at: Vec3) {
        let band = |k: usize| {
            let (s, c) = (k as f32 / 6.0 * PI).sin_cos();
            at + b(0.0, s * 0.085, c * 0.075)
        };
        for k in 0..6 {
            self.mesh.rod(frame.at(band(k)), frame.at(band(k + 1)), 0.008, 4, m::DARK);
        }
        for side in [-1.0, 1.0] {
            let cup = at + b(0.0, -0.025, side * 0.075);
            self.mesh.drum(frame.at(cup - b(0.0, 0.0, 0.022)), frame.at(cup + b(0.0, 0.0, 0.022)), 0.038, 8, m::DARK);
        }
        self.mesh.rod(frame.at(at + b(0.03, 0.075, 0.0)), frame.at(at + b(-0.03, 0.075, 0.0)), 0.008, 4, m::STEEL);
    }

    pub fn tool_bay(&mut self, frame: Frame, wide: f32, pick: usize) {
        let half = wide * 0.5;
        self.mesh.block(frame, b(-0.52, 0.0, -half), b(0.0, 0.09, half), m::DARK);
        self.mesh.block(frame, b(-0.58, 0.09, -half), b(0.0, 0.92, half), m::DARK);
        let fronts = 3;
        let part = wide / fronts as f32;
        for unit in 0..fronts {
            let z = -half + unit as f32 * part;
            let rows: &[(f32, f32)] = if (unit + pick) % 3 == 1 { &[(0.12, 0.74)] } else { &[(0.12, 0.27), (0.41, 0.19), (0.62, 0.11), (0.75, 0.11)] };
            for &(y, tall) in rows {
                self.slab(frame, b(-0.60, y, z + 0.008), b(-0.58, y + tall, z + part - 0.008), Ground::Dark);
                self.mesh.block(frame, b(-0.622, y + tall - 0.034, z + 0.09), b(-0.602, y + tall - 0.018, z + part - 0.09), m::STEEL);
            }
        }
        self.slab(frame, b(-0.605, 0.872, -half), b(-0.585, 0.90, half), Ground::Trim);
        self.mesh.block(frame, b(-0.64, 0.92, -half), b(0.0, 0.96, half), m::STEEL);
        self.slab(frame, b(-0.03, 0.96, -half), b(0.0, 1.98, half), Ground::Dark);
        match pick % 4 {
            0 => {
                for (z, y) in [(-0.55, 1.22), (0.55, 1.22)] {
                    self.screen(frame, -0.13, Vec2::new(z - 0.46, y), Vec2::new(z + 0.46, y + 0.54));
                    self.rod(frame, b(-0.10, y + 0.27, z), b(-0.03, y + 0.27, z), 0.03, m::STEEL);
                }
                self.mesh.block(frame, b(-0.42, 0.96, -0.80), b(-0.27, 0.98, -0.36), m::STEEL);
                self.mesh.block(frame, b(-0.42, 0.96, 0.30), b(-0.27, 0.98, 0.74), m::STEEL);
            }
            1 => {
                for row in 0..3 {
                    let y = 1.24 + row as f32 * 0.27;
                    self.mesh.block(frame, b(-0.045, y + 0.055, -half + 0.12), b(-0.030, y + 0.095, half - 0.12), m::STEEL);
                    for k in 0..8 {
                        self.headset(frame, b(-0.085, y, (k as f32 - 3.5) * (wide - 0.4) / 8.0));
                    }
                }
            }
            2 => {
                for k in 0..9 {
                    let z = (k as f32 - 4.0) * (wide - 0.4) / 9.0;
                    let long = 0.20 + 0.05 * (k % 4) as f32;
                    self.rod(frame, b(-0.05, 1.80, z), b(-0.05, 1.80 - long, z), 0.011, m::STEEL);
                    self.rod(frame, b(-0.05, 1.80, z), b(-0.05, 1.72, z), 0.021, if k % 3 == 0 { m::RED } else { m::DARK });
                }
                for k in 0..4 {
                    self.slab(frame, b(-0.40, 0.96, -0.86 + k as f32 * 0.44), b(-0.12, 1.12, -0.50 + k as f32 * 0.44), if k % 2 == 0 { Ground::Trim } else { Ground::Light });
                }
                for k in 0..3 {
                    self.wheel_gun(Frame { origin: frame.at(b(-0.12, 1.34, -0.6 + k as f32 * 0.6)), ..frame }, Vec3::ZERO);
                }
            }
            _ => {
                self.screen(frame, -0.10, Vec2::new(-0.82, 1.12), Vec2::new(0.82, 1.90));
                self.mesh.block(frame, b(-0.36, 0.96, -0.72), b(-0.10, 1.06, -0.30), m::RED);
                for k in 0..4 {
                    let at = b(-0.30, 0.96, 0.20 + k as f32 * 0.13);
                    self.mesh.drum(frame.at(at), frame.at(at + Vec3::Y * (0.12 + 0.03 * (k % 2) as f32)), 0.036, 10, if k % 2 == 0 { m::STEEL } else { m::WHITE });
                }
            }
        }
        self.mesh.block(frame, b(-0.30, 1.955, -half + 0.06), b(-0.24, 1.975, half - 0.06), m::TUBE);
    }

    pub fn plain_bay(&mut self, frame: Frame, wide: f32, pick: usize) {
        let half = wide * 0.5;
        self.mesh.block(frame, b(-0.56, 0.0, -half), b(0.0, 0.92, half), m::DARK);
        for unit in 0..3 {
            let z = -half + unit as f32 * wide / 3.0;
            self.slab(frame, b(-0.58, 0.10, z + 0.01), b(-0.56, 0.84, z + wide / 3.0 - 0.01), Ground::Dark);
        }
        self.slab(frame, b(-0.585, 0.86, -half), b(-0.56, 0.90, half), Ground::Trim);
        self.mesh.block(frame, b(-0.62, 0.92, -half), b(0.0, 0.96, half), m::STEEL);
        self.slab(frame, b(-0.03, 0.96, -half), b(0.0, 1.985, half), Ground::Dark);
        if pick == 2 {
            self.mesh.block(frame, b(-0.40, 0.96, -0.70), b(-0.12, 1.16, -0.24), m::RED);
            self.slab(frame, b(-0.44, 0.96, 0.12), b(-0.10, 1.20, 0.62), Ground::Trim);
        }
        if pick == 0 {
            for z in [-0.56, 0.56] {
                self.screen(frame, -0.10, Vec2::new(z - 0.46, 1.20), Vec2::new(z + 0.46, 1.74));
            }
        }
        self.mesh.block(frame, b(-0.30, 1.955, -half + 0.06), b(-0.24, 1.975, half - 0.06), m::TUBE);
    }

    pub fn wall_panel(&mut self, frame: Frame, wide: f32, low: f32, high: f32, share: f32) {
        let half = wide * 0.5 - 0.006;
        self.slab(frame, b(-0.36, low, -half), b(0.0, high, half), Ground::Wall);
        if share > 0.0 {
            let face = self.facing(frame, -0.363, Vec2::new(-half, low), Vec2::new(half, high));
            self.mesh.emblem(face, Ground::Wall, self.team, share);
        }
        self.slab(frame, b(-0.372, low, -half), b(-0.36, low + 0.035, half), Ground::Trim);
    }

    pub fn truss(&mut self, frame: Frame, long: f32) {
        let half = long * 0.5;
        for (x, y) in [(-0.14, 0.0), (0.14, 0.0), (0.0, 0.26)] {
            self.rod(frame, b(x, y, -half), b(x, y, half), 0.024, m::STEEL);
        }
        let bays = (long / 0.45).round() as usize;
        let z = |k: usize| -half + long * k as f32 / bays as f32;
        for k in 0..bays {
            let (from, to) = (z(k), z(k + 1));
            let middle = (from + to) * 0.5;
            for x in [-0.14, 0.14] {
                self.mesh.rod(frame.at(b(x, 0.0, from)), frame.at(b(0.0, 0.26, middle)), 0.010, 4, m::STEEL);
                self.mesh.rod(frame.at(b(0.0, 0.26, middle)), frame.at(b(x, 0.0, to)), 0.010, 4, m::STEEL);
            }
            self.mesh.rod(frame.at(b(-0.14, 0.0, from)), frame.at(b(0.14, 0.0, to)), 0.010, 4, m::STEEL);
        }
    }

    pub fn pod(&mut self, frame: Frame, y: f32, wide: f32, long: f32, hoses: bool) {
        for side in [-1.0f32, 1.0] {
            let (near, far) = (side * (wide - 0.42), side * wide);
            let (x0, x1) = (near.min(far), near.max(far));
            self.slab(frame, b(x0, y + 0.03, -long), b(x1, y + 0.30, long), Ground::Wall);
            self.mesh.block(frame, b(x0 + 0.05, y, -long + 0.06), b(x1 - 0.05, y + 0.03, long - 0.06), m::TUBE);
            let x = side * (wide + 0.004);
            let (a, c) = (-side * long, side * long);
            self.mesh.emblem([b(x, y + 0.03, -a), b(x, y + 0.03, -c), b(x, y + 0.30, -c), b(x, y + 0.30, -a)].map(|p| frame.at(p)), Ground::Wall, self.team, 0.86);
            self.slab(frame, b(far - 0.006, y + 0.012, -long), b(far + 0.006, y + 0.03, long), Ground::Trim);
        }
        for z in [-long, -long * 0.33, long * 0.33, long - 0.24] {
            self.mesh.block(frame, b(0.42 - wide, y + 0.06, z), b(wide - 0.42, y + 0.24, z + 0.24), m::DARK);
            self.mesh.block(frame, b(0.50 - wide, y + 0.045, z + 0.07), b(wide - 0.50, y + 0.06, z + 0.17), m::TUBE);
        }
        for x in [-wide * 0.8, wide * 0.8] {
            for z in [-long * 0.8, long * 0.8] {
                self.rod(frame, b(x, y + 0.30, z), b(x, y + 1.6, z), 0.016, m::STEEL);
            }
        }
        for z in [-long * 0.62, long * 0.62] {
            for x in [-0.55, 0.55].into_iter().filter(|_| hoses) {
                self.coil(frame, b(x * wide, y, z), 0.62);
            }
        }
    }

    fn coil(&mut self, frame: Frame, top: Vec3, drop: f32) {
        let point = |k: usize| {
            let t = k as f32 / 40.0;
            let (s, c) = (t * TAU * 9.0).sin_cos();
            top + b(c * 0.045, -t * drop, s * 0.045)
        };
        for k in 0..40 {
            self.mesh.rod(frame.at(point(k)), frame.at(point(k + 1)), 0.009, 4, if top.x > 0.0 { m::RED } else { m::DARK });
        }
        self.rod(frame, top - Vec3::Y * drop, top - Vec3::Y * (drop + 0.13), 0.020, m::STEEL);
    }

    pub fn blankets(&mut self, frame: Frame, compound: f32) {
        self.mesh.block(frame, b(-0.42, 0.0, -1.55), b(0.42, 0.10, 1.55), m::DARK);
        for (z, x) in [(-1.52, -0.40), (-1.52, 0.40), (1.52, -0.40), (1.52, 0.40)] {
            self.rod(frame, b(x, 0.10, z), b(x, 1.72, z), 0.022, m::STEEL);
        }
        for column in 0..4 {
            for row in 0..2 {
                let (y, z) = (0.46 + row as f32 * 0.76, -1.14 + column as f32 * 0.76);
                let first = self.mesh.vertices.len();
                self.mesh.drum(frame.at(b(-0.19, y, z)), frame.at(b(0.19, y, z)), 0.355, 22, m::TYRES);
                self.mesh.vertices[first..].iter_mut().for_each(|vertex| vertex.uv[0] += compound * 10.0);
                let first = self.mesh.vertices.len();
                self.mesh.rod(frame.at(b(-0.165, y, z)), frame.at(b(0.165, y, z)), 0.374, 22, m::EMBLEM);
                let cloth = crate::logos::plain(Ground::Wall, self.team);
                self.mesh.vertices[first..].iter_mut().for_each(|vertex| vertex.uv = cloth);
                self.cable(frame, &[b(0.10, y + 0.37, z), b(0.30, y + 0.44, z + 0.06), b(0.40, 1.70, z + 0.10)], 0.010, m::DARK);
            }
            let z = -1.14 + column as f32 * 0.76;
            self.screen(frame, -0.26, Vec2::new(z - 0.12, 1.62), Vec2::new(z + 0.12, 1.76));
        }
        self.mesh.block(frame, b(-0.24, 1.58, -1.55), b(0.24, 1.80, 1.55), m::DARK);
        self.slab(frame, b(-0.26, 1.80, -1.56), b(0.26, 1.83, 1.56), Ground::Trim);
    }

    pub fn island(&mut self, frame: Frame, seats: usize) {
        let half = seats as f32 * 0.55 + 0.1;
        self.desk(frame, seats);
        self.slab(frame, b(-0.46, 0.0, -half), b(-0.40, 1.24, half), Ground::Wall);
        let across = |x: f32, low: f32, high: f32| [b(x, low, half), b(x, low, -half), b(x, high, -half), b(x, high, half)].map(|c| frame.at(c));
        for z in [-half + 0.05, half - 0.05] {
            self.mesh.block(frame, b(-0.40, 0.78, z - 0.04), b(-0.32, 2.62, z + 0.04), m::DARK);
        }
        self.slab(frame, b(-0.60, 2.62, -half - 0.1), b(0.40, 2.92, half + 0.1), Ground::Wall);
        let fascia = across(0.404, 2.62, 2.92);
        self.mesh.emblem(fascia, Ground::Wall, self.team, 0.86);
        self.slab(frame, b(0.40, 2.60, -half - 0.1), b(0.41, 2.62, half + 0.1), Ground::Trim);
        self.mesh.block(frame, b(-0.35, 2.60, -half), b(0.25, 2.62, half), m::TUBE);
        let turned = turned(frame, Vec3::ZERO, PI);
        for k in 0..seats {
            let z = -half + 0.65 + k as f32 * 1.1;
            self.screen(turned, 0.26, Vec2::new(-z - 0.50, 1.62), Vec2::new(-z + 0.50, 2.22));
        }
    }

    pub fn cabinet(&mut self, frame: Frame, units: usize) {
        let wide = 0.92;
        let half = units as f32 * wide * 0.5;
        self.mesh.block(frame, b(-0.36, 0.10, -half), b(0.36, 0.96, half), m::DARK);
        self.mesh.block(frame, b(-0.39, 0.96, -half - 0.02), b(0.38, 1.0, half + 0.02), m::STEEL);
        self.painted(frame, b(-0.375, 0.86, 0.01 - half), b(-0.34, 0.945, half - 0.01));
        for unit in 0..units {
            let z = -half + unit as f32 * wide;
            for (y, tall) in [(0.13, 0.26), (0.41, 0.17), (0.60, 0.11), (0.73, 0.11)] {
                self.mesh.block(frame, b(-0.375, y, z + 0.025), b(-0.36, y + tall, z + wide - 0.025), m::CLADDING);
                self.mesh.block(frame, b(-0.395, y + tall - 0.030, z + 0.08), b(-0.376, y + tall - 0.012, z + wide - 0.08), m::STEEL);
            }
            for x in [-0.28, 0.28] {
                self.mesh.drum(frame.at(b(x, 0.05, z + 0.10)), frame.at(b(x, 0.05, z + 0.15)), 0.05, 10, m::DARK);
            }
        }
        for (k, z) in [(0, -0.35f32), (1, 0.15), (2, 0.55)] {
            if z.abs() < half - 0.2 {
                match k {
                    0 => {
                        self.mesh.block(frame, b(-0.12, 1.0, z - 0.19), b(0.18, 1.22, z + 0.19), m::RED);
                        self.rod(frame, b(0.03, 1.25, z - 0.09), b(0.03, 1.25, z + 0.09), 0.012, m::STEEL);
                    }
                    1 => {
                        for i in 0..4 {
                            self.mesh.drum(frame.at(b(-0.16 + i as f32 * 0.09, 1.0, z)), frame.at(b(-0.16 + i as f32 * 0.09, 1.10 + 0.02 * i as f32, z)), 0.030, 10, m::STEEL);
                        }
                    }
                    _ => {
                        let gun = Frame { origin: frame.at(b(0.0, 1.05, z)), ..frame };
                        self.wheel_gun(gun, Vec3::ZERO);
                    }
                }
            }
        }
    }

    pub fn tyre_trolley(&mut self, frame: Frame, compound: f32) {
        for z in [-0.86, 0.86] {
            for x in [-0.30, 0.30] {
                self.rod(frame, b(x, 0.12, z), b(x, 1.55, z), 0.020, m::STEEL);
                self.mesh.drum(frame.at(b(x, 0.055, z - 0.02)), frame.at(b(x, 0.055, z + 0.02)), 0.055, 10, m::DARK);
            }
            self.rod(frame, b(-0.30, 1.55, z), b(0.30, 1.55, z), 0.020, m::STEEL);
        }
        for level in 0..2 {
            let y = 0.18 + level as f32 * 0.76;
            for x in [-0.22, 0.22] {
                self.rod(frame, b(x, y, -0.86), b(x, y, 0.86), 0.018, m::STEEL);
            }
            for side in 0..2 {
                let z = -0.44 + side as f32 * 0.86;
                let first = self.mesh.vertices.len();
                self.mesh.drum(frame.at(b(0.0, y + 0.36, z - 0.19)), frame.at(b(0.0, y + 0.36, z + 0.19)), 0.355, 20, m::TYRES);
                for vertex in &mut self.mesh.vertices[first..] {
                    vertex.uv[0] += compound * 10.0;
                }
                let start = self.mesh.vertices.len();
                self.mesh.rod(frame.at(b(0.0, y + 0.36, z - 0.165)), frame.at(b(0.0, y + 0.36, z + 0.165)), 0.372, 20, m::TEAM);
                self.mesh.vertices[start..].iter_mut().for_each(|v| v.uv = [PLAIN, self.team + 0.5]);
            }
        }
        self.mesh.block(frame, b(-0.14, 1.56, -0.18), b(0.14, 1.74, 0.18), m::DARK);
        self.mesh.panel([b(-0.145, 1.59, -0.13), b(-0.145, 1.59, 0.13), b(-0.145, 1.70, 0.13), b(-0.145, 1.70, -0.13)].map(|c| frame.at(c)), m::SCREEN);
    }

    pub fn jack(&mut self, frame: Frame) {
        for z in [-0.26, 0.26] {
            self.rod(frame, b(0.0, 0.07, z), b(0.95, 0.09, z * 0.45), 0.022, m::RED);
            self.mesh.drum(frame.at(b(0.05, 0.07, z - 0.025)), frame.at(b(0.05, 0.07, z + 0.025)), 0.07, 12, m::DARK);
        }
        self.rod(frame, b(0.05, 0.07, -0.26), b(0.05, 0.07, 0.26), 0.018, m::STEEL);
        self.rod(frame, b(0.95, 0.09, 0.0), b(1.55, 1.00, 0.0), 0.024, m::RED);
        self.rod(frame, b(1.55, 1.00, -0.28), b(1.55, 1.00, 0.28), 0.020, m::DARK);
        self.mesh.block(frame, b(-0.16, 0.12, -0.17), b(0.06, 0.16, 0.17), m::DARK);
    }

    pub fn fan(&mut self, frame: Frame, reach: Vec3) {
        self.mesh.block(frame, b(-0.24, 0.10, -0.24), b(0.24, 0.62, 0.24), m::DARK);
        self.painted(frame, b(-0.245, 0.50, -0.245), b(0.245, 0.58, 0.245));
        for x in [-0.18, 0.18] {
            for z in [-0.18, 0.18] {
                self.mesh.drum(frame.at(b(x, 0.05, z - 0.02)), frame.at(b(x, 0.05, z + 0.02)), 0.05, 8, m::DARK);
            }
        }
        self.cable(frame, &[b(-0.20, 0.42, 0.0), b(-0.50, 0.46, 0.0), reach], 0.085, m::STEEL);
    }

    pub fn spare_nose(&mut self, frame: Frame) {
        for z in [-0.45, 0.45] {
            for x in [-0.30, 0.45] {
                self.rod(frame, b(x, 0.05, z), b(x * 0.8, 0.86, z * 0.55), 0.018, m::STEEL);
            }
            self.rod(frame, b(-0.24, 0.86, z * 0.55), b(0.36, 0.86, z * 0.55), 0.018, m::STEEL);
        }
        let rings = 9;
        let ring = |k: usize| {
            let t = k as f32 / (rings - 1) as f32;
            let (wide, tall) = (0.075 + 0.15 * t, 0.045 + 0.155 * t);
            (0..=12).map(move |i| {
                let (s, c) = (i as f32 / 12.0 * TAU).sin_cos();
                b(-1.05 + 1.65 * t, 1.02 + 0.10 * t + s * tall, c * wide)
            })
        };
        for k in 0..rings - 1 {
            let (near, far): (Vec<_>, Vec<_>) = (ring(k).collect(), ring(k + 1).collect());
            for i in 0..12 {
                let corners = [near[i], far[i], far[i + 1], near[i + 1]].map(|c| frame.at(c));
                let face = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
                let out = (corners[0] + corners[2]) * 0.5 - frame.at(b(near[i].x, 1.02 + 0.10 * k as f32 / 8.0, 0.0));
                let corners = if face.dot(out) > 0.0 { corners } else { [corners[3], corners[2], corners[1], corners[0]] };
                self.mesh.quad(corners, [Vec2::new(PLAIN, self.team + 0.5); 4], m::TEAM);
            }
        }
        for (k, chord) in [0.24, 0.19, 0.15].into_iter().enumerate() {
            let k = k as f32;
            for side in [-1.0f32, 1.0] {
                for part in 0..4 {
                    let z = |i: f32| side * (0.06 + i * 0.22);
                    let lift = |i: f32| 0.80 + k * 0.055 + 0.05 * (i / 4.0 * PI).sin() * k * 0.5;
                    let (i, j) = (part as f32, part as f32 + 1.0);
                    let (z0, z1) = (z(i).min(z(j)), z(i).max(z(j)));
                    let x = -1.22 + k * 0.19 + 0.05 * i;
                    if k as usize == 0 {
                        self.mesh.block(frame, b(x, lift(i), z0), b(x + chord, lift(i) + 0.016, z1), m::DARK);
                    } else {
                        self.painted(frame, b(x, lift(i), z0), b(x + chord, lift(i) + 0.012, z1));
                    }
                }
            }
        }
        for z in [-0.95, 0.94] {
            self.painted(frame, b(-1.22, 0.78, z), b(-0.62, 1.02, z + 0.012));
        }
    }

    pub fn desk(&mut self, frame: Frame, seats: usize) {
        let half = seats as f32 * 0.55 + 0.1;
        self.mesh.block(frame, b(-0.38, 0.74, -half), b(0.38, 0.78, half), m::DARK);
        self.painted(frame, b(-0.40, 0.735, -half - 0.01), b(-0.38, 0.785, half + 0.01));
        for z in [-half + 0.06, half - 0.06] {
            self.mesh.block(frame, b(-0.34, 0.0, z - 0.03), b(0.34, 0.74, z + 0.03), m::STEEL);
        }
        for k in 0..seats {
            let z = -half + 0.65 + k as f32 * 1.1;
            for (y, side) in [(1.02, -0.27), (1.02, 0.27)] {
                self.mesh.block(frame, b(-0.24, y - 0.17, z + side - 0.255), b(-0.21, y + 0.17, z + side + 0.255), m::DARK);
                self.mesh.panel([b(-0.206, y - 0.155, z + side + 0.24), b(-0.206, y - 0.155, z + side - 0.24), b(-0.206, y + 0.155, z + side - 0.24), b(-0.206, y + 0.155, z + side + 0.24)].map(|c| frame.at(c)), m::SCREEN);
                self.rod(frame, b(-0.24, 0.78, z + side), b(-0.24, y, z + side), 0.018, m::STEEL);
            }
            self.mesh.block(frame, b(0.05, 0.78, z - 0.21), b(0.20, 0.80, z + 0.21), m::STEEL);
            self.rod(frame, b(0.78, 0.05, z), b(0.78, 0.46, z), 0.03, m::STEEL);
            self.mesh.block(frame, b(0.58, 0.46, z - 0.22), b(0.99, 0.52, z + 0.22), m::DARK);
            self.mesh.block(frame, b(0.98, 0.56, z - 0.20), b(1.03, 1.02, z + 0.20), m::DARK);
            for arm in 0..5 {
                let (s, c) = (arm as f32 / 5.0 * TAU).sin_cos();
                self.rod(frame, b(0.78, 0.07, z), b(0.78 + c * 0.27, 0.04, z + s * 0.27), 0.018, m::DARK);
            }
        }
    }

    pub fn extinguisher(&mut self, frame: Frame) {
        self.mesh.drum(frame.at(b(0.0, 0.02, 0.0)), frame.at(b(0.0, 0.52, 0.0)), 0.085, 14, m::RED);
        self.mesh.drum(frame.at(b(0.0, 0.52, 0.0)), frame.at(b(0.0, 0.60, 0.0)), 0.035, 8, m::DARK);
        self.cable(frame, &[b(0.0, 0.58, 0.0), b(0.12, 0.54, 0.0), b(0.12, 0.25, 0.0)], 0.012, m::DARK);
    }

    pub fn boom(&mut self, frame: Frame, y: f32, long: f32) {
        self.mesh.block(frame, b(-long, y, -0.06), b(long, y + 0.12, 0.06), m::DARK);
        for x in [-long * 0.62, long * 0.62] {
            self.rod(frame, b(x, y + 0.12, 0.0), b(x, y + 1.6, 0.0), 0.03, m::STEEL);
        }
        for x in [-0.62, 0.62] {
            self.mesh.block(frame, b(x - 0.52, y - 0.68, -0.035), b(x + 0.52, y - 0.06, 0.0), m::DARK);
            self.mesh.panel([b(x + 0.49, y - 0.65, -0.040), b(x - 0.49, y - 0.65, -0.040), b(x - 0.49, y - 0.09, -0.040), b(x + 0.49, y - 0.09, -0.040)].map(|c| frame.at(c)), m::SCREEN);
        }
        for x in [-long * 0.92, long * 0.92] {
            let drop = |k: usize| {
                let t = k as f32 / 28.0;
                let (s, c) = (t * TAU * 7.0).sin_cos();
                b(x + c * 0.06, y - t * 0.85, s * 0.06)
            };
            for k in 0..28 {
                self.mesh.rod(frame.at(drop(k)), frame.at(drop(k + 1)), 0.010, 4, m::DARK);
            }
        }
    }
}
