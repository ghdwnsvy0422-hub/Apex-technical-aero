use crate::mesh::{fingerprint, Mesh, Vertex};
use crate::teams::Shape;
use glam::Vec3;
use std::collections::HashMap;
use std::path::Path;

const SMALL: f32 = 0.02;
const FINER: f32 = 0.3;
const LINES: f32 = 1080.0;
const USUAL: f32 = 74.0 * std::f32::consts::PI / 180.0;

pub struct Level {
    pub cell: f32,
    pub pixels: f32,
}

pub const LEVELS: [Level; 2] = [Level { cell: 0.022, pixels: 1.35 }, Level { cell: 0.065, pixels: 1.35 }];

pub const INNER: [f32; 4] = [0.002, 0.005, 0.014, 0.04];
const INNER_PIXELS: f32 = 1.35;
const SHADED: f32 = 1.3;

fn pixel(distance: f32, fov: f32) -> f32 {
    2.0 * distance * (fov * 0.5).tan() / LINES
}

pub fn choose(distance: f32, fov: f32) -> usize {
    LEVELS.iter().take_while(|level| pixel(distance, fov) * level.pixels >= level.cell).count()
}

pub fn choose_inner(distance: f32, fov: f32) -> usize {
    INNER.iter().take_while(|cell| pixel(distance, fov) * INNER_PIXELS >= **cell).count()
}

pub fn choose_inner_shaded(texel: f32) -> usize {
    INNER.iter().take_while(|cell| texel * SHADED >= **cell).count().max(2)
}

pub fn choose_shaded(texel: f32) -> usize {
    LEVELS.iter().take_while(|level| texel * SHADED >= level.cell).count()
}

pub fn apparent(distance: f32, fov: f32) -> f32 {
    distance * ((fov * 0.5).tan() / (USUAL * 0.5).tan()).min(1.0)
}

pub fn name(shape: &Shape, cell: f32) -> String {
    format!("simpler_{:016x}_{:.1}", fingerprint(bytemuck::bytes_of(shape)), cell * 1000.0)
}

pub fn cached(folder: &Path, name: &str, full: &Mesh) -> Vec<Mesh> {
    cached_from(folder, name, || full.clone())
}

pub fn cached_from(folder: &Path, name: &str, full: impl FnOnce() -> Mesh) -> Vec<Mesh> {
    kept(folder, name, &LEVELS.map(|level| level.cell), full)
}

pub fn cached_inner(folder: &Path, name: &str, full: &Mesh) -> Vec<Mesh> {
    kept(folder, name, &INNER, || full.clone())
}

fn kept(folder: &Path, name: &str, cells: &[f32], full: impl FnOnce() -> Mesh) -> Vec<Mesh> {
    let names: Vec<String> = cells.iter().map(|cell| format!("{:.0}", cell * 1000.0)).collect();
    Mesh::cached(folder, &format!("{name}_{}", names.join("_")), || thinner(&full(), cells))
}

pub fn levels(full: &Mesh) -> Vec<Mesh> {
    thinner(full, &LEVELS.map(|level| level.cell))
}

fn thinner(full: &Mesh, cells: &[f32]) -> Vec<Mesh> {
    std::thread::scope(|scope| {
        let jobs: Vec<_> = cells.iter().map(|cell| scope.spawn(|| thinned(full, *cell))).collect();
        jobs.into_iter().map(|job| job.join().unwrap()).collect()
    })
}

#[derive(Default)]
struct Cluster {
    place: Vec3,
    normal: Vec3,
    uv: [f32; 2],
    cover: [f32; 3],
    weight: f32,
    material: u32,
}

fn hinge(uv: [f32; 2]) -> u32 {
    if (9.5..11.5).contains(&uv[0]) { uv[0].round() as u32 } else { 0 }
}

fn facing(normal: [f32; 3]) -> u32 {
    let sizes = normal.map(f32::abs);
    let axis = if sizes[0] >= sizes[1] && sizes[0] >= sizes[2] { 0 } else if sizes[1] >= sizes[2] { 1 } else { 2 };
    axis as u32 * 2 + (normal[axis] > 0.0) as u32
}

pub fn thinned(full: &Mesh, cell: f32) -> Mesh {
    let mut counts = [0usize; 256];
    full.vertices.iter().for_each(|vertex| counts[(vertex.material & 255) as usize] += 1);
    let small = (full.vertices.len() as f32 * SMALL) as usize;
    let cells = counts.map(|count| if count < small { cell * FINER } else { cell });
    let mut names = HashMap::new();
    let mut clusters: Vec<Cluster> = Vec::new();
    let places: Vec<u32> = full
        .vertices
        .iter()
        .map(|vertex| {
            let cell = cells[(vertex.material & 255) as usize];
            let key = (vertex.pos.map(|x| (x / cell).floor() as i32), vertex.material & 255, facing(vertex.normal), hinge(vertex.uv));
            let index = *names.entry(key).or_insert_with(|| {
                clusters.push(Cluster { material: vertex.material & 255, ..Default::default() });
                clusters.len() as u32 - 1
            });
            let cluster = &mut clusters[index as usize];
            cluster.place += Vec3::from(vertex.pos);
            cluster.normal += Vec3::from(vertex.normal);
            for (sum, own) in cluster.uv.iter_mut().zip(vertex.uv) {
                *sum += own;
            }
            for (k, sum) in cluster.cover.iter_mut().enumerate() {
                *sum += ((vertex.material >> (8 + 8 * k)) & 255) as f32;
            }
            cluster.weight += 1.0;
            index
        })
        .collect();
    let mut seen = std::collections::HashSet::new();
    let mut indices = Vec::new();
    for t in full.indices.chunks(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| places[i as usize]);
        if a == b || b == c || c == a {
            continue;
        }
        let turned = if a < b && a < c { [a, b, c] } else if b < c { [b, c, a] } else { [c, a, b] };
        if seen.insert(turned) {
            indices.extend(turned);
        }
    }
    let vertices = clusters
        .iter()
        .map(|cluster| {
            let mean = 1.0 / cluster.weight;
            let cover = cluster.cover.map(|sum| (sum * mean).round() as u32);
            Vertex {
                pos: (cluster.place * mean).into(),
                normal: cluster.normal.normalize_or(Vec3::Y).into(),
                uv: cluster.uv.map(|sum| sum * mean),
                material: cluster.material | cover[0] << 8 | cover[1] << 16 | cover[2] << 24,
            }
        })
        .collect();
    let mut mesh = Mesh { vertices, indices, ..Default::default() };
    mesh.optimize();
    mesh
}
