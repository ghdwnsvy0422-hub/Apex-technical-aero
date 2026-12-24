use crate::city::{edge_distance, inside, ring, Block, City, Grid, Landmark, Look, RawGrid, RawLandmark, Shape};
use crate::mesh::GroundVertex;
use crate::track::{mix, smoothstep, Track};
use crate::world::{ground_chunk, Chunk};
use glam::Vec2;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

macro_rules! scenes {
    ($($id:literal),* $(,)?) => { [$(($id, include_str!(concat!("../data/scenes/", $id, ".json")))),*] };
}

const GROUNDS: f32 = 160.0;
const OFFICE: f32 = 9.0;
const BUNDLED: [(&str, &str); 17] = scenes!(
    "melbourne", "shanghai", "suzuka", "bahrain", "montreal", "barcelona", "spielberg", "silverstone", "spa", "budapest", "zandvoort", "monza", "austin", "mexico", "interlagos", "lusail", "yas_marina",
);
const BANK: f32 = 70.0;
const STRIP: f32 = 42.0;
const EDGE: f32 = 240.0;
const BESIDE: f32 = 160.0;
const OVERHANG: f32 = 24.0;
const JOINED: f32 = 40.0;

#[derive(Deserialize)]
struct RawArea {
    outer: Vec<[f32; 2]>,
    holes: Vec<Vec<[f32; 2]>>,
}

#[derive(Deserialize)]
struct RawPlot {
    ring: Vec<[f32; 2]>,
    tall: f32,
    look: Look,
}

#[derive(Deserialize)]
struct Raw {
    lakes: Vec<RawArea>,
    woods: Vec<RawArea>,
    trees: Vec<[f32; 2]>,
    buildings: Vec<RawPlot>,
    #[serde(default)]
    skyline: Vec<RawPlot>,
    ground: RawGrid,
    far: RawGrid,
}

static LANDMARKS: LazyLock<HashMap<String, Vec<RawLandmark>>> = LazyLock::new(|| serde_json::from_str(include_str!("../data/landmarks.json")).expect("bundled landmarks are valid"));

pub struct Area {
    outer: Vec<Vec2>,
    holes: Vec<Vec<Vec2>>,
    low: Vec2,
    high: Vec2,
}

impl Area {
    fn new(raw: RawArea) -> Area {
        let outer = ring(raw.outer);
        let (low, high) = outer.iter().fold((Vec2::MAX, Vec2::MIN), |(low, high), p| (low.min(*p), high.max(*p)));
        Area { outer, holes: raw.holes.into_iter().map(ring).filter(|hole| hole.len() > 2).collect(), low, high }
    }

    fn close(&self, p: Vec2, margin: f32) -> bool {
        p.cmpge(self.low - margin).all() && p.cmple(self.high + margin).all()
    }

    pub fn holds(&self, p: Vec2) -> bool {
        self.close(p, 0.0) && inside(&self.outer, p) && !self.holes.iter().any(|hole| inside(hole, p))
    }

    pub fn depth(&self, p: Vec2) -> f32 {
        let away = self.holes.iter().map(|hole| edge_distance(hole, p)).fold(edge_distance(&self.outer, p), f32::min);
        if self.holds(p) { away } else { -away }
    }
}

pub struct Lake {
    pub area: Area,
    pub level: f32,
}

pub struct Scene {
    pub lakes: Vec<Lake>,
    pub woods: Vec<Area>,
    pub trees: Vec<Vec2>,
    pub town: City,
    ground: Grid,
    far: Grid,
}

impl Scene {
    pub fn settle(track: &mut Track) {
        let Some((_, text)) = BUNDLED.iter().find(|(known, _)| *known == track.id) else { return };
        let raw: Raw = serde_json::from_str(text).expect("bundled scene is valid");
        let mut scene = Scene {
            lakes: Vec::new(),
            woods: raw.woods.into_iter().map(Area::new).collect(),
            trees: raw.trees.into_iter().map(|[x, y]| Vec2::new(x, -y)).collect(),
            town: City::settlement(Vec::new(), Vec::new()),
            ground: Grid::new(raw.ground),
            far: Grid::new(raw.far),
        };
        track.scene = Some(Arc::new(scene.bare()));
        let mut lakes: Vec<Lake> = raw
            .lakes
            .into_iter()
            .map(Area::new)
            .filter(|area| area.outer.len() > 2)
            .map(|area| {
                let mut banks: Vec<(f32, f32)> = area.outer.iter().map(|p| track.terrain_height(p.x, p.y)).collect();
                banks.sort_by(|a, b| a.0.total_cmp(&b.0));
                let roadside = banks.iter().filter(|(_, nearest)| *nearest < 90.0).map(|(land, _)| land - 1.0).fold(f32::MAX, f32::min);
                let roads = track.samples.iter().step_by(4).filter(|s| {
                    let p = Vec2::new(s.pos.x, s.pos.z);
                    area.close(p, BESIDE) && area.depth(p) > -BESIDE
                });
                let road = roads.map(|s| s.pos.y - 1.6).fold(f32::MAX, f32::min);
                Lake { level: (banks[banks.len() / 10].0 - 0.5).min(roadside).min(road), area }
            })
            .collect();
        level_out(&mut lakes);
        scene.lakes = lakes;
        let landmarks: Vec<Landmark> = LANDMARKS.get(&track.id).into_iter().flatten().cloned().map(Landmark::from).collect();
        let hotel = |mark: &Landmark| {
            let feet = mark.ring.iter().map(|p| track.terrain_height(p.x, p.y).0);
            let (low, high) = feet.fold((f32::MAX, f32::MIN), |(low, high), y| (low.min(y), high.max(y)));
            Block::new(mark.ring.clone(), [low, high, mark.tall], Look::Glass)
        };
        let hotels: Vec<Block> = landmarks.iter().filter(|mark| mark.kind == Shape::Wing).filter_map(hotel).collect();
        let blocks = raw
            .buildings
            .into_iter()
            .chain(raw.skyline)
            .filter_map(|plot| {
                let ring = ring(plot.ring);
                let middle = ring.iter().sum::<Vec2>() / ring.len().max(1) as f32;
                if landmarks.iter().any(|mark| ring.iter().chain([&middle]).any(|p| mark.covers(*p, 1.0))) {
                    return None;
                }
                let mut away = f32::MAX;
                let feet = ring.iter().map(|p| {
                    let (land, nearest) = track.terrain_height(p.x, p.y);
                    away = away.min(nearest);
                    scene.shaped(*p, land, nearest)
                });
                let (low, high) = feet.fold((f32::MAX, f32::MIN), |(low, high), y| (low.min(y), high.max(y)));
                let flats = matches!(plot.look, Look::Old | Look::Balconies);
                let look = match () {
                    _ if !flats || away > GROUNDS && track.sand() < 0.5 => plot.look,
                    _ if plot.tall > OFFICE => Look::Glass,
                    _ => Look::Hall,
                };
                Block::new(ring, [low, high, plot.tall], look)
            })
            .chain(hotels)
            .collect();
        scene.town = City::settlement(blocks, landmarks);
        track.scene = Some(Arc::new(scene));
    }

    fn bare(&self) -> Scene {
        Scene { lakes: Vec::new(), woods: Vec::new(), trees: Vec::new(), town: City::settlement(Vec::new(), Vec::new()), ground: self.ground.clone(), far: self.far.clone() }
    }

    pub fn land(&self, p: Vec2, roadside: f32, nearest: f32) -> f32 {
        let (low, high) = (self.ground.low, self.ground.high());
        let margin = (p - low).min(high - p).min_element();
        let share = smoothstep(0.0, EDGE, margin);
        let real = mix(self.far.at(p.x, p.y), if share > 0.0 { self.ground.at(p.x, p.y) } else { 0.0 }, share);
        mix(roadside, real, smoothstep(STRIP, STRIP + 38.0, nearest))
    }

    pub fn shaped(&self, p: Vec2, land: f32, nearest: f32) -> f32 {
        let depths: Vec<(f32, f32)> = self.lakes.iter().filter(|lake| lake.area.close(p, BANK)).map(|lake| (lake.level, lake.area.depth(p))).collect();
        let shore = |height: f32, (level, depth): &(f32, f32)| {
            let bank = mix(level + 0.45, height, smoothstep(0.0, BANK, -depth));
            mix(height, bank, smoothstep(STRIP, STRIP + 14.0, nearest))
        };
        let beside = || depths.iter().filter(|(_, depth)| (-BANK..=0.0).contains(depth));
        let bank = beside().fold(land, shore);
        let banks = beside().map(|(level, depth)| mix(level + 0.35, bank, smoothstep(OVERHANG, BANK, -depth))).fold(bank, f32::max);
        depths.iter().filter(|(_, depth)| *depth > 0.0).fold(banks, |height, (level, depth)| height.min(level - 1.2 - (depth * 0.15).min(3.0)))
    }

    pub fn wooded(&self, p: Vec2) -> bool {
        self.woods.iter().any(|wood| wood.holds(p))
    }

    pub fn wet(&self, p: Vec2, room: f32) -> bool {
        self.lakes.iter().any(|lake| lake.area.close(p, room) && lake.area.depth(p) > -room)
    }

    pub fn free(&self, p: Vec2, room: f32) -> bool {
        !self.wet(p, room) && self.town.clear(p, room) && !self.town.landmarks.iter().any(|mark| mark.covers(p, room))
    }

    pub fn water(&self) -> Vec<Chunk<GroundVertex>> {
        self.lakes.iter().flat_map(sheet).collect()
    }
}

fn level_out(lakes: &mut [Lake]) {
    let joined = |a: &Lake, b: &Lake| a.area.outer.iter().any(|p| b.area.close(*p, JOINED) && b.area.depth(*p) > -JOINED);
    let pairs: Vec<(usize, usize)> = (0..lakes.len()).flat_map(|a| (0..lakes.len()).map(move |b| (a, b))).filter(|(a, b)| a != b && (joined(&lakes[*a], &lakes[*b]) || joined(&lakes[*b], &lakes[*a]))).collect();
    for _ in 0..lakes.len() {
        for (a, b) in &pairs {
            let level = lakes[*a].level.min(lakes[*b].level);
            (lakes[*a].level, lakes[*b].level) = (level, level);
        }
    }
}

fn sheet(lake: &Lake) -> Vec<Chunk<GroundVertex>> {
    const TILE: usize = 48;
    let area = &lake.area;
    let size = area.high - area.low;
    let cell = (size.max_element() / 90.0).clamp(5.0, 14.0);
    let (columns, rows) = (((size.x / cell).ceil() as usize) + 2, ((size.y / cell).ceil() as usize) + 2);
    let corner = |x: usize, z: usize| area.low + (Vec2::new(x as f32, z as f32) - 1.0) * cell;
    let mut chunks = Vec::new();
    for bz in (0..rows).step_by(TILE) {
        for bx in (0..columns).step_by(TILE) {
            let (mut vertices, mut indices) = (Vec::new(), Vec::new());
            for z in bz..(bz + TILE).min(rows) {
                for x in bx..(bx + TILE).min(columns) {
                    if area.depth(corner(x, z) + cell * 0.5) < -cell * 0.8 {
                        continue;
                    }
                    let base = vertices.len() as u32;
                    for (dx, dz) in [(0, 0), (0, 1), (1, 1), (1, 0)] {
                        let p = corner(x + dx, z + dz);
                        vertices.push(GroundVertex { pos: [p.x, lake.level, p.y], normal: [0.0, 1.0, 0.0], path: [crate::shore::WATER, 0.0, 0.0, 0.0], edge: [0.0; 4] });
                    }
                    indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
                }
            }
            if !indices.is_empty() {
                chunks.push(ground_chunk(vertices, indices));
            }
        }
    }
    chunks
}
