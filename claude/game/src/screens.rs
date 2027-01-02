use crate::mesh::{material, Vertex};
use crate::track::Track;
use crate::world::Chunk;
use glam::{IVec3, Vec3};
use std::collections::{HashMap, HashSet};

const CELL: f32 = 0.5;
const PATCH: i32 = 16;
const TALLEST: f32 = 13.0;
const REACH: i32 = 2;
const STEEPEST_FLOOR: f32 = 0.7;
const SHORT: f32 = 1.4;
const THIN: [u32; 7] = [material::FENCE, material::GLASS, material::GALVANISED, material::STEEL, material::RAIL, material::LAMP, material::RED_LAMP];

#[derive(Clone, Default)]
pub struct Screens {
    cells: HashSet<[i16; 3]>,
}

fn cell(p: Vec3) -> IVec3 {
    (p / CELL).floor().as_ivec3()
}

fn named(at: IVec3) -> [i16; 3] {
    at.to_array().map(|k| k as i16)
}

impl Screens {
    pub fn new(track: &Track, props: &[Chunk<Vertex>]) -> Screens {
        let patch = |p: Vec3| (cell(p).x.div_euclid(PATCH), cell(p).z.div_euclid(PATCH));
        let mut watched: HashMap<(i32, i32), f32> = HashMap::new();
        for sample in &track.samples {
            let (x, z) = patch(sample.pos);
            for near in (-REACH..=REACH).flat_map(|i| (-REACH..=REACH).map(move |k| (x + i, z + k))) {
                let top = watched.entry(near).or_insert(f32::MIN);
                *top = top.max(sample.pos.y + TALLEST);
            }
        }
        let mut cells = HashSet::new();
        for chunk in props {
            for t in chunk.indices.chunks_exact(3) {
                let own = chunk.vertices[t[0] as usize].material & 255;
                let [a, b, c] = [t[0], t[1], t[2]].map(|k| Vec3::from(chunk.vertices[k as usize].pos));
                if THIN.contains(&own) {
                    continue;
                }
                if (b - a).cross(c - a).normalize_or(Vec3::Y).y.abs() > STEEPEST_FLOOR {
                    continue;
                }
                let steps = (a.distance(b).max(a.distance(c)).max(b.distance(c)) / (CELL * 0.8)).ceil().max(1.0) as usize;
                for i in 0..=steps {
                    for j in 0..=steps - i {
                        let (u, v) = (i as f32 / steps as f32, j as f32 / steps as f32);
                        let p = a + (b - a) * u + (c - a) * v;
                        if watched.get(&patch(p)).is_some_and(|top| p.y < *top) {
                            cells.insert(named(cell(p)));
                        }
                    }
                }
            }
        }
        Screens { cells }
    }

    pub fn of(cells: Vec<[i16; 3]>) -> Screens {
        Screens { cells: cells.into_iter().collect() }
    }

    pub fn cells(&self) -> Vec<[i16; 3]> {
        let mut cells: Vec<_> = self.cells.iter().copied().collect();
        cells.sort_unstable();
        cells
    }

    pub fn len(&self) -> usize {
        self.cells.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    pub fn hide(&self, eye: Vec3, target: Vec3) -> bool {
        let whole = eye.distance(target);
        let steps = (whole / (CELL * 0.8)).ceil() as usize;
        (0..steps).map(|k| k as f32 / steps as f32 * whole).take_while(|along| *along < whole - SHORT).any(|along| self.cells.contains(&named(cell(eye.lerp(target, along / whole)))))
    }

    pub fn crowd(&self, eye: Vec3, room: f32) -> bool {
        let reach = (room / CELL).ceil() as i32;
        let middle = cell(eye);
        (-reach..=reach).any(|x| (-reach..=reach).any(|y| (-reach..=reach).any(|z| {
            let at = middle + IVec3::new(x, y, z);
            self.cells.contains(&named(at)) && ((at.as_vec3() + 0.5) * CELL).distance(eye) < room
        })))
    }
}
