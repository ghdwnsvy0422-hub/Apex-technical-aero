use crate::city::{area, segment_distance, triangulate, Avenue, Block, City, Flag, Look};
use crate::light::Lamp;
use crate::mesh::{material as m, Bounds, Frame, Mesh, Vertex};
use crate::props::{person, turned};
use crate::shore::{landward, pieces, quay_height};
use crate::track::{mix, smoothstep, Track};
use crate::world::{patches, planted, Chunk, PlantPatch, Random};
use glam::{Vec2, Vec3};
use std::collections::BTreeMap;

const CELL: f32 = 160.0;
const FINE_CELL: f32 = 60.0;
const FINE_REACH: f32 = 170.0;
const STOREY: f32 = 3.1;
const BAY: f32 = 3.3;
const AVENUE_GAP: f32 = 24.0;
const HALLS: f32 = 64.0;
const DETAILED: f32 = 95.0;
const DRESSED: f32 = 52.0;
const TUNNEL_HEIGHT: f32 = 5.6;
const TUNNEL_LID: f32 = 0.6;
const PIER_TOP: f32 = 0.85;
const PIER_HALF: f32 = 1.2;

pub struct Berth {
    pub centre: Vec2,
    pub ahead: Vec2,
    pub length: f32,
    pub beam: f32,
}

impl Berth {
    pub fn outline(&self) -> [Vec2; 4] {
        let (along, across) = (self.ahead * self.length * 0.5, self.ahead.perp() * self.beam * 0.5);
        [self.centre + along + across, self.centre + along - across, self.centre - along - across, self.centre - along + across]
    }

    pub fn touches(&self, other: &Berth) -> bool {
        let (a, b) = (self.outline(), other.outline());
        [self.ahead, self.ahead.perp(), other.ahead, other.ahead.perp()].iter().all(|axis| {
            let span = |corners: &[Vec2; 4]| corners.iter().map(|p| p.dot(*axis)).fold((f32::MAX, f32::MIN), |(low, high), v| (low.min(v), high.max(v)));
            let ((a0, a1), (b0, b1)) = (span(&a), span(&b));
            a0 < b1 && b0 < a1
        })
    }
}

pub struct Street {
    pub props: Vec<Chunk<Vertex>>,
    pub lamps: Vec<Lamp>,
    pub berths: Vec<Berth>,
}

pub(crate) struct Builder<'a> {
    pub(crate) track: &'a Track,
    pub(crate) city: &'a City,
    cells: BTreeMap<(i32, i32, bool), Mesh>,
    pub(crate) random: Random,
    pub(crate) taken: Vec<(Vec2, f32)>,
    pub(crate) fronts: Vec<(Vec2, Vec2, Vec2, f32)>,
}

pub(crate) fn up(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}

pub(crate) fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

fn grown(ring: &[Vec2], out: f32) -> Vec<Vec2> {
    let n = ring.len();
    (0..n)
        .map(|i| {
            let side = |a: Vec2, b: Vec2| {
                let e = (b - a).normalize_or(Vec2::X);
                Vec2::new(e.y, -e.x)
            };
            let (before, after) = (side(ring[(i + n - 1) % n], ring[i]), side(ring[i], ring[(i + 1) % n]));
            let middle = (before + after).normalize_or(after);
            ring[i] + middle * out / middle.dot(after).max(0.5)
        })
        .collect()
}

pub fn build(track: &Track, city: &City) -> Street {
    let mut builder = Builder::new(track, city);
    for (i, block) in city.blocks.iter().enumerate() {
        builder.building(i, block);
    }
    builder.walls();
    builder.terraces();
    builder.piers();
    let berths = builder.harbour();
    builder.palms();
    builder.bustle();
    let lamps = builder.tunnel();
    Street { props: builder.chunks(), lamps, berths }
}

pub fn settlement(track: &Track, city: &City) -> Vec<Chunk<Vertex>> {
    let mut builder = Builder::new(track, city);
    for (i, block) in city.blocks.iter().enumerate() {
        builder.building(i, block);
    }
    builder.chunks()
}

impl Builder<'_> {
    fn new<'a>(track: &'a Track, city: &'a City) -> Builder<'a> {
        Builder { track, city, cells: BTreeMap::new(), random: Random::new(29), taken: Vec::new(), fronts: Vec::new() }
    }

    fn chunks(self) -> Vec<Chunk<Vertex>> {
        self.cells
            .into_iter()
            .filter(|(_, mesh)| !mesh.indices.is_empty())
            .map(|((_, _, fine), mesh)| Chunk { from: 0.0, reach: if fine { FINE_REACH } else { f32::MAX }, bounds: Bounds::around(mesh.vertices.iter().map(|v| &v.pos)), vertices: mesh.vertices, indices: mesh.indices })
            .collect()
    }

    pub(crate) fn mesh(&mut self, p: Vec2) -> &mut Mesh {
        let key = (p / CELL).floor();
        self.cells.entry((key.x as i32, key.y as i32, false)).or_default()
    }

    pub(crate) fn fine(&mut self, p: Vec2) -> &mut Mesh {
        let key = (p / FINE_CELL).floor();
        self.cells.entry((key.x as i32, key.y as i32, true)).or_default()
    }

    pub(crate) fn away(&self, p: Vec2) -> f32 {
        self.track.samples.iter().step_by(2).map(|s| flat(s.pos).distance_squared(p)).fold(f32::MAX, f32::min).sqrt()
    }

    fn covered_floor(&self, p: Vec2) -> Option<f32> {
        let located = self.track.locate(p.x, p.y, None);
        let sample = self.track.interpolated(located.index, located.blend);
        let raised = located.d.abs() < 12.0 || (located.d > 0.0) as usize == self.track.seaward;
        (self.track.in_tunnel(located.s, 16.0) && raised && flat(sample.pos).distance(p) < 90.0).then_some(sample.pos.y + TUNNEL_HEIGHT + TUNNEL_LID - 0.1)
    }

    fn building(&mut self, index: usize, block: &Block) {
        let ring = &block.ring;
        let n = ring.len();
        let edges: Vec<(Vec2, Vec2)> = (0..n).map(|i| (ring[i], ring[(i + 1) % n])).collect();
        let near = edges.iter().map(|(a, b)| self.away((*a + *b) * 0.5)).fold(f32::MAX, f32::min);
        let mut pick = Random::new(index as u64 * 7919 + 13);
        let chosen = block.look.map(|look| match look {
            Look::Old => 0,
            Look::Balconies => 1,
            Look::Glass | Look::Hall => 2,
        });
        let style = if let Some(style) = chosen { style } else if block.grand { 0 } else if block.office || (block.tall > 52.0 && pick.next() < 0.3) { 2 } else if pick.next() < if block.tall > 26.0 { 0.75 } else { 0.30 } { 1 } else { 0 };
        let hall = block.look == Some(Look::Hall);
        let seed = if block.grand { 9.0 } else { (pick.next() * 60.0).floor() + if hall { HALLS } else { 0.0 } };
        let street = if near < DETAILED && !block.over {
            let (a, b) = *edges.iter().min_by(|a, b| self.away((a.0 + a.1) * 0.5).total_cmp(&self.away((b.0 + b.1) * 0.5))).unwrap();
            let p = (a + b) * 0.5;
            self.track.terrain_height(p.x, p.y).0
        } else {
            block.low
        };
        let floors = (((mix(block.low, block.high, if block.over { 1.0 } else { 0.4 }) + block.tall - street) / STOREY).round()).clamp(if block.look.is_some() { 1.0 } else { 2.0 }, 120.0);
        let top = street + floors * STOREY + 0.4;
        let centre = block.centre;
        let rise = |y: f32| floors * 128.0 + 8.0 + (y - street) / STOREY;
        let open: Vec<bool> = edges
            .iter()
            .map(|(a, b)| {
                let (length, middle) = (a.distance(*b), (*a + *b) * 0.5);
                let e = (*b - *a) / length.max(1e-3);
                near < DETAILED
                    && length >= 4.5
                    && [2.2, 5.0].iter().all(|d| {
                        let p = middle + Vec2::new(e.y, -e.x) * *d;
                        !self.city.blocks_near(p).any(|other| other.holds(p))
                    })
            })
            .collect();
        for ((a, b), open) in edges.iter().zip(&open) {
            let length = a.distance(*b);
            let kind = if style == 1 && !open { 3 } else { style };
            let code = (seed * 4.0 + kind as f32) * 64.0;
            let bays = (length / BAY).round().max(1.0);
            let bays = if length < 1.6 { 0.12 } else { bays.min(62.0) };
            let cuts = if block.over { (length / 4.0).ceil().max(1.0) as usize } else { 1 };
            for k in 0..cuts {
                let (t0, t1) = (k as f32 / cuts as f32, (k + 1) as f32 / cuts as f32);
                let (p, q) = (a.lerp(*b, t0), a.lerp(*b, t1));
                let floor = |p: Vec2| if block.over { self.covered_floor(p).unwrap_or(self.track.terrain_height(p.x, p.y).0 - 2.0) } else { block.low - 1.5 };
                let (yp, yq) = (floor(p), floor(q));
                let uv = [Vec2::new(code + bays * t1, rise(yq)), Vec2::new(code + bays * t0, rise(yp)), Vec2::new(code + bays * t0, rise(top)), Vec2::new(code + bays * t1, rise(top))];
                self.mesh(centre).quad([up(q, yq), up(p, yp), up(p, top), up(q, top)], uv, m::FACADE);
            }
        }
        let tone = |kind: f32| Vec2::new(seed + 0.5, kind);
        if block.over {
            self.undercroft(block, tone(2.0));
        }
        let hipped = n == 4 && block.area() < 420.0 && floors <= 7.0 && style == 0 && pick.next() < 0.75;
        let inner = grown(ring, -1.15);
        let sound = (0..n).all(|i| (inner[(i + 1) % n] - inner[i]).dot(ring[(i + 1) % n] - ring[i]) > 0.0);
        let mansard = style == 0 && !hipped && sound && floors >= 4.0 && block.area() > 150.0 && (block.grand || pick.next() < 0.7);
        if hipped {
            self.hip_roof(ring, top);
        } else if mansard {
            self.ledge(ring, centre, top - 0.45, 0.45, 0.42, tone(2.0));
            self.mansard(block, &edges, &open, top, seed);
        } else {
            self.ledge(ring, centre, top - 0.45, 0.45, 0.32, tone(2.0));
            let inner = grown(ring, -0.25);
            let deck = top - 0.55;
            for t in triangulate(ring) {
                let base = [t[0], t[2], t[1]].map(|i| up(ring[i], deck));
                self.mesh(centre).quad([base[0], base[1], base[2], base[2]], [tone(1.0); 4], m::STUCCO);
            }
            for i in 0..n {
                let k = (i + 1) % n;
                self.mesh(centre).quad([up(inner[i], deck), up(inner[k], deck), up(inner[k], top), up(inner[i], top)], [tone(0.0); 4], m::STUCCO);
                self.mesh(centre).quad([up(inner[i], top), up(inner[k], top), up(ring[k], top), up(ring[i], top)], [tone(2.0); 4], m::STUCCO);
            }
            for _ in 0..(block.area() / 130.0).clamp(1.0, 16.0) as usize {
                let p = centre + Vec2::new(pick.range(-0.55, 0.55), pick.range(-0.55, 0.55)) * block.reach;
                let half = Vec2::new(pick.range(0.8, 2.6), pick.range(0.8, 2.0));
                let ahead = (edges[0].1 - edges[0].0).normalize_or(Vec2::X);
                let frame = Frame { origin: up(p, deck), right: up(ahead, 0.0), back: up(ahead.perp(), 0.0) };
                let fits = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().all(|(x, z)| block.holds(p + ahead * half.x * x * 1.3 + ahead.perp() * half.y * z * 1.3));
                if fits {
                    let high = pick.range(1.0, 2.8);
                    let first = self.mesh(centre).vertices.len();
                    self.mesh(centre).block(frame, Vec3::new(-half.x, 0.0, -half.y), Vec3::new(half.x, high, half.y), m::STUCCO);
                    let kind = if high > 1.9 { 0.0 } else { 1.0 };
                    self.mesh(centre).vertices[first..].iter_mut().for_each(|v| v.uv = tone(kind).into());
                }
            }
        }
        if block.grand {
            self.turrets(block, &edges, top, tone(2.0));
        }
        if near > DETAILED {
            return;
        }
        if style == 0 && !block.over {
            self.ledge(ring, centre, street + STOREY * 1.32, 0.22, 0.16, tone(2.0));
        }
        let pattern = pick.next();
        for ((a, b), open) in edges.iter().zip(&open) {
            let length = a.distance(*b);
            let e = (*b - *a) / length.max(1e-3);
            let out = Vec2::new(e.y, -e.x);
            let middle = (*a + *b) * 0.5;
            if !open || style == 2 {
                continue;
            }
            let bays = (length / BAY).round().max(1.0);
            let bay = length / bays;
            let base = if block.over { (0..=8).filter_map(|k| self.covered_floor(a.lerp(*b, k as f32 / 8.0) + out)).fold(street, f32::max) } else { street };
            for floor in 1..floors as usize {
                let y = street + floor as f32 * STOREY;
                if y < base + 0.3 {
                    continue;
                }
                let whole = style == 1 || floor == 2 || floor + 1 == floors as usize || pattern > 0.8;
                let depth = if style == 1 { 1.35 } else { 0.85 };
                if whole {
                    self.balcony(*a, e, out, [0.35, length - 0.35], y, depth, style, tone(2.0));
                } else if pattern > 0.25 {
                    for k in 0..bays as usize {
                        if (k + floor * (pattern > 0.55) as usize) % 2 == 0 {
                            let mid = (k as f32 + 0.5) * bay;
                            self.balcony(*a, e, out, [mid - 1.15, mid + 1.15], y, 0.65, style, tone(2.0));
                        }
                    }
                }
            }
            if self.away(middle) < DRESSED {
                if style == 0 {
                    self.window_dressing(*a, e, out, length, bays as usize, street, base, floors as usize, seed);
                } else {
                    self.loggias(*a, e, out, length, bays as usize, street, base, floors as usize, seed);
                }
            }
            if self.away(middle) < 45.0 && !block.over {
                let shade = (pick.next() * 8.0).floor();
                self.fronts.push((*a, e, out, length));
                for k in (0..bays as usize).filter(|k| (k / 2) % 2 == 0) {
                    let ends = [(k as f32 + 0.06) * bay, (k as f32 + 0.94) * bay];
                    let wall = |t: f32, y: f32, d: f32| up(*a + e * t + out * d, street + y);
                    let uv = |v: f32| [Vec2::new(shade * 8.0, v), Vec2::new(shade * 8.0 + 2.8, v), Vec2::new(shade * 8.0 + 2.8, v + 0.5), Vec2::new(shade * 8.0, v + 0.5)];
                    let mesh = self.mesh(middle);
                    mesh.quad([wall(ends[1], 2.35, 1.25), wall(ends[0], 2.35, 1.25), wall(ends[0], 2.95, 0.02), wall(ends[1], 2.95, 0.02)], uv(0.5), m::AWNING);
                    mesh.quad([wall(ends[1], 2.12, 1.26), wall(ends[0], 2.12, 1.26), wall(ends[0], 2.35, 1.25), wall(ends[1], 2.35, 1.25)], uv(0.0), m::AWNING);
                }
            }
        }
    }

    fn turrets(&mut self, block: &Block, edges: &[(Vec2, Vec2)], top: f32, uv: Vec2) {
        let longest = edges.iter().filter(|(a, b)| self.away((*a + *b) * 0.5) < 80.0).max_by(|a, b| a.0.distance(a.1).total_cmp(&b.0.distance(b.1)));
        let Some((a, b)) = longest else { return };
        let (e, length) = ((*b - *a).normalize(), a.distance(*b));
        let b3 = Vec3::new;
        for t in [3.4, length - 3.4, length * 0.5] {
            let small = if t == length * 0.5 { 0.8 } else { 1.0 };
            let p = *a + e * t + Vec2::new(-e.y, e.x) * 3.0;
            if !block.holds(p) {
                continue;
            }
            let frame = Frame { origin: up(p, top - 0.4), right: up(e, 0.0), back: up(e.perp(), 0.0) };
            let mesh = self.mesh(block.centre);
            let first = mesh.vertices.len();
            mesh.block(frame, b3(-2.5, 0.0, -2.5) * small, b3(2.5, 6.2, 2.5) * small, m::STUCCO);
            for y in [2.9, 5.9] {
                mesh.block(frame, b3(-2.8, y, -2.8) * small, b3(2.8, y + 0.4, 2.8) * small, m::STUCCO);
            }
            mesh.vertices[first..].iter_mut().for_each(|v| v.uv = uv.into());
            let first = mesh.vertices.len();
            for side in 0..4 {
                let turned = turned(frame, Vec3::ZERO, side as f32 * std::f32::consts::FRAC_PI_2);
                for x in [-1.1, 1.1] {
                    let c = [(0.55, 3.5), (-0.55, 3.5), (-0.55, 5.4), (0.55, 5.4)].map(|(dx, y)| turned.at(b3(x + dx, y, -2.515) * small));
                    mesh.quad(c, [Vec2::ZERO; 4], m::STUCCO);
                }
            }
            mesh.vertices[first..].iter_mut().for_each(|v| v.uv = [uv.x, 5.0]);
            let first = mesh.vertices.len();
            mesh.blob(frame, b3(0.0, 6.3, 0.0) * small, b3(2.45, 3.3, 2.45) * small, 10, 16, Vec2::ZERO, m::STUCCO);
            mesh.rod(frame.at(b3(0.0, 9.4, 0.0) * small), frame.at(b3(0.0, 12.0, 0.0) * small), 0.09, 6, m::STUCCO);
            mesh.vertices[first..].iter_mut().for_each(|v| v.uv = [uv.x, 13.0]);
        }
    }

    fn mansard(&mut self, block: &Block, edges: &[(Vec2, Vec2)], open: &[bool], top: f32, seed: f32) {
        let ring = &block.ring;
        let (inner, high) = (grown(ring, -1.15), 2.5);
        let slate = [Vec2::new(seed + 0.5, if block.grand { 13.0 } else { 3.0 }); 4];
        let centre = block.centre;
        for (i, ((a, b), open)) in edges.iter().zip(open).enumerate() {
            let k = (i + 1) % ring.len();
            let mesh = self.mesh(centre);
            mesh.quad([up(*b, top), up(*a, top), up(inner[i], top + high), up(inner[k], top + high)], slate, m::STUCCO);
            let length = a.distance(*b);
            let e = (*b - *a) / length;
            let frame = Frame { origin: up(*a, top), right: up(e, 0.0), back: up(e.perp(), 0.0) };
            if !open || self.away((*a + *b) * 0.5) > DETAILED {
                continue;
            }
            let bays = (length / BAY).round().max(1.0);
            for bay in (0..bays as usize).filter(|bay| bay % 2 == 0) {
                let x = (bay as f32 + 0.5) * length / bays;
                if x < 1.4 || x > length - 1.4 {
                    continue;
                }
                let mesh = self.mesh(centre);
                let first = mesh.vertices.len();
                mesh.block(frame, Vec3::new(x - 0.62, 0.35, 0.10), Vec3::new(x + 0.62, 2.05, 1.05), m::STUCCO);
                mesh.block(frame, Vec3::new(x - 0.75, 2.05, 0.0), Vec3::new(x + 0.75, 2.20, 1.1), m::STUCCO);
                mesh.vertices[first..].iter_mut().for_each(|v| v.uv = [seed + 0.5, 2.0]);
                let glass = [(0.42, 0.55), (-0.42, 0.55), (-0.42, 1.90), (0.42, 1.90)].map(|(dx, y)| frame.at(Vec3::new(x + dx, y, 0.085)));
                mesh.quad(glass, [Vec2::new(seed + 0.5, 5.0); 4], m::STUCCO);
            }
        }
        for t in triangulate(ring) {
            let c = [t[0], t[2], t[1]].map(|i| up(inner[i], top + high));
            self.mesh(centre).quad([c[0], c[1], c[2], c[2]], [Vec2::new(seed + 0.5, 1.0); 4], m::STUCCO);
        }
        for (i, (a, b)) in edges.iter().enumerate().filter(|(i, _)| i % 2 == 0) {
            let e = (*b - *a).normalize();
            let p = (inner[i] + inner[(i + 1) % ring.len()]) * 0.5 + Vec2::new(-e.y, e.x) * 1.2;
            if !block.holds(p) {
                continue;
            }
            let frame = Frame { origin: up(p, top + high - 0.3), right: up(e, 0.0), back: up(e.perp(), 0.0) };
            let mesh = self.mesh(centre);
            let first = mesh.vertices.len();
            mesh.block(frame, Vec3::new(-1.1, 0.0, -0.35), Vec3::new(1.1, 1.7, 0.35), m::STUCCO);
            mesh.vertices[first..].iter_mut().for_each(|v| v.uv = [seed + 0.5, 0.0]);
            for x in [-0.75, -0.25, 0.25, 0.75] {
                mesh.rod(frame.at(Vec3::new(x, 1.7, 0.0)), frame.at(Vec3::new(x, 2.15, 0.0)), 0.12, 8, m::TILES);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn window_dressing(&mut self, a: Vec2, e: Vec2, out: Vec2, length: f32, bays: usize, street: f32, base: f32, floors: usize, seed: f32) {
        let bay = length / bays as f32;
        let frame = Frame { origin: up(a, street), right: up(e, 0.0), back: up(out, 0.0) };
        let mut pick = Random::new((seed as u64 + 3) * 977 + (length * 100.0) as u64);
        let mesh = self.fine(a);
        let mut slab = |low: Vec3, high: Vec3, kind: f32| {
            let c = |x: f32, y: f32, z: f32| frame.at(Vec3::new(x, y, z));
            let (l, h) = (low, high);
            for corners in [
                [c(h.x, l.y, h.z), c(l.x, l.y, h.z), c(l.x, h.y, h.z), c(h.x, h.y, h.z)],
                [c(l.x, l.y, h.z), c(l.x, l.y, l.z), c(l.x, h.y, l.z), c(l.x, h.y, h.z)],
                [c(h.x, l.y, l.z), c(h.x, l.y, h.z), c(h.x, h.y, h.z), c(h.x, h.y, l.z)],
                [c(h.x, h.y, h.z), c(l.x, h.y, h.z), c(l.x, h.y, l.z), c(h.x, h.y, l.z)],
                [c(l.x, l.y, h.z), c(h.x, l.y, h.z), c(h.x, l.y, l.z), c(l.x, l.y, l.z)],
            ] {
                mesh.quad(corners, [Vec2::new(seed + 0.5, kind); 4], m::STUCCO);
            }
        };
        let foot = base - street;
        let top = floors as f32 * STOREY;
        for x in [0.0, length - 0.42] {
            slab(Vec3::new(x, foot.max(-1.0), 0.0), Vec3::new(x + 0.42, top - 0.1, 0.07), 2.0);
        }
        let mut guards = Vec::new();
        for floor in 1..floors {
            let y = floor as f32 * STOREY;
            if y < foot + 0.3 {
                continue;
            }
            if floor > 1 {
                slab(Vec3::new(0.42, y - 0.13, 0.0), Vec3::new(length - 0.42, y - 0.02, 0.055), 2.0);
            }
            for k in 0..bays {
                let x = |t: f32| (k as f32 + t) * bay;
                let shut = pick.next();
                if shut > 0.06 {
                    let ajar = if shut > 0.8 { 0.10 } else { 0.0 };
                    slab(Vec3::new(x(0.09 + ajar), y + 0.10, 0.0), Vec3::new(x(0.265 + ajar), y + 2.32, 0.055), 4.0);
                    slab(Vec3::new(x(0.735 - ajar), y + 0.10, 0.0), Vec3::new(x(0.91 - ajar), y + 2.32, 0.055), 4.0);
                }
                slab(Vec3::new(x(0.27), y + 2.40, 0.0), Vec3::new(x(0.73), y + 2.52, 0.11), 2.0);
                if floor % 2 == 0 {
                    slab(Vec3::new(x(0.30), y + 2.52, 0.0), Vec3::new(x(0.70), y + 2.62, 0.06), 2.0);
                }
                guards.push((x(0.30), x(0.70), y));
            }
        }
        if floors <= 8 {
            for k in 0..(length / 0.85) as usize {
                let x = 0.3 + k as f32 * 0.85;
                slab(Vec3::new(x, top - 0.34, 0.0), Vec3::new(x + 0.18, top - 0.08, 0.27), 2.0);
            }
        }
        for (x0, x1, y) in guards {
            let c = |x: f32, y: f32| frame.at(Vec3::new(x, y, 0.09));
            mesh.quad([c(x1, y + 0.06), c(x0, y + 0.06), c(x0, y + 0.98), c(x1, y + 0.98)], [Vec2::new(0.0, 0.0), Vec2::new(x1 - x0, 0.0), Vec2::new(x1 - x0, 1.0), Vec2::new(0.0, 1.0)], m::RAIL);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn loggias(&mut self, a: Vec2, e: Vec2, out: Vec2, length: f32, bays: usize, street: f32, base: f32, floors: usize, seed: f32) {
        let bay = length / bays as f32;
        let frame = Frame { origin: up(a, street), right: up(e, 0.0), back: up(out, 0.0) };
        let mut pick = Random::new((seed as u64 + 5) * 313 + (length * 100.0) as u64);
        let b = Vec3::new;
        let mesh = self.fine(a);
        for floor in 1..floors {
            let y = floor as f32 * STOREY + 0.02;
            if y < base - street + 0.3 {
                continue;
            }
            for k in 0..bays {
                let x = |t: f32| (k as f32 + t) * bay;
                if k > 0 && k % 2 == 0 {
                    let first = mesh.vertices.len();
                    mesh.block(frame, b(x(0.0) - 0.05, y, 0.0), b(x(0.0) + 0.05, y + 2.1, 1.18), m::STUCCO);
                    mesh.vertices[first..].iter_mut().for_each(|v| v.uv = [seed + 0.5, 2.0]);
                }
                let [what, shade, tone, turn] = [pick.next(), pick.next(), pick.next(), pick.next()];
                if k == 0 || k + 1 == bays {
                    continue;
                }
                if what < 0.16 {
                    mesh.drum(frame.at(b(x(0.5), y + 0.68, 0.72)), frame.at(b(x(0.5), y + 0.72, 0.72)), 0.36, 12, m::WHITE);
                    mesh.rod(frame.at(b(x(0.5), y, 0.72)), frame.at(b(x(0.5), y + 0.68, 0.72)), 0.03, 6, m::DARK);
                    for side in [-0.72, 0.72] {
                        mesh.block(frame, b(x(0.5) + side - 0.22, y + 0.40, 0.48), b(x(0.5) + side + 0.22, y + 0.45, 0.92), m::DARK);
                        mesh.block(frame, b(x(0.5) + side * 1.28 - 0.02, y, 0.48), b(x(0.5) + side * 1.28 + 0.02, y + 0.88, 0.92), m::DARK);
                    }
                } else if what < 0.40 {
                    let first = mesh.vertices.len();
                    mesh.blob(frame, b(x(0.18), y + 0.72, 0.9), b(0.30, 0.46, 0.26), 5, 8, Vec2::new(tone, 7.0), m::STUCCO);
                    mesh.vertices[first..].iter_mut().for_each(|v| v.uv = [seed + 0.5, 7.0]);
                    mesh.drum(frame.at(b(x(0.18), y, 0.9)), frame.at(b(x(0.18), y + 0.38, 0.9)), 0.19, 10, m::TILES);
                } else if what < 0.62 && floor < 9 {
                    for i in 0..1 + (shade * 2.6) as usize {
                        let at = b(x(0.28 + 0.24 * i as f32), y, 0.92 - 0.1 * i as f32);
                        let looking = Frame { origin: frame.origin, right: -frame.back, back: frame.right };
                        let spot = Frame { origin: frame.at(at), ..looking };
                        person(mesh, turned(spot, Vec3::ZERO, (turn - 0.5) * 1.4), Vec2::new((tone + i as f32 * 0.37).fract(), shade), turn);
                    }
                }
                if shade > 0.78 {
                    let dye = (seed % 4.0) * 8.0 + 32.0 * (seed % 2.0);
                    let c = |t: f32, y: f32, z: f32| frame.at(b(x(t), y, z));
                    let drop = 0.35 + tone * 0.75;
                    let uv = [Vec2::new(dye, 0.0), Vec2::new(dye + 3.0, 0.0), Vec2::new(dye + 3.0, 1.0), Vec2::new(dye, 1.0)];
                    mesh.quad([c(0.98, y + 2.80 - drop, 1.30), c(0.02, y + 2.80 - drop, 1.30), c(0.02, y + 2.82, 0.06), c(0.98, y + 2.82, 0.06)], uv, m::AWNING);
                }
            }
        }
    }

    fn undercroft(&mut self, block: &Block, uv: Vec2) {
        let (low, high) = block.ring.iter().fold((Vec2::MAX, Vec2::MIN), |(low, high), p| (low.min(*p), high.max(*p)));
        let step = 6.0;
        let size = ((high - low) / step).ceil();
        for z in 0..size.y as usize {
            for x in 0..size.x as usize {
                let corner = low + Vec2::new(x as f32, z as f32) * step;
                let corners = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y].map(|k| corner + k * step);
                let floors = corners.map(|p| if block.holds(p) { self.covered_floor(p) } else { None });
                let [Some(a), Some(b), Some(c), Some(d)] = floors else { continue };
                self.mesh(block.centre).quad([up(corners[0], a), up(corners[1], b), up(corners[2], c), up(corners[3], d)], [uv; 4], m::STUCCO);
                let p = corner + step * 0.5;
                if x % 2 == 0 && z % 2 == 0 && self.away(p) > 12.5 {
                    self.mesh(block.centre).rod(up(p, -2.0), up(p, a), 0.45, 10, m::CONCRETE);
                }
            }
        }
    }

    fn ledge(&mut self, ring: &[Vec2], centre: Vec2, y: f32, high: f32, out: f32, uv: Vec2) {
        let wide = grown(ring, out);
        for i in 0..ring.len() {
            let k = (i + 1) % ring.len();
            let mesh = self.mesh(centre);
            mesh.quad([up(wide[k], y), up(wide[i], y), up(wide[i], y + high), up(wide[k], y + high)], [uv; 4], m::STUCCO);
            mesh.quad([up(wide[k], y + high), up(wide[i], y + high), up(ring[i], y + high), up(ring[k], y + high)], [uv; 4], m::STUCCO);
            mesh.quad([up(ring[k], y - 0.12), up(ring[i], y - 0.12), up(wide[i], y), up(wide[k], y)], [uv; 4], m::STUCCO);
        }
    }

    fn hip_roof(&mut self, ring: &[Vec2], top: f32) {
        let wide = grown(ring, 0.45);
        let (first, second) = (wide[0].distance(wide[1]), wide[1].distance(wide[2]));
        let order = if first >= second { [0, 1, 2, 3] } else { [1, 2, 3, 0] };
        let c = order.map(|i| wide[i]);
        let (left, right) = ((c[3] + c[0]) * 0.5, (c[1] + c[2]) * 0.5);
        let (long, short) = (left.distance(right), first.min(second));
        let inset = (short * 0.5 / long).min(0.42);
        let ridge = [left.lerp(right, inset), left.lerp(right, 1.0 - inset)].map(|p| up(p, top + short * 0.5 * 0.42));
        let e = c.map(|p| up(p, top - 0.1));
        let mesh = self.mesh(c[0]);
        let slope = short * 0.55;
        let uv = |a: f32, b: f32, c: f32, d: f32| [Vec2::new(a, 0.0), Vec2::new(b, 0.0), Vec2::new(c, slope), Vec2::new(d, slope)];
        mesh.quad([e[1], e[0], ridge[0], ridge[1]], uv(long, 0.0, long * inset, long * (1.0 - inset)), m::TILES);
        mesh.quad([e[3], e[2], ridge[1], ridge[0]], uv(0.0, long, long * (1.0 - inset), long * inset), m::TILES);
        mesh.quad([e[0], e[3], ridge[0], ridge[0]], uv(0.0, short, short * 0.5, short * 0.5), m::TILES);
        mesh.quad([e[2], e[1], ridge[1], ridge[1]], uv(0.0, short, short * 0.5, short * 0.5), m::TILES);
        mesh.quad([e[0], e[1], e[2], e[3]], [Vec2::new(1.5, 2.0); 4], m::STUCCO);
    }

    #[allow(clippy::too_many_arguments)]
    fn balcony(&mut self, a: Vec2, e: Vec2, out: Vec2, span: [f32; 2], y: f32, depth: f32, style: usize, uv: Vec2) {
        let at = |t: f32, d: f32, y: f32| up(a + e * t + out * d, y);
        let [t0, t1] = span;
        let mesh = self.mesh(a);
        let (low, high) = (y - 0.16, y + 0.02);
        for corners in [
            [at(t1, depth, low), at(t0, depth, low), at(t0, depth, high), at(t1, depth, high)],
            [at(t1, depth, high), at(t0, depth, high), at(t0, 0.0, high), at(t1, 0.0, high)],
            [at(t0, depth, low), at(t1, depth, low), at(t1, 0.0, low), at(t0, 0.0, low)],
            [at(t0, depth, low), at(t0, 0.0, low), at(t0, 0.0, high), at(t0, depth, high)],
            [at(t1, 0.0, low), at(t1, depth, low), at(t1, depth, high), at(t1, 0.0, high)],
        ] {
            mesh.quad(corners, [uv; 4], m::STUCCO);
        }
        let kind = style as f32 * 4.0;
        let inset = depth - 0.05;
        for (from, to, wide) in [((t1, inset), (t0, inset), t1 - t0), ((t0, inset), (t0, 0.0), inset), ((t1, 0.0), (t1, inset), inset)] {
            let point = |p: (f32, f32), y: f32| at(p.0, p.1, y);
            mesh.quad(
                [point(from, high), point(to, high), point(to, high + 1.0), point(from, high + 1.0)],
                [Vec2::new(0.0, kind), Vec2::new(wide, kind), Vec2::new(wide, kind + 1.0), Vec2::new(0.0, kind + 1.0)],
                m::RAIL,
            );
        }
    }

    fn walls(&mut self) {
        let (track, city) = (self.track, self.city);
        for quay in &city.quays {
            let line = pieces(quay, 5.0);
            let mut u = 0.0;
            for pair in line.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let inland = landward(city, a, b);
                let (ya, yb) = (quay_height(track, a), quay_height(track, b));
                let length = a.distance(b);
                let uv = |v0: f32, v1: f32| [Vec2::new(u, v0), Vec2::new(u + length, v0), Vec2::new(u + length, v1), Vec2::new(u, v1)];
                let mesh = self.mesh(a);
                mesh.quad([up(a, -3.0), up(b, -3.0), up(b, yb), up(a, ya)], uv(-3.0, ya), m::QUAY);
                let step = |p: Vec2, d: f32, y: f32| up(p + inland * d, y);
                let (ta, tb) = (ya + 0.16, yb + 0.16);
                mesh.quad([step(a, -0.08, ya - 0.2), step(b, -0.08, yb - 0.2), step(b, -0.08, tb), step(a, -0.08, ta)], uv(20.0, 20.36), m::QUAY);
                mesh.quad([step(a, -0.08, ta), step(b, -0.08, tb), step(b, 0.55, tb), step(a, 0.55, ta)], uv(20.4, 21.0), m::QUAY);
                mesh.quad([step(a, 0.55, ta), step(b, 0.55, tb), step(b, 0.55, yb), step(a, 0.55, ya)], uv(20.0, 20.16), m::QUAY);
                u += length;
            }
        }
    }

    fn terraces(&mut self) {
        let track = self.track;
        let rows = track.samples.len();
        for (side, sign) in [(0, -1.0), (1, 1.0)] {
            let edge = |i: usize| {
                let sample = &track.samples[i % rows];
                let d = sign * sample.reach[side];
                let beyond = sample.pos + sample.right * (d + sign * 0.4);
                let foot = track.terrain_height(beyond.x, beyond.z).0;
                ((sample.pos + sample.right * (d + sign * 0.14)).with_y(track.beside(i % rows, d)), foot, sample.right * sign)
            };
            let edges: Vec<_> = (0..=rows).map(edge).collect();
            for (i, pair) in edges.windows(2).enumerate() {
                let [(a, foot_a, out_a), (b, foot_b, out_b)] = [pair[0], pair[1]];
                if (a.y - foot_a).max(b.y - foot_b) < 0.5 || a.distance(b) < 0.02 {
                    continue;
                }
                let (a, b, out_a, out_b) = if side == 1 { (a, b, out_a, out_b) } else { (b, a, out_b, out_a) };
                let foot = foot_a.min(foot_b) - 0.8;
                let u = i as f32 * track.step;
                let long = a.distance(b);
                let mesh = self.mesh(flat(a));
                let high = Vec3::Y * 0.3;
                let low = |p: Vec3| p.with_y(foot.min(p.y));
                mesh.quad([low(b), low(a), a + high, b + high], [Vec2::new(u + long, foot), Vec2::new(u, foot), Vec2::new(u, a.y), Vec2::new(u + long, b.y)], m::QUAY);
                let cap = [b + high + out_b * 0.08, a + high + out_a * 0.08, a + high - out_a * 0.35, b + high - out_b * 0.35];
                let uv = [Vec2::new(u + long, 20.0), Vec2::new(u, 20.0), Vec2::new(u, 20.4), Vec2::new(u + long, 20.4)];
                mesh.quad(cap, uv, m::QUAY);
                mesh.quad([cap[3], cap[2], cap[2] - high * 1.2, cap[3] - high * 1.2], uv, m::QUAY);
            }
        }
    }

    fn piers(&mut self) {
        let city = self.city;
        for pier in &city.piers {
            let closed = pier.len() > 3 && pier[0].distance(pier[pier.len() - 1]) < 0.1;
            if closed {
                let ring = &pier[..pier.len() - 1];
                for t in triangulate(ring) {
                    let t = if area(ring) > 0.0 { [t[0], t[2], t[1]] } else { t };
                    let c = t.map(|i| up(ring[i], PIER_TOP));
                    let uv = t.map(|i| ring[i]);
                    self.mesh(ring[0]).quad([c[0], c[1], c[2], c[2]], [uv[0], uv[1], uv[2], uv[2]], m::QUAY);
                }
                for pair in pier.windows(2) {
                    let long = pair[0].distance(pair[1]);
                    self.mesh(ring[0]).quad([up(pair[0], 0.3), up(pair[1], 0.3), up(pair[1], PIER_TOP), up(pair[0], PIER_TOP)], [Vec2::new(0.0, 20.0), Vec2::new(long, 20.0), Vec2::new(long, 20.5), Vec2::new(0.0, 20.5)], m::QUAY);
                }
                continue;
            }
            for pair in pieces(pier, 12.0).windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let ahead = (b - a).normalize_or(Vec2::X);
                let frame = Frame { origin: up(a, 0.0), right: up(ahead, 0.0), back: up(ahead.perp(), 0.0) };
                let mesh = self.mesh(a);
                mesh.block(frame, Vec3::new(0.0, 0.35, -PIER_HALF), Vec3::new(a.distance(b), PIER_TOP, PIER_HALF), m::QUAY);
                for z in [-1.32, 1.32] {
                    mesh.rod(frame.at(Vec3::new(0.4, -2.0, z)), frame.at(Vec3::new(0.4, 2.2, z)), 0.12, 8, m::WHITE);
                }
            }
        }
    }

    fn harbour(&mut self) -> Vec<Berth> {
        let city = self.city;
        let mut berths: Vec<Berth> = Vec::new();
        let mut lines: Vec<(&Vec<Vec2>, bool)> = city.piers.iter().filter(|p| p.len() < 4 || p[0].distance(p[p.len() - 1]) > 0.1).map(|p| (p, true)).collect();
        if city.flag == Flag::Monaco {
            lines.extend(city.quays.iter().map(|q| (q, false)));
        }
        for (line, pier) in lines {
            let points = pieces(line, 1.0);
            for side in if pier { vec![-1.0, 1.0] } else { vec![0.0] } {
                let mut skip = 2.0;
                for pair in points.windows(2) {
                    skip -= pair[0].distance(pair[1]);
                    if skip > 0.0 {
                        continue;
                    }
                    let ahead = if pier { (pair[1] - pair[0]).normalize_or(Vec2::X).perp() * side } else { -landward(city, pair[0], pair[1]) };
                    let wanted = if pier { self.random.range(11.0, 27.0) } else { self.random.range(20.0, 56.0) };
                    let found = [1.0, 0.62, 0.40].into_iter().map(|share| wanted * share).filter(|length| *length > 7.0).find_map(|length| {
                        let beam = 1.6 + length * 0.165;
                        let start = if pier { PIER_HALF + 0.9 } else { 1.6 };
                        let berth = Berth { centre: pair[0] + ahead * (start + length * 0.5), ahead, length, beam };
                        let hull: Vec<Vec2> = (0..=8).flat_map(|k| [-0.5, 0.0, 0.5].map(|x| (k, x))).map(|(k, x)| berth.centre + ahead * length * (k as f32 / 8.0 - 0.5) + ahead.perp() * beam * x).collect();
                        let afloat = hull.iter().all(|p| city.sea(p.x, p.y) > 0.7);
                        let free = berths.iter().all(|other| other.centre.distance(berth.centre) > (other.length + length) * 0.6 || !other.touches(&Berth { beam: beam + 0.8, ..berth }));
                        let open = city.piers.iter().all(|p| p.windows(2).all(|s| hull.iter().all(|h| segment_distance(s[0], s[1], *h) > PIER_HALF + 0.3)));
                        (afloat && free && open).then_some(berth)
                    });
                    if let Some(berth) = found {
                        skip = berth.beam + self.random.range(0.9, 2.4) + if self.random.next() < 0.14 { 9.0 } else { 0.0 };
                        berths.push(berth);
                    }
                }
            }
        }
        for berth in &berths {
            self.boat(berth);
        }
        berths
    }

    fn boat(&mut self, berth: &Berth) {
        let (length, half) = (berth.length, berth.beam * 0.5);
        let tone = self.random.next();
        let cabins = self.random.next();
        let guests: Vec<[f32; 4]> = (0..(length / 4.5) as usize).map(|_| [self.random.next(), self.random.next(), self.random.next(), self.random.next()]).collect();
        let frame = Frame { origin: up(berth.centre - berth.ahead * length * 0.5, 0.0), right: up(berth.ahead.perp(), 0.0), back: up(berth.ahead, 0.0) };
        let p = |x: f32, y: f32, z: f32| frame.at(Vec3::new(x, y, z));
        let stations = 12;
        let side = length * 0.055 + 0.55;
        let shape = |k: usize| {
            let t = k as f32 / stations as f32;
            let wide = half * (0.90 + 0.10 * smoothstep(0.0, 0.3, t)) * (1.0 - ((t - 0.42).max(0.0) / 0.58).powf(2.3)).max(0.02);
            (t * length, wide, side * (0.86 + 0.42 * t * t))
        };
        let uv = |kind: f32| [Vec2::new(tone, kind); 4];
        let mesh = self.fine(berth.centre);
        for k in 5..stations {
            let ((z0, w0, h0), (z1, w1, h1)) = (shape(k), shape(k + 1));
            for s in [-0.93, 0.93] {
                for y in [0.55, 0.95] {
                    mesh.rod(p(s * w0, h0 + y, z0), p(s * w1, h1 + y, z1), 0.018, 5, m::STEEL);
                }
                mesh.rod(p(s * w0, h0, z0), p(s * w0, h0 + 0.95, z0), 0.02, 5, m::STEEL);
            }
        }
        let mesh = self.mesh(berth.centre);
        for k in 0..stations {
            let ((z0, w0, h0), (z1, w1, h1)) = (shape(k), shape(k + 1));
            for s in [-1.0, 1.0] {
                let rake = |z: f32, w: f32| (z - (1.0 - w / half).max(0.0).powi(2) * length * 0.07).max(0.0);
                let corners = [p(s * w0 * 0.80, -0.5, rake(z0, w0)), p(s * w1 * 0.80, -0.5, rake(z1, w1)), p(s * w1, h1, z1), p(s * w0, h0, z0)];
                mesh.quad(corners, [Vec2::new(tone, 0.0), Vec2::new(tone, 0.0), Vec2::new(tone, 0.5), Vec2::new(tone, 0.5)], m::HULL);
                mesh.quad([p(s * w0, h0, z0), p(s * w1, h1, z1), p(s * w1 * 0.96, h1 + 0.28, z1), p(s * w0 * 0.96, h0 + 0.28, z0)], uv(1.0), m::HULL);
                if length > 16.0 && (2..8).contains(&k) {
                    let (y0, y1) = (h0 * 0.52, h0 * 0.72);
                    let out = 0.80 + 0.20 * 0.72 + 0.012;
                    mesh.quad([p(s * w0 * out, y0, z0 + length * 0.015), p(s * w1 * out, y0, z1 - length * 0.015), p(s * w1 * (out + 0.02), y1, z1 - length * 0.015), p(s * w0 * (out + 0.02), y1, z0 + length * 0.015)], uv(3.0), m::HULL);
                }
            }
            mesh.quad([p(-w0, h0, z0), p(w0, h0, z0), p(w1, h1, z1), p(-w1, h1, z1)], [Vec2::new(-w0, 2.0 + z0), Vec2::new(w0, 2.0 + z0), Vec2::new(w1, 2.0 + z1), Vec2::new(-w1, 2.0 + z1)].map(|t| Vec2::new(t.x, 100.0 + t.y)), m::HULL);
        }
        let (_, w, h) = shape(0);
        mesh.quad([p(-w * 0.8, -0.5, 0.0), p(w * 0.8, -0.5, 0.0), p(w, h, 0.0), p(-w, h, 0.0)], uv(0.3), m::HULL);
        let tiers = ((length - 6.0) / 11.0).round().clamp(1.0, 4.0) as usize;
        let mut y = side * 0.9;
        for tier in 0..tiers {
            let share = tier as f32 / tiers as f32;
            let tall = if length > 20.0 { 2.35 } else { 1.55 };
            let (z0, z1) = (length * (0.17 + 0.09 * tier as f32), length * (0.70 - 0.10 * tier as f32 - 0.03 * cabins));
            let wide = half * (0.80 - 0.13 * share - 0.05 * tier as f32);
            let slope = tall * 0.85;
            let shell = |low: f32, high: f32, out: f32| {
                let front = |y: f32| z1 - slope * (y - low.min(y)) / tall - slope * (low / tall) + slope * 0.0;
                [
                    p(-wide - out, y + low, z0 - out), p(wide + out, y + low, z0 - out), p(wide + out, y + high, z0 - out), p(-wide - out, y + high, z0 - out),
                    p(-wide * 0.9 - out, y + low, front(low) + out), p(wide * 0.9 + out, y + low, front(low) + out), p(wide * 0.86 + out, y + high, front(high) + out), p(-wide * 0.86 - out, y + high, front(high) + out),
                ]
            };
            let first = mesh.vertices.len();
            mesh.solid(shell(0.0, tall, 0.0), m::HULL);
            mesh.vertices[first..].iter_mut().for_each(|v| v.uv = [tone, 1.0]);
            let first = mesh.vertices.len();
            mesh.solid(shell(tall * 0.40, tall * 0.80, 0.03), m::HULL);
            mesh.vertices[first..].iter_mut().for_each(|v| v.uv = [tone, 3.0]);
            let first = mesh.vertices.len();
            mesh.block(frame, Vec3::new(-wide - 0.35, y + tall, z0 - length * 0.07), Vec3::new(wide + 0.35, y + tall + 0.16, z1 - slope * 0.75), m::HULL);
            mesh.vertices[first..].iter_mut().for_each(|v| v.uv = [tone, 1.0]);
            let aft = z0 - length * 0.07;
            if tier + 1 < tiers {
                let rail = |a: Vec3, b: Vec3, long: f32, mesh: &mut Mesh| {
                    mesh.quad([a, b, b + Vec3::Y, a + Vec3::Y], [Vec2::new(0.0, 4.0), Vec2::new(long, 4.0), Vec2::new(long, 5.0), Vec2::new(0.0, 5.0)], m::RAIL);
                };
                let (x, up) = (wide + 0.28, y + tall + 0.16);
                rail(p(x, up, aft + 0.05), p(-x, up, aft + 0.05), x * 2.0, mesh);
                rail(p(-x, up, aft + 0.05), p(-x, up, z0 + length * 0.09), length * 0.16, mesh);
                rail(p(x, up, z0 + length * 0.09), p(x, up, aft + 0.05), length * 0.16, mesh);
            }
            for x in [-wide, wide] {
                mesh.rod(p(x, y, z0 - length * 0.06), p(x, y + tall, z0 - length * 0.06), 0.05, 6, m::WHITE);
            }
            y += tall + 0.16;
        }
        if tiers > 1 {
            let floor = side * 0.9 + if length > 20.0 { 2.35 } else { 1.55 } + 0.16;
            let crowd = self.fine(berth.centre);
            for [x, z, tone, shade] in guests {
                let at = p((x - 0.5) * half * 1.2, floor, length * (0.115 + 0.13 * z));
                let spot = Frame { origin: at, ..frame };
                person(crowd, turned(spot, Vec3::ZERO, tone * 6.28), Vec2::new((tone * 5.3).fract(), shade), x);
            }
        }
        let mesh = self.mesh(berth.centre);
        let z = length * 0.34;
        for x in [-0.5, 0.5] {
            mesh.rod(p(x * half * 0.7, y, z), p(x * half * 0.4, y + 1.5, z - 0.5), 0.07, 6, m::WHITE);
        }
        mesh.rod(p(-half * 0.25, y + 1.5, z - 0.5), p(half * 0.25, y + 1.5, z - 0.5), 0.09, 6, m::WHITE);
        mesh.rod(p(0.0, y + 1.4, z - 0.5), p(0.0, y + 3.6 + length * 0.04, z - 0.7), 0.03, 5, m::WHITE);
        if length > 24.0 {
            mesh.blob(frame, Vec3::new(0.0, y + 1.9, z - 0.5), Vec3::new(0.45, 0.45, 0.45), 6, 10, Vec2::new(tone, 1.0), m::HULL);
        }
    }

    pub(crate) fn in_pits(&self, p: Vec2) -> bool {
        self.track.samples.iter().filter(|s| s.pit > 0.02).any(|s| {
            let away = p - flat(s.pos);
            let d = away.dot(flat(s.right));
            (d > 0.0) as usize == self.track.pit_side && d.abs() < self.track.pit_wall + 33.0 && away.dot(flat(s.tangent)).abs() < self.track.step * 2.0
        })
    }

    pub(crate) fn free(&self, p: Vec2, room: f32) -> bool {
        let located = self.track.locate(p.x, p.y, None);
        let sample = self.track.interpolated(located.index, located.blend);
        let side = (located.d > 0.0) as usize;
        let away = flat(sample.pos).distance(p);
        let pit = self.track.pit_share(&sample, side) > 0.02 && away < 46.0;
        !pit && !self.in_pits(p) && !self.track.in_tunnel(located.s, 8.0) && away > sample.barrier[side] + room && !crate::props::in_front_of_stand(self.track, located.s, side) && self.city.sea(p.x, p.y) < -room - 0.4 && self.city.clear(p, room)
    }

    fn avenue(&self) -> Vec<Vec2> {
        let track = self.track;
        let mut places: Vec<Vec2> = Vec::new();
        for i in 0..(track.length / AVENUE_GAP) as usize {
            for (side, sign) in [(0, -1.0), (1, 1.0)] {
                let sample = track.at((i as f32 + side as f32 * 0.5) * AVENUE_GAP);
                let p = flat(sample.pos + sample.right * sign * (sample.barrier[side] + 4.2));
                if self.free(p, 2.2) && self.city.trees.iter().all(|(other, _)| other.distance(p) > 11.0) && places.iter().all(|other| other.distance(p) > 11.0) {
                    places.push(p);
                }
            }
        }
        places
    }

    fn palms(&mut self) {
        let (track, city) = (self.track, self.city);
        if city.avenue != Avenue::Palm {
            for (p, _) in city.trees.iter().filter(|(p, palm)| *palm && self.free(*p, 1.0)).collect::<Vec<_>>() {
                self.palm(*p, track.terrain_height(p.x, p.y).0);
                self.taken.push((*p, 0.6));
            }
            return;
        }
        let mut places: Vec<Vec2> = city.trees.iter().filter(|(p, palm)| *palm && self.free(*p, 1.0)).map(|(p, _)| *p).collect();
        let steps = (track.length / 13.0) as usize;
        for i in 0..steps {
            let sample = track.at(i as f32 * 13.0);
            for (side, sign) in [(0, -1.0), (1, 1.0)] {
                let p = flat(sample.pos + sample.right * sign * (sample.barrier[side] + 2.6));
                if self.free(p, 1.5) && places.iter().all(|other| other.distance(p) > 7.0) {
                    places.push(p);
                }
            }
        }
        for park in &city.parks {
            let (low, high) = park.iter().fold((Vec2::MAX, Vec2::MIN), |(low, high), p| (low.min(*p), high.max(*p)));
            for _ in 0..((high - low).element_product() / 420.0).min(40.0) as usize {
                let p = Vec2::new(self.random.range(low.x, high.x), self.random.range(low.y, high.y));
                if crate::city::inside(park, p) && self.away(p) < 160.0 && self.free(p, 1.5) && places.iter().all(|other| other.distance(p) > 6.0) {
                    places.push(p);
                }
            }
        }
        for p in places {
            let height = track.terrain_height(p.x, p.y).0;
            self.palm(p, height);
            self.taken.push((p, 0.6));
        }
    }

    fn palm(&mut self, foot: Vec2, ground: f32) {
        let mut random = std::mem::replace(&mut self.random, Random::new(1));
        palm(self.mesh(foot), &mut random, foot, ground);
        self.random = random;
    }

    fn tunnel(&mut self) -> Vec<Lamp> {
        let track = self.track;
        let Some(tunnel) = track.surroundings.tunnel else { return Vec::new() };
        let count = ((tunnel.to_m - tunnel.from_m) / 3.0).round() as usize;
        let gap = (tunnel.to_m - tunnel.from_m) / count as f32;
        let seaward = track.seaward;
        let place = |s: f32, side: f32, extra: f32, y: f32| {
            let sample = track.at(s);
            let wall = sample.barrier[(side > 0.0) as usize] + extra;
            let p = sample.pos + sample.right * side * wall;
            p.with_y(sample.pos.y + y)
        };
        let mut lamps = Vec::new();
        for i in 0..count {
            let s = tunnel.from_m + i as f32 * gap;
            let e = s + gap;
            let mesh = self.mesh(flat(track.at(s).pos));
            let uv = |v0: f32, v1: f32| [Vec2::new(s, v0), Vec2::new(e, v0), Vec2::new(e, v1), Vec2::new(s, v1)];
            mesh.quad([place(s, -1.0, 1.1, TUNNEL_HEIGHT), place(e, -1.0, 1.1, TUNNEL_HEIGHT), place(e, 1.0, 1.1, TUNNEL_HEIGHT), place(s, 1.0, 1.1, TUNNEL_HEIGHT)], uv(20.0, 36.0), m::TUNNEL);
            let lid = TUNNEL_HEIGHT + TUNNEL_LID;
            mesh.quad([place(s, 1.0, 1.1, lid), place(e, 1.0, 1.1, lid), place(e, -1.0, 1.1, lid), place(s, -1.0, 1.1, lid)], uv(0.0, 16.0), m::PAVING);
            for (side, sign) in [(0, -1.0), (1, 1.0)] {
                mesh.quad([place(s, sign, 1.1, TUNNEL_HEIGHT), place(e, sign, 1.1, TUNNEL_HEIGHT), place(e, sign, 1.1, lid), place(s, sign, 1.1, lid)], uv(0.0, TUNNEL_LID), m::CONCRETE);
                if side != seaward {
                    mesh.quad([place(s, sign, 0.75, -0.4), place(e, sign, 0.75, -0.4), place(e, sign, 0.75, TUNNEL_HEIGHT), place(s, sign, 0.75, TUNNEL_HEIGHT)], uv(0.0, 6.0), m::TUNNEL);
                    continue;
                }
                mesh.quad([place(s, sign, 0.75, 4.7), place(e, sign, 0.75, 4.7), place(e, sign, 0.75, TUNNEL_HEIGHT), place(s, sign, 0.75, TUNNEL_HEIGHT)], uv(5.1, 6.0), m::TUNNEL);
                if i % 2 == 0 {
                    let sample = track.at(s);
                    let frame = Frame { origin: place(s, sign, 0.8, 0.0), right: sample.right * sign, back: -sample.tangent };
                    mesh.block(frame, Vec3::new(-0.05, -4.0, -0.4), Vec3::new(0.75, TUNNEL_HEIGHT - 0.01, 0.4), m::TUNNEL);
                }
            }
            for x in [-2.7, 2.7] {
                let sample = track.at(s + gap * 0.5);
                let frame = Frame { origin: sample.pos + sample.right * x, right: sample.right, back: -sample.tangent };
                mesh.block(frame, Vec3::new(-0.22, TUNNEL_HEIGHT - 0.16, -1.1), Vec3::new(0.22, TUNNEL_HEIGHT - 0.04, 1.1), m::TUBE);
            }
            if i % 4 == 2 {
                let sample = track.at(s);
                let head = sample.pos + Vec3::Y * (TUNNEL_HEIGHT - 0.25);
                lamps.push(Lamp::new(head, sample.pos, 24.0, Vec3::new(1.0, 0.96, 0.90), 4.2).always());
            }
        }
        for (s, ahead) in [(tunnel.from_m, -1.0), (tunnel.to_m, 1.0)] {
            let sample = track.at(s);
            let frame = Frame { origin: sample.pos, right: sample.right, back: sample.tangent * ahead };
            let (left, right) = (-sample.barrier[0] - 1.6, sample.barrier[1] + 1.6);
            self.mesh(flat(sample.pos)).block(frame, Vec3::new(left, TUNNEL_HEIGHT - 0.35, 0.02), Vec3::new(right, TUNNEL_HEIGHT + 1.7, 0.6), m::CONCRETE);
        }
        lamps
    }
}

pub fn trees(track: &Track, city: &City) -> Vec<PlantPatch> {
    let mut random = Random::new(3);
    let probe = Builder { track, city, cells: BTreeMap::new(), random: Random::new(1), taken: Vec::new(), fronts: Vec::new() };
    let young = if city.flag == Flag::Monaco { 1.0 } else { 0.62 };
    let mut plants = Vec::new();
    let mut plant = |p: Vec2, share: f32, random: &mut Random| {
        let pine = random.next() < 0.35;
        let (kind, size) = if pine { ((random.next() * 3.0).floor(), random.range(0.5, 0.85)) } else { (3.0 + (random.next() * 3.0).floor(), random.range(0.6, 1.2) * share) };
        plants.push(planted([p.x, track.terrain_height(p.x, p.y).0 - 0.1, p.y], kind, size, random));
    };
    for (p, _) in city.trees.iter().filter(|(p, palm)| !palm && probe.free(*p, 2.2)) {
        plant(*p, young, &mut random);
    }
    if city.avenue == Avenue::Tree {
        for p in probe.avenue() {
            plant(p, young, &mut random);
        }
    }
    for park in &city.parks {
        let (low, high) = park.iter().fold((Vec2::MAX, Vec2::MIN), |(low, high), p| (low.min(*p), high.max(*p)));
        for _ in 0..((high - low).element_product() / 75.0).min(900.0) as usize {
            let p = Vec2::new(random.range(low.x, high.x), random.range(low.y, high.y));
            if crate::city::inside(park, p) && probe.free(p, 2.4) {
                plant(p, young, &mut random);
            }
        }
    }
    patches(plants, 160.0, 14.0)
}

pub(crate) fn palm(mesh: &mut Mesh, random: &mut Random, foot: Vec2, ground: f32) {
    let tall = random.range(6.0, 11.5);
    let lean = Vec2::from_angle(random.next() * std::f32::consts::TAU) * random.range(0.0, 0.7);
    let turns: Vec<[f32; 3]> = (0..34).map(|_| [random.next(), random.next(), random.next()]).collect();
    let trunk = |t: f32| up(foot + lean * t * t, ground - 0.3 + (tall + 0.3) * t);
    for k in 0..4 {
        let first = mesh.vertices.len();
        mesh.rod(trunk(k as f32 / 4.0), trunk((k + 1) as f32 / 4.0), 0.27 - 0.022 * k as f32, 9, m::FROND);
        mesh.vertices[first..].iter_mut().for_each(|v| v.uv[1] += 10.0 + k as f32 * tall / 4.0);
    }
    let head = trunk(1.0);
    for (i, [a, b, c]) in turns.iter().enumerate() {
        let angle = i as f32 * 2.39996 + a * 0.5;
        let lift = mix(1.15, -0.55, i as f32 / 33.0) + b * 0.2;
        let long = mix(2.3, 3.3, *c);
        let ahead = Vec3::new(angle.cos(), 0.0, angle.sin());
        let across = Vec3::new(-angle.sin(), 0.0, angle.cos());
        let point = |t: f32| head + ahead * long * t * (lift.cos() * 0.35 + 0.65) + Vec3::Y * (lift.sin() * long * t * 0.9 - 1.35 * t * t * long * 0.42);
        for k in 0..5 {
            let (t0, t1) = (k as f32 / 5.0, (k + 1) as f32 / 5.0);
            let wide = |t: f32| 0.42 * (t * 3.14 * 0.86 + 0.32).sin().max(0.05);
            for s in [-1.0, 1.0] {
                let edge = |t: f32| point(t) + across * s * wide(t) - Vec3::Y * wide(t) * 0.45;
                mesh.quad([point(t0), point(t1), edge(t1), edge(t0)], [Vec2::new(t0, 0.0), Vec2::new(t1, 0.0), Vec2::new(t1, 1.0), Vec2::new(t0, 1.0)], m::FROND);
            }
        }
    }
}
