use crate::course::Side;
use crate::track::mix;
use glam::Vec2;
use serde::Deserialize;

const BUNDLED: [(&str, &str); 7] = [
    ("monaco", include_str!("../data/cities/monaco.json")),
    ("baku", include_str!("../data/cities/baku.json")),
    ("las_vegas", include_str!("../data/cities/las_vegas.json")),
    ("singapore", include_str!("../data/cities/singapore.json")),
    ("jeddah", include_str!("../data/cities/jeddah.json")),
    ("madrid", include_str!("../data/cities/madrid.json")),
    ("miami", include_str!("../data/cities/miami.json")),
];
const CELL: f32 = 24.0;
const FAR_SEA: f32 = 60.0;

#[derive(Deserialize)]
pub struct RawGrid {
    west: f32,
    south: f32,
    step: f32,
    columns: usize,
    heights: Vec<f32>,
}

#[derive(Deserialize)]
struct RawSea {
    outer: Vec<[f32; 2]>,
    holes: Vec<Vec<[f32; 2]>>,
}

#[derive(Deserialize)]
struct RawRoad {
    line: Vec<[f32; 2]>,
    wide: f32,
}

#[derive(Deserialize)]
struct RawBlock {
    ring: Vec<[f32; 2]>,
    low: f32,
    high: f32,
    tall: f32,
    kind: String,
    over: bool,
    look: Option<Look>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(try_from = "u8")]
pub enum Look {
    Old,
    Balconies,
    Glass,
    Hall,
}

impl TryFrom<u8> for Look {
    type Error = String;

    fn try_from(code: u8) -> Result<Look, String> {
        [Look::Old, Look::Balconies, Look::Glass, Look::Hall].get(code as usize).copied().ok_or(format!("{code}번 건물 양식은 없습니다."))
    }
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum Avenue {
    #[default]
    Palm,
    Tree,
}

#[derive(Deserialize)]
struct Raw {
    ground: RawGrid,
    far: RawGrid,
    sea: Vec<RawSea>,
    quays: Vec<Vec<[f32; 2]>>,
    piers: Vec<Vec<[f32; 2]>>,
    pools: Vec<Vec<[f32; 2]>>,
    parks: Vec<Vec<[f32; 2]>>,
    roads: Vec<RawRoad>,
    trees: Vec<[f32; 3]>,
    #[serde(default)]
    avenue: Avenue,
    #[serde(default)]
    flag: Flag,
    #[serde(default)]
    green: f32,
    #[serde(default)]
    landmarks: Vec<RawLandmark>,
    buildings: Vec<RawBlock>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum Flag {
    #[default]
    Monaco,
    Azerbaijan,
    UnitedStates,
    Singapore,
    SaudiArabia,
    Spain,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Sphere,
    Wheel,
    Lattice,
    Deck,
    Leaning,
    Flame,
    Stadium,
    Keep,
    Rampart,
    Dome,
    Pavilion,
    Veil,
    Banking,
    Wing,
    Bridge,
}

#[derive(Deserialize, Clone)]
pub struct RawLandmark {
    kind: Shape,
    #[serde(default)]
    at: [f32; 2],
    #[serde(default)]
    ring: Vec<[f32; 2]>,
    #[serde(default)]
    size: f32,
    tall: f32,
    #[serde(default)]
    turn: f32,
    #[serde(default)]
    from_m: f32,
    #[serde(default)]
    to_m: f32,
    #[serde(default = "Side::right")]
    side: Side,
}

pub struct Landmark {
    pub kind: Shape,
    pub at: Vec2,
    pub ring: Vec<Vec2>,
    pub size: f32,
    pub tall: f32,
    pub turn: f32,
    pub from_m: f32,
    pub to_m: f32,
    pub side: usize,
}

#[derive(Clone)]
pub struct Grid {
    pub low: Vec2,
    pub step: f32,
    pub columns: usize,
    pub rows: usize,
    heights: Vec<f32>,
}

impl Grid {
    pub fn new(raw: RawGrid) -> Grid {
        let rows = raw.heights.len() / raw.columns;
        let heights = raw.heights.chunks(raw.columns).rev().flatten().copied().collect();
        Grid { low: Vec2::new(raw.west, -raw.south - (rows - 1) as f32 * raw.step), step: raw.step, columns: raw.columns, rows, heights }
    }

    pub fn high(&self) -> Vec2 {
        self.low + Vec2::new((self.columns - 1) as f32, (self.rows - 1) as f32) * self.step
    }

    pub fn holds(&self, x: f32, z: f32, margin: f32) -> bool {
        let (low, high) = (self.low + margin, self.high() - margin);
        x >= low.x && x <= high.x && z >= low.y && z <= high.y
    }

    pub fn at(&self, x: f32, z: f32) -> f32 {
        let u = ((x - self.low.x) / self.step).clamp(0.0, self.columns as f32 - 1.001);
        let v = ((z - self.low.y) / self.step).clamp(0.0, self.rows as f32 - 1.001);
        let (i, k) = (u as usize, v as usize);
        let at = |i: usize, k: usize| self.heights[k * self.columns + i];
        let (u, v) = (u - i as f32, v - k as f32);
        mix(mix(at(i, k), at(i + 1, k), u), mix(at(i, k + 1), at(i + 1, k + 1), u), v)
    }
}

pub struct Block {
    pub ring: Vec<Vec2>,
    pub low: f32,
    pub high: f32,
    pub tall: f32,
    pub office: bool,
    pub grand: bool,
    pub over: bool,
    pub look: Option<Look>,
    pub centre: Vec2,
    pub reach: f32,
}

impl Block {
    pub fn new(ring: Vec<Vec2>, [low, high, tall]: [f32; 3], look: Look) -> Option<Block> {
        if ring.len() < 3 {
            return None;
        }
        let centre = ring.iter().sum::<Vec2>() / ring.len() as f32;
        let reach = ring.iter().map(|p| p.distance(centre)).fold(0.0, f32::max);
        Some(Block { ring, low, high, tall, office: false, grand: false, over: false, look: Some(look), centre, reach })
    }

    pub fn holds(&self, p: Vec2) -> bool {
        p.distance_squared(self.centre) <= self.reach * self.reach && inside(&self.ring, p)
    }

    pub fn away(&self, p: Vec2) -> f32 {
        if inside(&self.ring, p) { 0.0 } else { edge_distance(&self.ring, p) }
    }

    pub fn area(&self) -> f32 {
        area(&self.ring).abs()
    }
}

impl From<RawLandmark> for Landmark {
    fn from(l: RawLandmark) -> Landmark {
        Landmark { kind: l.kind, at: Vec2::new(l.at[0], -l.at[1]), ring: ring(l.ring), size: l.size, tall: l.tall, turn: l.turn.to_radians(), from_m: l.from_m, to_m: l.to_m, side: l.side.index() }
    }
}

impl Landmark {
    pub fn covers(&self, p: Vec2, room: f32) -> bool {
        match self.kind {
            Shape::Banking => self.ring.windows(2).any(|pair| segment_distance(pair[0], pair[1], p) < self.size * 0.5 + room),
            _ if self.ring.len() > 2 => inside(&self.ring, p) || edge_distance(&self.ring, p) < room,
            _ => self.at.distance(p) < self.size + room,
        }
    }
}

pub struct Road {
    pub line: Vec<Vec2>,
    pub wide: f32,
}

pub struct City {
    pub ground: Grid,
    pub far: Grid,
    pub quays: Vec<Vec<Vec2>>,
    pub piers: Vec<Vec<Vec2>>,
    pub pools: Vec<Vec<Vec2>>,
    pub parks: Vec<Vec<Vec2>>,
    lawns: Vec<(Vec2, Vec2)>,
    pub roads: Vec<Road>,
    pub trees: Vec<(Vec2, bool)>,
    pub avenue: Avenue,
    pub flag: Flag,
    pub green: f32,
    pub landmarks: Vec<Landmark>,
    pub blocks: Vec<Block>,
    sea: Vec<(Vec<Vec2>, Vec<Vec<Vec2>>)>,
    shore: Lookup,
    footprints: Lookup,
}

struct Lookup {
    low: Vec2,
    columns: usize,
    rows: usize,
    cells: Vec<Vec<u32>>,
    edges: Vec<(Vec2, Vec2)>,
}

impl Lookup {
    fn new(low: Vec2, high: Vec2) -> Lookup {
        let size = ((high - low) / CELL).ceil();
        let (columns, rows) = (size.x as usize + 1, size.y as usize + 1);
        Lookup { low, columns, rows, cells: vec![Vec::new(); columns * rows], edges: Vec::new() }
    }

    fn of(blocks: &[Block], low: Vec2, high: Vec2) -> Lookup {
        let mut found = Lookup::new(low, high);
        for (item, block) in blocks.iter().enumerate() {
            found.put(block.centre - block.reach, block.centre + block.reach, item as u32);
        }
        found
    }

    fn cell(&self, p: Vec2) -> (isize, isize) {
        let at = ((p - self.low) / CELL).floor();
        (at.x as isize, at.y as isize)
    }

    fn put(&mut self, a: Vec2, b: Vec2, item: u32) {
        let (from, to) = (self.cell(a.min(b)), self.cell(a.max(b)));
        for z in from.1.max(0)..=to.1.min(self.rows as isize - 1) {
            for x in from.0.max(0)..=to.0.min(self.columns as isize - 1) {
                self.cells[z as usize * self.columns + x as usize].push(item);
            }
        }
    }

    fn near(&self, p: Vec2, reach: isize) -> impl Iterator<Item = u32> + '_ {
        let (cx, cz) = self.cell(p);
        (cz - reach..=cz + reach)
            .filter(|z| (0..self.rows as isize).contains(z))
            .flat_map(move |z| (cx - reach..=cx + reach).filter(|x| (0..self.columns as isize).contains(x)).map(move |x| (x, z)))
            .flat_map(|(x, z)| self.cells[z as usize * self.columns + x as usize].iter().copied())
    }
}

pub fn area(ring: &[Vec2]) -> f32 {
    (0..ring.len()).map(|i| ring[i].perp_dot(ring[(i + 1) % ring.len()])).sum::<f32>() * 0.5
}

pub fn inside(ring: &[Vec2], p: Vec2) -> bool {
    let mut within = false;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            within = !within;
        }
    }
    within
}

pub fn segment_distance(a: Vec2, b: Vec2, p: Vec2) -> f32 {
    let along = b - a;
    let t = ((p - a).dot(along) / along.length_squared().max(1e-9)).clamp(0.0, 1.0);
    p.distance(a + along * t)
}

pub fn edge_distance(ring: &[Vec2], p: Vec2) -> f32 {
    (0..ring.len()).map(|i| segment_distance(ring[i], ring[(i + 1) % ring.len()], p)).fold(f32::MAX, f32::min)
}

pub fn triangulate(ring: &[Vec2]) -> Vec<[usize; 3]> {
    let turn = area(ring).signum();
    let mut left: Vec<usize> = (0..ring.len()).collect();
    let mut found = Vec::new();
    while left.len() > 3 {
        let n = left.len();
        let ear = (0..n).find(|&i| {
            let (a, b, c) = (ring[left[(i + n - 1) % n]], ring[left[i]], ring[left[(i + 1) % n]]);
            (b - a).perp_dot(c - b) * turn > 1e-6
                && left.iter().all(|&k| {
                    let p = ring[k];
                    p == a || p == b || p == c || [(a, b), (b, c), (c, a)].iter().any(|(u, v)| (*v - *u).perp_dot(p - *u) * turn < 0.0)
                })
        });
        let i = ear.unwrap_or(0);
        found.push([left[(i + n - 1) % n], left[i], left[(i + 1) % n]]);
        left.remove(i);
    }
    found.push([left[0], left[1], left[2]]);
    found
}

fn line(points: Vec<[f32; 2]>) -> Vec<Vec2> {
    points.into_iter().map(|[east, north]| Vec2::new(east, -north)).collect()
}

pub fn ring(points: Vec<[f32; 2]>) -> Vec<Vec2> {
    let mut ring = line(points);
    ring.dedup_by(|a, b| a.distance(*b) < 0.02);
    if ring.len() > 1 && ring[0].distance(ring[ring.len() - 1]) < 0.02 {
        ring.pop();
    }
    if area(&ring) < 0.0 {
        ring.reverse();
    }
    ring
}

impl City {
    pub fn named(id: &str) -> Option<City> {
        let (_, text) = BUNDLED.iter().find(|(known, _)| *known == id)?;
        let raw: Raw = serde_json::from_str(text).expect("bundled city is valid");
        let ground = Grid::new(raw.ground);
        let (low, high) = (ground.low, ground.high());
        let blocks: Vec<Block> = raw
            .buildings
            .into_iter()
            .filter_map(|b| {
                let ring = ring(b.ring);
                if ring.len() < 3 {
                    return None;
                }
                let centre = ring.iter().sum::<Vec2>() / ring.len() as f32;
                let reach = ring.iter().map(|p| p.distance(centre)).fold(0.0, f32::max);
                let office = matches!(b.kind.as_str(), "commercial" | "office");
                let grand = b.kind == "palace";
                Some(Block { ring, low: b.low, high: b.high, tall: b.tall, office, grand, over: b.over, look: b.look, centre, reach })
            })
            .collect();
        let quays: Vec<Vec<Vec2>> = raw.quays.into_iter().map(line).collect();
        let mut shore = Lookup::new(low, high);
        for quay in &quays {
            for pair in quay.windows(2) {
                let item = shore.edges.len() as u32;
                shore.edges.push((pair[0], pair[1]));
                shore.put(pair[0], pair[1], item);
            }
        }
        let footprints = Lookup::of(&blocks, low, high);
        let parks: Vec<Vec<Vec2>> = raw.parks.into_iter().map(ring).collect();
        Some(City {
            ground,
            far: Grid::new(raw.far),
            quays,
            piers: raw.piers.into_iter().map(line).collect(),
            pools: raw.pools.into_iter().map(ring).collect(),
            lawns: parks.iter().map(|ring| ring.iter().fold((Vec2::MAX, Vec2::MIN), |(low, high), p| (low.min(*p), high.max(*p)))).collect(),
            parks,
            roads: raw.roads.into_iter().map(|r| Road { line: line(r.line), wide: r.wide }).collect(),
            trees: raw.trees.into_iter().map(|[x, y, palm]| (Vec2::new(x, -y), palm > 0.5)).collect(),
            avenue: raw.avenue,
            flag: raw.flag,
            green: raw.green,
            landmarks: raw
                .landmarks
                .into_iter()
                .map(Landmark::from)
                .collect(),
            sea: raw.sea.into_iter().map(|s| (ring(s.outer), s.holes.into_iter().map(ring).collect())).collect(),
            blocks,
            shore,
            footprints,
        })
    }

    pub fn settlement(blocks: Vec<Block>, landmarks: Vec<Landmark>) -> City {
        let around = |pick: fn(Vec2, Vec2) -> Vec2, start: Vec2, out: f32| blocks.iter().fold(start, |far, b| pick(far, b.centre + b.reach * out));
        let (low, high) = (around(Vec2::min, Vec2::ZERO, -1.0), around(Vec2::max, Vec2::ONE, 1.0));
        let plain = || Grid { low, step: (high - low).max_element(), columns: 2, rows: 2, heights: vec![0.0; 4] };
        City {
            ground: plain(),
            far: plain(),
            quays: Vec::new(),
            piers: Vec::new(),
            pools: Vec::new(),
            parks: Vec::new(),
            lawns: Vec::new(),
            roads: Vec::new(),
            trees: Vec::new(),
            avenue: Avenue::Tree,
            flag: Flag::Monaco,
            green: 1.0,
            landmarks,
            sea: Vec::new(),
            shore: Lookup::new(low, low),
            footprints: Lookup::of(&blocks, low, high),
            blocks,
        }
    }

    pub fn height(&self, x: f32, z: f32) -> f32 {
        if self.ground.holds(x, z, 0.0) { self.ground.at(x, z) } else { self.far.at(x, z) }
    }

    pub fn sea(&self, x: f32, z: f32) -> f32 {
        if !self.ground.holds(x, z, 0.0) {
            return if self.far.at(x, z) < 0.5 { FAR_SEA } else { -FAR_SEA };
        }
        let p = Vec2::new(x, z);
        let wet = self.sea.iter().any(|(outer, holes)| inside(outer, p) && !holes.iter().any(|hole| inside(hole, p)));
        let away = self.shore.near(p, 2).map(|i| self.shore.edges[i as usize]).map(|(a, b)| segment_distance(a, b, p)).fold(CELL * 2.0, f32::min);
        if wet { away } else { -away }
    }

    pub fn blocks_near(&self, p: Vec2) -> impl Iterator<Item = &Block> {
        self.footprints.near(p, 0).map(|i| &self.blocks[i as usize])
    }

    pub fn clear(&self, p: Vec2, room: f32) -> bool {
        let mut near = self.footprints.near(p, 1).map(|i| &self.blocks[i as usize]);
        !near.any(|b| p.distance(b.centre) < b.reach + room && b.away(p) < room)
    }

    pub fn park(&self, p: Vec2, soft: f32) -> f32 {
        let deep = |ring: &Vec<Vec2>| edge_distance(ring, p) * if inside(ring, p) { 1.0 } else { -1.0 };
        let near = |(low, high): &(Vec2, Vec2)| p.cmpge(*low - soft).all() && p.cmple(*high + soft).all();
        let within = self.parks.iter().zip(&self.lawns).filter(|(_, bounds)| near(bounds)).map(|(ring, _)| deep(ring)).fold(-soft, f32::max);
        (0.5 + 0.5 * within / soft).min(1.0)
    }
}
