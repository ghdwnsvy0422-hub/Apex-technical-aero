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

    fn painted(&mut self, frame: Frame, low: Vec3, high: Vec3) {
        let first = self.mesh.vertices.len();
        self.mesh.block(frame, low, high, m::TEAM);
        self.mesh.vertices[first..].iter_mut().for_each(|v| v.uv = [PLAIN, self.team + 0.5]);
    }

    fn rod(&mut self, frame: Frame, a: Vec3, c: Vec3, radius: f32, material: u32) {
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
        let who = Who { head, ..Who::crew(tone, self.team) }.close();
        let frame = turned(self.frame, place, (-facing.y).atan2(-facing.x));
        figure(self.mesh, frame, &who, &pose);
    }

    pub fn wheel_gun(&mut self, frame: Frame, at: Vec3) {
        self.rod(frame, at + b(0.10, 0.0, 0.0), at - b(0.16, 0.0, 0.0), 0.045, m::DARK);
        self.rod(frame, at - b(0.16, 0.0, 0.0), at - b(0.24, 0.0, 0.0), 0.030, m::STEEL);
        self.rod(frame, at + b(0.05, -0.02, 0.0), at + b(0.08, -0.17, 0.0), 0.020, m::DARK);
        self.painted(frame, at + b(-0.06, 0.035, -0.03), at + b(0.07, 0.055, 0.03));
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

    pub fn light_ring(&mut self, frame: Frame, y: f32, wide: f32, long: f32) {
        let turns = 24;
        let round = 0.9;
        let point = |k: usize, grow: f32| {
            let angle = (k as f32 + 0.5) / turns as f32 * TAU;
            let (s, c) = angle.sin_cos();
            b((wide - round) * c.signum() + c * (round + grow), y, (long - round) * s.signum() + s * (round + grow))
        };
        for k in 0..turns {
            let ring = |grow: f32, up: f32, k: usize| frame.at(point(k % turns, grow) + Vec3::Y * up);
            self.mesh.panel([ring(0.10, 0.0, k + 1), ring(0.10, 0.0, k), ring(-0.10, 0.0, k), ring(-0.10, 0.0, k + 1)], m::TUBE);
            for (grow, low, high) in [(0.14, 0.02, 0.12), (-0.14, 0.02, 0.12)] {
                let corners = [ring(grow, low, k), ring(grow, low, k + 1), ring(grow, high, k + 1), ring(grow, high, k)];
                self.mesh.panel(if grow > 0.0 { [corners[1], corners[0], corners[3], corners[2]] } else { corners }, m::DARK);
            }
            if k % 6 == 0 {
                self.mesh.rod(ring(0.0, 0.10, k), ring(0.0, 1.0, k), 0.008, 5, m::STEEL);
            }
        }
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
