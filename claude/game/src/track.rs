use glam::{Vec2, Vec3};
use serde::Deserialize;

pub const SPACING: f32 = 2.0;
pub const KERB_WIDTH: f32 = 1.3;
pub const PIT_WALL: f32 = 11.2;
const GRAVITY: f32 = 9.81;
const LATERAL_G: f32 = 2.3;
const BRAKING_G: f32 = 2.1;
const TOP_SPEED: f32 = 86.0;
const LINE_MARGIN: f32 = 1.1;

#[derive(Deserialize)]
struct Source {
    name: String,
    width_m: f32,
    segments: Vec<Segment>,
}

#[derive(Deserialize)]
struct Segment {
    kind: String,
    #[serde(default)]
    length_m: f32,
    #[serde(default)]
    offset_m: f32,
    #[serde(default)]
    angle_deg: f32,
    #[serde(default)]
    radius_m: f32,
    #[serde(default)]
    banking_deg: f32,
    #[serde(default)]
    elevation_m: f32,
}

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
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Surface {
    Road,
    Kerb,
    Asphalt,
    Gravel,
    Grass,
}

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
    pub name: String,
    pub half_width: f32,
    pub samples: Vec<Sample>,
    pub length: f32,
    pub step: f32,
}

fn direction(heading: f32) -> Vec3 {
    Vec3::new(heading.sin(), 0.0, -heading.cos())
}

fn right_of(heading: f32) -> Vec3 {
    Vec3::new(heading.cos(), 0.0, heading.sin())
}

fn turn_right(v: Vec3, angle: f32) -> Vec3 {
    let (s, c) = angle.sin_cos();
    Vec3::new(v.x * c - v.z * s, v.y, v.x * s + v.z * c)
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

fn trace(source: &Source) -> (Vec<Vec3>, Vec<f32>, Vec3) {
    let mut points = Vec::new();
    let mut banks = Vec::new();
    let mut cursor = Vec3::ZERO;
    let mut heading = 0.0f32;
    for segment in &source.segments {
        let rise = Vec3::Y * segment.elevation_m;
        match segment.kind.as_str() {
            "corner" => {
                let turn = segment.angle_deg.to_radians();
                let centre = cursor + right_of(heading) * segment.radius_m * turn.signum();
                let spoke = cursor - centre;
                let steps = ((turn.abs() * segment.radius_m / SPACING).round() as usize).max(2);
                for i in 0..steps {
                    let t = i as f32 / steps as f32;
                    points.push(centre + turn_right(spoke, turn * t) + rise * t);
                    banks.push(segment.banking_deg.to_radians());
                }
                cursor = centre + turn_right(spoke, turn) + rise;
                heading += turn;
            }
            kind => {
                let sway = if kind == "chicane" { segment.offset_m } else { 0.0 };
                let steps = ((segment.length_m / SPACING).round() as usize).max(2);
                for i in 0..steps {
                    let t = i as f32 / steps as f32;
                    let side = right_of(heading) * sway * (std::f32::consts::PI * t).sin();
                    points.push(cursor + direction(heading) * segment.length_m * t + side + rise * t);
                    banks.push(0.0);
                }
                cursor += direction(heading) * segment.length_m + rise;
            }
        }
    }
    (points, banks, cursor)
}

impl Track {
    pub fn aurora() -> Track {
        Track::from_json(include_str!("../data/aurora_speedway.json")).expect("bundled track is valid")
    }

    pub fn from_json(text: &str) -> Result<Track, serde_json::Error> {
        let source: Source = serde_json::from_str(text)?;
        let (mut points, mut banks, end) = trace(&source);
        let count = points.len();
        let gap = points[0] - end;
        for (i, point) in points.iter_mut().enumerate() {
            *point += gap * (i as f32 / count as f32);
        }
        for axis in 0..3 {
            let mut column: Vec<f32> = points.iter().map(|p| p[axis]).collect();
            if axis == 1 {
                blur(&mut column, 30, 3);
            } else {
                blur(&mut column, 7, 2);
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
        blur(&mut curvature, 4, 2);
        for (sample, k) in samples.iter_mut().zip(curvature) {
            sample.curvature = k;
        }
        let mut track = Track {
            name: source.name,
            half_width: source.width_m * 0.5,
            samples,
            length,
            step,
        };
        track.plan_line();
        track.plan_speed();
        track.plan_edges();
        Ok(track)
    }

    fn plan_line(&mut self) {
        let stride = 4;
        let coarse: Vec<usize> = (0..self.samples.len()).step_by(stride).collect();
        let n = coarse.len();
        let limit = self.half_width - LINE_MARGIN;
        let mut offsets = vec![0.0f32; n];
        for _ in 0..500 {
            for i in 0..n {
                let at = |k: usize, o: &[f32]| {
                    let sample = &self.samples[coarse[k]];
                    sample.pos + sample.right * o[k]
                };
                let middle = (at((i + n - 1) % n, &offsets) + at((i + 1) % n, &offsets)) * 0.5;
                let sample = &self.samples[coarse[i]];
                let wanted = (middle - sample.pos).dot(sample.right);
                offsets[i] = (offsets[i] + (wanted - offsets[i]) * 0.9).clamp(-limit, limit);
            }
        }
        let count = self.samples.len();
        let mut fine: Vec<f32> = (0..count)
            .map(|i| {
                let base = i / stride;
                let t = (i % stride) as f32 / stride as f32;
                mix(offsets[base % n], offsets[(base + 1) % n], t)
            })
            .collect();
        blur(&mut fine, 4, 2);
        for (sample, offset) in self.samples.iter_mut().zip(fine) {
            sample.line = offset;
            sample.line_pos = sample.pos + sample.right * offset;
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
        let limit = LATERAL_G * GRAVITY;
        let mut speed: Vec<f32> = bend
            .iter()
            .map(|k| (limit / k.max(1e-5)).sqrt().min(TOP_SPEED))
            .collect();
        for _ in 0..2 {
            for i in 0..n {
                let next = (i + 1) % n;
                let v = speed[i];
                let spare = (1.0 - (v * v * bend[i] / limit).min(1.0).powi(2)).sqrt();
                let engine = (11.0 - v * 0.122).max(0.3);
                let gain = engine.min(BRAKING_G * GRAVITY * spare);
                speed[next] = speed[next].min((v * v + 2.0 * gain * self.step).sqrt());
            }
            for i in (0..n).rev() {
                let next = (i + 1) % n;
                let v = speed[next];
                let spare = (1.0 - (v * v * bend[next] / limit).min(1.0).powi(2)).sqrt();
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
        let reach = (90.0 / self.step) as usize;
        for side in 0..2 {
            let sign = if side == 0 { -1.0 } else { 1.0 };
            let mut kerb: Vec<f32> = (0..n)
                .map(|i| {
                    let near = (0..40).any(|k| self.samples[(i + n + k - 20) % n].curvature.abs() > 0.0022);
                    let close = self.samples[i].line * sign > limit * 0.62;
                    (near && close) as u32 as f32
                })
                .collect();
            blur(&mut kerb, 5, 1);
            let mut runoff: Vec<f32> = (0..n)
                .map(|i| {
                    (0..=reach + 15).any(|k| {
                        let k = self.samples[(i + n + k - reach) % n].curvature;
                        k * sign < -0.0026
                    }) as u32 as f32
                })
                .collect();
            blur(&mut runoff, 16, 2);
            for i in 0..n {
                let s = i as f32 * self.step;
                let sample = &mut self.samples[i];
                sample.kerb[side] = smoothstep(0.0, 1.0, kerb[i]);
                sample.runoff[side] = runoff[i];
                sample.barrier[side] = mix(13.5, 34.0, runoff[i]);
                if side == 1 {
                    let pit = self.length - s;
                    let inside = 1.0 - smoothstep(560.0, 600.0, s);
                    let before = smoothstep(self.length - 190.0, self.length - 150.0, s);
                    let share = if s < pit { inside } else { before };
                    sample.barrier[side] = mix(sample.barrier[side], PIT_WALL, share);
                    sample.runoff[side] *= 1.0 - share;
                }
            }
        }
    }

    pub fn sample_at(&self, s: f32) -> (usize, f32) {
        let x = s.rem_euclid(self.length) / self.step;
        let index = (x as usize).min(self.samples.len() - 1);
        (index, (x - index as f32).clamp(0.0, 1.0))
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
        }
    }

    pub fn at(&self, s: f32) -> Sample {
        let (index, t) = self.sample_at(s);
        self.interpolated(index, t)
    }

    pub fn locate(&self, x: f32, z: f32, hint: Option<usize>) -> Located {
        let n = self.samples.len();
        let distance = |i: usize| {
            let p = self.samples[i].pos;
            (p.x - x).powi(2) + (p.z - z).powi(2)
        };
        let nearest = match hint {
            Some(hint) => (0..61)
                .map(|k| (hint + n + k - 30) % n)
                .min_by(|a, b| distance(*a).total_cmp(&distance(*b)))
                .unwrap(),
            None => {
                let rough = (0..n)
                    .step_by(6)
                    .min_by(|a, b| distance(*a).total_cmp(&distance(*b)))
                    .unwrap();
                (0..13)
                    .map(|k| (rough + n + k - 6) % n)
                    .min_by(|a, b| distance(*a).total_cmp(&distance(*b)))
                    .unwrap()
            }
        };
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
            sign * slope * (kerb_edge + 16.0 * (t - 0.5 * t * t))
        };
        let crown = -0.012 * a.min(kerb_edge);
        let mut height = sample.pos.y + tilt + crown;
        if a <= half {
            return (height, Surface::Road);
        }
        let kerb = sample.kerb[side];
        if a <= kerb_edge {
            let t = (a - half) / KERB_WIDTH;
            height += kerb * 0.055 * (t * std::f32::consts::PI * 0.62).sin();
            let surface = if kerb > 0.3 { Surface::Kerb } else { Surface::Grass };
            return (height, surface);
        }
        let past = a - kerb_edge;
        height += kerb * 0.051 * (1.0 - smoothstep(0.0, 0.5, past));
        height -= 0.015 * past.min(12.0);
        let barrier = sample.barrier[side];
        height += 1.6 * smoothstep(barrier + 1.5, barrier + 14.0, a) * (1.0 - self.pit_share(sample, side));
        (height, self.outer_surface(sample, side, a))
    }

    pub fn pit_share(&self, sample: &Sample, side: usize) -> f32 {
        if side == 1 {
            1.0 - smoothstep(PIT_WALL, PIT_WALL + 2.0, sample.barrier[1])
        } else {
            0.0
        }
    }

    fn outer_surface(&self, sample: &Sample, side: usize, a: f32) -> Surface {
        if self.pit_share(sample, side) > 0.5 {
            return if a < 46.0 { Surface::Asphalt } else { Surface::Grass };
        }
        if sample.runoff[side] < 0.35 || a > sample.barrier[side] {
            return Surface::Grass;
        }
        if a < self.half_width + 6.5 {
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
        let climb = (next - self.samples[located.index].pos.y) / self.step;
        let across = (right - left) / (2.0 * reach);
        let normal = (Vec3::Y - sample.right * across - sample.tangent * climb).normalize();
        (height, normal, surface, located)
    }

    pub fn terrain_height(&self, x: f32, z: f32) -> (f32, f32) {
        let located = self.locate(x, z, None);
        let sample = self.interpolated(located.index, located.blend);
        let nearest = Vec2::new(x - sample.pos.x, z - sample.pos.z).length();
        let signed = if located.d >= 0.0 { nearest } else { -nearest };
        let (base, _) = self.profile(&sample, signed);
        let rise = smoothstep(60.0, 420.0, nearest);
        let far = smoothstep(350.0, 1500.0, nearest);
        let rolling = value_noise(x * 0.0042, z * 0.0042) * 9.0 + value_noise(x * 0.013, z * 0.013) * 2.2;
        let hills = value_noise(x * 0.0011 + 7.3, z * 0.0011 + 2.1) * 120.0
            + value_noise(x * 0.0035, z * 0.0035) * 28.0;
        (base + rolling * rise + hills.max(0.0) * far, nearest)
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
