use crate::marks::Marks;
use crate::mesh::{material as m, Bounds, Frame, GroundVertex, Mesh};
use crate::track::{mix, smoothstep, value_noise, Sample, Track, KERB_WIDTH, PIT_WALL};
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

const CHUNK_ROWS: usize = 50;
pub const BOARD_COUNT: u32 = 10;

pub struct Chunk<V> {
    pub vertices: Vec<V>,
    pub indices: Vec<u32>,
    pub bounds: Bounds,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Plant {
    pub pos: [f32; 3],
    pub size: f32,
    pub kind: f32,
    pub turn: f32,
    pub tint: f32,
    pub spare: f32,
}

pub struct PlantPatch {
    pub plants: Vec<Plant>,
    pub bounds: Bounds,
}

pub struct World {
    pub marks: Marks,
    pub ground: Vec<Chunk<GroundVertex>>,
    pub props: Vec<Chunk<crate::mesh::Vertex>>,
    pub trees: Vec<PlantPatch>,
    pub grass: Vec<PlantPatch>,
}

pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Random {
        Random(seed)
    }

    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}

impl World {
    pub fn build(track: &Track) -> World {
        let mut ground = road_strip(track);
        ground.extend(terrain(track));
        World {
            marks: Marks::build(track),
            ground,
            props: props(track),
            trees: trees(track),
            grass: grass(track),
        }
    }
}

fn lateral_stations(half: f32) -> Vec<f32> {
    let kerb = half + KERB_WIDTH;
    let outer = [
        half, half + 0.15, half + 0.35, half + 0.6, half + 0.85, half + 1.1, kerb, kerb + 0.2, kerb + 0.5, 10.4, 11.6,
        13.2, 15.0, 17.5, 20.5, 24.0, 28.0, 33.0, 38.0, 42.0,
    ];
    let mut stations: Vec<f32> = outer.iter().rev().map(|d| -d).collect();
    stations.extend((1..12).map(|i| mix(-half, half, i as f32 / 12.0)));
    stations.extend(outer);
    stations
}

fn road_strip(track: &Track) -> Vec<Chunk<GroundVertex>> {
    let stations = lateral_stations(track.half_width);
    let columns = stations.len();
    let rows = track.samples.len();
    let row = |i: usize| -> Vec<Vec3> {
        let sample = &track.samples[i % rows];
        stations
            .iter()
            .map(|&d| {
                let (height, _) = track.profile(sample, d);
                let sink = if d.abs() > 41.0 { 1.0 } else { -0.02 };
                let p = sample.pos + sample.right * d;
                Vec3::new(p.x, height - sink, p.z)
            })
            .collect()
    };
    let positions: Vec<Vec<Vec3>> = (0..rows).map(row).collect();
    let mut chunks = Vec::new();
    for start in (0..rows).step_by(CHUNK_ROWS) {
        let end = (start + CHUNK_ROWS).min(rows);
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for i in start..=end {
            let sample = &track.samples[i % rows];
            let ahead = &positions[(i + 1) % rows];
            let behind = &positions[(i + rows - 1) % rows];
            let here = &positions[i % rows];
            for (c, &d) in stations.iter().enumerate() {
                let side = (d > 0.0) as usize;
                let along = ahead[c] - behind[c];
                let across = here[(c + 1).min(columns - 1)] - here[c.saturating_sub(1)];
                let normal = across.cross(along).normalize();
                vertices.push(GroundVertex {
                    pos: here[c].into(),
                    normal: normal.into(),
                    path: [d, i as f32 * track.step, sample.line, sample.braking],
                    edge: [
                        sample.kerb[side],
                        sample.runoff[side],
                        sample.barrier[side],
                        track.pit_share(sample, side),
                    ],
                });
            }
        }
        for r in 0..(end - start) as u32 {
            for c in 0..columns as u32 - 1 {
                let a = r * columns as u32 + c;
                let b = a + columns as u32;
                indices.extend([a, a + 1, b, a + 1, b + 1, b]);
            }
        }
        chunks.push(ground_chunk(vertices, indices));
    }
    chunks
}

fn ground_chunk(vertices: Vec<GroundVertex>, indices: Vec<u32>) -> Chunk<GroundVertex> {
    let bounds = Bounds::around(vertices.iter().map(|v| &v.pos));
    Chunk { vertices, indices, bounds }
}

fn terrain(track: &Track) -> Vec<Chunk<GroundVertex>> {
    let area = Bounds::around(track.samples.iter().map(|s| s.pos.as_ref()));
    let centre = (area.low + area.high) * 0.5;
    let cells = 360usize;
    let warp = |i: usize| {
        let t = i as f32 / cells as f32 * 2.0 - 1.0;
        t * 900.0 + t.abs().powi(5) * t.signum() * 2400.0
    };
    let side = cells + 1;
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut grid = vec![(Vec3::ZERO, 0.0f32); side * side];
    std::thread::scope(|scope| {
        for (band, slice) in grid.chunks_mut(side * side.div_ceil(threads)).enumerate() {
            scope.spawn(move || {
                let first = band * side.div_ceil(threads);
                for (k, cell) in slice.iter_mut().enumerate() {
                    let x = centre.x + warp(k % side);
                    let z = centre.z + warp(first + k / side);
                    let (height, distance) = track.terrain_height(x, z);
                    let sink = if distance < 36.0 { 0.6 } else { 0.0 };
                    let shaded = smoothstep(0.44, 0.60, woodland(x, z)) * smoothstep(26.0, 60.0, distance);
                    *cell = (Vec3::new(x, height - sink, z), shaded);
                }
            });
        }
    });
    let vertex = |x: usize, z: usize| {
        let at = |x: usize, z: usize| grid[z.min(cells) * side + x.min(cells)].0;
        let across = at(x + 1, z) - at(x.saturating_sub(1), z);
        let along = at(x, z + 1) - at(x, z.saturating_sub(1));
        GroundVertex {
            pos: at(x, z).into(),
            normal: along.cross(across).normalize().into(),
            path: [1000.0, 0.0, 0.0, 0.0],
            edge: [grid[z.min(cells) * side + x.min(cells)].1, 0.0, 0.0, 0.0],
        }
    };
    let block = 40;
    let mut chunks = Vec::new();
    for bz in (0..cells).step_by(block) {
        for bx in (0..cells).step_by(block) {
            let mut vertices = Vec::new();
            let mut indices = Vec::new();
            for z in bz..=bz + block {
                for x in bx..=bx + block {
                    vertices.push(vertex(x, z));
                }
            }
            let stride = block as u32 + 1;
            for z in 0..block as u32 {
                for x in 0..block as u32 {
                    let a = z * stride + x;
                    indices.extend([a, a + stride, a + 1, a + 1, a + stride, a + stride + 1]);
                }
            }
            chunks.push(ground_chunk(vertices, indices));
        }
    }
    chunks
}

struct Props<'a> {
    track: &'a Track,
    meshes: Vec<Mesh>,
    random: Random,
}

impl Props<'_> {
    fn bucket(&mut self, s: f32) -> &mut Mesh {
        let size = self.track.length / self.meshes.len() as f32;
        let index = (s.rem_euclid(self.track.length) / size) as usize;
        let last = self.meshes.len() - 1;
        &mut self.meshes[index.min(last)]
    }

    fn frame(&self, s: f32, d: f32) -> Frame {
        let sample = self.track.at(s);
        let (height, _) = self.track.profile(&sample, d);
        let mut origin = sample.pos + sample.right * d;
        origin.y = height + 0.02;
        Frame { origin, right: sample.right, back: -sample.tangent }
    }

    fn wall_point(&self, s: f32, side: usize, extra: f32) -> (Vec3, Sample) {
        let sample = self.track.at(s);
        let sign = if side == 0 { -1.0 } else { 1.0 };
        let d = sign * (sample.barrier[side] + extra);
        let (height, _) = self.track.profile(&sample, d);
        let mut p = sample.pos + sample.right * d;
        p.y = height;
        (p, sample)
    }

    fn ribbon(&mut self, s0: f32, s1: f32, side: usize, profile: &[(f32, f32)], material: u32, u: f32) {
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

    fn barriers(&mut self) {
        let step = 4.0;
        let count = (self.track.length / step) as usize;
        let step = self.track.length / count as f32;
        for side in 0..2 {
            let sign = if side == 0 { -1.0 } else { 1.0 };
            for i in 0..count {
                let s = i as f32 * step;
                let sample = self.track.at(s);
                let pit = self.track.pit_share(&sample, side) > 0.5;
                let straight = !(900.0..=self.track.length - 260.0).contains(&s);
                let u = s;
                if sample.runoff[side] > 0.55 {
                    let belt = [(0.0, 0.0), (-0.02, 0.5), (0.0, 1.0), (0.10, 1.06), (0.9, 1.06), (0.98, 0.0)];
                    self.ribbon(s, s + step, side, &belt, m::BELT, u);
                    self.fence_section(s, step, side, 1.6, u);
                } else if straight || pit {
                    let wall = [(0.0, 0.0), (0.02, 0.30), (0.10, 0.42), (0.14, 1.05), (0.36, 1.05), (0.40, 0.0)];
                    self.ribbon(s, s + step, side, &wall, m::CONCRETE, u);
                    if pit {
                        self.pit_rail(s, step, u);
                    } else {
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
                        self.bucket(at).block(frame, Vec3::new(-0.04, -0.3, -0.05), Vec3::new(0.06, 1.16, 0.05), m::STEEL);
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
        let uv = |v0: f32, v1: f32| [Vec2::new(u, v0), Vec2::new(u + length, v0), Vec2::new(u + length, v1), Vec2::new(u, v1)];
        mesh.quad([a + Vec3::Y * low, b + Vec3::Y * low, top_b, top_a], uv(low, high), m::FENCE);
        mesh.quad([top_a, top_b, lean_b, lean_a], uv(high, high + 0.85), m::FENCE);
        mesh.rod(a - Vec3::Y * 0.4, top_a, 0.045, 6, m::STEEL);
        mesh.rod(top_a, lean_a, 0.04, 6, m::STEEL);
        for y in [1.3, 2.1, 2.9, 3.7] {
            mesh.rod(a + Vec3::Y * y, b + Vec3::Y * y, 0.011, 4, m::STEEL);
        }
        mesh.rod(lean_a, lean_b, 0.011, 4, m::STEEL);
    }

    fn pit_rail(&mut self, s: f32, step: f32, u: f32) {
        let (a, _) = self.wall_point(s, 1, 0.25);
        let (b, _) = self.wall_point(s + step, 1, 0.25);
        let mesh = self.bucket(s);
        let length = a.distance(b);
        let uv = [Vec2::new(u, 1.0), Vec2::new(u + length, 1.0), Vec2::new(u + length, 2.0), Vec2::new(u, 2.0)];
        mesh.quad([a + Vec3::Y * 1.05, b + Vec3::Y * 1.05, b + Vec3::Y * 2.0, a + Vec3::Y * 2.0], uv, m::FENCE);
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
                let offset = -0.13;
                let (low, high) = if corner { (0.08, 0.98) } else { (0.10, 0.98) };
                let pieces = 6;
                let span = 12.0 / pieces as f32;
                for k in 0..pieces {
                    let (a, _) = self.wall_point(s + k as f32 * span, side, offset);
                    let (b, _) = self.wall_point(s + (k + 1) as f32 * span, side, offset);
                    let mut corners = [
                        a + Vec3::Y * low,
                        b + Vec3::Y * low,
                        b + Vec3::Y * high,
                        a + Vec3::Y * high,
                    ];
                    let (u0, u1) = (k as f32 / pieces as f32, (k + 1) as f32 / pieces as f32);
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
        let sign = if side == 0 { -1.0 } else { 1.0 };
        let bay = 6.0;
        let bays = (length / bay) as usize;
        let depth = rows as f32 * 0.82;
        let rise = 0.44;
        let front = 2.2;
        for i in 0..bays {
            let s = s0 + i as f32 * bay;
            let (p, sample) = self.wall_point(s + bay * 0.5, side, gap);
            let frame = Frame { origin: p, right: sample.right * sign, back: -sample.tangent };
            let half = bay * 0.5;
            let mut people = Vec::new();
            for row in 0..rows {
                for seat in 0..11 {
                    if self.random.next() < 0.80 && seat != 5 {
                        people.push((row, seat, self.random.next(), self.random.next()));
                    }
                }
            }
            let mesh = self.bucket(s);
            mesh.block(frame, Vec3::new(-0.25, -0.5, -half), Vec3::new(0.0, front + 0.9, half), m::CLADDING);
            for row in 0..rows {
                let x = row as f32 * 0.82;
                let y = front + row as f32 * rise;
                mesh.block(frame, Vec3::new(x, y - 0.5, -half), Vec3::new(x + 0.86, y, half), m::CONCRETE);
                for seat in 0..11 {
                    if seat == 5 {
                        continue;
                    }
                    let z = -half + 0.30 + seat as f32 * 0.54;
                    mesh.block(frame, Vec3::new(x + 0.42, y + 0.38, z - 0.21), Vec3::new(x + 0.80, y + 0.43, z + 0.21), m::SEAT);
                    mesh.block(frame, Vec3::new(x + 0.78, y + 0.40, z - 0.21), Vec3::new(x + 0.82, y + 0.78, z + 0.21), m::SEAT);
                }
            }
            for (row, seat, colour, tone) in people {
                let x = row as f32 * 0.82 + 0.60;
                let y = front + row as f32 * rise + 0.43;
                let z = -half + 0.30 + seat as f32 * 0.54;
                let uv = Vec2::new(colour, tone);
                let lean = (tone - 0.5) * 0.12;
                mesh.blob(frame, Vec3::new(x + lean, y + 0.30, z), Vec3::new(0.13, 0.33, 0.20), 3, 6, uv, m::PERSON);
                mesh.blob(frame, Vec3::new(x + lean - 0.02, y + 0.74, z), Vec3::new(0.10, 0.125, 0.09), 3, 6, uv + Vec2::X * 2.0, m::PERSON);
                mesh.blob(frame, Vec3::new(x - 0.24, y + 0.06, z), Vec3::new(0.24, 0.08, 0.15), 2, 6, uv + Vec2::X * 4.0, m::PERSON);
            }
            let back = depth + 0.4;
            let top = front + rows as f32 * rise;
            let roof = top + 4.2;
            mesh.block(frame, Vec3::new(back, -0.5, -half), Vec3::new(back + 0.2, top + 1.6, half), m::CLADDING);
            mesh.rod(frame.at(Vec3::new(back, -0.5, -half)), frame.at(Vec3::new(back, roof + 0.9, -half)), 0.16, 10, m::WHITE);
            mesh.rod(frame.at(Vec3::new(back, roof, -half)), frame.at(Vec3::new(-0.8, roof + 1.5, -half)), 0.10, 8, m::WHITE);
            mesh.rod(frame.at(Vec3::new(back, roof - 1.6, -half)), frame.at(Vec3::new(depth * 0.45, roof + 0.75, -half)), 0.08, 8, m::WHITE);
            let a = |x: f32, y: f32, z: f32| frame.at(Vec3::new(x, y, z));
            mesh.panel([a(back + 0.8, roof + 0.05, half), a(back + 0.8, roof + 0.05, -half), a(-1.2, roof + 1.7, -half), a(-1.2, roof + 1.7, half)], m::ROOF);
            mesh.panel([a(-1.2, roof + 1.62, half), a(-1.2, roof + 1.62, -half), a(back + 0.8, roof - 0.03, -half), a(back + 0.8, roof - 0.03, half)], m::WHITE);
            mesh.block(frame, Vec3::new(-1.26, roof + 1.35, -half), Vec3::new(-1.18, roof + 2.0, half), m::RED);
            if i % 2 == 0 {
                mesh.block(frame, Vec3::new(-0.3, front + 0.9, -half), Vec3::new(-0.26, front + 1.0, half), m::STEEL);
            }
        }
    }

    fn pit_building(&mut self) {
        let bay = 7.0;
        for i in 0..52 {
            let s = 180.0 - 364.0 + i as f32 * bay + 130.0;
            let frame = Frame { ..self.frame(s + bay * 0.5, PIT_WALL + 17.0) };
            let half = bay * 0.5;
            let mesh = self.bucket(s);
            let b = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
            mesh.block(frame, b(0.0, -0.5, -half), b(0.5, 4.2, -half + 0.45), m::CLADDING);
            mesh.block(frame, b(0.0, 3.5, -half), b(0.5, 4.6, half), m::CLADDING);
            mesh.quad(
                [
                    frame.at(b(-0.02, 3.62, half)), frame.at(b(-0.02, 3.62, -half)),
                    frame.at(b(-0.02, 4.42, -half)), frame.at(b(-0.02, 4.42, half)),
                ],
                {
                    let v = (i / 4 % BOARD_COUNT) as f32;
                    let (u1, u0) = (1.0 - (i % 4) as f32 * 0.25, 0.75 - (i % 4) as f32 * 0.25);
                    [Vec2::new(u1, v), Vec2::new(u0, v), Vec2::new(u0, v + 0.999), Vec2::new(u1, v + 0.999)]
                },
                m::BOARD,
            );
            mesh.panel([frame.at(b(9.0, 0.0, half)), frame.at(b(9.0, 0.0, -half)), frame.at(b(9.0, 3.6, -half)), frame.at(b(9.0, 3.6, half))], m::INTERIOR);
            mesh.panel([frame.at(b(0.2, 0.0, -half + 0.45)), frame.at(b(9.0, 0.0, -half + 0.45)), frame.at(b(9.0, 3.6, -half + 0.45)), frame.at(b(0.2, 3.6, -half + 0.45))], m::INTERIOR);
            mesh.panel([frame.at(b(9.0, 0.0, half)), frame.at(b(0.2, 0.0, half)), frame.at(b(0.2, 3.6, half)), frame.at(b(9.0, 3.6, half))], m::INTERIOR);
            mesh.panel([frame.at(b(0.2, 3.55, half)), frame.at(b(9.0, 3.55, half)), frame.at(b(9.0, 3.55, -half)), frame.at(b(0.2, 3.55, -half))], m::LAMP);
            mesh.panel([frame.at(b(0.0, 0.03, half)), frame.at(b(9.0, 0.03, half)), frame.at(b(9.0, 0.03, -half)), frame.at(b(0.0, 0.03, -half))], m::WHITE);
            for level in 0..2 {
                let y = 4.6 + level as f32 * 3.7;
                mesh.block(frame, b(-2.4, y - 0.25, -half), b(14.0, y, half), m::CLADDING);
                mesh.panel([frame.at(b(0.4, y, half)), frame.at(b(0.4, y, -half)), frame.at(b(0.4, y + 3.45, -half)), frame.at(b(0.4, y + 3.45, half))], m::GLASS);
                for k in 0..3 {
                    let z = -half + k as f32 * bay / 3.0;
                    mesh.block(frame, b(0.30, y, z - 0.04), b(0.42, y + 3.45, z + 0.04), m::DARK);
                }
                mesh.panel([frame.at(b(-2.35, y + 0.1, half)), frame.at(b(-2.35, y + 0.1, -half)), frame.at(b(-2.35, y + 1.0, -half)), frame.at(b(-2.35, y + 1.0, half))], m::GLASS);
                mesh.rod(frame.at(b(-2.35, y + 1.05, half)), frame.at(b(-2.35, y + 1.05, -half)), 0.03, 6, m::STEEL);
                mesh.rod(frame.at(b(-2.35, y, -half)), frame.at(b(-2.35, y + 1.05, -half)), 0.025, 6, m::STEEL);
            }
            mesh.block(frame, b(-3.6, 12.0, -half), b(14.0, 12.35, half), m::WHITE);
            mesh.block(frame, b(-3.66, 11.9, -half), b(-3.58, 12.45, half), m::RED);
            mesh.panel([frame.at(b(14.0, -0.5, -half)), frame.at(b(14.0, -0.5, half)), frame.at(b(14.0, 12.0, half)), frame.at(b(14.0, 12.0, -half))], m::CLADDING);
            if i == 0 || i == 51 {
                mesh.block(frame, b(0.4, -0.5, if i == 0 { half - 0.1 } else { -half }), b(14.0, 12.0, if i == 0 { half } else { -half + 0.1 }), m::CLADDING);
            }
            if i % 3 == 1 {
                let stand = self.frame(s + bay * 0.5, PIT_WALL + 1.6);
                let mesh = self.bucket(s);
                mesh.block(stand, b(-0.5, 0.0, -2.0), b(0.9, 0.35, 2.0), m::DARK);
                mesh.block(stand, b(-0.55, 0.35, -2.0), b(-0.35, 1.5, 2.0), m::DARK);
                mesh.block(stand, b(-0.34, 1.05, -1.8), b(-0.30, 1.75, 1.8), m::SCREEN);
                mesh.block(stand, b(-0.8, 2.5, -2.2), b(1.2, 2.6, 2.2), m::WHITE);
                for z in [-2.1, 2.1] {
                    mesh.rod(stand.at(b(-0.5, 0.0, z)), stand.at(b(-0.5, 2.5, z)), 0.04, 6, m::DARK);
                }
            }
        }
    }

    fn gantry(&mut self, s: f32, start: bool) {
        let half = self.track.half_width;
        let frame = self.frame(s, 0.0);
        let mesh = self.bucket(s);
        let b = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        let left = -half - 6.8;
        let right = half + if start { 4.4 } else { 6.8 };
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
                let x = (k as f32 - 2.0) * 1.05 - 1.2;
                mesh.block(frame, b(x - 0.32, 4.55, 0.35), b(x + 0.32, 5.85, 0.55), m::DARK);
                for y in [4.88, 5.48] {
                    mesh.blob(frame, b(x, y, 0.56), b(0.20, 0.20, 0.05), 6, 14, Vec2::ZERO, m::RED_LAMP);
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
            if self.track.pit_share(&sample, side) < 0.2 {
                let (p, sample) = self.wall_point(s, side, 1.6);
                let sign = if side == 0 { -1.0 } else { 1.0 };
                let frame = Frame { origin: p, right: sample.right * sign, back: -sample.tangent };
                let mesh = self.bucket(s);
                let b = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
                mesh.block(frame, b(0.8, -0.3, -1.1), b(2.8, 0.9, 1.1), m::DARK);
                mesh.block(frame, b(0.8, 0.9, -1.1), b(2.8, 1.0, 1.1), m::WHITE);
                for (x, z) in [(0.85, -1.05), (0.85, 1.05), (2.75, -1.05), (2.75, 1.05)] {
                    mesh.rod(frame.at(b(x, 1.0, z)), frame.at(b(x, 3.1, z)), 0.035, 6, m::STEEL);
                }
                mesh.block(frame, b(0.5, 3.1, -1.4), b(3.1, 3.22, 1.4), m::RED);
                mesh.blob(frame, b(1.6, 1.85, 0.0), b(0.16, 0.42, 0.24), 5, 8, Vec2::new(0.07, 0.5), m::PERSON);
                mesh.blob(frame, b(1.6, 2.42, 0.0), b(0.11, 0.14, 0.10), 5, 8, Vec2::new(2.4, 0.5), m::PERSON);
                mesh.rod(frame.at(b(4.2, -0.5, 0.0)), frame.at(b(4.2, 13.0, 0.0)), 0.13, 8, m::STEEL);
                mesh.block(frame, b(3.3, 12.8, -1.2), b(3.6, 13.6, 1.2), m::DARK);
                mesh.block(frame, b(3.26, 12.9, -1.1), b(3.30, 13.5, 1.1), m::LAMP);
            }
            s += 160.0;
        }
    }
}

fn props(track: &Track) -> Vec<Chunk<crate::mesh::Vertex>> {
    let mut props = Props {
        track,
        meshes: vec![Mesh::default(); (track.length / 60.0) as usize],
        random: Random::new(11),
    };
    props.barriers();
    props.boards();
    props.grandstand(-150.0, 330.0, 0, 7.0, 20);
    props.grandstand(770.0, 90.0, 0, 9.0, 14);
    props.grandstand(track.length - 330.0, 72.0, 0, 9.0, 12);
    props.pit_building();
    props.gantry(4.0, true);
    props.gantry(track.length * 0.52, false);
    props.markers();
    props
        .meshes
        .into_iter()
        .filter(|mesh| !mesh.indices.is_empty())
        .map(|mesh| Chunk {
            bounds: Bounds::around(mesh.vertices.iter().map(|v| &v.pos)),
            vertices: mesh.vertices,
            indices: mesh.indices,
        })
        .collect()
}

fn patches(plants: Vec<Plant>, size: f32, margin: f32) -> Vec<PlantPatch> {
    let mut cells: std::collections::BTreeMap<(i32, i32), Vec<Plant>> = Default::default();
    for plant in plants {
        let key = ((plant.pos[0] / size).floor() as i32, (plant.pos[2] / size).floor() as i32);
        cells.entry(key).or_default().push(plant);
    }
    cells
        .into_values()
        .map(|plants| {
            let mut bounds = Bounds::around(plants.iter().map(|p| &p.pos));
            bounds.low -= Vec3::new(margin, 0.5, margin);
            bounds.high += Vec3::new(margin, margin * 2.0, margin);
            PlantPatch { plants, bounds }
        })
        .collect()
}

fn open_ground(track: &Track, x: f32, z: f32, room: f32) -> Option<(f32, f32)> {
    let located = track.locate(x, z, None);
    let sample = track.interpolated(located.index, located.blend);
    let (height, distance) = track.terrain_height(x, z);
    let side = (located.d > 0.0) as usize;
    let mut clear = sample.barrier[side] + room;
    if track.pit_share(&sample, side) > 0.1 {
        clear = 70.0;
    }
    let stand = located.s < 220.0
        || located.s > track.length - 350.0
        || (740.0..890.0).contains(&located.s);
    if side == 0 && stand {
        clear += 26.0;
    }
    (distance >= clear).then_some((height, distance - clear))
}

fn woodland(x: f32, z: f32) -> f32 {
    value_noise(x * 0.008 + 9.0, z * 0.008) * 0.7 + value_noise(x * 0.03, z * 0.03) * 0.3
}

fn trees(track: &Track) -> Vec<PlantPatch> {
    let mut random = Random::new(3);
    let mut plants = Vec::new();
    let area = Bounds::around(track.samples.iter().map(|s| s.pos.as_ref()));
    let mut attempts = 0;
    while plants.len() < 13_000 && attempts < 90_000 {
        attempts += 1;
        let spread = 900.0 * random.next().powf(1.4) + 20.0;
        let x = random.range(area.low.x - spread, area.high.x + spread);
        let z = random.range(area.low.z - spread, area.high.z + spread);
        let Some((height, beyond)) = open_ground(track, x, z, 11.0) else { continue };
        let edge = 1.0 - smoothstep(0.0, 60.0, beyond);
        if woodland(x, z) + edge * 0.16 < 0.50 {
            continue;
        }
        let conifer = value_noise(x * 0.005 + 50.0, z * 0.005) > 0.5;
        let pick = random.next();
        let (kind, size) = if conifer && pick < 0.85 {
            ((random.next() * 3.0).floor(), random.range(0.85, 1.35))
        } else if pick < 0.55 {
            (3.0, random.range(0.55, 0.95))
        } else if pick < 0.82 {
            (4.0, random.range(1.6, 2.5))
        } else {
            (5.0, random.range(1.2, 2.2))
        };
        plants.push(planted([x, height - 0.15, z], kind, size, &mut random));
    }
    let mut attempts = 0;
    let mut bushes = 0;
    while bushes < 5_000 && attempts < 60_000 {
        attempts += 1;
        let s = random.next() * track.length;
        let sample = track.at(s);
        let side = (random.next() > 0.5) as usize;
        let sign = if side == 0 { -1.0 } else { 1.0 };
        let away = sample.barrier[side] + 5.0 + random.next().powf(1.6) * 70.0;
        let p = sample.pos + sample.right * sign * away;
        let Some((height, beyond)) = open_ground(track, p.x, p.z, 5.0) else { continue };
        let thicket = value_noise(p.x * 0.06, p.z * 0.06 + 20.0);
        if woodland(p.x, p.z) * 0.6 + thicket * 0.5 < 0.52 {
            continue;
        }
        let (kind, size) = if random.next() < 0.45 {
            (6.0, random.range(0.40, 0.85) * mix(0.7, 1.1, smoothstep(0.0, 15.0, beyond)))
        } else {
            (7.0, random.range(0.55, 1.25))
        };
        plants.push(planted([p.x, height - 0.08, p.z], kind, size, &mut random));
        bushes += 1;
    }
    patches(plants, 160.0, 14.0)
}

fn planted(pos: [f32; 3], kind: f32, size: f32, random: &mut Random) -> Plant {
    Plant { pos, size, kind, turn: random.next() * std::f32::consts::TAU, tint: random.next(), spare: 0.0 }
}

fn grass(track: &Track) -> Vec<PlantPatch> {
    let mut random = Random::new(5);
    let mut plants = Vec::new();
    let kerb = track.half_width + KERB_WIDTH;
    let area = track.length * 11.0 * 2.0;
    for _ in 0..(area * 12.0) as usize {
        let s = random.next() * track.length;
        let side = (random.next() > 0.5) as usize;
        let sign = if side == 0 { -1.0 } else { 1.0 };
        let sample = track.at(s);
        if track.pit_share(&sample, side) > 0.01 {
            continue;
        }
        let bare = sample.kerb[side] > 0.05;
        let start = if bare { kerb + 1.45 } else { track.half_width + 0.25 };
        let a = start + random.next().powf(1.5) * 13.0;
        let (height, surface) = track.profile(&sample, sign * a);
        if surface != crate::track::Surface::Grass || (a - sample.barrier[side]).abs() < 0.12 {
            continue;
        }
        let p = sample.pos + sample.right * sign * a;
        let trimmed = if a < sample.barrier[side] - 0.35 { 1.0 } else { 2.4 };
        plants.push(Plant {
            pos: [p.x, height + 0.015, p.z],
            size: random.range(0.045, 0.085) * trimmed,
            kind: random.next(),
            turn: random.next() * std::f32::consts::TAU,
            tint: random.next(),
            spare: 0.0,
        });
    }
    patches(plants, 24.0, 0.3)
}
