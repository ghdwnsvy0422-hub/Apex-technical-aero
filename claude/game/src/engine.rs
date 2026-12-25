use crate::gear::Kit;
use crate::mesh::{material as m, Frame, Vertex};
use glam::Vec3;
use std::f32::consts::{FRAC_PI_4, TAU};

const SIDES: usize = 28;
const SQUARE: f32 = 0.45;
const BENDS: usize = 9;
const CYLINDERS: [f32; 3] = [-0.42, -0.20, 0.02];

struct Station(f32, f32, f32, f32);

fn b(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn squared(i: usize) -> (f32, f32) {
    let (s, c) = (i as f32 / SIDES as f32 * TAU).sin_cos();
    let round = |v: f32| v.signum() * v.abs().powf(SQUARE);
    (round(c), round(s))
}

impl Kit<'_> {
    fn shell(&mut self, frame: Frame, last: usize, place: impl Fn(usize, usize) -> Vec3, material: u32) {
        let base = self.mesh.vertices.len() as u32;
        let mut run = 0.0;
        for k in 0..=last {
            run += place(k, 0).distance(place(k.saturating_sub(1), 0));
            for i in 0..=SIDES {
                let along = place((k + 1).min(last), i) - place(k.saturating_sub(1), i);
                let round = place(k, (i + 1) % SIDES) - place(k, (i + SIDES - 1) % SIDES);
                let normal = frame.turn(round.cross(along)).normalize_or(Vec3::Y);
                self.mesh.vertices.push(Vertex { pos: frame.at(place(k, i)).into(), normal: normal.into(), uv: [i as f32 / SIDES as f32, run], material });
            }
        }
        let row = SIDES as u32 + 1;
        for k in 0..last as u32 {
            for i in 0..SIDES as u32 {
                let a = base + k * row + i;
                self.mesh.indices.extend([a, a + 1, a + row, a + 1, a + row + 1, a + row]);
            }
        }
        for (k, next, front) in [(0, 1, false), (last, last - 1, true)] {
            let centre = |k: usize| (0..SIDES).map(|i| place(k, i)).sum::<Vec3>() / SIDES as f32;
            let normal = frame.turn(centre(k) - centre(next)).normalize_or(Vec3::Y).into();
            let hub = self.mesh.vertices.len() as u32;
            self.mesh.vertices.push(Vertex { pos: frame.at(centre(k)).into(), normal, uv: [0.0, 0.0], material });
            for i in 0..=SIDES {
                self.mesh.vertices.push(Vertex { pos: frame.at(place(k, i)).into(), normal, uv: [1.0, 0.0], material });
            }
            for i in 0..SIDES as u32 {
                let (one, two) = (hub + 1 + i, hub + 2 + i);
                self.mesh.indices.extend(if front { [hub, one, two] } else { [hub, two, one] });
            }
        }
    }

    fn casing(&mut self, frame: Frame, turn: f32, about: Vec3, stations: &[Station], material: u32) {
        let (sin, cos) = turn.sin_cos();
        let place = |k: usize, i: usize| {
            let Station(z, y, wide, tall) = stations[k];
            let (x, up) = squared(i);
            let (x, y) = (x * wide, y + up * tall);
            about + b(x * cos - y * sin, x * sin + y * cos, z)
        };
        self.shell(frame, stations.len() - 1, place, material);
    }

    fn caliper(&mut self, frame: Frame) {
        let on = |x: f32, r: f32, turn: f32| b(x - 0.080, r * turn.sin(), -r * turn.cos());
        let steps = 22;
        let place = |k: usize, i: usize| {
            let t = k as f32 / steps as f32 * 2.0 - 1.0;
            let full = (1.0 - t.abs().powi(9)).max(0.0).sqrt().max(0.62);
            let (x, up) = squared((SIDES - i % SIDES) % SIDES);
            on(0.036 + x * 0.036 * full, 0.143 + up * 0.044 * full, t * 0.62)
        };
        self.shell(frame, steps, place, m::RED);
        for turn in [-0.36, 0.0, 0.36] {
            for (from, to, radius, material) in [(0.070, 0.0745, 0.0200, m::TURNED), (0.0745, 0.0752, 0.0165, m::DARK), (0.0752, 0.0775, 0.0120, m::TURNED)] {
                self.mesh.drum(frame.at(on(from, 0.145, turn)), frame.at(on(to, 0.145, turn)), radius, 28, material);
            }
        }
        for (turn, r) in [(-0.52, 0.118), (-0.52, 0.168), (0.52, 0.118), (0.52, 0.168), (-0.18, 0.176), (0.18, 0.176)] {
            self.mesh.drum(frame.at(on(0.066, r, turn)), frame.at(on(0.0765, r, turn)), 0.0062, 12, m::TURNED);
        }
        self.pipe(frame, &[on(0.070, 0.176, -0.46), on(0.084, 0.182, -0.30), on(0.084, 0.184, 0.30), on(0.070, 0.176, 0.46)], 0.0032, m::TURNED);
        self.pipe(frame, &[on(0.040, 0.186, 0.30), on(0.030, 0.215, 0.34), on(-0.040, 0.225, 0.42), on(-0.120, 0.190, 0.46)], 0.0045, m::DARK);
    }

    fn pipe(&mut self, frame: Frame, points: &[Vec3], radius: f32, material: u32) {
        let last = points.len() as isize - 1;
        let point = |i: isize| points[i.clamp(0, last) as usize];
        let count = last as usize * BENDS;
        let way = |k: usize| {
            let (i, t) = ((k / BENDS) as isize, (k % BENDS) as f32 / BENDS as f32);
            let [p, q, r, s] = [point(i - 1), point(i), point(i + 1), point(i + 2)];
            0.5 * (q * 2.0 + (r - p) * t + (p * 2.0 - q * 5.0 + r * 4.0 - s) * t * t + (q * 3.0 - p - r * 3.0 + s) * t * t * t)
        };
        let sides = if radius > 0.012 { 18 } else { 8 };
        let base = self.mesh.vertices.len() as u32;
        let mut side = (way(1) - way(0)).normalize().any_orthonormal_vector();
        let mut run = 0.0;
        for k in 0..=count {
            let along = (way((k + 1).min(count)) - way(k.saturating_sub(1))).normalize();
            side = (side - along * side.dot(along)).normalize();
            let other = along.cross(side);
            run += if k > 0 { way(k).distance(way(k - 1)) } else { 0.0 };
            for i in 0..=sides {
                let (s, c) = (i as f32 / sides as f32 * TAU).sin_cos();
                let normal = side * c + other * s;
                self.mesh.vertices.push(Vertex { pos: frame.at(way(k) + normal * radius).into(), normal: frame.turn(normal).into(), uv: [i as f32 / sides as f32, run], material });
            }
        }
        let row = sides as u32 + 1;
        for k in 0..count as u32 {
            for i in 0..sides as u32 {
                let a = base + k * row + i;
                self.mesh.indices.extend([a, a + 1, a + row, a + 1, a + row + 1, a + row]);
            }
        }
        for (end, next) in [(way(0), way(1)), (way(count), way(count - 1))] {
            let back = (end - next).normalize();
            self.mesh.drum(frame.at(end), frame.at(end + back * 0.001), radius * 0.86, sides as u32, m::DARK);
        }
    }

    pub fn power_unit(&mut self, frame: Frame) {
        self.stand(frame);
        self.battery(frame);
        self.engine(frame);
        self.gearbox(frame);
    }

    fn stand(&mut self, frame: Frame) {
        for x in [-0.27, 0.27] {
            self.painted(frame, b(x - 0.025, 0.20, -1.12), b(x + 0.025, 0.26, 1.12));
            for z in [-1.02, 1.02] {
                self.mesh.drum(frame.at(b(x - 0.02, 0.075, z)), frame.at(b(x + 0.02, 0.075, z)), 0.075, 16, m::DARK);
                self.rod(frame, b(x, 0.10, z), b(x, 0.22, z), 0.020, m::STEEL);
            }
            for z in [-0.80, -0.30, 0.45] {
                self.rod(frame, b(x, 0.24, z), b(x * 0.8, 0.56, z), 0.016, m::STEEL);
            }
        }
        for z in [-1.02, -0.30, 0.45, 1.02] {
            self.painted(frame, b(-0.27, 0.205, z - 0.022), b(0.27, 0.255, z + 0.022));
        }
        for z in [-0.80, -0.30, 0.45] {
            self.rod(frame, b(-0.24, 0.555, z), b(0.24, 0.555, z), 0.016, m::STEEL);
        }
    }

    fn battery(&mut self, frame: Frame) {
        self.casing(frame, 0.0, b(0.0, 0.66, 0.0), &[Station(-1.10, 0.0, 0.225, 0.075), Station(-1.08, 0.0, 0.245, 0.092), Station(-0.66, 0.0, 0.245, 0.092), Station(-0.64, 0.0, 0.225, 0.075)], m::WOVEN);
        self.painted(frame, b(-0.247, 0.655, -1.04), b(0.247, 0.668, -0.70));
        self.mesh.block(frame, b(-0.17, 0.752, -1.03), b(0.17, 0.80, -0.71), m::CAST);
        for k in 0..12 {
            let x = -0.155 + k as f32 * 0.0282;
            self.mesh.block(frame, b(x - 0.004, 0.80, -1.02), b(x + 0.004, 0.845, -0.72), m::CAST);
        }
        for x in [0.10, 0.155] {
            self.mesh.drum(frame.at(b(x, 0.68, -0.655)), frame.at(b(x, 0.68, -0.60)), 0.024, 14, m::RED);
            self.pipe(frame, &[b(x, 0.68, -0.60), b(x + 0.06, 0.70, -0.48), b(x + 0.115, 0.66, -0.22), b(x + 0.12, 0.655, -0.05)], 0.014, m::RED);
        }
    }

    fn engine(&mut self, frame: Frame) {
        self.casing(frame, 0.0, b(0.0, 0.70, 0.0), &[Station(-0.57, 0.0, 0.15, 0.115), Station(-0.55, 0.0, 0.17, 0.13), Station(0.12, 0.0, 0.17, 0.13), Station(0.15, 0.0, 0.20, 0.15), Station(0.18, 0.0, 0.20, 0.15)], m::CAST);
        for side in [-1.0f32, 1.0] {
            let lean = -side * FRAC_PI_4;
            let bank = |from: f32, to: f32, wide: f32, low: f32, high: f32| {
                let (y, tall) = ((low + high) * 0.5, (high - low) * 0.5);
                [Station(from, y, wide * 0.93, tall * 0.93), Station(from + 0.015, y, wide, tall), Station(to - 0.015, y, wide, tall), Station(to, y, wide * 0.93, tall * 0.93)]
            };
            let about = b(0.0, 0.72, 0.0);
            self.casing(frame, lean, about, &bank(-0.54, 0.13, 0.082, 0.05, 0.27), m::CAST);
            self.casing(frame, lean, about, &bank(-0.55, 0.14, 0.098, 0.262, 0.345), m::CAST);
            let (sin, cos) = lean.sin_cos();
            let on = |x: f32, y: f32, z: f32| about + b(x * cos - y * sin, x * sin + y * cos, z);
            for z in CYLINDERS {
                self.mesh.drum(frame.at(on(0.0, 0.34, z - 0.015)), frame.at(on(0.0, 0.375, z - 0.015)), 0.028, 20, m::DARK);
                self.pipe(frame, &[on(0.0, 0.37, z - 0.015), on(-side * 0.05, 0.40, z - 0.01), on(-side * 0.10, 0.36, z)], 0.006, m::DARK);
                for x in [-0.085, 0.085] {
                    self.mesh.drum(frame.at(on(x, 0.33, z - 0.09)), frame.at(on(x, 0.352, z - 0.09)), 0.009, 10, m::TURNED);
                }
            }
            for (k, z) in CYLINDERS.into_iter().enumerate() {
                let port = on(side * 0.085, 0.20, z);
                let out = on(side * 0.155, 0.185, z + 0.015);
                let low = b(side * (0.335 - k as f32 * 0.012), 0.80 - k as f32 * 0.016, z + 0.10);
                let join = b(side * (0.285 - k as f32 * 0.02), 0.84 + (k as f32 - 1.0) * 0.022, 0.20);
                self.pipe(frame, &[port, out, low, join], 0.021, m::SCORCHED);
                self.mesh.drum(frame.at(port), frame.at(port + (out - port) * 0.16), 0.034, 20, m::TURNED);
            }
            self.pipe(frame, &[b(side * 0.27, 0.84, 0.18), b(side * 0.23, 0.90, 0.27), b(side * 0.13, 0.975, 0.33), b(side * 0.05, 1.0, 0.35)], 0.036, m::SCORCHED);
        }
        self.casing(frame, 0.0, b(0.0, 1.055, 0.0), &[Station(-0.60, 0.0, 0.045, 0.045), Station(-0.56, 0.0, 0.085, 0.062), Station(-0.10, 0.0, 0.092, 0.07), Station(0.08, 0.0, 0.075, 0.06), Station(0.12, -0.01, 0.045, 0.045)], m::WOVEN);
        self.painted(frame, b(-0.045, 1.118, -0.42), b(0.045, 1.128, -0.14));
        self.rod(frame, b(0.0, 1.05, -0.72), b(0.0, 1.05, -0.58), 0.062, m::WOVEN);
        self.turbo(frame);
        self.mesh.drum(frame.at(b(0.262, 0.655, -0.10)), frame.at(b(0.262, 0.655, 0.13)), 0.072, 32, m::TURNED);
        self.mesh.drum(frame.at(b(0.262, 0.655, 0.13)), frame.at(b(0.262, 0.655, 0.165)), 0.050, 20, m::DARK);
        for k in 0..5 {
            let z = -0.07 + k as f32 * 0.043;
            self.mesh.drum(frame.at(b(0.262, 0.655, z)), frame.at(b(0.262, 0.655, z + 0.012)), 0.078, 32, m::CAST);
        }
        for (z, tall) in [(-0.62, 0.095), (-0.60, 0.06)] {
            self.mesh.drum(frame.at(b(0.0, 0.70, z)), frame.at(b(0.0, 0.70, z + 0.02)), tall, 32, m::TURNED);
        }
        for side in [-1.0, 1.0] {
            self.mesh.drum(frame.at(b(side * 0.115, 0.66, -0.63)), frame.at(b(side * 0.115, 0.66, -0.56)), 0.040, 20, m::CAST);
            self.pipe(frame, &[b(side * 0.115, 0.66, -0.62), b(side * 0.18, 0.62, -0.62), b(side * 0.235, 0.60, -0.45), b(side * 0.225, 0.60, 0.05)], 0.017, m::DARK);
        }
    }

    fn turbo(&mut self, frame: Frame) {
        for (z, radius, long, material) in [(0.17, 0.105, 0.075, m::CAST), (0.33, 0.098, 0.07, m::SCORCHED)] {
            let steps = 22;
            let point = |k: usize| {
                let turn = k as f32 / steps as f32 * TAU;
                let away = radius * (0.70 + 0.30 * k as f32 / steps as f32);
                b(turn.cos() * away, 1.0 + turn.sin() * away, z + long * 0.5)
            };
            for k in 0..steps {
                self.mesh.rod(frame.at(point(k)), frame.at(point(k + 1)), 0.022 + 0.018 * k as f32 / steps as f32, 14, material);
            }
            self.mesh.drum(frame.at(b(0.0, 1.0, z)), frame.at(b(0.0, 1.0, z + long)), radius * 0.72, 24, material);
        }
        self.mesh.drum(frame.at(b(0.0, 1.0, 0.235)), frame.at(b(0.0, 1.0, 0.34)), 0.046, 20, m::DARK);
        self.pipe(frame, &[b(0.10, 1.03, 0.205), b(0.15, 1.09, 0.12), b(0.10, 1.12, 0.0), b(0.04, 1.09, -0.08)], 0.030, m::DARK);
        self.pipe(frame, &[b(0.0, 1.0, 0.40), b(0.0, 1.0, 0.55), b(0.0, 1.02, 0.80), b(0.0, 1.03, 1.18)], 0.052, m::SCORCHED);
    }

    fn gearbox(&mut self, frame: Frame) {
        let shape = [
            Station(0.18, 0.0, 0.200, 0.150),
            Station(0.21, 0.0, 0.200, 0.150),
            Station(0.24, 0.0, 0.172, 0.142),
            Station(0.42, 0.005, 0.140, 0.138),
            Station(0.60, 0.012, 0.118, 0.132),
            Station(0.80, 0.022, 0.092, 0.112),
            Station(0.86, 0.025, 0.088, 0.106),
        ];
        self.casing(frame, 0.0, b(0.0, 0.70, 0.0), &shape, m::WOVEN);
        let tail = [Station(0.86, 0.025, 0.100, 0.118), Station(0.875, 0.025, 0.100, 0.118), Station(0.89, 0.025, 0.082, 0.092), Station(1.22, 0.05, 0.058, 0.066), Station(1.24, 0.05, 0.050, 0.058)];
        self.casing(frame, 0.0, b(0.0, 0.70, 0.0), &tail, m::WOVEN);
        for (z, wide, tall) in [(0.33, 0.160, 0.146), (0.47, 0.139, 0.143), (0.72, 0.111, 0.129)] {
            self.casing(frame, 0.0, b(0.0, 0.71, 0.0), &[Station(z, 0.0, wide, tall), Station(z + 0.012, 0.0, wide, tall)], m::TURNED);
        }
        for side in [-1.0f32, 1.0] {
            let axle = |x: f32| frame.at(b(side * x, 0.69, 0.60));
            self.mesh.drum(axle(0.10), axle(0.150), 0.088, 32, m::CAST);
            self.mesh.drum(axle(0.150), axle(0.185), 0.062, 32, m::TURNED);
            for k in 0..8 {
                let (s, c) = (k as f32 / 8.0 * TAU).sin_cos();
                let bolt = |x: f32| frame.at(b(side * x, 0.69 + s * 0.074, 0.60 + c * 0.074));
                self.mesh.drum(bolt(0.148), bolt(0.158), 0.007, 10, m::TURNED);
            }
            self.mesh.drum(axle(0.185), axle(0.235), 0.046, 20, m::DARK);
            self.rod(frame, b(side * 0.235, 0.69, 0.60), b(side * 0.44, 0.675, 0.62), 0.021, m::TURNED);
            self.mesh.drum(frame.at(b(side * 0.44, 0.675, 0.62)), frame.at(b(side * 0.485, 0.672, 0.623)), 0.040, 20, m::DARK);
            for (from, to) in [(b(0.13, 0.80, 0.42), b(0.47, 0.83, 0.62)), (b(0.10, 0.80, 0.80), b(0.47, 0.83, 0.64)), (b(0.14, 0.585, 0.36), b(0.48, 0.545, 0.60)), (b(0.09, 0.60, 0.82), b(0.48, 0.545, 0.63))] {
                let mirror = |p: Vec3| b(side * p.x, p.y, p.z);
                self.rod(frame, mirror(from), mirror(to), 0.012, m::WOVEN);
            }
            let hub = |x: f32| frame.at(b(side * x, 0.685, 0.625));
            self.mesh.drum(hub(0.480), hub(0.525), 0.150, 48, m::GRAPHITE);
            self.mesh.drum(hub(0.525), hub(0.575), 0.052, 28, m::TURNED);
            self.mesh.drum(frame.at(b(side * 0.075, 0.835, 0.36)), frame.at(b(side * 0.075, 0.90, 0.36)), 0.040, 20, m::CAST);
            self.rod(frame, b(side * 0.10, 0.88, 0.36), b(side * 0.46, 0.56, 0.61), 0.011, m::DARK);
        }
        self.rod(frame, b(-0.075, 0.885, 0.36), b(0.075, 0.885, 0.36), 0.026, m::RED);
        self.mesh.drum(frame.at(b(0.0, 0.875, 0.50)), frame.at(b(0.0, 0.875, 0.76)), 0.034, 20, m::CAST);
        for k in 0..4 {
            let z = 0.53 + k as f32 * 0.058;
            self.mesh.block(frame, b(-0.028, 0.90, z), b(0.028, 0.935, z + 0.034), m::DARK);
            self.pipe(frame, &[b(0.0, 0.93, z + 0.017), b(0.06, 0.94, z), b(0.11, 0.86, z - 0.05), b(0.15, 0.80, 0.30)], 0.0055, m::STEEL);
        }
    }

    pub fn bare_hub(&mut self, frame: Frame) {
        let axle = |x: f32| frame.at(b(x - 0.080, 0.0, 0.0));
        self.mesh.drum(axle(0.000), axle(0.010), 0.176, 64, m::WOVEN);
        self.mesh.drum(axle(0.018), axle(0.050), 0.158, 96, m::GRAPHITE);
        self.mesh.drum(axle(0.050), axle(0.054), 0.104, 48, m::DARK);
        self.mesh.drum(axle(0.054), axle(0.074), 0.066, 40, m::TURNED);
        self.mesh.drum(axle(0.074), axle(0.118), 0.036, 32, m::TURNED);
        for k in 0..6 {
            self.mesh.drum(axle(0.080 + k as f32 * 0.006), axle(0.083 + k as f32 * 0.006), 0.038, 28, m::DARK);
        }
        for k in 0..10 {
            let (s, c) = (k as f32 / 10.0 * TAU).sin_cos();
            let peg = |x: f32| frame.at(b(x - 0.080, s * 0.053, c * 0.053));
            self.mesh.drum(peg(0.074), peg(0.092), 0.0065, 12, m::TURNED);
        }
        for k in 0..36 {
            let (s, c) = (k as f32 / 36.0 * TAU).sin_cos();
            let hole = |x: f32, r: f32| frame.at(b(x - 0.080, s * r, c * r));
            for r in [0.122, 0.136] {
                self.mesh.drum(hole(0.0502, r), hole(0.0506, r), 0.0036, 8, m::DARK);
            }
        }
        self.caliper(frame);
    }
}
