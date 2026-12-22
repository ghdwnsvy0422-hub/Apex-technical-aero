use crate::mesh::{material as m, Frame, Mesh};
use glam::{Vec2, Vec3};
use std::f32::consts::PI;

const WHITE: f32 = 1.0;
const PANES: f32 = 5.0;
const CLOTH: f32 = 8.0;
const POOL: f32 = 9.0;
const TEAK: f32 = 100.0;

#[derive(Clone, Copy)]
pub struct Yacht {
    length: f32,
    half: f32,
    tone: f32,
    rake: f32,
    lean: f32,
    square: f32,
    decks: usize,
    storey: f32,
    stern: f32,
    detailed: bool,
}

struct Deck {
    floor: f32,
    aft: f32,
    nose: f32,
    wide: f32,
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn ease(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn spread(seed: f32, k: f32) -> f32 {
    (seed * 97.31 + k * 0.618_034).fract()
}

fn sheet(mesh: &mut Mesh, frame: Frame, rows: &[Vec<Vec3>], uv: impl Fn(usize, usize) -> Vec2, out: impl Fn(Vec3) -> Vec3) {
    let base = mesh.vertices.len() as u32;
    let columns = rows[0].len();
    let pick = |i: usize, j: usize| rows[i.min(rows.len() - 1)][j.min(columns - 1)];
    for i in 0..rows.len() {
        for j in 0..columns {
            let p = rows[i][j];
            let along = pick(i, j + 1) - pick(i, j.saturating_sub(1));
            let up = pick(i + 1, j) - pick(i.saturating_sub(1), j);
            let way = out(p);
            let normal = along.cross(up).try_normalize().unwrap_or(way.normalize_or(Vec3::Y));
            let normal = if normal.dot(way) < 0.0 { -normal } else { normal };
            mesh.vertices.push(crate::mesh::Vertex { pos: frame.at(p).into(), normal: frame.turn(normal).into(), uv: uv(i, j).into(), material: m::HULL });
        }
    }
    let at = |mesh: &Mesh, i: u32| (Vec3::from(mesh.vertices[i as usize].pos), Vec3::from(mesh.vertices[i as usize].normal));
    for i in 0..rows.len() as u32 - 1 {
        for j in 0..columns as u32 - 1 {
            let k = base + i * columns as u32 + j;
            let next = k + columns as u32;
            for t in [[k, k + 1, next + 1], [k, next + 1, next]] {
                let [a, b, c] = t.map(|i| at(mesh, i));
                let face = (b.0 - a.0).cross(c.0 - a.0);
                if face.length() < 1e-5 {
                    continue;
                }
                mesh.indices.extend(if face.dot(a.1 + b.1 + c.1) > 0.0 { t } else { [t[0], t[2], t[1]] });
            }
        }
    }
}

fn walls(mesh: &mut Mesh, frame: Frame, low: &[Vec3], high: &[Vec3], kind: impl Fn(f32, f32) -> Vec2) {
    let mut run = vec![0.0];
    for pair in low.windows(2) {
        run.push(run[run.len() - 1] + pair[0].distance(pair[1]));
    }
    let (first, last) = (low[0], low[low.len() / 2]);
    let heart = |p: Vec3| Vec3::new(p.x, 0.0, (p.z - mix(first.z, last.z, 0.55)).max(0.0) * 0.8 + if p.z <= first.z + 0.01 && p.x.abs() < low[0].x.abs() * 0.98 { -4.0 } else { 0.0 });
    sheet(mesh, frame, &[low.to_vec(), high.to_vec()], |i, j| kind(run[j], i as f32), heart);
}

fn lid(mesh: &mut Mesh, frame: Frame, ring: &[Vec3], up: f32, uv: impl Fn(Vec3) -> Vec2) {
    let half = ring.len() / 2;
    let rows: Vec<Vec<Vec3>> = (0..=half).map(|k| vec![ring[k], ring[ring.len() - 1 - k]]).collect();
    sheet(mesh, frame, &rows, |i, j| uv(rows[i][j]), |_| Vec3::Y * up);
}

fn teak(p: Vec3) -> Vec2 {
    Vec2::new(p.x, TEAK + p.z)
}

impl Yacht {
    pub fn new(length: f32, beam: f32, seed: f32) -> Yacht {
        let modern = spread(seed, 1.0);
        let stern = if length > 12.0 { (length * 0.055).min(2.4) } else { 0.7 };
        Yacht {
            length,
            half: beam * 0.5,
            tone: seed,
            rake: mix(0.015, 0.13, modern),
            lean: mix(0.25, 1.15, spread(seed, 2.0)),
            square: mix(0.55, 0.95, spread(seed, 3.0)),
            decks: ((length - 5.0) / 11.0).round().clamp(1.0, 4.0) as usize,
            storey: if length > 20.0 { 2.3 } else { mix(1.25, 1.9, ((length - 7.0) / 13.0).clamp(0.0, 1.0)) },
            stern,
            detailed: true,
        }
    }

    pub fn plain(self) -> Yacht {
        Yacht { detailed: false, ..self }
    }

    fn sheer(&self, t: f32) -> f32 {
        (0.62 + self.length * 0.050) * (0.92 + 0.42 * t.max(0.0).powf(2.0))
    }

    fn width(&self, t: f32) -> f32 {
        self.half * (0.92 + 0.08 * ease(0.0, 0.25, t)) * (1.0 - ((t - 0.46).max(0.0) / 0.54).powf(2.5)).max(0.0)
    }

    fn side(&self, t: f32, v: f32) -> Vec3 {
        let foot = mix(0.95, 0.28, ease(0.42, 1.0, t));
        let reach = self.length - self.stern;
        Vec3::new(self.width(t) * mix(foot, 1.0, v.max(0.0).powf(0.75)), mix(-0.5, self.sheer(t), v), self.stern + t * reach * (1.0 - self.rake * (1.0 - v)))
    }

    fn deck(&self, t: f32) -> f32 {
        self.sheer(t) - (0.16 + self.length * 0.012).min(0.75)
    }

    fn outline(&self, wide: f32, aft: f32, fore: f32, nose: f32, y: f32) -> Vec<Vec3> {
        let straight = |x: f32| [0.0, 0.5, 1.0].map(|k| Vec3::new(x, y, mix(aft, fore - nose, k)));
        let turns = if self.detailed { 14 } else { 6 };
        let bend = (1..turns).map(|k| {
            let (s, c) = (PI * (1.0 - k as f32 / turns as f32)).sin_cos();
            Vec3::new(wide * c.signum() * c.abs().powf(self.square), y, fore - nose + nose * s.powf(self.square))
        });
        straight(-wide).into_iter().chain(bend).chain(straight(wide).into_iter().rev()).collect()
    }

    fn storeys(&self) -> Vec<Deck> {
        (0..self.decks)
            .map(|i| {
                let k = i as f32;
                let small = self.length < 14.0;
                Deck {
                    floor: self.deck(0.2) + k * (self.storey + 0.2),
                    aft: self.length * (0.23 + 0.075 * k),
                    nose: self.length * (if small { 0.70 } else { 0.76 } - 0.105 * k),
                    wide: self.half * (0.80 - 0.045 * k * (1.0 + 0.3 * k)),
                }
            })
            .collect()
    }

    fn lean(&self) -> f32 {
        self.lean * self.storey
    }

    fn top(&self) -> f32 {
        self.deck(0.2) + self.decks as f32 * (self.storey + 0.2)
    }

    pub fn build(&self, frame: Frame, mesh: &mut Mesh) {
        self.hull(frame, mesh);
        let storeys = self.storeys();
        for (i, deck) in storeys.iter().enumerate() {
            self.storey(frame, mesh, deck, storeys.get(i + 1));
        }
        self.crown(frame, mesh, &storeys[storeys.len() - 1]);
    }

    fn hull(&self, frame: Frame, mesh: &mut Mesh) {
        let (stations, levels) = if self.detailed { (22, 6) } else { (8, 2) };
        let at = |k: usize| 1.0 - (1.0 - k as f32 / stations as f32).powf(1.35);
        for sign in [-1.0, 1.0] {
            let mirror = Vec3::new(sign, 1.0, 1.0);
            let outward = |p: Vec3| Vec3::new(sign, 0.0, ease(0.7, 1.0, p.z / self.length));
            let rows: Vec<Vec<Vec3>> = (0..=levels).map(|j| (0..=stations).map(|k| self.side(at(k), j as f32 / levels as f32) * mirror).collect()).collect();
            sheet(mesh, frame, &rows, |j, _| Vec2::new(self.tone, j as f32 / levels as f32 * 0.5), outward);
            if !self.detailed {
                continue;
            }
            let inside = |v: f32, inset: f32| (0..=stations).map(|k| (self.side(at(k), v) - Vec3::X * inset).max(Vec3::new(0.0, -9.0, 0.0)) * mirror).collect::<Vec<_>>();
            let drop = 1.0 - (self.sheer(0.4) - self.deck(0.4)) / (self.sheer(0.4) + 0.5);
            sheet(mesh, frame, &[inside(1.0, 0.0), inside(1.0, 0.12)], |_, _| Vec2::new(self.tone, WHITE), |_| Vec3::Y);
            sheet(mesh, frame, &[inside(1.0, 0.12), inside(drop, 0.12)], |_, _| Vec2::new(self.tone, WHITE), |p| Vec3::new(-sign, 0.0, -ease(0.7, 1.0, p.z / self.length)));
            if self.length > 15.0 {
                let band = |from: f32, to: f32, low: f32, high: f32, mesh: &mut Mesh| {
                    let steps = ((to - from) * 22.0).ceil() as usize;
                    let row = |v: f32| (0..=steps).map(|k| (self.side(mix(from, to, k as f32 / steps as f32), v) + Vec3::X * 0.02) * mirror).collect::<Vec<_>>();
                    sheet(mesh, frame, &[row(low), row(high)], |i, j| Vec2::new(mix(from, to, j as f32 / steps as f32) * self.length, PANES + i as f32), outward);
                };
                band(0.12, 0.40, 0.60, 0.78, mesh);
                band(0.44, 0.66, 0.62, 0.80, mesh);
                for k in 0..(self.length / 11.0) as usize {
                    let t = 0.70 + k as f32 * 0.045;
                    band(t, t + 0.55 / self.length, 0.62, 0.74, mesh);
                }
            }
        }
        let rows: Vec<Vec<Vec3>> = (0..=stations).map(|k| {
            let t = at(k);
            let (w, y, z) = ((self.width(t) - 0.12).max(0.0), self.deck(t), self.side(t, 1.0).z);
            vec![Vec3::new(-w, y, z), Vec3::new(w, y, z)]
        }).collect();
        sheet(mesh, frame, &rows, |i, j| teak(rows[i][j]), |_| Vec3::Y);
        let (w, z) = (self.width(0.0), self.stern);
        let low = 0.42;
        let rows: Vec<Vec<Vec3>> = [(0.95, -0.5), (0.97, low), (1.0, self.deck(0.0) + 0.02)].map(|(k, y)| [-1.0, 1.0].map(|x| Vec3::new(x * w * k, y, z)).to_vec()).to_vec();
        sheet(mesh, frame, &rows, |_, _| Vec2::new(self.tone, 0.3), |_| -Vec3::Z);
        let shape = |y: f32| -> Vec<Vec3> { self.outline(w * 0.94, z, 0.0, -z.min(0.7), y) };
        walls(mesh, frame, &shape(low - 0.26).iter().map(|p| Vec3::new(p.x, p.y, p.z)).collect::<Vec<_>>(), &shape(low), |_, _| Vec2::new(self.tone, WHITE));
        lid(mesh, frame, &shape(low), 1.0, teak);
        if self.length > 12.0 && self.detailed {
            let steps = 5;
            for sign in [-1.0, 1.0] {
                for k in 0..steps {
                    let rise = |k: usize| mix(low, self.deck(0.0), k as f32 / steps as f32);
                    let (x0, x1) = (sign * w * 0.58, sign * w * 0.90);
                    let z0 = z - (steps - k) as f32 * (self.stern * 0.13);
                    let first = mesh.vertices.len();
                    mesh.block(frame, Vec3::new(x0.min(x1), low - 0.05, z0), Vec3::new(x0.max(x1), rise(k + 1) - 0.04, z - 0.01), m::HULL);
                    mesh.vertices[first..].iter_mut().for_each(|v| v.uv = [self.tone, WHITE]);
                }
            }
        }
    }

    fn storey(&self, frame: Frame, mesh: &mut Mesh, deck: &Deck, next: Option<&Deck>) {
        let tall = self.storey;
        let bow = (self.length * 0.17).min(deck.nose - deck.aft - 1.0);
        let ring = |v: f32, out: f32| self.outline(deck.wide * (1.0 - 0.05 * v) + out, deck.aft - out, deck.nose - self.lean() * v + out, bow, deck.floor + tall * v);
        let white = |_: f32, _: f32| Vec2::new(self.tone, WHITE);
        let (sill, head) = (0.30, 0.86);
        walls(mesh, frame, &ring(-0.12, 0.0), &ring(sill, 0.0), white);
        if self.detailed {
            walls(mesh, frame, &ring(sill, 0.0), &ring(sill, -0.05), white);
        }
        walls(mesh, frame, &ring(sill, -0.05), &ring(head, -0.05), |along, v| Vec2::new(along, PANES + v));
        walls(mesh, frame, &ring(head, 0.0), &ring(1.0, 0.0), white);
        let (low, high) = (ring(-0.05, 0.0), ring(1.0, 0.0));
        let end = |points: &[Vec3]| vec![points[0], points[points.len() - 1]];
        sheet(mesh, frame, &[end(&low), end(&high)], |i, j| Vec2::new(j as f32 * deck.wide * 2.0, PANES + i as f32), |_| -Vec3::Z);

        let porch = self.length * 0.115;
        let brow = 0.45 + self.length * 0.008;
        let slab = |y: f32, out: f32| self.outline(deck.wide * 0.95 + 0.32 + out, deck.aft - porch - out, deck.nose - self.lean() + brow + out, bow, y);
        let roof = deck.floor + tall;
        if self.detailed {
            lid(mesh, frame, &slab(roof, -0.10), -1.0, |_| Vec2::new(self.tone, WHITE));
        }
        let edges = [slab(roof, -0.10), slab(roof + 0.07, 0.0), slab(roof + 0.15, 0.0), slab(roof + 0.2, -0.05)];
        if self.detailed {
            for pair in edges.windows(2) {
                walls(mesh, frame, &pair[0], &pair[1], white);
            }
        } else {
            walls(mesh, frame, &edges[0], &edges[3], white);
        }
        let back = |k: usize| vec![edges[k][0], edges[k][edges[k].len() - 1]];
        sheet(mesh, frame, &[back(0), back(1), back(2), back(3)], |_, _| Vec2::new(self.tone, WHITE), |_| -Vec3::Z);
        lid(mesh, frame, &edges[3], 1.0, |_| Vec2::new(self.tone, WHITE));
        let floor = roof + 0.225;
        let until = next.map_or(deck.aft + self.length * 0.10, |next| next.aft);
        let half = deck.wide * 0.95 + 0.1;
        let rows = [deck.aft - porch + 0.2, until].map(|z| vec![Vec3::new(-half, floor, z), Vec3::new(half, floor, z)]);
        sheet(mesh, frame, &rows, |i, j| teak(rows[i][j]), |_| Vec3::Y);
    }

    fn crown(&self, frame: Frame, mesh: &mut Mesh, last: &Deck) {
        let y = self.top();
        let white = |_: f32, _: f32| Vec2::new(self.tone, WHITE);
        let fore = last.nose - self.lean() - self.length * 0.03;
        let aft = last.aft + self.length * 0.02;
        let bow = (fore - aft) * 0.4;
        let wide = last.wide * 0.78;
        let ring = |v: f32, out: f32| self.outline(wide + out, aft, fore - v * 0.5 + out, bow, y + v);
        walls(mesh, frame, &ring(-0.02, 0.0), &ring(0.55, 0.0), white);
        walls(mesh, frame, &ring(0.55, -0.03), &ring(1.0, -0.03), |along, v| Vec2::new(along, PANES + v));
        let high = (self.storey * 0.92).max(1.6);
        let (z0, z1) = (mix(aft, fore, 0.12), mix(aft, fore, 0.86));
        for sign in [-1.0, 1.0] {
            for (foot, head) in [(mix(z0, z1, 0.30), mix(z0, z1, 0.10)), (mix(z0, z1, 0.72), mix(z0, z1, 0.60))] {
                let (x0, x1) = (sign * wide * 0.98, sign * wide * 0.90);
                let long = (z1 - z0) * 0.10;
                let c = |x: f32, dx: f32, y: f32, z: f32| frame.at(Vec3::new(x + dx, y, z));
                let first = mesh.vertices.len();
                mesh.solid([
                    c(x0, -0.05, y, foot + long), c(x0, 0.05, y, foot + long), c(x1, 0.05, y + high, head + long), c(x1, -0.05, y + high, head + long),
                    c(x0, -0.05, y, foot), c(x0, 0.05, y, foot), c(x1, 0.05, y + high, head), c(x1, -0.05, y + high, head),
                ], m::HULL);
                mesh.vertices[first..].iter_mut().for_each(|v| v.uv = [self.tone, WHITE]);
            }
        }
        let plate = |dy: f32, out: f32| self.outline(wide + 0.12 + out, z0 - out, z1 + out, (z1 - z0) * 0.35, y + high + dy);
        let edges = [plate(0.0, -0.12), plate(0.08, 0.0), plate(0.17, -0.08)];
        lid(mesh, frame, &edges[0], -1.0, |_| Vec2::new(self.tone, WHITE));
        for pair in edges.windows(2) {
            walls(mesh, frame, &pair[0], &pair[1], white);
        }
        let back = |k: usize| vec![edges[k][0], edges[k][edges[k].len() - 1]];
        sheet(mesh, frame, &[back(0), back(1), back(2)], |_, _| Vec2::new(self.tone, WHITE), |_| -Vec3::Z);
        lid(mesh, frame, &edges[2], 1.0, |_| Vec2::new(self.tone, WHITE));

        let (top, z) = (y + high + 0.15, mix(z0, z1, 0.42));
        let tall = 0.7 + self.length * 0.030;
        let deep = 0.26 + self.length * 0.009;
        let c = |x: f32, y: f32, z: f32| frame.at(Vec3::new(x, y, z));
        let first = mesh.vertices.len();
        mesh.solid([
            c(-0.16, top, z + deep), c(0.16, top, z + deep), c(0.09, top + tall, z - deep * 1.1), c(-0.09, top + tall, z - deep * 1.1),
            c(-0.16, top, z - deep), c(0.16, top, z - deep), c(0.09, top + tall, z - deep * 2.0), c(-0.09, top + tall, z - deep * 2.0),
        ], m::HULL);
        mesh.vertices[first..].iter_mut().for_each(|v| v.uv = [self.tone, WHITE]);
        if self.length > 18.0 && self.detailed {
            let r = 0.20 + self.length * 0.0065;
            for x in [-1.0, 1.0] {
                mesh.blob(frame, Vec3::new(x * wide * 0.5, top + r * 0.9, z + 0.2), Vec3::splat(r), 6, 12, Vec2::new(self.tone, WHITE), m::HULL);
            }
        }
    }

    pub fn trim(&self, frame: Frame, mesh: &mut Mesh) {
        let p = |x: f32, y: f32, z: f32| frame.at(Vec3::new(x, y, z));
        let small = self.length < 14.0;
        let stations = if small { 7 } else { 12 };
        for sign in [-1.0, 1.0] {
            let rail = |k: usize, y: f32| {
                let t = mix(0.42, 0.985, k as f32 / stations as f32);
                let at = self.side(t, 1.0);
                p(sign * (at.x - 0.07).max(0.0), at.y + y, at.z)
            };
            for k in 0..=stations {
                mesh.rod(rail(k, -0.02), rail(k, 0.62), 0.017, 5, m::STEEL);
                if k < stations {
                    mesh.rod(rail(k, 0.62), rail(k + 1, 0.62), 0.022, 6, m::STEEL);
                    mesh.rod(rail(k, 0.32), rail(k + 1, 0.32), 0.010, 4, m::STEEL);
                }
            }
            for k in 0..(self.length / 5.5) as usize {
                let t = 0.10 + k as f32 * 5.0 / self.length;
                if t > 0.62 {
                    break;
                }
                let at = self.side(t, 0.62);
                let r = 0.13 + self.length * 0.0022;
                mesh.blob(frame, Vec3::new(sign * (at.x + r * 0.9), 0.75, at.z), Vec3::new(r, r * 2.2, r), 6, 8, Vec2::new(0.9, CLOTH), m::HULL);
                let top = self.side(t, 1.0);
                mesh.rod(p(sign * (at.x + r * 0.9), 0.75 + r * 2.1, at.z), p(sign * top.x, top.y, top.z), 0.012, 4, m::DARK);
            }
            let w = self.width(0.0);
            mesh.rod(p(sign * w * 0.8, self.sheer(0.0), self.stern), p(sign * w * 1.02, 0.86, -1.3), 0.022, 5, m::WHITE);
        }
        self.fences(frame, mesh);
        self.furniture(frame, mesh);
        self.mast(frame, mesh);
        let y = self.deck(0.0);
        let x = self.width(0.0) * 0.38;
        for side in [-0.24, 0.24] {
            mesh.rod(p(x + side, y - 0.1, self.stern + 0.1), p(x + side, 1.0, -1.5), 0.03, 5, m::STEEL);
        }
        mesh.panel([p(x - 0.22, y - 0.08, self.stern + 0.1), p(x - 0.22, 1.0, -1.5), p(x + 0.22, 1.0, -1.5), p(x + 0.22, y - 0.08, self.stern + 0.1)], m::CONCRETE);
    }

    fn fences(&self, frame: Frame, mesh: &mut Mesh) {
        let p = |x: f32, y: f32, z: f32| frame.at(Vec3::new(x, y, z));
        let storeys = self.storeys();
        for (i, deck) in storeys.iter().enumerate() {
            let y = deck.floor + self.storey + 0.2;
            let x = deck.wide * 0.95 + 0.2;
            let aft = deck.aft - self.length * 0.115 + 0.08;
            let fore = storeys.get(i + 1).map_or(deck.aft + self.length * 0.12, |next| next.aft + self.length * 0.05);
            let line = [Vec3::new(-x, y, fore), Vec3::new(-x, y, aft), Vec3::new(x, y, aft), Vec3::new(x, y, fore)];
            for pair in line.windows(2) {
                let steps = (pair[0].distance(pair[1]) / 1.4).ceil() as usize;
                for k in 0..steps {
                    let at = pair[0].lerp(pair[1], k as f32 / steps as f32);
                    mesh.rod(p(at.x, y, at.z), p(at.x, y + 0.92, at.z), 0.018, 5, m::STEEL);
                }
                let lift = |v: Vec3, h: f32| p(v.x, y + h, v.z);
                mesh.rod(lift(pair[0], 0.92), lift(pair[1], 0.92), 0.028, 6, m::STEEL);
                for h in [0.30, 0.60] {
                    mesh.rod(lift(pair[0], h), lift(pair[1], h), 0.010, 4, m::STEEL);
                }
            }
            for x in [-deck.wide * 0.9, deck.wide * 0.9] {
                mesh.rod(p(x, deck.floor, aft + 0.35), p(x, deck.floor + self.storey, aft + 0.35), 0.045, 8, m::STEEL);
            }
        }
    }

    fn cushion(&self, frame: Frame, mesh: &mut Mesh, low: Vec3, high: Vec3) {
        let first = mesh.vertices.len();
        mesh.block(frame, low, high, m::HULL);
        mesh.vertices[first..].iter_mut().for_each(|v| v.uv = [spread(self.tone, 5.0) * 0.8, CLOTH]);
    }

    fn furniture(&self, frame: Frame, mesh: &mut Mesh) {
        let b = Vec3::new;
        let storeys = self.storeys();
        let mut floors: Vec<(f32, f32, f32)> = vec![(self.deck(0.05), self.stern + 0.35, self.width(0.05) * 0.62)];
        if self.length > 20.0 {
            floors.extend(storeys.iter().map(|d| (d.floor + self.storey + 0.23, d.aft - self.length * 0.115 + 0.35, d.wide * 0.66)));
        }
        for (y, z, x) in floors {
            self.cushion(frame, mesh, b(-x, y + 0.02, z), b(x, y + 0.44, z + 0.7));
            self.cushion(frame, mesh, b(-x, y + 0.45, z), b(x, y + 0.82, z + 0.18));
            for side in [-1.0f32, 1.0] {
                let (x0, x1) = (side * x, side * (x - 0.66));
                self.cushion(frame, mesh, b(x0.min(x1), y + 0.02, z + 0.71), b(x0.max(x1), y + 0.44, z + 1.7));
            }
            mesh.drum(frame.at(b(0.0, y + 0.01, z + 1.3)), frame.at(b(0.0, y + 0.55, z + 1.3)), 0.05, 6, m::STEEL);
            let first = mesh.vertices.len();
            mesh.block(frame, b(-x * 0.42, y + 0.55, z + 0.95), b(x * 0.42, y + 0.60, z + 1.65), m::HULL);
            mesh.vertices[first..].iter_mut().for_each(|v| v.uv = [v.pos[0], TEAK + v.pos[2]]);
        }
        let house = storeys[0].nose + 0.4;
        let t = (house / self.length + 0.05).min(0.86);
        let (y, x) = (self.deck(t).max(self.deck(t - 0.05)), self.width(t + 0.06) * 0.62);
        if self.length > 11.0 && x > 0.5 {
            for side in [-1.0f32, 1.0] {
                let (x0, x1) = (side * 0.06, side * x);
                self.cushion(frame, mesh, b(x0.min(x1), y + 0.03, house + 0.3), b(x0.max(x1), y + 0.36, house + 0.3 + self.length * 0.055));
            }
        }
        if self.length > 30.0 {
            let deck = &storeys[storeys.len() - 1];
            let at = b(0.0, self.top() + 0.02, deck.aft - self.length * 0.045);
            let r = deck.wide * 0.42;
            let tub = |mesh: &mut Mesh, from: f32, to: f32, radius: f32, uv: [f32; 2]| {
                let first = mesh.vertices.len();
                mesh.drum(frame.at(at + Vec3::Y * from), frame.at(at + Vec3::Y * to), radius, 20, m::HULL);
                mesh.vertices[first..].iter_mut().for_each(|v| v.uv = uv);
            };
            tub(mesh, 0.0, 0.50, r, [self.tone, WHITE]);
            tub(mesh, 0.40, 0.53, r * 0.86, [self.tone, POOL]);
        }
        if self.length > 24.0 {
            let z = self.stern * 0.42;
            let x = -self.width(0.0) * 0.42;
            for side in [-0.42, 0.42] {
                mesh.blob(frame, b(x, 0.72, z + side), b(1.45, 0.20, 0.20), 6, 8, Vec2::new(0.55, CLOTH), m::HULL);
            }
            self.cushion(frame, mesh, b(x - 0.9, 0.62, z - 0.3), b(x + 0.9, 0.86, z + 0.3));
        }
    }

    fn mast(&self, frame: Frame, mesh: &mut Mesh) {
        let p = |x: f32, y: f32, z: f32| frame.at(Vec3::new(x, y, z));
        let storeys = self.storeys();
        let last = &storeys[storeys.len() - 1];
        let (aft, fore) = (last.aft + self.length * 0.02, last.nose - self.lean() - self.length * 0.03);
        let (z0, z1) = (mix(aft, fore, 0.12), mix(aft, fore, 0.86));
        let deep = 0.26 + self.length * 0.009;
        let top = self.top() + (self.storey * 0.92).max(1.6) + 0.15 + 0.7 + self.length * 0.030;
        let z = mix(z0, z1, 0.42) - deep * 1.55;
        mesh.block(frame, Vec3::new(-0.75, top + 0.10, z - 0.07), Vec3::new(0.75, top + 0.20, z + 0.07), m::WHITE);
        mesh.rod(p(0.0, top - 0.02, z), p(0.0, top + 0.10, z), 0.09, 8, m::WHITE);
        for (x, tall) in [(-0.5, 1.4), (0.5, 1.9)] {
            mesh.rod(p(x * last.wide, top - 0.7 - self.length * 0.03, z - 0.3), p(x * last.wide * 1.05, top + tall, z - 0.7), 0.012, 4, m::WHITE);
        }
        let (y, z) = (self.sheer(0.0), self.stern + 0.1);
        let tall = 1.1 + self.length * 0.02;
        mesh.rod(p(0.0, y - 0.3, z), p(0.0, y + tall, z - 0.45), 0.018, 5, m::STEEL);
        let cloth = |k: usize, low: f32| {
            let u = k as f32 / 6.0;
            Vec3::new((u * 7.0 + self.tone * 9.0).sin() * 0.09 * u, y + tall - 0.08 - low * tall * 0.42 - u * 0.16, z - 0.42 - u * tall * 0.62 + low * 0.15)
        };
        let rows = [0.0, 0.5, 0.5001, 1.0].map(|low| (0..=6).map(|k| cloth(k, low)).collect::<Vec<_>>());
        let dye = [Vec2::new(0.55, CLOTH + 0.5), Vec2::new(0.05, CLOTH + 0.5)];
        sheet(mesh, frame, &rows[..2], |_, _| dye[0], |_| Vec3::X);
        sheet(mesh, frame, &rows[2..], |_, _| dye[1], |_| Vec3::X);
    }

    pub fn lounge(&self) -> (f32, f32, f32, f32) {
        let storeys = self.storeys();
        let deck = &storeys[0];
        (deck.floor + self.storey + 0.225, deck.aft - self.length * 0.115 + 2.0, storeys.get(1).map_or(deck.aft + self.length * 0.1, |n| n.aft) - 0.4, deck.wide * 0.8)
    }
}
