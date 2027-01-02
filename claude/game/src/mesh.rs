use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use crate::cockpit::{Fitting, FORE_ARM, UPPER_ARM};
use crate::teams::Shape;
use std::sync::atomic::{AtomicU32, Ordering};

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable, Debug)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub material: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable, Debug)]
pub struct GroundVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub path: [f32; 4],
    pub edge: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable, Debug)]
pub struct Particle {
    pub pos: [f32; 3],
    pub size: f32,
    pub velocity: [f32; 3],
    pub age: f32,
    pub life: f32,
    pub alpha: f32,
    pub seed: f32,
    pub kind: f32,
}

#[repr(C)]
struct NativeMesh {
    vertices: *const Vertex,
    indices: *const u32,
    vertex_count: u32,
    index_count: u32,
    vertex_capacity: u32,
    index_capacity: u32,
}

#[repr(C)]
struct OcclusionTree {
    hidden: [u8; 0],
}

struct SharedTree(*mut OcclusionTree);

unsafe impl Sync for SharedTree {}

extern "C" {
    fn apex_occlusion_tree(vertices: *const Vertex, indices: *const u32, index_count: u32) -> *mut OcclusionTree;
    fn apex_occlusion_bake(tree: *const OcclusionTree, vertices: *mut Vertex, count: u32, grounded: bool);
    fn apex_occlusion_free(tree: *mut OcclusionTree);
    fn apex_build_car(part: u32) -> *mut NativeMesh;
    fn apex_form(shape: *const Shape);
    fn apex_piece_count() -> u32;
    fn apex_sculpt(piece: u32, cell: f32, slab: u32, slabs: u32) -> *mut NativeMesh;
    fn apex_cockpit(job: u32, fittings: *const Fitting, count: u32, length: f32) -> *mut NativeMesh;
    fn apex_free_mesh(mesh: *mut NativeMesh);
    fn apex_optimize_vertex_cache(indices: *mut u32, index_count: u32, vertex_count: u32);
    fn apex_update_particles(particles: *mut Particle, count: u32, wind: *const [f32; 3], dt: f32) -> u32;
    fn apex_dent(vertices: *mut Vertex, count: u32, point: *const [f32; 3], push: *const [f32; 3], radius: f32);
}

pub fn update_particles(particles: &mut Vec<Particle>, wind: Vec3, dt: f32) {
    let alive = unsafe { apex_update_particles(particles.as_mut_ptr(), particles.len() as u32, &wind.into(), dt) };
    particles.truncate(alive as usize);
}

pub mod material {
    pub const HELMET: u32 = 4;
    pub const CONCRETE: u32 = 32;
    pub const GALVANISED: u32 = 33;
    pub const STEEL: u32 = 34;
    pub const FENCE: u32 = 35;
    pub const BOARD: u32 = 36;
    pub const CLADDING: u32 = 37;
    pub const GLASS: u32 = 38;
    pub const SEAT: u32 = 39;
    pub const BELT: u32 = 41;
    pub const ROOF: u32 = 42;
    pub const RED_LAMP: u32 = 43;
    pub const INTERIOR: u32 = 44;
    pub const SCREEN: u32 = 45;
    pub const WHITE: u32 = 46;
    pub const RED: u32 = 47;
    pub const DARK: u32 = 48;
    pub const SIGN: u32 = 49;
    pub const LAMP: u32 = 50;
    pub const TEAM: u32 = 51;
    pub const TYRES: u32 = 52;
    pub const FLOOR: u32 = 53;
    pub const PAVING: u32 = 54;
    pub const BIG_SCREEN: u32 = 55;
    pub const SKIN: u32 = 56;
    pub const FLOODLIGHT: u32 = 57;
    pub const FACADE: u32 = 58;
    pub const STUCCO: u32 = 59;
    pub const TILES: u32 = 60;
    pub const AWNING: u32 = 61;
    pub const FROND: u32 = 62;
    pub const HULL: u32 = 63;
    pub const QUAY: u32 = 64;
    pub const TUNNEL: u32 = 65;
    pub const TUBE: u32 = 66;
    pub const RAIL: u32 = 67;
    pub const GLOBE: u32 = 68;
    pub const EMBLEM: u32 = 69;
    pub const NEON: u32 = 70;
    pub const GILDED: u32 = 71;
    pub const CAST: u32 = 72;
    pub const SCORCHED: u32 = 73;
    pub const WOVEN: u32 = 74;
    pub const TURNED: u32 = 75;
    pub const GRAPHITE: u32 = 76;
}

#[derive(Default, Clone)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub people: Vec<crate::people::Person>,
}

pub fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))
}

impl Mesh {
    fn adopt(native: *mut NativeMesh) -> Mesh {
        let mut mesh = Mesh::default();
        unsafe {
            let view = &*native;
            if view.index_count > 0 {
                mesh.vertices = std::slice::from_raw_parts(view.vertices, view.vertex_count as usize).to_vec();
                mesh.indices = std::slice::from_raw_parts(view.indices, view.index_count as usize).to_vec();
            }
            apex_free_mesh(native);
        }
        mesh
    }

    fn append(&mut self, other: &Mesh) {
        let base = self.vertices.len() as u32;
        self.vertices.extend(&other.vertices);
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }

    fn weld(&mut self) {
        let mut names = HashMap::with_capacity(self.vertices.len());
        let mut kept = Vec::with_capacity(self.vertices.len());
        let places: Vec<u32> = self
            .vertices
            .iter()
            .map(|vertex| {
                *names.entry((vertex.pos.map(f32::to_bits), vertex.normal.map(f32::to_bits), vertex.material)).or_insert_with(|| {
                    kept.push(*vertex);
                    kept.len() as u32 - 1
                })
            })
            .collect();
        self.vertices = kept;
        self.indices.iter_mut().for_each(|i| *i = places[*i as usize]);
    }

    pub fn car_body(shape: &Shape, cell: f32) -> Mesh {
        static FORMING: Mutex<()> = Mutex::new(());
        let _held = FORMING.lock().unwrap_or_else(|e| e.into_inner());
        unsafe { apex_form(shape) };
        let threads = crate::host::thread::available_parallelism().map_or(4, |n| n.get()) as u32;
        let pieces = unsafe { apex_piece_count() };
        let slabs = threads * 3;
        let next = AtomicU32::new(0);
        let total = pieces * slabs + 5;
        let work = || {
            let mut own = Mesh::default();
            loop {
                let job = next.fetch_add(1, Ordering::Relaxed);
                if job >= total {
                    return own;
                }
                let native = unsafe {
                    if job < 5 {
                        apex_build_car(job)
                    } else {
                        apex_sculpt((job - 5) / slabs, cell, (job - 5) % slabs, slabs)
                    }
                };
                own.append(&Mesh::adopt(native));
            }
        };
        let mut mesh = Mesh::default();
        crate::host::thread::scope(|scope| {
            let jobs: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
            jobs.into_iter().for_each(|job| mesh.append(&job.join().unwrap()));
        });
        mesh.weld();
        mesh
    }

    pub fn car_wheel(index: u32) -> Mesh {
        let mut mesh = Mesh::adopt(unsafe { apex_build_car(5 + index) });
        mesh.optimize();
        mesh
    }

    pub fn bake_occlusion(&mut self, blockers: &[Mesh], grounded: bool) {
        let mut scene = self.clone();
        for blocker in blockers {
            let base = scene.vertices.len() as u32;
            scene.vertices.extend(&blocker.vertices);
            scene.indices.extend(blocker.indices.iter().map(|i| i + base));
        }
        let tree = unsafe {
            SharedTree(apex_occlusion_tree(scene.vertices.as_ptr(), scene.indices.as_ptr(), scene.indices.len() as u32))
        };
        let threads = crate::host::thread::available_parallelism().map_or(4, |n| n.get());
        let share = self.vertices.len().div_ceil(threads).max(1);
        crate::host::thread::scope(|scope| {
            for part in self.vertices.chunks_mut(share) {
                let tree = &tree;
                scope.spawn(move || unsafe { apex_occlusion_bake(tree.0, part.as_mut_ptr(), part.len() as u32, grounded) });
            }
        });
        unsafe { apex_occlusion_free(tree.0) }
    }

    pub fn cached(folder: &Path, name: &str, make: impl FnOnce() -> Vec<Mesh>) -> Vec<Mesh> {
        let path = folder.join(format!("{name}_{}.bin", env!("SHAPE_KEY")));
        if let Some(parts) = crate::host::fs::read(&path).ok().and_then(|bytes| Mesh::unpack(&bytes)) {
            return parts;
        }
        let parts = make();
        if crate::host::fs::create_dir_all(folder).is_ok() {
            if let Err(error) = crate::host::fs::write(&path, Mesh::pack(&parts)) {
                eprintln!("{}: {error}", path.display());
            }
        }
        parts
    }

    pub fn wheels(folder: &Path) -> Vec<Mesh> {
        Mesh::cached(folder, "wheels", || {
            let mut wheels: Vec<Mesh> = (0..4).map(Mesh::car_wheel).collect();
            wheels.iter_mut().for_each(|wheel| wheel.bake_occlusion(&[], false));
            wheels
        })
    }

    pub fn cockpit(folder: &Path, fittings: &[Fitting]) -> Vec<Mesh> {
        let key = fingerprint(bytemuck::cast_slice(fittings));
        Mesh::cached(folder, &format!("cockpit_{key:016x}"), || {
            let build = |job: u32| {
                let length = if job == 8 { FORE_ARM } else { UPPER_ARM };
                Mesh::adopt(unsafe { apex_cockpit(job, fittings.as_ptr(), fittings.len() as u32, length) })
            };
            let pieces: Vec<Mesh> = crate::host::thread::scope(|scope| {
                let jobs: Vec<_> = (0..9).map(|job| scope.spawn(move || build(job))).collect();
                jobs.into_iter().map(|job| job.join().unwrap()).collect()
            });
            let mut wheel = Mesh::default();
            pieces[..7].iter().for_each(|piece| wheel.append(piece));
            let mut parts = vec![wheel, pieces[7].clone(), pieces[8].clone()];
            for part in &mut parts {
                part.optimize();
                part.bake_occlusion(&[], false);
            }
            parts
        })
    }

    pub fn body(folder: &Path, shape: &Shape, cell: f32, wheels: &[Mesh]) -> Mesh {
        let key = fingerprint(bytemuck::bytes_of(shape));
        let name = format!("body_{key:016x}_{:.1}", cell * 1000.0);
        let parts = Mesh::cached(folder, &name, || {
            let mut body = Mesh::car_body(shape, cell);
            body.bake_occlusion(wheels, true);
            vec![body]
        });
        parts.into_iter().next().unwrap_or_default()
    }

    fn pack(parts: &[Mesh]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for part in parts {
            bytes.extend((part.vertices.len() as u32).to_le_bytes());
            bytes.extend((part.indices.len() as u32).to_le_bytes());
            bytes.extend(bytemuck::cast_slice::<_, u8>(&part.vertices));
            bytes.extend(bytemuck::cast_slice::<_, u8>(&part.indices));
        }
        bytes
    }

    fn unpack(mut bytes: &[u8]) -> Option<Vec<Mesh>> {
        let mut parts = Vec::new();
        while !bytes.is_empty() {
            let (head, rest) = bytes.split_at_checked(8)?;
            let vertices = u32::from_le_bytes(head[..4].try_into().ok()?) as usize * std::mem::size_of::<Vertex>();
            let indices = u32::from_le_bytes(head[4..].try_into().ok()?) as usize * 4;
            let (vertex_bytes, rest) = rest.split_at_checked(vertices)?;
            let (index_bytes, rest) = rest.split_at_checked(indices)?;
            parts.push(Mesh {
                people: Vec::new(),
                vertices: bytemuck::pod_collect_to_vec(vertex_bytes),
                indices: bytemuck::pod_collect_to_vec(index_bytes),
            });
            bytes = rest;
        }
        (!parts.is_empty()).then_some(parts)
    }

    pub fn moved(&self, offset: Vec3) -> Mesh {
        let mut mesh = self.clone();
        for vertex in &mut mesh.vertices {
            vertex.pos = (Vec3::from(vertex.pos) + offset).into();
        }
        mesh
    }

    pub fn optimize(&mut self) {
        unsafe {
            apex_optimize_vertex_cache(
                self.indices.as_mut_ptr(),
                self.indices.len() as u32,
                self.vertices.len() as u32,
            )
        }
    }

    pub fn dent(&mut self, point: Vec3, push: Vec3, radius: f32) {
        let count = self.vertices.len() as u32;
        unsafe { apex_dent(self.vertices.as_mut_ptr(), count, &point.into(), &push.into(), radius) }
    }

    pub fn quad(&mut self, corners: [Vec3; 4], uv: [Vec2; 4], material: u32) {
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or(Vec3::Y);
        let base = self.vertices.len() as u32;
        for (corner, uv) in corners.into_iter().zip(uv) {
            self.vertices.push(Vertex {
                pos: corner.into(),
                normal: normal.into(),
                uv: uv.into(),
                material,
            });
        }
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }

    pub fn panel(&mut self, corners: [Vec3; 4], material: u32) {
        let u = corners[0].distance(corners[1]);
        let v = corners[1].distance(corners[2]);
        let uv = [Vec2::ZERO, Vec2::new(u, 0.0), Vec2::new(u, v), Vec2::new(0.0, v)];
        self.quad(corners, uv, material);
    }

    pub fn block(&mut self, frame: Frame, low: Vec3, high: Vec3, material: u32) {
        let p = |x: f32, y: f32, z: f32| frame.at(Vec3::new(x, y, z));
        let (a, b) = (low, high);
        self.solid([
            p(a.x, a.y, b.z), p(b.x, a.y, b.z), p(b.x, b.y, b.z), p(a.x, b.y, b.z),
            p(a.x, a.y, a.z), p(b.x, a.y, a.z), p(b.x, b.y, a.z), p(a.x, b.y, a.z),
        ], material);
    }

    pub fn solid(&mut self, c: [Vec3; 8], material: u32) {
        for face in [[0, 1, 2, 3], [5, 4, 7, 6], [1, 5, 6, 2], [4, 0, 3, 7], [3, 2, 6, 7], [4, 5, 1, 0]] {
            self.panel(face.map(|k| c[k]), material);
        }
    }

    pub fn drum(&mut self, a: Vec3, b: Vec3, radius: f32, sides: u32, material: u32) {
        self.rod(a, b, radius, sides, material);
        let along = (b - a).normalize();
        let side = along.any_orthonormal_vector();
        let other = along.cross(side);
        for (centre, normal, turn) in [(a, -along, 1), (b, along, 0)] {
            let base = self.vertices.len() as u32;
            let mut push = |offset: Vec3, reach: f32| {
                self.vertices.push(Vertex { pos: (centre + offset).into(), normal: normal.into(), uv: [reach, -1.0], material });
            };
            push(Vec3::ZERO, 0.0);
            for i in 0..=sides {
                let (s, c) = (i as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
                push((side * c + other * s) * radius, 1.0);
            }
            self.indices.extend((0..sides).flat_map(|i| [base, base + 1 + i + turn, base + 2 + i - turn]));
        }
    }

    pub fn rod(&mut self, a: Vec3, b: Vec3, radius: f32, sides: u32, material: u32) {
        let along = (b - a).normalize();
        let side = along.any_orthonormal_vector();
        let other = along.cross(side);
        let base = self.vertices.len() as u32;
        let length = a.distance(b);
        for i in 0..=sides {
            let (s, c) = (i as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
            let normal = side * c + other * s;
            for (end, v) in [(a, 0.0), (b, length)] {
                self.vertices.push(Vertex {
                    pos: (end + normal * radius).into(),
                    normal: normal.into(),
                    uv: [i as f32 / sides as f32, v],
                    material,
                });
            }
        }
        for i in 0..sides {
            let k = base + i * 2;
            self.indices.extend([k, k + 2, k + 1, k + 1, k + 2, k + 3]);
        }
    }

    pub fn blob(&mut self, frame: Frame, centre: Vec3, radius: Vec3, rows: u32, columns: u32, uv: Vec2, material: u32) {
        let base = self.vertices.len() as u32;
        for r in 0..=rows {
            for c in 0..=columns {
                let (sb, cb) = ((r as f32 / rows as f32 - 0.5) * std::f32::consts::PI).sin_cos();
                let (sa, ca) = (c as f32 / columns as f32 * std::f32::consts::TAU).sin_cos();
                let unit = Vec3::new(ca * cb, sb, sa * cb);
                self.vertices.push(Vertex {
                    pos: frame.at(centre + unit * radius).into(),
                    normal: frame.turn((unit / radius).normalize()).into(),
                    uv: uv.into(),
                    material,
                });
            }
        }
        for r in 0..rows {
            for c in 0..columns {
                let k = base + r * (columns + 1) + c;
                let up = k + columns + 1;
                if r > 0 {
                    self.indices.extend([k, up, k + 1]);
                }
                if r + 1 < rows {
                    self.indices.extend([k + 1, up, up + 1]);
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct Frame {
    pub origin: Vec3,
    pub right: Vec3,
    pub back: Vec3,
}

impl Frame {
    pub fn at(&self, p: Vec3) -> Vec3 {
        self.origin + self.right * p.x + Vec3::Y * p.y + self.back * p.z
    }

    pub fn turn(&self, v: Vec3) -> Vec3 {
        self.right * v.x + Vec3::Y * v.y + self.back * v.z
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub low: Vec3,
    pub high: Vec3,
}

impl Bounds {
    pub fn around<'a>(points: impl Iterator<Item = &'a [f32; 3]>) -> Bounds {
        let mut bounds = Bounds { low: Vec3::splat(f32::MAX), high: Vec3::splat(f32::MIN) };
        for point in points {
            bounds.low = bounds.low.min(Vec3::from(*point));
            bounds.high = bounds.high.max(Vec3::from(*point));
        }
        bounds
    }

    pub fn touches(&self, matrix: &glam::Mat4) -> bool {
        let rows = matrix.transpose();
        let planes = [
            rows.w_axis + rows.x_axis,
            rows.w_axis - rows.x_axis,
            rows.w_axis + rows.y_axis,
            rows.w_axis - rows.y_axis,
            rows.w_axis - rows.z_axis,
            rows.z_axis,
        ];
        planes.iter().all(|plane| {
            let far = Vec3::new(
                if plane.x > 0.0 { self.high.x } else { self.low.x },
                if plane.y > 0.0 { self.high.y } else { self.low.y },
                if plane.z > 0.0 { self.high.z } else { self.low.z },
            );
            plane.truncate().dot(far) + plane.w >= 0.0
        })
    }
}
