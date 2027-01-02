use crate::overpass::BANKED;
use crate::render::CarView;
use crate::marks::Marks;
use crate::screens::Screens;
use crate::mesh::{Bounds, GroundVertex};
use crate::opening;
use crate::track::{mix, smoothstep, value_noise, Track, KERB_WIDTH, STRIP};
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::LazyLock;

const COVERED: f32 = 36.0;
const RIM: f32 = 0.10;
const RIM_REACH: f32 = 0.8;
const PRESSES: usize = 3;
const CLEARANCE: f32 = 0.02;
const LEAST_HOLD: f32 = 0.01;
const CHUNK_ROWS: usize = 50;

pub struct Chunk<V> {
    pub vertices: Vec<V>,
    pub indices: Vec<u32>,
    pub bounds: Bounds,
    pub from: f32,
    pub reach: f32,
    pub after_dark: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Plant {
    pub pos: [f32; 3],
    pub size: f32,
    pub kind: f32,
    pub turn: f32,
    pub tint: f32,
    pub dye: f32,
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
    pub lamps: Vec<crate::light::Lamp>,
    pub hall: (Chunk<crate::mesh::Vertex>, Vec<crate::light::Lamp>),
    pub people: Vec<crate::people::Person>,
    pub berths: Vec<crate::street::Berth>,
    pub bays: Vec<CarView>,
}

const PARKED_REACH: f32 = 95.0;

pub fn parked(bays: &[CarView], out: &[CarView], eye: Vec3) -> Vec<CarView> {
    let away = |car: &CarView| out.iter().all(|other| other.ghost || (other.team, other.driver) != (car.team, car.driver));
    bays.iter().filter(|car| car.body.w_axis.truncate().distance(eye) < PARKED_REACH && away(car)).copied().collect()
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

pub struct Relief {
    faces: Vec<[Vec3; 3]>,
    cells: std::collections::HashMap<(i32, i32), Vec<u32>>,
}

const RELIEF_CELL: f32 = 12.0;

impl Relief {
    pub fn new(ground: &[Chunk<GroundVertex>]) -> Relief {
        let mut relief = Relief { faces: Vec::new(), cells: Default::default() };
        for chunk in ground {
            for face in chunk.indices.chunks_exact(3) {
                let corners = [face[0], face[1], face[2]].map(|k| Vec3::from(chunk.vertices[k as usize].pos));
                let low = corners[0].min(corners[1]).min(corners[2]) / RELIEF_CELL;
                let high = corners[0].max(corners[1]).max(corners[2]) / RELIEF_CELL;
                if (high - low).max_element() > 3.0 {
                    continue;
                }
                let index = relief.faces.len() as u32;
                relief.faces.push(corners);
                for x in low.x.floor() as i32..=high.x.floor() as i32 {
                    for z in low.z.floor() as i32..=high.z.floor() as i32 {
                        relief.cells.entry((x, z)).or_default().push(index);
                    }
                }
            }
        }
        relief
    }

    pub fn lowest(&self, x: f32, z: f32, room: f32) -> Option<f32> {
        [(0.0, 0.0), (room, 0.0), (-room, 0.0), (0.0, room), (0.0, -room)].into_iter().filter_map(|(east, south)| self.height(x + east, z + south)).reduce(f32::min)
    }

    pub fn height(&self, x: f32, z: f32) -> Option<f32> {
        let at = Vec2::new(x, z);
        let cell = ((x / RELIEF_CELL).floor() as i32, (z / RELIEF_CELL).floor() as i32);
        let over = |face: &[Vec3; 3]| {
            let [a, b, c] = face.map(|p| Vec2::new(p.x, p.z));
            let whole = (b - a).perp_dot(c - a);
            let (u, v) = ((at - a).perp_dot(c - a) / whole, (b - a).perp_dot(at - a) / whole);
            (whole.abs() > 1e-6 && u >= 0.0 && v >= 0.0 && u + v <= 1.0).then(|| face[0].y + (face[1].y - face[0].y) * u + (face[2].y - face[0].y) * v)
        };
        self.cells.get(&cell)?.iter().filter_map(|index| over(&self.faces[*index as usize])).reduce(f32::max)
    }
}

impl World {
    pub fn build(track: &Track) -> World {
        let mut ground = road_strip(track);
        ground.extend(if track.city.is_some() { crate::shore::ground(track) } else { terrain(track, &ground) });
        let relief = Relief::new(&ground);
        let (mut props, mut lamps, footings, bays, mut people) = crate::props::build_on(track, Some(&relief));
        let mut berths = Vec::new();
        if let Some(city) = &track.city {
            let street = crate::street::build(track, city, &footings);
            props.extend(street.props);
            props.extend(crate::landmarks::build(track, city));
            lamps.extend(street.lamps);
            berths = street.berths;
            people.extend(street.people);
        }
        if let Some(scene) = &track.scene {
            ground.extend(scene.water());
            props.extend(crate::street::settlement(track, &scene.town));
            props.extend(crate::landmarks::build(track, &scene.town));
        }
        people.extend(crate::hall::staff(track));
        crate::people::dress_locally(&mut people, &track.id);
        track.screens.get_or_init(|| Screens::new(track, &props));
        World {
            marks: Marks::build(track),
            ground,
            props,
            lamps,
            hall: crate::hall::build(track),
            people,
            berths,
            bays,
            trees: if let Some(city) = &track.city { crate::street::trees(track, city) } else { trees(track, &relief) },
            grass: if track.street { Vec::new() } else { grass(track) },
        }
    }
}

fn street_stations(track: &Track, i: usize) -> Vec<f32> {
    let half = track.half_width;
    let kerb = half + KERB_WIDTH;
    let sample = &track.samples[i % track.samples.len()];
    let inner = [half, half + 0.15, half + 0.35, half + 0.6, half + 0.85, half + 1.1, kerb, kerb + 0.15];
    let shares = [0.10, 0.22, 0.35, 0.48, 0.61, 0.74, 0.87, 1.0, 1.0];
    let outer = |side: usize| -> Vec<f32> {
        let first = kerb + 0.15;
        inner.iter().copied().chain(shares.iter().map(|t| mix(first, sample.reach[side], *t))).collect()
    };
    let mut stations: Vec<f32> = outer(0).iter().rev().map(|d| -d).collect();
    stations.extend((1..12).map(|i| mix(-half, half, i as f32 / 12.0)));
    stations.extend(outer(1));
    stations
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

fn squeezed(track: &Track, i: usize, common: &[f32]) -> Vec<f32> {
    let kept = common.iter().filter(|d| **d > track.half_width + KERB_WIDTH + 0.25).count();
    let reach = track.samples[i % track.samples.len()].reach;
    let first = track.half_width + KERB_WIDTH + 0.2;
    let place = |d: &f32| {
        let past = (d.abs() - first).max(0.0) / (STRIP - first);
        d.signum() * (d.abs().min(first) + past * (reach[(*d > 0.0) as usize] - first))
    };
    let mut stations: Vec<f32> = common.iter().map(place).collect();
    let last = stations.len() - 1;
    for side in 0..2 {
        for (k, d) in track.wall_stations(i % track.samples.len(), side, first, kept).into_iter().flatten().enumerate() {
            if side == 0 {
                stations[kept - 1 - k] = -d;
            } else {
                stations[last + 1 - kept + k] = d;
            }
        }
    }
    stations
}

fn road_strip(track: &Track) -> Vec<Chunk<GroundVertex>> {
    let common = lateral_stations(track.half_width);
    let stations = |i: usize| if track.street { street_stations(track, i) } else { squeezed(track, i, &common) };
    let columns = stations(0).len();
    let rows = track.samples.len();
    let row = |i: usize| -> Vec<Vec3> {
        let sample = &track.samples[i % rows];
        stations(i)
            .iter()
            .enumerate()
            .map(|(c, &d)| {
                let p = sample.pos + sample.right * d;
                if track.street {
                    let skirt = c == 0 || c == columns - 1;
                    let beyond = d.abs() > sample.barrier[(d > 0.0) as usize] + 1.0;
                    let height = if beyond { track.beside(i % rows, d) } else { track.profile(sample, d).0 };
                    return Vec3::new(p.x, height + if skirt { -6.0 } else { 0.02 }, p.z);
                }
                let height = track.verge(sample, d);
                let sink = if d.abs() > 41.0 { 1.0 } else { -0.02 };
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
            for (c, &d) in stations(i).iter().enumerate() {
                let side = (d > 0.0) as usize;
                let banked = track.near_crossing(here[c].x, here[c].z, 110.0) && d.abs() > sample.barrier[side] + 0.3;
                let along = ahead[c] - behind[c];
                let outermost = if track.street { 1 } else { 0 };
                let inner = c.clamp(outermost, columns - 1 - outermost);
                let along = if inner == c { along } else { ahead[inner] - behind[inner] };
                let across = here[(inner + 1).min(columns - 1 - outermost)] - here[inner.saturating_sub(1).max(outermost)];
                let normal = if banked { track.bank_normal(sample, d) } else { across.cross(along).normalize() };
                vertices.push(GroundVertex {
                    pos: here[c].into(),
                    normal: normal.into(),
                    path: [d, i as f32 * track.step, sample.line, sample.braking],
                    edge: [
                        sample.kerb[side],
                        if banked { 0.0 } else { sample.runoff[side] },
                        sample.barrier[side],
                        if track.street || d.abs() < sample.rim[side] + 1.0 { track.pit_share(sample, side) } else { 0.0 },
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

pub fn ground_chunk(vertices: Vec<GroundVertex>, indices: Vec<u32>) -> Chunk<GroundVertex> {
    let bounds = Bounds::around(vertices.iter().map(|v| &v.pos));
    Chunk { vertices, indices, bounds, from: 0.0, reach: f32::MAX, after_dark: false }
}

fn faces(chunk: &Chunk<GroundVertex>) -> impl Iterator<Item = (Vec3, f32)> + '_ {
    chunk.indices.chunks_exact(3).map(|face| {
        let corners = [face[0], face[1], face[2]].map(|k| &chunk.vertices[k as usize]);
        (corners.iter().map(|v| Vec3::from(v.pos)).sum::<Vec3>() / 3.0, corners[0].path[0].abs())
    })
}

fn terrain(track: &Track, strips: &[Chunk<GroundVertex>]) -> Vec<Chunk<GroundVertex>> {
    let area = Bounds::around(track.samples.iter().map(|s| s.pos.as_ref()));
    let centre = (area.low + area.high) * 0.5;
    let cells = 360usize;
    let warp = |i: usize| {
        let t = i as f32 / cells as f32 * 2.0 - 1.0;
        t * 900.0 + t.abs().powi(5) * t.signum() * 2400.0
    };
    let side = cells + 1;
    let threads = crate::host::thread::available_parallelism().map_or(4, |n| n.get());
    let mut grid = vec![(Vec3::ZERO, 0.0f32, false); side * side];
    crate::host::thread::scope(|scope| {
        for (band, slice) in grid.chunks_mut(side * side.div_ceil(threads)).enumerate() {
            scope.spawn(move || {
                let first = band * side.div_ceil(threads);
                for (k, cell) in slice.iter_mut().enumerate() {
                    let x = centre.x + warp(k % side);
                    let z = centre.z + warp(first + k / side);
                    let (mut height, distance) = track.terrain_height(x, z);
                    if distance < 36.0 && track.near_crossing(x, z, 75.0) {
                        let gap = warp(first + k / side + 1) - warp(first + k / side);
                        for (east, south) in [(-gap, 0.0), (gap, 0.0), (0.0, -gap), (0.0, gap), (-gap, -gap), (gap, gap), (-gap, gap), (gap, -gap)] {
                            height = height.min(track.terrain_height(x + east, z + south).0);
                        }
                    }
                    let room = 1.5 * (warp(k % side + 1) - warp(k % side)).max(warp(first + k / side + 1) - warp(first + k / side));
                    if let Some(floor) = track.garage_floor(x, z, room) {
                        height = height.min(floor - 0.04);
                    }
                    let shaded = smoothstep(0.44, 0.60, canopy(track, x, z)) * smoothstep(26.0, 60.0, distance);
                    *cell = (Vec3::new(x, height, z), shaded, if track.street || track.near_crossing(x, z, 90.0) { distance < COVERED || distance < STRIP - 1.0 && track.under_strip(x, z, 1.5) } else { distance < STRIP && track.under_strip(x, z, 0.6) });
                }
            });
        }
    });
    let lowest = |x: usize, z: usize| {
        let around = (z.saturating_sub(1)..=(z + 1).min(cells)).flat_map(|z| (x.saturating_sub(1)..=(x + 1).min(cells)).map(move |x| (x, z)));
        around.map(|(x, z)| grid[z * side + x].0.y).fold(f32::MAX, f32::min)
    };
    let inner = |k: usize| {
        let (x, z) = (k % side, k / side);
        (z.saturating_sub(1)..=(z + 1).min(cells)).all(|z| (x.saturating_sub(1)..=(x + 1).min(cells)).all(|x| grid[z * side + x].2))
    };
    let sunk: Vec<f32> = (0..side * side)
        .map(|k| match grid[k] {
            (p, _, false) => p.y,
            (p, _, true) if track.street => p.y - 0.6,
            (p, _, true) if !track.near_crossing(p.x, p.z, 90.0) && !inner(k) && !track.under_strip(p.x, p.z, 1.3 * (warp(k % side + 1) - warp(k % side))) => {
                let gap = RIM_REACH * (warp(k % side + 1) - warp(k % side));
                let around = [(0.0, 0.0), (gap, 0.0), (-gap, 0.0), (0.0, gap), (0.0, -gap), (gap, gap), (-gap, gap), (gap, -gap), (-gap, -gap)];
                let floor = |(east, south): (f32, f32)| {
                    let (x, z) = (p.x + east, p.z + south);
                    let found = track.locate(x, z, None);
                    let sample = track.interpolated(found.index, found.blend);
                    let covered = found.d.abs() < sample.reach[(found.d > 0.0) as usize];
                    covered.then(|| track.verge(&sample, found.d).min(track.terrain_height(x, z).0))
                };
                around.into_iter().filter_map(floor).fold(p.y, f32::min) - RIM
            }
            _ => lowest(k % side, k / side) - 0.6,
        })
        .collect();
    for (cell, height) in grid.iter_mut().zip(sunk) {
        cell.0.y = height;
    }
    let places: Vec<f32> = (0..side).map(warp).collect();
    let cell = |at: f32| places.partition_point(|place| *place <= at).clamp(1, cells) - 1;
    for _ in 0..PRESSES {
        for (p, _) in strips.iter().flat_map(faces).filter(|(p, d)| *d < STRIP && !track.street && !track.near_crossing(p.x, p.z, 110.0)) {
            let (east, south) = (p.x - centre.x, p.z - centre.z);
            let (x, z) = (cell(east), cell(south));
            let (u, v) = ((east - places[x]) / (places[x + 1] - places[x]), (south - places[z]) / (places[z + 1] - places[z]));
            let a = z * side + x;
            let corners = if u + v <= 1.0 { [(a, 1.0 - u - v), (a + 1, u), (a + side, v)] } else { [(a + side + 1, u + v - 1.0), (a + 1, 1.0 - v), (a + side, 1.0 - u)] };
            let over = corners.iter().map(|(k, share)| grid[*k].0.y * share).sum::<f32>() - p.y + CLEARANCE;
            let held = corners.iter().filter(|(k, _)| grid[*k].2).map(|(_, share)| share * share).sum::<f32>();
            if over > 0.0 && held > LEAST_HOLD {
                for (k, share) in corners {
                    grid[k].0.y -= if grid[k].2 { over * share / held } else { 0.0 };
                }
            }
        }
    }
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

pub fn patches(plants: Vec<Plant>, size: f32, margin: f32) -> Vec<PlantPatch> {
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

pub(crate) fn open_ground(track: &Track, x: f32, z: f32, room: f32) -> Option<(f32, f32)> {
    let located = track.locate(x, z, None);
    let sample = track.interpolated(located.index, located.blend);
    let (height, distance) = track.terrain_height(x, z);
    let side = (located.d > 0.0) as usize;
    let mut clear = sample.barrier[side] + room;
    if track.pit_share(&sample, side) > 0.1 {
        clear = 70.0;
    }
    if crate::props::in_front_of_stand(track, located.s, side) {
        clear += 26.0;
    }
    let free = || track.scene.as_ref().is_none_or(|scene| scene.free(Vec2::new(x, z), room * 0.5));
    (distance >= clear && !track.roads_block(x, z, room) && free()).then_some((height, distance - clear))
}

const DUNES: f32 = 0.6;
const FRINGE: f32 = 110.0;
const HILLSIDE: f32 = 430.0;
const ROOM: f32 = 110.0;

fn woodland(track: &Track, x: f32, z: f32) -> f32 {
    let patchy = value_noise(x * 0.008 + 9.0, z * 0.008) * 0.7 + value_noise(x * 0.03, z * 0.03) * 0.3;
    match &track.scene {
        Some(scene) if scene.wooded(Vec2::new(x, z)) => 0.46 + patchy * 0.5,
        Some(_) => patchy * 0.62,
        None => patchy,
    }
}

fn canopy(track: &Track, x: f32, z: f32) -> f32 {
    woodland(track, x, z) + track.surroundings.forest * 0.34
}

const DESERT_TREE: f32 = 5.0;
const BROAD: std::ops::RangeInclusive<f32> = 3.0..=5.0;
const DYES: f32 = 63.0;
const BUSHES: f32 = 6.0;
const STRONGEST: f32 = 1.6;

#[derive(Clone, Debug, Deserialize)]
pub struct Grove {
    tall: f32,
    kinds: [f32; 3],
    #[serde(default = "mostly_pines")]
    firs: [f32; 3],
    leaves: Vec<[f32; 3]>,
    pub palms: f32,
}

fn mostly_pines() -> [f32; 3] {
    [0.15, 0.45, 0.40]
}

fn picked(shares: [f32; 3], pick: f32) -> f32 {
    shares.iter().scan(0.0, |sum, share| { *sum += share; Some(*sum) }).position(|sum| pick < sum).unwrap_or(2) as f32
}

impl Grove {
    pub fn at(circuit: &str) -> Option<&'static Grove> {
        static KNOWN: LazyLock<HashMap<String, Grove>> = LazyLock::new(|| serde_json::from_str(include_str!("../data/woods.json")).expect("data/woods.json"));
        KNOWN.get(circuit)
    }

    fn grow(&self, plant: &mut Plant, random: &mut Random) {
        let [x, _, z] = plant.pos;
        if BROAD.contains(&plant.kind) {
            let pick = value_noise(x * 0.02 + 70.0, z * 0.02) * 0.4 + random.next() * 0.8 - 0.1;
            plant.kind = 3.0 + picked(self.kinds, pick);
            plant.size *= self.tall;
        } else if plant.kind < *BROAD.start() {
            plant.kind = picked(self.firs, random.next());
        }
        let place = value_noise(x * 0.012 + 31.0, z * 0.012) * 0.6 + random.next() * 0.4;
        let colour = self.leaves[((place * self.leaves.len() as f32) as usize).min(self.leaves.len() - 1)];
        plant.dye = colour.iter().rev().fold(0.0, |packed, part| packed * (DYES + 1.0) + (part / STRONGEST * DYES).round().clamp(0.0, DYES));
    }
}

fn tree(place: [f32; 3], firs: f32, old: f32, random: &mut Random) -> Plant {
    let conifer = value_noise(place[0] * 0.005 + 50.0, place[2] * 0.005) < firs;
    let pick = random.next();
    let (kind, size) = if conifer && pick < 0.85 {
        ((random.next() * 3.0).floor(), random.range(0.85, 1.35))
    } else if pick < 0.55 {
        (3.0, random.range(0.60, 1.00))
    } else if pick < 0.82 {
        (3.0, random.range(0.38, 0.62))
    } else if pick < 0.92 {
        (4.0, random.range(0.85, 1.25))
    } else {
        (5.0, random.range(0.95, 1.40))
    };
    planted(place, kind, size * (1.0 + 0.5 * old), random)
}

fn hides(plant: &Plant, (eye, target, fov): (Vec3, Vec3, f32)) -> bool {
    static SPANS: LazyLock<Vec<f32>> = LazyLock::new(|| serde_json::from_str(include_str!("../data/trees.json")).expect("data/trees.json"));
    let tall = SPANS[plant.kind as usize] * plant.size;
    let crown = Vec3::from(plant.pos) + Vec3::Y * tall * 0.62 - eye;
    let ahead = (target - eye).normalize_or_zero();
    let depth = crown.dot(ahead);
    if depth <= 0.0 || crown.length() > eye.distance(target) * 0.88 {
        return false;
    }
    let half = (fov * 0.5).tan();
    let right = ahead.cross(Vec3::Y).normalize_or_zero();
    let (x, y) = (crown.dot(right) / (depth * half * 16.0 / 9.0), crown.dot(right.cross(ahead)) / (depth * half));
    let wide = tall * 0.30 / (crown.length() * half);
    wide > 0.40 && x.abs() < 0.55 + wide * 0.45 && y.abs() < 0.65 + wide * 0.65
}

fn trees(track: &Track, relief: &Relief) -> Vec<PlantPatch> {
    let mut random = Random::new(3);
    let mut plants = Vec::new();
    let area = Bounds::around(track.samples.iter().map(|s| s.pos.as_ref()));
    let woods = ((13_000.0 - 12_950.0 * track.sand()) * (1.0 + track.surroundings.forest.min(0.0))) as usize;
    let (forest, firs) = (track.surroundings.forest, track.surroundings.firs.unwrap_or(0.5));
    let fringe = (track.length * 2.0 * FRINGE / 120.0 * forest) as usize;
    let hillside = (track.length * 2.0 * HILLSIDE / ROOM * forest) as usize;
    for k in 0..fringe + hillside {
        let sample = track.at(random.next() * track.length);
        let side = (random.next() > 0.5) as usize;
        let away = sample.barrier[side] + if k < fringe { 9.0 + random.next().powf(1.25) * FRINGE } else { FRINGE * 0.5 + random.next() * (HILLSIDE - FRINGE * 0.5) };
        let p = sample.pos + sample.right * if side == 0 { -away } else { away };
        let Some((height, _)) = open_ground(track, p.x, p.z, 9.0) else { continue };
        if canopy(track, p.x, p.z) >= 0.50 {
            plants.push(tree([p.x, height - 0.15, p.z], firs, forest.max(0.0), &mut random));
        }
    }
    let woods = woods + plants.len();
    let mut attempts = 0;
    while plants.len() < woods && attempts < 90_000 {
        attempts += 1;
        let spread = 900.0 * random.next().powf(1.4) + 20.0;
        let x = random.range(area.low.x - spread, area.high.x + spread);
        let z = random.range(area.low.z - spread, area.high.z + spread);
        let Some((height, beyond)) = open_ground(track, x, z, 11.0) else { continue };
        let edge = 1.0 - smoothstep(0.0, 60.0, beyond);
        if woodland(track, x, z) + edge * 0.16 + forest * 0.12 < 0.50 {
            continue;
        }
        plants.push(tree([x, height - 0.15, z], firs, forest.max(0.0), &mut random));
    }
    let desert = track.sand() > 0.5;
    if desert {
        for plant in &mut plants {
            (plant.kind, plant.size) = (DESERT_TREE, 0.5 + 0.5 * plant.tint);
        }
    }
    let sparse = if desert { 20 } else { 1 };
    for p in track.scene.iter().flat_map(|scene| &scene.trees).step_by(sparse) {
        if let Some((height, _)) = open_ground(track, p.x, p.y, 5.0) {
            let (kind, size) = if desert { (DESERT_TREE, random.range(0.5, 1.0)) } else if random.next() < 0.6 { (3.0, random.range(0.45, 0.8)) } else { (5.0, random.range(1.1, 2.0)) };
            plants.push(planted([p.x, height - 0.15, p.y], kind, size, &mut random));
        }
    }
    let mut attempts = 0;
    let mut bushes = 0;
    let dunes = Some(-track.surroundings.forest).filter(|bare| *bare > DUNES).unwrap_or(0.0);
    while bushes < 5_000 + (5_000.0 * dunes) as usize && attempts < 60_000 + (90_000.0 * dunes) as usize {
        attempts += 1;
        let s = random.next() * track.length;
        let sample = track.at(s);
        let side = (random.next() > 0.5) as usize;
        let sign = if side == 0 { -1.0 } else { 1.0 };
        let away = sample.barrier[side] + 5.0 + random.next().powf(1.6) * 70.0;
        let p = sample.pos + sample.right * sign * away;
        let Some((height, beyond)) = open_ground(track, p.x, p.z, 5.0) else { continue };
        let thicket = value_noise(p.x * 0.06, p.z * 0.06 + 20.0);
        if woodland(track, p.x, p.z) * 0.6 + thicket * 0.5 + dunes * 0.18 < 0.52 {
            continue;
        }
        let (kind, size) = if track.sand() > 0.5 {
            (7.0, random.range(0.25, 0.70))
        } else if dunes > 0.0 {
            (7.0, random.range(0.25, 0.85))
        } else if random.next() < 0.45 {
            (6.0, random.range(0.40, 0.85) * mix(0.7, 1.1, smoothstep(0.0, 15.0, beyond)))
        } else {
            (7.0, random.range(0.55, 1.25))
        };
        plants.push(planted([p.x, height - 0.08, p.z], kind, size, &mut random));
        bushes += 1;
    }
    if let Some(grove) = Grove::at(&track.id) {
        plants.iter_mut().for_each(|plant| grove.grow(plant, &mut random));
    }
    for plant in &mut plants {
        if let Some(height) = relief.lowest(plant.pos[0], plant.pos[2], 0.25) {
            plant.pos[1] = plant.pos[1].min(height - 0.08);
        }
    }
    let views = opening::views(track);
    plants.retain(|plant| plant.kind >= BUSHES || !views.iter().any(|view| hides(plant, *view)));
    patches(plants, 160.0, 14.0)
}

pub fn planted(pos: [f32; 3], kind: f32, size: f32, random: &mut Random) -> Plant {
    Plant { pos, size, kind, turn: random.next() * std::f32::consts::TAU, tint: random.next(), dye: 0.0 }
}

pub(crate) fn grass(track: &Track) -> Vec<PlantPatch> {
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
        let start = if bare { kerb + 1.45 } else { track.half_width + 0.06 };
        let a = start + random.next().powf(1.9) * 13.0;
        let (_, surface) = track.profile(&sample, sign * a);
        if surface != crate::track::Surface::Grass || (a - sample.barrier[side]).abs() < 0.12 {
            continue;
        }
        let p = sample.pos + sample.right * sign * a;
        let height = track.verge(&sample, sign * a);
        if track.near_crossing(p.x, p.z, 110.0) && (sample.runoff[side] > 0.3 && a < sample.barrier[side] || (0.0..1.3).contains(&(a - sample.barrier[side])) || a > sample.reach[side]) {
            continue;
        }
        if track.near_crossing(p.x, p.z, BANKED) && track.creased(p.x, p.z) {
            continue;
        }
        if track.sand() > 0.5 && (!track.surroundings.watered || a > sample.barrier[side]) {
            continue;
        }
        let trimmed = if a < sample.barrier[side] - 0.35 { 1.0 } else { 2.4 };
        plants.push(Plant {
            pos: [p.x, height + 0.015, p.z],
            size: random.range(0.040, 0.075) * trimmed,
            kind: random.next(),
            turn: random.next() * std::f32::consts::TAU,
            tint: random.next(),
            dye: 0.0,
        });
    }
    patches(plants, 24.0, 0.3)
}
