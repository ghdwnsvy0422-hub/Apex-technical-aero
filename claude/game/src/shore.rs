use crate::city::{triangulate, City};
use crate::mesh::GroundVertex;
use crate::track::{mix, Track};
use crate::world::{ground_chunk, Chunk};
use glam::{Vec2, Vec3};

pub const LAND: f32 = 1000.0;
pub const TARMAC: f32 = 2000.0;
pub const WATER: f32 = 3000.0;
const NODE: f32 = 4.0;
const BLOCK: usize = 40;
const FAR_FROM_ROAD: f32 = 90.0;
const DECK: f32 = 9.0;
const SUNK: f32 = -5.0;
const ROAD_LIFT: f32 = 0.10;
const OPEN_AIR: f32 = 12.0;

struct Sheet {
    vertices: Vec<GroundVertex>,
    indices: Vec<u32>,
}

impl Sheet {
    fn new() -> Sheet {
        Sheet { vertices: Vec::new(), indices: Vec::new() }
    }

    fn put(&mut self, p: Vec3, normal: Vec3, kind: f32, share: f32) {
        self.vertices.push(GroundVertex { pos: p.into(), normal: normal.into(), path: [kind, 0.0, 0.0, 0.0], edge: [share, 0.0, 0.0, 0.0] });
    }

    fn face(&mut self, corners: [Vec3; 3], kind: f32, share: f32) {
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or(Vec3::Y);
        let order = if normal.y < 0.0 { [0, 2, 1] } else { [0, 1, 2] };
        let base = self.vertices.len() as u32;
        for k in order {
            self.put(corners[k], if normal.y < 0.0 { -normal } else { normal }, kind, share);
        }
        self.indices.extend([base, base + 1, base + 2]);
    }

    fn quad(&mut self, corners: [Vec3; 4], kind: f32, share: f32) {
        self.face([corners[0], corners[1], corners[2]], kind, share);
        self.face([corners[0], corners[2], corners[3]], kind, share);
    }
}

pub fn ground(track: &Track) -> Vec<Chunk<GroundVertex>> {
    let city = track.city.as_deref().expect("a street circuit stands in a city");
    let mut chunks = land(track, city);
    chunks.extend(hills(city));
    let mut flats = Sheet::new();
    decks(track, city, &mut flats);
    chunks.extend(split(flats));
    let mut tarmac = Sheet::new();
    streets(track, city, &mut tarmac);
    chunks.extend(split(tarmac));
    chunks.push(water(city));
    chunks
}

fn split(sheet: Sheet) -> Vec<Chunk<GroundVertex>> {
    let mut cells: std::collections::BTreeMap<(i32, i32), Sheet> = Default::default();
    for t in sheet.indices.chunks(3) {
        let corner = sheet.vertices[t[0] as usize].pos;
        let cell = cells.entry(((corner[0] / 200.0).floor() as i32, (corner[2] / 200.0).floor() as i32)).or_insert_with(Sheet::new);
        for i in t {
            cell.indices.push(cell.vertices.len() as u32);
            cell.vertices.push(sheet.vertices[*i as usize]);
        }
    }
    cells.into_values().map(|sheet| ground_chunk(sheet.vertices, sheet.indices)).collect()
}

fn land(track: &Track, city: &City) -> Vec<Chunk<GroundVertex>> {
    let low = city.ground.low;
    let size = ((city.ground.high() - low) / NODE).floor();
    let (columns, rows) = (size.x as usize + 1, size.y as usize + 1);
    let threads = crate::host::thread::available_parallelism().map_or(4, |n| n.get());
    let band = rows.div_ceil(threads);
    let mut grid = vec![(Vec3::ZERO, 0.0f32); columns * rows];
    crate::host::thread::scope(|scope| {
        for (k, slice) in grid.chunks_mut(columns * band).enumerate() {
            scope.spawn(move || {
                for (i, cell) in slice.iter_mut().enumerate() {
                    let p = low + Vec2::new((i % columns) as f32, (k * band + i / columns) as f32) * NODE;
                    let sea = city.sea(p.x, p.y);
                    let y = if sea > -(NODE * 1.5) { SUNK } else { sunk(track, p) };
                    *cell = (Vec3::new(p.x, y, p.y), city.green + (1.0 - city.green) * city.park(p, NODE * 1.5));
                }
            });
        }
    });
    let at = |x: usize, z: usize| grid[z.min(rows - 1) * columns + x.min(columns - 1)];
    let mut chunks = Vec::new();
    for bz in (0..rows - 1).step_by(BLOCK) {
        for bx in (0..columns - 1).step_by(BLOCK) {
            let (wide, deep) = (BLOCK.min(columns - 1 - bx), BLOCK.min(rows - 1 - bz));
            let mut sheet = Sheet::new();
            for z in bz..=bz + deep {
                for x in bx..=bx + wide {
                    let across = at(x + 1, z).0 - at(x.saturating_sub(1), z).0;
                    let along = at(x, z + 1).0 - at(x, z.saturating_sub(1)).0;
                    let (p, park) = at(x, z);
                    sheet.put(p, along.cross(across).normalize(), LAND, park);
                }
            }
            let stride = wide as u32 + 1;
            for z in 0..deep {
                for x in 0..wide {
                    let corners = [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)].map(|(x, z)| at(bx + x, bz + z).0.y);
                    if corners.iter().all(|y| *y <= SUNK) {
                        continue;
                    }
                    let a = z as u32 * stride + x as u32;
                    sheet.indices.extend([a, a + stride, a + 1, a + 1, a + stride, a + stride + 1]);
                }
            }
            if !sheet.indices.is_empty() {
                chunks.push(ground_chunk(sheet.vertices, sheet.indices));
            }
        }
    }
    chunks
}

fn sunk(track: &Track, p: Vec2) -> f32 {
    let open = open_land(track, p);
    track.garage_floor(p.x, p.y, NODE * 1.5).map_or(open, |floor| open.min(floor - 0.04))
}

fn open_land(track: &Track, p: Vec2) -> f32 {
    let (height, nearest) = track.terrain_height(p.x, p.y);
    if nearest > FAR_FROM_ROAD {
        return height;
    }
    let located = track.locate(p.x, p.y, None);
    let sample = track.interpolated(located.index, located.blend);
    let side = (located.d >= 0.0) as usize;
    let covered = (sample.reach[side] - NODE * 1.5).max(sample.barrier[side] + 0.4);
    let roads = track.samples.iter().filter(|s| Vec2::new(s.pos.x - p.x, s.pos.z - p.y).length() < track.half_width + NODE * 1.5);
    let lowest = roads.map(|s| s.pos.y).fold(f32::MAX, f32::min);
    if nearest < covered { height.min(sample.pos.y).min(lowest) - 1.4 } else { height.min(lowest - 1.4) }
}

fn hills(city: &City) -> Vec<Chunk<GroundVertex>> {
    let far = &city.far;
    let node = |x: usize, z: usize| {
        let p = far.low + Vec2::new(x.min(far.columns - 1) as f32, z.min(far.rows - 1) as f32) * far.step;
        let height = far.at(p.x, p.y);
        let y = if city.ground.holds(p.x, p.y, -5.0) { height - 40.0 } else if height < 0.5 { -30.0 } else { height };
        Vec3::new(p.x, y, p.y)
    };
    let mut chunks = Vec::new();
    for bz in (0..far.rows - 1).step_by(35) {
        for bx in (0..far.columns - 1).step_by(35) {
            let (wide, deep) = (35.min(far.columns - 1 - bx), 35.min(far.rows - 1 - bz));
            let mut sheet = Sheet::new();
            for z in bz..=bz + deep {
                for x in bx..=bx + wide {
                    let across = node(x + 1, z) - node(x.saturating_sub(1), z);
                    let along = node(x, z + 1) - node(x, z.saturating_sub(1));
                    sheet.put(node(x, z), along.cross(across).normalize(), LAND, 1.0);
                }
            }
            let stride = wide as u32 + 1;
            for z in 0..deep as u32 {
                for x in 0..wide as u32 {
                    let a = z * stride + x;
                    let highest = [a, a + 1, a + stride, a + stride + 1].iter().map(|i| sheet.vertices[*i as usize].pos[1]).fold(f32::MIN, f32::max);
                    if highest > 0.0 {
                        sheet.indices.extend([a, a + stride, a + 1, a + 1, a + stride, a + stride + 1]);
                    }
                }
            }
            if !sheet.indices.is_empty() {
                chunks.push(ground_chunk(sheet.vertices, sheet.indices));
            }
        }
    }
    chunks
}

pub fn pieces(line: &[Vec2], longest: f32) -> Vec<Vec2> {
    let mut found = Vec::new();
    for pair in line.windows(2) {
        let count = (pair[0].distance(pair[1]) / longest).ceil().max(1.0) as usize;
        found.extend((0..count).map(|k| pair[0].lerp(pair[1], k as f32 / count as f32)));
    }
    found.extend(line.last());
    found
}

pub fn landward(city: &City, a: Vec2, b: Vec2) -> Vec2 {
    let normal = (b - a).perp().normalize_or(Vec2::X);
    let middle = (a + b) * 0.5;
    let probe = |side: f32| {
        let p = middle + normal * side * 0.6;
        city.sea(p.x, p.y)
    };
    if probe(1.0) < probe(-1.0) { normal } else { -normal }
}

pub fn quay_height(track: &Track, p: Vec2) -> f32 {
    track.terrain_height(p.x, p.y).0.clamp(0.9, 60.0)
}

fn decks(track: &Track, city: &City, sheet: &mut Sheet) {
    for quay in &city.quays {
        let line = pieces(quay, 5.0);
        let shares = [0.0, 0.33, 0.66, 1.0];
        let inward: Vec<Vec2> = (0..line.len())
            .map(|i| {
                let before = landward(city, line[i.saturating_sub(1)], line[i.max(1)]);
                let after = landward(city, line[i.min(line.len() - 2)], line[(i + 1).min(line.len() - 1)]);
                (before + after).normalize_or(before)
            })
            .collect();
        let place = |i: usize, share: f32| {
            let p = line[i] + inward[i] * DECK * share;
            let height = if share > 0.0 && city.sea(p.x, p.y) > 0.0 { quay_height(track, line[i]) } else { quay_height(track, p) };
            let located = track.locate(p.x, p.y, None);
            let sample = track.interpolated(located.index, located.blend);
            let under = located.d.abs() < sample.reach[(located.d >= 0.0) as usize] && Vec2::new(p.x - sample.pos.x, p.y - sample.pos.z).length() < located.d.abs() + 0.5;
            Vec3::new(p.x, height + if under { -0.35 } else { 0.03 }, p.y)
        };
        for i in 0..line.len() - 1 {
            for pair in shares.windows(2) {
                sheet.quad([place(i, pair[0]), place(i + 1, pair[0]), place(i + 1, pair[1]), place(i, pair[1])], TARMAC, 1.0);
            }
        }
    }
    let away = |p: &Vec2| track.samples.iter().map(|s| p.distance(Vec2::new(s.pos.x, s.pos.z))).fold(f32::MAX, f32::min);
    for pool in city.pools.iter().filter(|pool| pool.iter().all(|p| away(p) > track.half_width + OPEN_AIR)) {
        for t in triangulate(pool) {
            let corner = |i: usize| {
                let p = pool[t[i]];
                Vec3::new(p.x, track.terrain_height(p.x, p.y).0 + 0.14, p.y)
            };
            sheet.face([corner(0), corner(1), corner(2)], WATER, 1.0);
        }
    }
}

fn streets(track: &Track, city: &City, sheet: &mut Sheet) {
    for road in &city.roads {
        let line = pieces(&road.line, 5.0);
        let side: Vec<Vec2> = (0..line.len())
            .map(|i| (line[(i + 1).min(line.len() - 1)] - line[i.saturating_sub(1)]).perp().normalize_or(Vec2::X) * road.wide * 0.5)
            .collect();
        let place = |i: usize, share: f32| {
            let p = line[i] + side[i] * share;
            Vec3::new(p.x, track.terrain_height(p.x, p.y).0 + ROAD_LIFT, p.y)
        };
        let open = |i: usize| {
            [-1.0, 0.0, 1.0].iter().all(|share| {
                let p = line[i] + side[i] * *share;
                let located = track.locate(p.x, p.y, None);
                let sample = track.interpolated(located.index, located.blend);
                let away = Vec2::new(p.x - sample.pos.x, p.y - sample.pos.z).length();
                away > sample.reach[(located.d >= 0.0) as usize] + 0.3 && city.sea(p.x, p.y) < -2.0 && city.ground.holds(p.x, p.y, 8.0)
            })
        };
        let clear: Vec<bool> = (0..line.len()).map(open).collect();
        for i in 0..line.len() - 1 {
            if clear[i] && clear[i + 1] {
                for share in [[-1.0, -0.33], [-0.33, 0.33], [0.33, 1.0]] {
                    sheet.quad([place(i, share[0]), place(i, share[1]), place(i + 1, share[1]), place(i + 1, share[0])], TARMAC, 0.0);
                }
            }
        }
    }
}

fn water(city: &City) -> Chunk<GroundVertex> {
    let mut sheet = Sheet::new();
    let centre = (city.ground.low + city.ground.high()) * 0.5;
    let cells = 60;
    let place = |i: i32| {
        let t = i as f32 / cells as f32 * 2.0 - 1.0;
        t * mix(700.0, 20000.0, t.abs().powi(3))
    };
    for z in 0..=cells {
        for x in 0..=cells {
            sheet.put(Vec3::new(centre.x + place(x), 0.0, centre.y + place(z)), Vec3::Y, WATER, 0.0);
        }
    }
    let stride = cells as u32 + 1;
    for z in 0..cells as u32 {
        for x in 0..cells as u32 {
            let a = z * stride + x;
            sheet.indices.extend([a, a + stride, a + 1, a + 1, a + stride, a + stride + 1]);
        }
    }
    ground_chunk(sheet.vertices, sheet.indices)
}
