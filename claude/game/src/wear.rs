use crate::people::{Shape, Skinned, GRIPS, HAT};
use glam::Vec3;
use std::f32::consts::{PI, TAU};

const FELT: i8 = 1;
const PLASTIC: i8 = 2;
const VISOR: i8 = 3;
const PAPER: i8 = 4;
const FLAG: i8 = 5;
const DISPLAY: i8 = 6;
const CASE: i8 = 7;

#[derive(Clone, Copy)]
struct Ring {
    centre: Vec3,
    u: Vec3,
    v: Vec3,
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn slice(y: f32, ahead: f32, deep: f32, wide: f32) -> Ring {
    Ring { centre: v(-ahead, y, 0.0), u: v(-deep, 0.0, 0.0), v: v(0.0, 0.0, wide) }
}

struct Maker {
    shape: Shape,
    slot: usize,
}

impl Maker {
    fn new(slot: usize) -> Maker {
        Maker { shape: Shape::default(), slot }
    }

    fn sheet(&mut self, rows: &[Vec<Vec3>], part: i8, outward: impl Fn(Vec3) -> Vec3) {
        let first = self.shape.vertices.len() as u16;
        let wide = rows[0].len();
        for (j, row) in rows.iter().enumerate() {
            for (i, p) in row.iter().enumerate() {
                let closed = row[0].distance(row[wide - 1]) < 1e-5;
                let (left, right) = if closed { (row[(i + wide - 2) % (wide - 1)], row[(i + 1) % (wide - 1)]) } else { (row[i.saturating_sub(1)], row[(i + 1).min(wide - 1)]) };
                let (above, below) = (rows[(j + 1).min(rows.len() - 1)][i], rows[j.saturating_sub(1)][i]);
                let out = outward(*p);
                let normal = (right - left).cross(above - below).try_normalize().unwrap_or(out.normalize_or(Vec3::Y));
                let normal = if normal.dot(out) < 0.0 { -normal } else { normal };
                let small = |x: f32| (x * 127.0).round() as i8;
                self.shape.vertices.push(Skinned {
                    pos: (*p).into(),
                    normal: [small(normal.x), small(normal.y), small(normal.z), part],
                    tangent: [127, 0, 0, 127],
                    uv: [i, j].map(|k| (k * 4096) as u16),
                    bones: [self.slot as u8, 0, 0, 0],
                    share: [255, 0, 0, 0],
                });
            }
        }
        for j in 0..rows.len() - 1 {
            for i in 0..wide - 1 {
                let (a, b) = (rows[j][i], rows[j][i + 1]);
                let (c, d) = (rows[j + 1][i], rows[j + 1][i + 1]);
                let at = |j: usize, i: usize| first + (j * wide + i) as u16;
                for (t, [p, q, r]) in [([at(j, i), at(j, i + 1), at(j + 1, i)], [a, b, c]), ([at(j, i + 1), at(j + 1, i + 1), at(j + 1, i)], [b, d, c])] {
                    let face = (q - p).cross(r - p);
                    if face.length() > 1e-9 {
                        self.shape.indices.extend(if face.dot(outward((p + q + r) / 3.0)) < 0.0 { [t[0], t[2], t[1]] } else { t });
                    }
                }
            }
        }
    }

    fn loft(&mut self, rings: &[Ring], sides: usize, part: i8) {
        let rows: Vec<Vec<Vec3>> = rings.iter().map(|ring| (0..=sides).map(|k| { let (s, c) = (k as f32 / sides as f32 * TAU).sin_cos(); ring.centre + ring.u * c + ring.v * s }).collect()).collect();
        let (from, to) = (rings[0].centre, rings[rings.len() - 1].centre);
        let axis = to - from;
        let line = move |p: Vec3| from + axis * ((p - from).dot(axis) / axis.length_squared().max(1e-9)).clamp(0.02, 0.98);
        self.sheet(&rows, part, |p| p - line(p));
    }

    fn rod(&mut self, a: Vec3, b: Vec3, radius: f32, sides: usize, part: i8) {
        let way = (b - a).normalize();
        let (u, side) = way.any_orthonormal_pair();
        let ring = |p: Vec3, r: f32| Ring { centre: p, u: u * r, v: side * r };
        self.loft(&[ring(a, 0.0), ring(a, radius), ring(b, radius), ring(b, 0.0)], sides, part);
    }

    fn block(&mut self, low: Vec3, high: Vec3, part: i8) {
        let middle = (low + high) * 0.5;
        for axis in 0..3 {
            for end in [low, high] {
                let (i, j) = ((axis + 1) % 3, (axis + 2) % 3);
                let corner = |a: Vec3, b: Vec3| {
                    let mut p = end;
                    p[i] = a[i];
                    p[j] = b[j];
                    p
                };
                self.sheet(&[vec![corner(low, low), corner(high, low)], vec![corner(low, high), corner(high, high)]], part, |_| { let mut out = Vec3::ZERO; out[axis] = end[axis] - middle[axis]; out });
            }
        }
    }
}

fn kept(rings: &[Ring], plain: bool, few: &[usize]) -> Vec<Ring> {
    if plain { few.iter().map(|k| rings[*k]).collect() } else { rings.to_vec() }
}

fn cap(plain: bool) -> Shape {
    let mut made = Maker::new(HAT);
    let sides = if plain { 8 } else { 24 };
    let hoop = |y: f32, deep: f32, wide: f32, lean: f32| Ring { centre: v(0.007, y, 0.0), u: v(-deep, lean * deep, 0.0), v: v(0.0, 0.0, wide) };
    let dome = [hoop(0.030, 0.110, 0.096, 0.18), hoop(0.062, 0.109, 0.095, 0.14), hoop(0.098, 0.096, 0.083, 0.08), hoop(0.126, 0.066, 0.058, 0.03), hoop(0.139, 0.026, 0.022, 0.0), hoop(0.141, 0.0, 0.0, 0.0)];
    made.loft(&kept(&dome, plain, &[0, 1, 3, 5]), sides, FELT);
    let (across, out) = if plain { (4, 1) } else { (14, 4) };
    for (drop, way) in [(0.0, 1.0), (0.0035, -1.0)] {
        let rows: Vec<Vec<Vec3>> = (0..=out)
            .map(|j| {
                let far = j as f32 / out as f32;
                (0..=across)
                    .map(|i| {
                        let share = i as f32 / across as f32 * 2.0 - 1.0;
                        let (s, c) = (share * 1.02).sin_cos();
                        let long = 0.070 * (1.0 - share.powi(4)).powf(0.7) * far;
                        v(0.007 - c * 0.108 - long, 0.034 + 0.0194 * c - far * 0.012 - 0.020 * share * share * far - drop, s * (0.094 + long * 0.10))
                    })
                    .collect()
            })
            .collect();
        made.sheet(&rows, FELT, |_| Vec3::Y * way);
    }
    made.shape
}

fn headset(plain: bool) -> Shape {
    let mut made = Maker::new(HAT);
    let sides = if plain { 6 } else { 18 };
    for side in [-1.0, 1.0] {
        let cup = |k: f32, r: f32| Ring { centre: v(0.006, -0.020, side * k), u: v(r * 0.86, 0.0, 0.0), v: v(0.0, r, 0.0) };
        let whole = [cup(0.080, 0.0), cup(0.080, 0.040), cup(0.092, 0.045), cup(0.106, 0.043), cup(0.116, 0.034), cup(0.118, 0.0)];
        made.loft(&kept(&whole, plain, &[1, 3, 5]), sides, PLASTIC);
    }
    let steps = if plain { 5 } else { 16 };
    let arc = |k: usize, grow: f32, x: f32| {
        let (s, c) = (PI * k as f32 / steps as f32).sin_cos();
        v(0.006 + x, -0.010 + s * (0.141 + grow), c * (0.106 + grow))
    };
    let rows: Vec<Vec<Vec3>> = (0..=steps).map(|k| [(0.0, -0.014), (0.007, -0.012), (0.007, 0.012), (0.0, 0.014), (0.0, -0.014)].map(|(grow, x)| arc(k, grow, x)).to_vec()).collect();
    made.sheet(&rows, PLASTIC, |p| (p - v(0.006, -0.010, 0.0)).with_x(p.x * 0.5));
    if !plain {
        let points = [v(-0.02, -0.045, 0.104), v(-0.075, -0.075, 0.088), v(-0.112, -0.088, 0.045)];
        made.rod(points[0], points[1], 0.0038, 6, PLASTIC);
        made.rod(points[1], points[2], 0.0038, 6, PLASTIC);
        made.rod(points[2], points[2] + v(-0.004, -0.001, -0.022), 0.009, 8, PLASTIC);
    }
    made.shape
}

fn helmet(plain: bool) -> Shape {
    let mut made = Maker::new(HAT);
    let sides = if plain { 10 } else { 32 };
    let shell = [slice(-0.128, 0.0, 0.088, 0.082), slice(-0.134, 0.0, 0.106, 0.098), slice(-0.118, 0.006, 0.133, 0.115), slice(-0.070, 0.010, 0.148, 0.126), slice(-0.010, 0.004, 0.150, 0.130), slice(0.050, -0.002, 0.143, 0.125), slice(0.100, -0.008, 0.116, 0.104), slice(0.134, -0.012, 0.070, 0.064), slice(0.150, -0.014, 0.0, 0.0)];
    made.loft(&kept(&shell, plain, &[1, 3, 5, 7, 8]), sides, FELT);
    let (across, up) = if plain { (6, 1) } else { (20, 5) };
    let rows: Vec<Vec<Vec3>> = (0..=up)
        .map(|j| {
            let high = j as f32 / up as f32 * 2.0 - 1.0;
            let (y, round) = (0.044 * high, 0.0075 * (1.0 - high * high));
            (0..=across)
                .map(|i| {
                    let (s, c) = ((i as f32 / across as f32 * 2.0 - 1.0) * 1.45).sin_cos();
                    v(-0.006 - c * (0.1505 + round), y, s * (0.1325 + round))
                })
                .collect()
        })
        .collect();
    made.sheet(&rows, VISOR, |p| p.with_y(0.0));
    if !plain {
        for side in [-1.0, 1.0] {
            let hinge = |out: f32, r: f32| Ring { centre: v(-0.012, -0.002, side * out), u: v(r, 0.0, 0.0), v: v(0.0, r, 0.0) };
            made.loft(&[hinge(0.124, 0.024), hinge(0.139, 0.022), hinge(0.142, 0.017), hinge(0.142, 0.0)], 14, PLASTIC);
        }
    }
    made.shape
}

fn phone() -> Shape {
    let mut made = Maker::new(GRIPS[1]);
    made.block(v(-0.076, -0.037, 0.0), v(0.076, 0.037, 0.008), CASE);
    made.block(v(-0.073, -0.034, 0.008), v(0.073, 0.034, 0.0085), DISPLAY);
    made.shape
}

fn cup(plain: bool) -> Shape {
    let mut made = Maker::new(GRIPS[1]);
    let ring = |y: f32, r: f32| Ring { centre: v(0.015, y, 0.050), u: v(r, 0.0, 0.0), v: v(0.0, 0.0, r) };
    made.loft(&[ring(0.055, 0.0), ring(0.055, 0.031), ring(-0.060, 0.041), ring(-0.060, 0.0)], if plain { 5 } else { 16 }, PAPER);
    made.shape
}

fn flag(plain: bool) -> Shape {
    let mut made = Maker::new(GRIPS[1]);
    made.rod(v(0.015, 0.10, 0.030), v(0.015, -0.62, 0.030), 0.006, if plain { 3 } else { 6 }, PLASTIC);
    let (across, up) = if plain { (3, 1) } else { (14, 4) };
    for way in [-1.0, 1.0] {
        let rows: Vec<Vec<Vec3>> = (0..=up).map(|j| (0..=across).map(|i| v(0.015 + way * 0.0015, -0.60 + 0.32 * j as f32 / up as f32, 0.034 + 0.48 * i as f32 / across as f32)).collect()).collect();
        made.sheet(&rows, FLAG, |_| Vec3::X * way);
    }
    made.shape
}

pub fn shapes() -> Vec<Shape> {
    vec![cap(false), cap(true), headset(false), headset(true), helmet(false), helmet(true), phone(), phone(), cup(false), cup(true), flag(false), flag(true)]
}
