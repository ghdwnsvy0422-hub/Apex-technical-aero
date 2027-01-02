use std::sync::atomic::{AtomicUsize, Ordering};
use crate::coat::{Coat, Use};
use crate::assets::{self, Ink, Pixels, Sky};
use crate::opening::Look;
use crate::outline::{self, Outline};
use crate::fans::Fans;
use crate::tarmac::Tarmac;
use crate::people::{Person, Skinned};
use crate::troupe::{Troupe, Watched};
use crate::cockpit::{self, Layout};
use crate::crew::{self, Works};
use crate::detail;
use crate::forge::{Forge, Moulds, Parts, Recipe, DEPTH, HDR};
use crate::light::{jitter, Effects, LampGrid, Time};
use crate::livery::{dressed, Paintwork, HEADER};
use crate::probe::{Probe, STAGES};
use crate::shop::Dress;
use crate::spray::{rainfall, Wet};
use crate::hall;
use crate::podium::PODIUM;
use crate::hud::{Hud, HudVertex, PANEL_SIZE};
use crate::marks::{Marks, COLUMNS, HALF_SPAN, ROWS};
use crate::mesh::{material, Bounds, GroundVertex, Mesh, Particle, Vertex};
use crate::race::grid_paint;
use crate::sim::wheel_centre;
use crate::assist::GUIDES;
use crate::soil::Soil;
use crate::skids::{Mark, Skids, CAPACITY};
use crate::scale::{Distant, SLACK};
use crate::track::Track;
use crate::workshop::Workshop;
use crate::world::{Chunk, Plant, PlantPatch, World};
use bytemuck::{Pod, Zeroable};
use crate::teams::{Season, Team};
use glam::{Mat4, Vec2, Vec3, Vec4};
use std::collections::HashMap;
use wgpu::util::DeviceExt;
use wgpu::*;

pub const COATS: [(&str, u32, u32, u32); 2] = [("", 3392, 1008, 8), ("_ground", 848, 252, 6)];
const SKY_SIZE: u32 = 256;
const CUBE_LEVELS: u32 = 7;
const BLOOM_LEVELS: usize = 6;
const CASCADE_ENDS: [f32; 4] = [0.0, 26.0, 130.0, 520.0];
const CAR_RADIUS: f32 = 3.1;
const OBJECT_STRIDE: u64 = 256;
const MAX_OBJECTS: u64 = 256;
const LEAP: f32 = 8.0;
const PARTS_PER_CAR: usize = 10;
const COCKPIT: usize = 1000;
const SIMPLER: usize = 10000;
const FULL: usize = 1000;
const FULL_KEPT: usize = 2;
const STAGED: u64 = 48 << 20;
const COCKPIT_DISTANCE: f32 = 40.0;
const OWN_PLAINNESS: f32 = 1.5;
const PANEL_LEVELS: u32 = 4;
const MAX_PARTICLES: u64 = 6656;
pub const MAX_HUD: u64 = 60_000;
const MAX_PANEL: u64 = 2000;
const NEAR: f32 = 0.1;
const MAX_NEAR_TREES: usize = 2048;
const SHADED_CARS: usize = 6;
const PHONE_COCKPIT: f32 = 12.0;
const PHONE_PAUSE: usize = 4;
const NOWHERE: Mat4 = Mat4::from_cols(Vec4::ZERO, Vec4::ZERO, Vec4::ZERO, Vec4::new(9.0, 9.0, 9.0, 1.0));
const TOP_SPEED: f32 = 90.0;
const NIGHT_GRADE: f32 = 0.3;
const INDOOR_EXPOSURE: f32 = 0.52;
const USUAL_EXPOSURE: f32 = 0.95;
const TALLEST: f32 = 28.0;

#[derive(Clone, Copy, Debug)]
pub struct Quality {
    pub shadow_size: u32,
    pub mirror_size: u32,
    pub scale: f32,
    pub capture_size: u32,
    pub capture_faces: u32,
    pub grass_distance: f32,
    pub view_distance: f32,
    pub tree_distance: f32,
    pub bare: bool,
    pub body_cell: f32,
    pub plainness: f32,
    pub skip: u32,
    pub sparing: bool,
    pub phone: bool,
    pub pixels: f32,
}

impl Quality {
    pub fn named(name: &str) -> Quality {
        match name {
            "draft" => Quality { shadow_size: 256, mirror_size: 96, scale: 0.5, capture_size: 64, capture_faces: 1, grass_distance: 0.0, view_distance: 260.0, tree_distance: 0.0, bare: true, body_cell: 0.05, plainness: 1.0, skip: 0, sparing: false, phone: false, pixels: f32::MAX },
            "phone" => Quality { grass_distance: 20.0, tree_distance: 0.0, plainness: 6.0, phone: true, pixels: 0.7e6, ..Quality::named("low") },
            "low" => Quality { shadow_size: 1024, mirror_size: 240, scale: 0.7, capture_size: 64, capture_faces: 1, grass_distance: 30.0, view_distance: 6000.0, tree_distance: 35.0, bare: false, body_cell: 0.0075, plainness: 2.8, skip: 1, sparing: true, phone: false, pixels: f32::MAX },
            "medium" => Quality { shadow_size: 2048, mirror_size: 360, scale: 0.85, capture_size: 128, capture_faces: 1, grass_distance: 55.0, view_distance: 6000.0, tree_distance: 70.0, bare: false, body_cell: 0.0075, plainness: 1.5, skip: 0, sparing: false, phone: false, pixels: f32::MAX },
            "ultra" => Quality { shadow_size: 4096, mirror_size: 800, scale: 1.25, capture_size: 256, capture_faces: 6, grass_distance: 85.0, view_distance: 6000.0, tree_distance: 150.0, bare: false, body_cell: 0.0075, plainness: 0.7, skip: 0, sparing: false, phone: false, pixels: f32::MAX },
            _ => Quality { shadow_size: 2048, mirror_size: 560, scale: 1.0, capture_size: 192, capture_faces: 2, grass_distance: 85.0, view_distance: 6000.0, tree_distance: 110.0, bare: false, body_cell: 0.0075, plainness: 1.0, skip: 0, sparing: false, phone: false, pixels: f32::MAX },
        }
    }
}

const COVER: usize = 12;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameData {
    view_proj: Mat4,
    previous_view_proj: Mat4,
    inverse_view_proj: Mat4,
    cascades: [Mat4; 4],
    cascade_ends: [f32; 4],
    cascade_texels: [f32; 4],
    eye: Vec4,
    sun_direction: Vec4,
    sun_colour: Vec4,
    irradiance: [[f32; 4]; 9],
    viewport: Vec4,
    options: Vec4,
    blob: Vec4,
    forward: Vec4,
    marks: Vec4,
    lens: Vec4,
    shades: [Mat4; SHADED_CARS],
    cover: [Vec4; COVER],
    hall: Vec4,
    runoff: Vec4,
    grid: Vec4,
    weather: Vec4,
    outline: [Vec4; outline::PAIRS],
    dots: [Vec4; outline::DOTS],
    tarmac: [Vec4; 2],
    fans: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ObjectData {
    model: Mat4,
    previous: Mat4,
    params: Vec4,
    soil: Vec4,
    pose: Vec4,
    flex: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PostData {
    inverse_view_proj: Mat4,
    view_proj: Mat4,
    size: Vec4,
    look: Vec4,
    extra: Vec4,
    grade: Vec4,
    focus: Vec4,
    cut: Vec4,
    beads: Vec4,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Glass {
    pub flare: f32,
    pub distance: f32,
    pub blur: f32,
    pub drops: f32,
    pub pillar: f32,
    pub visor: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    pub fov: f32,
}

fn closer(fov: f32) -> f32 {
    (0.466 / (fov * 0.5).tan()).clamp(1.0, 6.0)
}

#[derive(Clone, Copy)]
pub struct CarView {
    pub ghost: bool,
    pub body: Mat4,
    pub wheels: [Mat4; 4],
    pub spin: f32,
    pub heat: f32,
    pub braking: f32,
    pub team: usize,
    pub driver: usize,
    pub compound: f32,
    pub turn: f32,
    pub lights: f32,
    pub soil: Soil,
    pub wing: f32,
    pub broken: f32,
    pub lean: Vec3,
    pub speed: f32,
    pub squash: [f32; 4],
    pub shear: [f32; 4],
    pub worn: f32,
    pub left: bool,
}

pub struct Scene<'a> {
    pub camera: Camera,
    pub cars: &'a [CarView],
    pub particles: &'a [Particle],
    pub skids: &'a Skids,
    pub guide: &'a [Mark],
    pub dress: &'a Dress,
    pub time: f32,
    pub shutter: f32,
    pub start_lights: f32,
    pub refresh_reflections: bool,
    pub own: bool,
    pub mirrors: bool,
    pub glass: Glass,
    pub look: Look,
    pub fresh: bool,
    pub wet: Wet,
    pub works: &'a Works,
}

struct Draw {
    part: usize,
    offset: u32,
    bounds: Bounds,
    own: bool,
    ghost: bool,
}

#[derive(Clone)]
struct Span {
    vertices: Buffer,
    indices: Buffer,
    format: IndexFormat,
    solid: u32,
    count: u32,
    bounds: Bounds,
    from: f32,
    reach: f32,
    after_dark: bool,
}

struct Plants {
    buffer: Buffer,
    patches: Vec<(std::ops::Range<u32>, Bounds)>,
}

struct NearTrees {
    vertices: Buffer,
    indices: Buffer,
    shapes: Vec<(i32, std::ops::Range<u32>)>,
    patches: Vec<PlantPatch>,
    chosen: Buffer,
    counts: Vec<std::ops::Range<u32>>,
}

struct Pipelines {
    ground: RenderPipeline,
    object: RenderPipeline,
    tree: RenderPipeline,
    sky: RenderPipeline,
}

struct Targets {
    width: u32,
    height: u32,
    colour: TextureView,
    resolved: TextureView,
    steady: [TextureView; 2],
    focused: TextureView,
    level: [TextureView; 2],
    depth: TextureView,
    thin: TextureView,
    thin_depth: TextureView,
    ao_raw: TextureView,
    ao: TextureView,
    blurred: TextureView,
    bloom: Vec<TextureView>,
    main_group: Parts<BindGroup>,
    ao_group: [BindGroup; 2],
    puddle_group: [BindGroup; 2],
    puddle: TextureView,
    pour_groups: [BindGroup; 2],
    steady_group: [BindGroup; 2],
    focus_group: [BindGroup; 2],
    adapt_group: [BindGroup; 2],
    ao_blur_group: BindGroup,
    motion_group: BindGroup,
    shrink_groups: Vec<BindGroup>,
    grow_groups: Vec<BindGroup>,
    compose_group: [BindGroup; 2],
}

struct Cube {
    levels: Vec<Vec<TextureView>>,
    whole: TextureView,
}

struct Shared {
    shadow_all: TextureView,
    shadow_sampler: Sampler,
    tiled: Sampler,
    clamped: Sampler,
    textures: Vec<TextureView>,
    paint: Buffer,
    coats: [(Texture, TextureView); 2],
    white: TextureView,
    open: TextureView,
    lamp_cells: Buffer,
    lamps: Buffer,
    blank_depth: TextureView,
    blank_shadow: TextureView,
    panel: TextureView,
    panel_levels: Vec<TextureView>,
    mirrors: TextureView,
    marks: TextureView,
}

pub struct Renderer {
    device: Device,
    queue: Queue,
    quality: Quality,
    layout: Parts<BindGroupLayout>,
    shared: Shared,
    sky: Sky,
    frame_buffer: Buffer,
    cascade_buffers: Vec<Buffer>,
    cascade_groups: Vec<Parts<BindGroup>>,
    cascade_views: Vec<TextureView>,
    face_buffers: Vec<Buffer>,
    face_groups: Vec<Parts<BindGroup>>,
    thin_group: Parts<BindGroup>,
    object_buffer: Buffer,
    object_group: BindGroup,
    main: Pipelines,
    capture: Pipelines,
    thin_ground: RenderPipeline,
    thin_object: RenderPipeline,
    thin_tree: RenderPipeline,
    thin_near_tree: RenderPipeline,
    near_tree: RenderPipeline,
    near_trees: NearTrees,
    troupe: Troupe,
    people: RenderPipeline,
    people_captured: RenderPipeline,
    thin_people: RenderPipeline,
    shadow_people: RenderPipeline,
    shadow_object: RenderPipeline,
    shadow_tree: RenderPipeline,
    blended: RenderPipeline,
    grass: RenderPipeline,
    puff: RenderPipeline,
    skid: RenderPipeline,
    skid_buffer: Buffer,
    skid_seen: u64,
    skid_count: u32,
    guide_buffer: Buffer,
    guide_count: u32,
    paintwork: Paintwork,
    dressed: Option<(usize, Dress)>,
    grid_paint: Vec4,
    outline: Outline,
    tarmac: Tarmac,
    fans: Vec4,
    runoff: Vec4,
    hall: Vec4,
    pub share: f32,
    lens: f32,
    pub probing: bool,
    probe: Option<Probe>,
    ao_pipeline: RenderPipeline,
    puddle_pipeline: RenderPipeline,
    pour_pipelines: [RenderPipeline; 2],
    ao_blur_pipeline: RenderPipeline,
    motion_pipeline: RenderPipeline,
    steady_pipeline: RenderPipeline,
    focus_pipeline: RenderPipeline,
    adapt_pipeline: RenderPipeline,
    from_map: RenderPipeline,
    sky_raw: Cube,
    time: Time,
    pub effects: Effects,
    settled: usize,
    middle: Distant,
    distant: Distant,
    frames: usize,
    clock: f32,
    shrink_pipeline: RenderPipeline,
    grow_pipeline: RenderPipeline,
    compose_pipeline: RenderPipeline,
    overlay_pipeline: RenderPipeline,
    shrink_cube: RenderPipeline,
    soften_cube: RenderPipeline,
    post_buffer: Buffer,
    sky_cube: Cube,
    near_raw: Cube,
    near_cube: Cube,
    capture_depth: TextureView,
    near_ready: bool,
    next_face: usize,
    ground_spans: Vec<Span>,
    prop_spans: Vec<Span>,
    car_spans: HashMap<usize, Span>,
    workshop: Workshop<Vec<(usize, Span)>>,
    bays: Vec<CarView>,
    spoiled: Vec<usize>,
    whole: Vec<usize>,
    cloth: Vec<TextureView>,
    arrivals: usize,
    drawn: AtomicUsize,
    season: Season,
    trees: Plants,
    grass_plants: Plants,
    particle_buffer: Buffer,
    overlay_buffer: Buffer,
    overlay_uniform: Buffer,
    overlay_group: BindGroup,
    mirror_buffers: Vec<Buffer>,
    mirror_groups: Vec<Parts<BindGroup>>,
    mirror_depth: TextureView,
    panel_pipeline: RenderPipeline,
    panel_buffer: Buffer,
    panel_group: BindGroup,
    panel_shrink: Vec<BindGroup>,
    pub hud: Hud,
    targets: Option<Targets>,
    previous_view_proj: Mat4,
    previous_objects: Vec<Mat4>,
    grid_line: f32,
    half_width: f32,
    cover: [Vec4; COVER],
    marks: Vec4,
}

pub(crate) fn texture(device: &Device, width: u32, height: u32, layers: u32, levels: u32, samples: u32, format: TextureFormat, usage: TextureUsages) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d { width, height, depth_or_array_layers: layers },
        mip_level_count: levels,
        sample_count: samples,
        dimension: TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

pub(crate) fn write_level(queue: &Queue, target: &Texture, level: u32, layer: u32, width: u32, height: u32, bytes: u32, data: &[u8]) {
    queue.write_texture(
        TexelCopyTextureInfo {
            texture: target,
            mip_level: level,
            origin: Origin3d { x: 0, y: 0, z: layer },
            aspect: TextureAspect::All,
        },
        data,
        TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * bytes), rows_per_image: Some(height) },
        Extent3d { width, height, depth_or_array_layers: 1 },
    );
}

pub(crate) fn upload(device: &Device, queue: &Queue, pixels: &Pixels, format: TextureFormat) -> TextureView {
    let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    let target = texture(device, pixels.width, pixels.height, 1, pixels.levels.len() as u32, 1, format, usage);
    for (level, data) in pixels.levels.iter().enumerate() {
        let (w, h) = ((pixels.width >> level).max(1), (pixels.height >> level).max(1));
        write_level(queue, &target, level as u32, 0, w, h, 4, data);
    }
    target.create_view(&Default::default())
}

pub(crate) fn settle(device: &Device, queue: &Queue) {
    queue.submit([]);
    let _ = device.poll(PollType::Wait);
}

fn halved(mut pixels: Pixels, times: u32) -> Pixels {
    pixels.levels.drain(..times as usize);
    Pixels { width: pixels.width >> times, height: pixels.height >> times, ..pixels }
}

fn upload_ink(device: &Device, queue: &Queue, ink: &Ink) -> TextureView {
    let mut levels = vec![ink.data.clone()];
    let (mut w, mut h) = (ink.width as usize, ink.height as usize);
    for _ in 1..6 {
        let source = levels.last().unwrap();
        let (nw, nh) = (w / 2, h / 2);
        let next = (0..nw * nh)
            .map(|k| {
                let (x, y) = (k % nw * 2, k / nw * 2);
                let total: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                    .iter()
                    .map(|(dx, dy)| source[(y + dy) * w + x + dx] as u32)
                    .sum();
                (total / 4) as u8
            })
            .collect();
        levels.push(next);
        (w, h) = (nw, nh);
    }
    let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    let target = texture(device, ink.width, ink.height, 1, levels.len() as u32, 1, TextureFormat::R8Unorm, usage);
    for (level, data) in levels.iter().enumerate() {
        write_level(queue, &target, level as u32, 0, ink.width >> level, ink.height >> level, 1, data);
    }
    target.create_view(&Default::default())
}

fn cover(track: &Track) -> [Vec4; COVER] {
    let mut points = [Vec4::ZERO; COVER];
    if let Some(tunnel) = track.surroundings.tunnel {
        let long = tunnel.to_m - tunnel.from_m;
        for (i, point) in points.iter_mut().enumerate() {
            *point = track.at(tunnel.from_m + long * i as f32 / (COVER - 1) as f32).pos.extend(0.0);
        }
        points[0].w = track.half_width + 6.0;
        points[1].w = long;
    }
    points
}

fn marks_texture(device: &Device, queue: &Queue, marks: &Marks) -> Texture {
    let levels = 8;
    let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    let target = texture(device, COLUMNS as u32, ROWS as u32, marks.layers as u32, levels, 1, TextureFormat::Rg8Unorm, usage);
    for (layer, base) in marks.data.chunks(COLUMNS * ROWS * 2).enumerate() {
        let mut data = base.to_vec();
        for level in 0..levels {
            let (w, h) = (COLUMNS >> level, ROWS >> level);
            write_level(queue, &target, level, layer as u32, w as u32, h as u32, 2, &data);
            data = crate::marks::halved(&data, w, h);
        }
    }
    target
}

fn cube(device: &Device, size: u32, levels: u32) -> Cube {
    let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT;
    let target = texture(device, size, size, 6, levels, 1, HDR, usage);
    let level_views = (0..levels)
        .map(|level| {
            (0..6)
                .map(|face| {
                    target.create_view(&TextureViewDescriptor {
                        dimension: Some(TextureViewDimension::D2),
                        base_mip_level: level,
                        mip_level_count: Some(1),
                        base_array_layer: face,
                        array_layer_count: Some(1),
                        ..Default::default()
                    })
                })
                .collect()
        })
        .collect();
    let whole = target.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..Default::default() });
    Cube { levels: level_views, whole }
}

fn cube_level(cube: &Cube, level: usize) -> TextureView {
    cube.levels[level][0].texture().create_view(&TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        base_mip_level: level as u32,
        mip_level_count: Some(1),
        ..Default::default()
    })
}

fn face_axes(face: usize) -> [Vec3; 3] {
    let v = Vec3::new;
    match face {
        0 => [v(1.0, 0.0, 0.0), v(0.0, 0.0, -1.0), v(0.0, -1.0, 0.0)],
        1 => [v(-1.0, 0.0, 0.0), v(0.0, 0.0, 1.0), v(0.0, -1.0, 0.0)],
        2 => [v(0.0, 1.0, 0.0), v(1.0, 0.0, 0.0), v(0.0, 0.0, 1.0)],
        3 => [v(0.0, -1.0, 0.0), v(1.0, 0.0, 0.0), v(0.0, 0.0, -1.0)],
        4 => [v(0.0, 0.0, 1.0), v(1.0, 0.0, 0.0), v(0.0, -1.0, 0.0)],
        _ => [v(0.0, 0.0, -1.0), v(-1.0, 0.0, 0.0), v(0.0, -1.0, 0.0)],
    }
}

fn face_matrix(face: usize, eye: Vec3) -> Mat4 {
    let [forward, right, down] = face_axes(face);
    let row = |axis: Vec3| axis.extend(-axis.dot(eye));
    Mat4::from_cols(row(right), row(-down), Vec4::new(0.0, 0.0, 0.0, NEAR), row(forward)).transpose()
}

fn span<T: Pod>(device: &Device, vertices: &[T], indices: &[u32], solid: u32, bounds: Bounds) -> Span {
    let brief: Option<Vec<u16>> = (vertices.len() <= 1 << 16).then(|| indices.iter().map(|i| *i as u16).collect());
    let contents = brief.as_ref().map_or(bytemuck::cast_slice(indices), |brief| bytemuck::cast_slice(brief));
    Span {
        vertices: device.create_buffer_init(&util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(vertices), usage: BufferUsages::VERTEX }),
        indices: device.create_buffer_init(&util::BufferInitDescriptor { label: None, contents, usage: BufferUsages::INDEX }),
        format: if brief.is_some() { IndexFormat::Uint16 } else { IndexFormat::Uint32 },
        solid,
        count: indices.len() as u32,
        bounds,
        from: 0.0,
        reach: f32::MAX,
        after_dark: false,
    }
}

fn ground_span(device: &Device, chunk: &Chunk<GroundVertex>) -> Span {
    span(device, &chunk.vertices, &chunk.indices, chunk.indices.len() as u32, chunk.bounds)
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Slim {
    pos: [f32; 3],
    normal: [i16; 2],
    uv: [f32; 2],
    material: u32,
}

pub fn folded(normal: [f32; 3]) -> [i16; 2] {
    let n = Vec3::from(normal);
    let sum = n.abs().element_sum();
    if sum < 1e-12 {
        return [0, 0];
    }
    let flat = Vec2::new(n.x, n.y) / sum;
    let sign = |x: f32| if x < 0.0 { -1.0 } else { 1.0 };
    let flat = if n.z < 0.0 { (1.0 - Vec2::new(flat.y, flat.x).abs()) * Vec2::new(sign(flat.x), sign(flat.y)) } else { flat };
    flat.to_array().map(|x| (x.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16)
}

fn slim(vertices: &[Vertex]) -> Vec<Slim> {
    vertices.iter().map(|v| Slim { pos: v.pos, normal: folded(v.normal), uv: v.uv, material: v.material }).collect()
}

fn car_span(device: &Device, mesh: &Mesh) -> Span {
    let helmet = |t: &&[u32]| mesh.vertices[t[0] as usize].material & 255 == material::HELMET;
    let mut ordered: Vec<u32> = mesh.indices.chunks(3).filter(|t| !helmet(t)).flatten().copied().collect();
    let solid = ordered.len() as u32;
    ordered.extend(mesh.indices.chunks(3).filter(helmet).flatten());
    let bounds = Bounds::around(mesh.vertices.iter().map(|v| &v.pos));
    span(device, &slim(&mesh.vertices), &ordered, solid, bounds)
}

fn mesh_span(device: &Device, mesh: &Mesh) -> Span {
    object_span(device, &mesh.vertices, &mesh.indices, Bounds::around(mesh.vertices.iter().map(|v| &v.pos)))
}

fn object_span(device: &Device, vertices: &[Vertex], indices: &[u32], bounds: Bounds) -> Span {
    let see_through = |t: &&[u32]| matches!(vertices[t[0] as usize].material, material::FENCE | material::GLASS);
    let mut ordered: Vec<u32> = indices.chunks(3).filter(|t| !see_through(t)).flatten().copied().collect();
    let solid = ordered.len() as u32;
    ordered.extend(indices.chunks(3).filter(see_through).flatten());
    span(device, &slim(vertices), &ordered, solid, bounds)
}

fn plants(device: &Device, patches: &[PlantPatch]) -> Plants {
    let all: Vec<Plant> = patches.iter().flat_map(|patch| patch.plants.iter().copied()).collect();
    let mut start = 0;
    let ranges = patches
        .iter()
        .map(|patch| {
            let range = start..start + patch.plants.len() as u32;
            start = range.end;
            (range, patch.bounds)
        })
        .collect();
    let buffer = device.create_buffer_init(&util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(&all),
        usage: BufferUsages::VERTEX,
    });
    Plants { buffer, patches: ranges }
}

fn near_trees(device: &Device, patches: &[PlantPatch]) -> Result<NearTrees, String> {
    let (mut vertices, mut indices, mut shapes) = (Vec::new(), Vec::new(), Vec::new());
    for shape in assets::tree_shapes()? {
        let first = indices.len() as u32;
        indices.extend_from_slice(&shape.indices);
        shapes.push((vertices.len() as i32, first..indices.len() as u32));
        vertices.extend_from_slice(&shape.vertices);
    }
    let fixed = |contents: &[u8], usage| device.create_buffer_init(&util::BufferInitDescriptor { label: None, contents, usage });
    Ok(NearTrees {
        vertices: fixed(bytemuck::cast_slice(&vertices), BufferUsages::VERTEX),
        indices: fixed(bytemuck::cast_slice(&indices), BufferUsages::INDEX),
        shapes,
        patches: patches.iter().map(|p| PlantPatch { plants: p.plants.clone(), bounds: p.bounds }).collect(),
        chosen: device.create_buffer(&BufferDescriptor {
            label: None,
            size: (MAX_NEAR_TREES * std::mem::size_of::<Plant>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }),
        counts: Vec::new(),
    })
}

const GROUND_ATTRIBUTES: [VertexAttribute; 4] =
    vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x4];
const OBJECT_ATTRIBUTES: [VertexAttribute; 4] =
    vertex_attr_array![0 => Float32x3, 1 => Snorm16x2, 2 => Float32x2, 3 => Uint32];
const PLANT_ATTRIBUTES: [VertexAttribute; 3] = vertex_attr_array![0 => Float32x3, 1 => Float32, 2 => Float32x4];
const LEAF_ATTRIBUTES: [VertexAttribute; 4] = vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x2];
const ROOT_ATTRIBUTES: [VertexAttribute; 3] = vertex_attr_array![4 => Float32x3, 5 => Float32, 6 => Float32x4];
const PUFF_ATTRIBUTES: [VertexAttribute; 5] =
    vertex_attr_array![0 => Float32x3, 1 => Float32, 2 => Float32x3, 3 => Float32, 4 => Float32x4];
const SKID_ATTRIBUTES: [VertexAttribute; 4] = vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4];
const HUD_ATTRIBUTES: [VertexAttribute; 3] = vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4];

fn vertex_layout<T>(attributes: &[VertexAttribute], step_mode: VertexStepMode) -> VertexBufferLayout<'_> {
    VertexBufferLayout { array_stride: std::mem::size_of::<T>() as u64, step_mode, attributes }
}

const AIR: [u32; 15] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 16, 22, 25, 26, 27];
const USED: Parts<&[u32]> = Parts { things: &[10, 15, 17, 18, 19, 20, 21], nature: &[11, 12, 13, 14, 23, 24], people: &[] };

fn is_used(own: &[u32], binding: u32) -> bool {
    AIR.contains(&binding) || own.contains(&binding)
}

fn shared_layout(device: &Device, own: &[u32]) -> BindGroupLayout {
    let sampled = |dimension: TextureViewDimension, sample_type: TextureSampleType| BindingType::Texture {
        sample_type,
        view_dimension: dimension,
        multisampled: false,
    };
    let float = TextureSampleType::Float { filterable: true };
    let kinds = [
        BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
        sampled(TextureViewDimension::D2Array, TextureSampleType::Depth),
        BindingType::Sampler(SamplerBindingType::Comparison),
        BindingType::Sampler(SamplerBindingType::Filtering),
        BindingType::Sampler(SamplerBindingType::Filtering),
        sampled(TextureViewDimension::Cube, float),
        sampled(TextureViewDimension::Cube, float),
        sampled(TextureViewDimension::D2, float),
        sampled(TextureViewDimension::D2Array, float),
        sampled(TextureViewDimension::D2Array, float),
        sampled(TextureViewDimension::D2, float),
        sampled(TextureViewDimension::D2, float),
        sampled(TextureViewDimension::D2, float),
        sampled(TextureViewDimension::D2, float),
        sampled(TextureViewDimension::D2, TextureSampleType::Depth),
        sampled(TextureViewDimension::D2, float),
        BindingType::Buffer { ty: BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
        sampled(TextureViewDimension::D2Array, float),
        sampled(TextureViewDimension::D2Array, float),
        sampled(TextureViewDimension::D2, float),
        sampled(TextureViewDimension::D2, float),
        sampled(TextureViewDimension::D2, float),
        sampled(TextureViewDimension::D2Array, float),
        sampled(TextureViewDimension::D2, float),
        sampled(TextureViewDimension::D2, float),
        BindingType::Buffer { ty: BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
        BindingType::Buffer { ty: BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
        sampled(TextureViewDimension::D2, float),
    ];
    let entries: Vec<BindGroupLayoutEntry> = kinds
        .into_iter()
        .enumerate()
        .filter(|(binding, _)| is_used(own, *binding as u32))
        .map(|(binding, ty)| BindGroupLayoutEntry {
            binding: binding as u32,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("shared"), entries: &entries })
}

struct Variable<'a> {
    frame: &'a Buffer,
    shadow: &'a TextureView,
    sky: &'a TextureView,
    near: &'a TextureView,
    ao: &'a TextureView,
    depth: &'a TextureView,
    mirrors: &'a TextureView,
}

fn shared_group(device: &Device, layouts: &Parts<BindGroupLayout>, shared: &Shared, v: Variable) -> Parts<BindGroup> {
    let view = |view| BindingResource::TextureView(view);
    let resources = [
        v.frame.as_entire_binding(),
        view(v.shadow),
        BindingResource::Sampler(&shared.shadow_sampler),
        BindingResource::Sampler(&shared.tiled),
        BindingResource::Sampler(&shared.clamped),
        view(v.sky),
        view(v.near),
        view(v.ao),
        view(&shared.textures[0]),
        view(&shared.textures[1]),
        view(&shared.textures[2]),
        view(&shared.textures[3]),
        view(&shared.textures[4]),
        view(&shared.textures[5]),
        view(v.depth),
        view(&shared.textures[6]),
        shared.paint.as_entire_binding(),
        view(&shared.coats[0].1),
        view(&shared.coats[1].1),
        view(&shared.textures[7]),
        view(&shared.panel),
        view(v.mirrors),
        view(&shared.marks),
        view(&shared.textures[8]),
        view(&shared.textures[9]),
        shared.lamp_cells.as_entire_binding(),
        shared.lamps.as_entire_binding(),
        view(&shared.textures[10]),
    ];
    let entries: Vec<BindGroupEntry> = resources
        .into_iter()
        .enumerate()
        .map(|(binding, resource)| BindGroupEntry { binding: binding as u32, resource })
        .collect();
    let part = |layout, own: &[u32]| {
        let entries: Vec<BindGroupEntry> = entries.iter().filter(|entry| is_used(own, entry.binding)).cloned().collect();
        device.create_bind_group(&BindGroupDescriptor { label: None, layout, entries: &entries })
    };
    Parts { things: part(&layouts.things, USED.things), nature: part(&layouts.nature, USED.nature), people: part(&layouts.people, USED.people) }
}

fn group(device: &Device, pipeline: &RenderPipeline, entries: &[(u32, BindingResource)]) -> BindGroup {
    let entries: Vec<BindGroupEntry> = entries
        .iter()
        .map(|(binding, resource)| BindGroupEntry { binding: *binding, resource: resource.clone() })
        .collect();
    device.create_bind_group(&BindGroupDescriptor { label: None, layout: &pipeline.get_bind_group_layout(0), entries: &entries })
}

fn uniform(device: &Device, size: u64) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: None,
        size,
        usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn cube_uniform(device: &Device, face: usize, params: [f32; 4]) -> Buffer {
    let [forward, right, down] = face_axes(face);
    let data = [forward.extend(0.0), right.extend(0.0), down.extend(0.0), Vec4::from(params)];
    device.create_buffer_init(&util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&data), usage: BufferUsages::UNIFORM })
}

fn draw_to(encoder: &mut CommandEncoder, target: &TextureView, pipeline: &RenderPipeline, group: &BindGroup) {
    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
        color_attachments: &[Some(RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Store },
        })],
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..3, 0..1);
}

fn load_cloth(device: &Device, queue: &Queue, skip: u32) -> Result<Vec<TextureView>, String> {
    let mut surfaces: Result<(), String> = Ok(());
    let mut trees: Result<_, String> = Err(String::new());
    let mut logos = Err(String::new());
    let coat = Coat::of(device);
    let skip = skip.max(coat.pared());
    let next = AtomicUsize::new(0);
    let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    let covering = |used: Use| {
        let (format, size) = (coat.format(used), assets::SURFACE_SIZE >> skip);
        texture(device, size, size, assets::SURFACES.len() as u32, assets::SURFACE_LEVELS - skip, 1, format, usage)
    };
    let colours = covering(Use::Cover);
    let normals = covering(Use::Relief);
    let work = || -> Result<(), String> {
        loop {
            let layer = next.fetch_add(1, Ordering::Relaxed);
            let Some(name) = assets::SURFACES.get(layer) else { return Ok(()) };
            let made = assets::surface(name, coat)?;
            write_coat(queue, &colours, layer as u32, &made.colour, skip - coat.pared());
            write_coat(queue, &normals, layer as u32, &made.normal, skip - coat.pared());
            settle(device, queue);
        }
    };
    crate::host::thread::scope(|scope| {
        let threads = crate::host::thread::available_parallelism().map_or(4, |n| n.get());
        let jobs: Vec<_> = (0..threads).map(|_| scope.spawn(&work)).collect();
        let tree_job = scope.spawn(|| {
            let spans: Vec<f32> = serde_json::from_str(include_str!("../data/trees.json")).map_err(|error| error.to_string())?;
            Ok((crate::plates::trees(&assets::tree_shapes()?, &spans)?, assets::atlas("leaves")?))
        });
        let logo_job = scope.spawn(crate::logos::sheet);
        surfaces = jobs.into_iter().try_for_each(|job| job.join().unwrap());
        trees = tree_job.join().unwrap();
        logos = logo_job.join().unwrap();
    });
    surfaces?;
    let layered = |whole: &Texture| whole.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() });
    let ((tree_colour, tree_normal), (leaf_colour, leaf_normal)) = trees?;
    Ok(vec![
        layered(&colours),
        layered(&normals),
        upload(device, queue, &halved(tree_colour, skip), TextureFormat::Rgba8UnormSrgb),
        upload(device, queue, &halved(tree_normal, skip), TextureFormat::Rgba8Unorm),
        upload(device, queue, &halved(leaf_colour, skip), TextureFormat::Rgba8UnormSrgb),
        upload(device, queue, &halved(leaf_normal, skip), TextureFormat::Rgba8Unorm),
        upload(device, queue, &halved(logos?, skip), TextureFormat::Rgba8UnormSrgb),
    ])
}

fn load_textures(device: &Device, queue: &Queue, cloth: &[TextureView], paint_ink: &Ink, layout: &Layout, time: &Time, title: &str, street: bool) -> Result<(Vec<TextureView>, Sky), String> {
    let [colours, normals, trees, tree_normals, leaves, leaf_normals, logos] = cloth else { return Err("그림이 모자랍니다".into()) };
    let sky = Sky::load(time, street)?;
    let sky_map = texture(device, sky.width, sky.height, 1, 1, 1, TextureFormat::Rgb9e5Ufloat, TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST);
    write_level(queue, &sky_map, 0, 0, sky.width, sky.height, 4, bytemuck::cast_slice(&sky.packed));
    Ok((
        vec![
            colours.clone(),
            normals.clone(),
            upload_ink(device, queue, &assets::decals(title)?),
            trees.clone(),
            tree_normals.clone(),
            sky_map.create_view(&Default::default()),
            upload_ink(device, queue, paint_ink),
            upload(device, queue, &layout.legend()?, TextureFormat::Rgba8UnormSrgb),
            leaves.clone(),
            leaf_normals.clone(),
            logos.clone(),
        ],
        sky,
    ))
}

fn coat_array(device: &Device, width: u32, height: u32, layers: u32, levels: u32) -> (Texture, TextureView) {
    let format = Coat::of(device).format(Use::Paint);
    let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    let target = texture(device, width, height, layers, levels, 1, format, usage);
    let view = target.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() });
    (target, view)
}

pub(crate) fn write_coat(queue: &Queue, target: &Texture, layer: u32, sheet: &assets::Sheet, skip: u32) {
    let block = target.format().block_dimensions().0;
    let bytes = target.format().block_copy_size(None).unwrap();
    let mut at = 0;
    for level in 0..sheet.levels {
        let blocks = |size: u32| (size >> level).max(1).div_ceil(block);
        let (columns, rows) = (blocks(sheet.width), blocks(sheet.height));
        let size = (columns * rows * bytes) as usize;
        if level < skip {
            at += size;
            continue;
        }
        queue.write_texture(
            TexelCopyTextureInfo { texture: target, mip_level: level - skip, origin: Origin3d { x: 0, y: 0, z: layer }, aspect: TextureAspect::All },
            &sheet.data[at..at + size],
            TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(columns * bytes), rows_per_image: Some(rows) },
            Extent3d { width: columns * block, height: rows * block, depth_or_array_layers: 1 },
        );
        at += size;
    }
}

fn load_coat(device: &Device, queue: &Queue, coats: &[Texture; 2], team: usize, name: &str) -> Result<(), String> {
    let packing = Coat::of(device);
    crate::host::thread::scope(|scope| {
        let jobs: Vec<_> = COATS
            .iter()
            .enumerate()
            .flat_map(|(kind, coat)| ["right", "left"].into_iter().enumerate().map(move |(side, hand)| (kind, coat, side, hand)))
            .map(|(kind, &(suffix, width, height, levels), side, hand)| {
                let job = scope.spawn(move || assets::sheet(&format!("{name}_{hand}{suffix}"), (width, height), levels, packing));
                (job, kind, side, (width, height))
            })
            .collect();
        for (job, kind, side, size) in jobs {
            let sheet = joined(job)?;
            if (sheet.width, sheet.height) != size {
                return Err(format!("livery {name}: expected {size:?}"));
            }
            write_coat(queue, &coats[kind], (team * 2 + side) as u32, &sheet, 0);
        }
        Ok(())
    })
}

fn body_workshop(device: Device, queue: Queue, coats: [Texture; 2], teams: Vec<Team>, wheels: Vec<Mesh>, cell: f32, sparing: bool, phone: bool) -> Workshop<Vec<(usize, Span)>> {
    Workshop::new(move |wanted| {
        let folder = assets::folder().join("cache");
        let team = wanted % FULL;
        let (shape, slot) = (&teams[team].shape, 4 + team);
        let whole = || Mesh::body(&folder, shape, cell, &wheels);
        if wanted >= FULL {
            let made = vec![(slot, car_span(&device, &whole()))];
            settle(&device, &queue);
            return made;
        }
        let body = (!sparing).then(whole);
        let simpler = if phone {
            crate::phone::car(&folder, shape, cell, whole)
        } else {
            detail::cached_from(&folder, &detail::name(shape, cell), || body.clone().unwrap_or_else(whole))
        };
        if let Err(error) = load_coat(&device, &queue, &coats, team, &teams[team].sheet) {
            eprintln!("{error}");
        }
        let first = body.is_none() as usize;
        let made = body.iter().chain(&simpler).enumerate().map(|(k, mesh)| (slot + (k + first) * SIMPLER, car_span(&device, mesh))).collect();
        settle(&device, &queue);
        made
    })
}

fn joined<T>(handle: crate::host::thread::ScopedJoinHandle<T>) -> T {
    handle.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

pub fn scene_source() -> Result<String, String> {
    if let Ok(path) = std::env::var("APEX_SCENE_SHADER") {
        return crate::host::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"));
    }
    let pair = |back: &str, ink: &str| -> Result<String, String> {
        let show = |c: [f32; 3]| format!("vec3f({:.4}, {:.4}, {:.4})", c[0], c[1], c[2]);
        Ok(format!("Tones({}, {})", show(crate::livery::colour(back)?), show(crate::livery::colour(ink)?)))
    };
    let signs = assets::signs()?.iter().map(|sign| pair(&sign.back, &sign.ink)).collect::<Result<Vec<_>, _>>()?;
    let season = Season::load()?;
    let teams = season.teams.iter().map(|team| {
        let base = crate::livery::colour(&team.paint.base)?;
        let light = base[0] * 0.3 + base[1] * 0.6 + base[2] * 0.1;
        pair(&team.paint.base, if light > 0.30 { "#101114" } else { "#f2f2f2" })
    });
    let teams = teams.collect::<Result<Vec<_>, String>>()?;
    let trims = season.teams.iter().zip(&teams).map(|(team, tones)| {
        let c = crate::livery::colour(&team.paint.accent)?;
        let own = format!("vec3f({:.4}, {:.4}, {:.4})", c[0], c[1], c[2]);
        Ok(if team.paint.accent == team.paint.base { format!("{tones}.ink") } else { own })
    });
    let trims = trims.collect::<Result<Vec<String>, String>>()?;
    let table = |rows: &[String]| format!("array<Tones, {}>({})", rows.len(), rows.join(", "));
    let object_shader = include_str!("../shaders/object.wgsl").replace("SIGN_TONES", &table(&signs)).replace("TEAM_TONES", &table(&teams)).replace("TEAM_TRIMS", &format!("array<vec3f, {}>({})", trims.len(), trims.join(", "))).replace("GROUND_TONES", &crate::logos::table()?);
    let spans: Vec<f32> = serde_json::from_str(include_str!("../data/trees.json")).map_err(|e| e.to_string())?;
    let spans = spans.iter().map(|s| format!("{s:.3}")).collect::<Vec<_>>().join(", ");
    Ok([
        include_str!("../shaders/common.wgsl"),
        include_str!("../shaders/road.wgsl"),
        include_str!("../shaders/ground.wgsl"),
        &object_shader,
        &include_str!("../shaders/plants.wgsl").replace("SPANS", &spans),
        include_str!("../shaders/passes.wgsl"),
        include_str!("../shaders/trees.wgsl"),
        include_str!("../shaders/skids.wgsl"),
        include_str!("../shaders/particles.wgsl"),
        include_str!("../shaders/people.wgsl"),
    ]
    .join("\n"))
}

fn moulds(device: &Device) -> Result<Moulds, String> {
    let allowed = if cfg!(target_arch = "wasm32") { "diagnostic(off, derivative_uniformity);\n" } else { "" };
    let compile = |label: &str, source: &str| {
        let source = format!("{allowed}{source}");
        let checks = ShaderRuntimeChecks { force_loop_bounding: false, ..ShaderRuntimeChecks::checked() };
        unsafe { device.create_shader_module_trusted(ShaderModuleDescriptor { label: Some(label), source: ShaderSource::Wgsl(source.into()) }, checks) }
    };
    let scene_module = compile("scene", &scene_source()?);
    let post_module = compile("post", include_str!("../shaders/post.wgsl"));
    let cube_module = compile("cube", include_str!("../shaders/cube.wgsl"));
    let overlay_module = compile("overlay", include_str!("../shaders/overlay.wgsl"));

    let shared = Parts { things: shared_layout(device, USED.things), nature: shared_layout(device, USED.nature), people: shared_layout(device, USED.people) };
    let object_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("object"),
        entries: &[BindGroupLayoutEntry {
            binding: 0,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty: BindingType::Buffer {
                ty: BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: BufferSize::new(std::mem::size_of::<ObjectData>() as u64),
            },
            count: None,
        }],
    });
    let people_layout = crate::troupe::layout(device);
    let staged = |groups: &[&BindGroupLayout]| device.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: groups, push_constant_ranges: &[] });
    let staged = Parts {
        things: staged(&[&shared.things, &object_layout]),
        nature: staged(&[&shared.nature, &object_layout]),
        people: staged(&[&shared.people, &object_layout, &people_layout]),
    };
    Ok(Moulds { scene: scene_module, post: post_module, cube: cube_module, overlay: overlay_module, shared, object: object_layout, people: people_layout, staged })
}

#[derive(Clone, Copy, PartialEq)]
struct Cut {
    skip: u32,
    cell: f32,
    sparing: bool,
    phone: bool,
}

impl Cut {
    fn of(quality: &Quality) -> Cut {
        Cut { skip: quality.skip, cell: quality.body_cell, sparing: quality.sparing, phone: quality.phone }
    }
}

pub struct Kit {
    cut: Cut,
    cloth: Vec<TextureView>,
    coats: [(Texture, TextureView); 2],
    car_spans: HashMap<usize, Span>,
    workshop: Workshop<Vec<(usize, Span)>>,
    spoiled: Vec<usize>,
    whole: Vec<usize>,
}

impl Kit {
    fn suits(&self, quality: &Quality) -> bool {
        self.cut == Cut::of(quality)
    }

    pub fn bodies(&self) -> usize {
        self.car_spans.keys().filter(|part| (4..COCKPIT).contains(&(*part % SIMPLER))).count()
    }

    pub fn ready(forge: &Forge, kit: Option<Kit>, quality: &Quality) -> Result<Kit, String> {
        match kit.filter(|kit| kit.suits(quality)) {
            Some(kit) => Ok(kit),
            None => Kit::gather(forge, &Season::load()?, quality),
        }
    }

    fn gather(forge: &Forge, season: &Season, quality: &Quality) -> Result<Kit, String> {
        let (device, queue) = (&forge.device, &forge.queue);
        forge.enter("그림");
        let cloth = load_cloth(device, queue, quality.skip)?;
        let coats = COATS.map(|(_, width, height, levels)| coat_array(device, width, height, season.teams.len() as u32 * 2, levels));
        forge.enter("차");
        let cache = assets::folder().join("cache");
        let wheels = Mesh::wheels(&cache);
        let inside = Mesh::cockpit(&cache, &Layout::load()?.fittings()?);
        let car_spans = wheels.iter().enumerate().chain(inside.iter().enumerate().map(|(k, part)| (COCKPIT + k, part)));
        let mut car_spans: HashMap<usize, Span> = car_spans.map(|(k, part)| (k, mesh_span(device, part))).collect();
        for (k, wheel) in wheels.iter().enumerate() {
            let mut simpler = detail::cached(&cache, &format!("simpler_wheel_{k}"), wheel);
            simpler.extend(simpler.last().map(|mesh| detail::thinned(mesh, crate::phone::WHEEL)));
            for (level, mesh) in simpler.iter().enumerate() {
                car_spans.insert(k + (level + 1) * SIMPLER, mesh_span(device, mesh));
            }
        }
        for (k, part) in inside.iter().enumerate() {
            let mut simpler = detail::cached_inner(&cache, &format!("simpler_cockpit_{k}"), part);
            if quality.phone {
                simpler.push(detail::thinned(&simpler[1], crate::phone::INNER_CELL));
            }
            for (level, mesh) in simpler.iter().enumerate() {
                car_spans.insert(COCKPIT + k + (level + 1) * SIMPLER, mesh_span(device, mesh));
            }
        }
        car_spans.extend(crew::tools().iter().map(|(part, mesh)| (*part, mesh_span(device, mesh))));
        let wheels = wheels.iter().enumerate().map(|(k, wheel)| wheel.moved(wheel_centre(k))).collect();
        let sheets = [coats[0].0.clone(), coats[1].0.clone()];
        let workshop = body_workshop(device.clone(), queue.clone(), sheets, season.teams.clone(), wheels, quality.body_cell, quality.sparing, quality.phone);
        Ok(Kit { cut: Cut::of(quality), cloth, coats, car_spans, workshop, spoiled: Vec::new(), whole: Vec::new() })
    }
}

impl Renderer {
    pub fn new(forge: &Forge, kit: Option<Kit>, output: TextureFormat, world: &World, track: &Track, quality: Quality, time: &Time) -> Result<Renderer, String> {
        let (device, queue) = (forge.device.clone(), forge.queue.clone());
        let season = Season::load()?;
        let Kit { cloth, coats, car_spans, workshop, spoiled, whole, .. } = Kit::ready(forge, kit, &quality)?;
        forge.enter("서킷");
        let panel_layout = Layout::load()?;
        let paintwork = Paintwork::build(&season)?;
        let (textures, sky) = load_textures(&device, &queue, &cloth, &paintwork.ink, &panel_layout, time, &track.name, track.street)?;
        let paint = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("paint"),
            contents: bytemuck::cast_slice(&paintwork.data),
            usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        });
        let sampler = |address, filter, anisotropy| {
            device.create_sampler(&SamplerDescriptor {
                address_mode_u: address,
                address_mode_v: address,
                mag_filter: filter,
                min_filter: filter,
                mipmap_filter: filter,
                anisotropy_clamp: anisotropy,
                ..Default::default()
            })
        };
        let tiled = sampler(AddressMode::Repeat, FilterMode::Linear, 16);
        let clamped = sampler(AddressMode::ClampToEdge, FilterMode::Linear, 4);
        let shadow_sampler = device.create_sampler(&SamplerDescriptor {
            compare: Some(CompareFunction::LessEqual),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let bound = TextureUsages::TEXTURE_BINDING;
        let drawn = TextureUsages::RENDER_ATTACHMENT;
        let shadow = texture(&device, quality.shadow_size, quality.shadow_size, 4, 1, 1, DEPTH, bound | drawn);
        let cascade_views: Vec<TextureView> = (0..4)
            .map(|layer| {
                shadow.create_view(&TextureViewDescriptor {
                    dimension: Some(TextureViewDimension::D2),
                    base_array_layer: layer,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let dot = |bytes: [u8; 4]| device.create_texture_with_data(
            &queue,
            &TextureDescriptor {
                label: None,
                size: Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Rgba8Unorm,
                usage: bound,
                view_formats: &[],
            },
            Default::default(),
            &bytes,
        ).create_view(&Default::default());
        let blank = texture(&device, 1, 1, 1, 1, 1, DEPTH, bound | drawn);
        let array_view = TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() };
        let (panel_width, panel_height) = (PANEL_SIZE.x as u32, PANEL_SIZE.y as u32);
        let panel = texture(&device, panel_width, panel_height, 1, PANEL_LEVELS, 1, HDR, bound | drawn);
        let panel_levels = (0..PANEL_LEVELS)
            .map(|level| panel.create_view(&TextureViewDescriptor { base_mip_level: level, mip_level_count: Some(1), ..Default::default() }))
            .collect();
        let mirror_height = quality.mirror_size / 3;
        let mirrors = texture(&device, quality.mirror_size * 2, mirror_height, 1, 1, 1, HDR, bound | drawn);
        let mirror_depth = texture(&device, quality.mirror_size * 2, mirror_height, 1, 1, 1, DEPTH, drawn);
        let marks = marks_texture(&device, &queue, &world.marks);
        let lamps: Vec<_> = world.lamps.iter().chain(&world.hall.1).copied().collect();
        let (grid, lamps) = (LampGrid::new(&lamps), &lamps[..]);
        let fixed = |contents: &[u8]| device.create_buffer_init(&util::BufferInitDescriptor { label: None, contents, usage: BufferUsages::STORAGE });
        let shared = Shared {
            marks: marks.create_view(&array_view),
            panel: panel.create_view(&Default::default()),
            panel_levels,
            mirrors: mirrors.create_view(&Default::default()),
            shadow_all: shadow.create_view(&array_view),
            shadow_sampler,
            tiled,
            clamped,
            textures,
            paint,
            coats,
            white: dot([255; 4]),
            open: dot([0, 0, 0, 255]),
            lamp_cells: fixed(bytemuck::cast_slice(&grid.packed())),
            lamps: fixed(if lamps.is_empty() { &[0; 48] } else { bytemuck::cast_slice(lamps) }),
            blank_depth: blank.create_view(&Default::default()),
            blank_shadow: blank.create_view(&array_view),
        };

        let Moulds { scene: scene_module, post: post_module, cube: cube_module, overlay: overlay_module, shared: layout, object: object_layout, people: people_layout, staged } = forge.moulds(moulds)?;
        forge.enter("셰이더");
        let person_buffers = [
            vertex_layout::<Skinned>(&crate::troupe::SKINNED, VertexStepMode::Vertex),
            vertex_layout::<Person>(&crate::troupe::PERSON, VertexStepMode::Instance),
        ];
        let ground_buffers = [vertex_layout::<GroundVertex>(&GROUND_ATTRIBUTES, VertexStepMode::Vertex)];
        let object_buffers = [vertex_layout::<Slim>(&OBJECT_ATTRIBUTES, VertexStepMode::Vertex)];
        let plant_buffers = [vertex_layout::<Plant>(&PLANT_ATTRIBUTES, VertexStepMode::Instance)];
        let leaf_buffers = [
            vertex_layout::<[f32; 10]>(&LEAF_ATTRIBUTES, VertexStepMode::Vertex),
            vertex_layout::<Plant>(&ROOT_ATTRIBUTES, VertexStepMode::Instance),
        ];
        let puff_buffers = [vertex_layout::<Particle>(&PUFF_ATTRIBUTES, VertexStepMode::Instance)];
        let skid_buffers = [vertex_layout::<Mark>(&SKID_ATTRIBUTES, VertexStepMode::Instance)];
        let hud_buffers = [vertex_layout::<HudVertex>(&HUD_ATTRIBUTES, VertexStepMode::Vertex)];
        let base = || Recipe {
            layout: Some(&staged.nature),
            module: &scene_module,
            vertex: "ground_vertex",
            fragment: Some("ground_fragment"),
            buffers: &ground_buffers,
            target: Some(HDR),
            blend: None,
            depth: Some((CompareFunction::Greater, true)),
            samples: 4,
            cutout: false,
            mirrored: false,
            bias: (0, 0.0),
            alone: quality.sparing,
        };
        let family = |samples: u32, mirrored: bool| {
            crate::host::thread::scope(|scope| {
                let ground = scope.spawn(|| forge.pipeline(Recipe { samples, mirrored, ..base() }));
                let object = scope.spawn(|| forge.pipeline(Recipe { layout: Some(&staged.things), samples, mirrored, cutout: samples > 1, vertex: "object_vertex", fragment: Some(if samples > 1 { "object_fragment" } else { "object_captured" }), buffers: &object_buffers, ..base() }));
                let tree = scope.spawn(|| forge.pipeline(Recipe { samples, mirrored, cutout: samples > 1, vertex: "tree_vertex", fragment: Some("tree_fragment"), buffers: &plant_buffers, ..base() }));
                let sky = forge.pipeline(Recipe { samples, vertex: "sky_vertex", fragment: Some("sky_fragment"), buffers: &[], depth: Some((CompareFunction::GreaterEqual, false)), ..base() });
                Pipelines { ground: joined(ground), object: joined(object), tree: joined(tree), sky }
            })
        };
        let premultiplied = Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let person = |samples: u32, mirrored: bool| Recipe { layout: Some(&staged.people), samples, mirrored, cutout: samples > 1, vertex: "person_vertex", fragment: Some("person_fragment"), buffers: &person_buffers, ..base() };
        let (main, capture, near_tree, blended, grass, people, people_captured) = crate::host::thread::scope(|scope| {
            let main = scope.spawn(|| family(4, false));
            let capture = scope.spawn(|| family(1, true));
            let near_tree = scope.spawn(|| forge.pipeline(Recipe { cutout: true, vertex: "near_tree_vertex", fragment: Some("near_tree_fragment"), buffers: &leaf_buffers, ..base() }));
            let blended = scope.spawn(|| forge.pipeline(Recipe {
                layout: Some(&staged.things),
                vertex: "object_vertex",
                fragment: Some("object_blended"),
                buffers: &object_buffers,
                blend: premultiplied,
                depth: Some((CompareFunction::Greater, false)),
                ..base()
            }));
            let people = scope.spawn(|| forge.pipeline(person(4, false)));
            let captured = scope.spawn(|| forge.pipeline(person(1, true)));
            let grass = forge.pipeline(Recipe { vertex: "grass_vertex", fragment: Some("grass_fragment"), buffers: &plant_buffers, ..base() });
            (joined(main), joined(capture), joined(near_tree), joined(blended), grass, joined(people), joined(captured))
        });
        let thin = |layout, vertex, fragment, buffers| forge.pipeline(Recipe { layout: Some(layout), samples: 1, vertex, fragment: Some(fragment), buffers, ..base() });
        let shadow_recipe = |layout, vertex, fragment, buffers| {
            forge.pipeline(Recipe {
                layout: Some(layout),
                samples: 1,
                vertex,
                fragment,
                buffers,
                target: None,
                depth: Some((CompareFunction::LessEqual, true)),
                bias: (2, 1.6),
                ..base()
            })
        };
        let screen = |module, vertex, fragment, target| {
            forge.pipeline(Recipe { layout: None, module, vertex, fragment: Some(fragment), buffers: &[], target: Some(target), depth: None, samples: 1, ..base() })
        };
        let post = |fragment, target| screen(&post_module, "screen_vertex", fragment, target);
        let ao_format = HDR;
        let from_map = screen(&cube_module, "cube_vertex", "from_map", HDR);
        let shrink_cube = screen(&cube_module, "cube_vertex", "shrink_cube", HDR);
        let soften_cube = screen(&cube_module, "cube_vertex", "soften_cube", HDR);
        let overlay = |target| {
            forge.pipeline(Recipe {
                layout: None,
                module: &overlay_module,
                vertex: "overlay_vertex",
                fragment: Some("overlay_fragment"),
                buffers: &hud_buffers,
                target: Some(target),
                blend: Some(BlendState::ALPHA_BLENDING),
                depth: None,
                samples: 1,
                ..base()
            })
        };
        let (overlay_pipeline, panel_pipeline) = (overlay(output), overlay(HDR));
        let shrink_pipeline = post("shrink_fragment", HDR);

        let sky_raw = cube(&device, SKY_SIZE, CUBE_LEVELS);
        let sky_cube = cube(&device, SKY_SIZE, CUBE_LEVELS);
        let near_raw = cube(&device, quality.capture_size, CUBE_LEVELS);
        let near_cube = cube(&device, quality.capture_size, CUBE_LEVELS);

        let frame_size = std::mem::size_of::<FrameData>() as u64;
        let frame_buffer = uniform(&device, frame_size);
        let cascade_buffers: Vec<Buffer> = (0..4).map(|_| uniform(&device, frame_size)).collect();
        let face_buffers: Vec<Buffer> = (0..6).map(|_| uniform(&device, frame_size)).collect();
        let quiet = |frame, shadow| {
            shared_group(&device, &layout, &shared, Variable {
                frame,
                shadow,
                sky: &sky_cube.whole,
                near: &sky_cube.whole,
                ao: &shared.open,
                depth: &shared.blank_depth,
                mirrors: &shared.white,
            })
        };
        let cascade_groups = cascade_buffers.iter().map(|b| quiet(b, &shared.blank_shadow)).collect();
        let face_groups = face_buffers.iter().map(|b| quiet(b, &shared.shadow_all)).collect();
        let thin_group = quiet(&frame_buffer, &shared.shadow_all);
        let object_buffer = uniform(&device, OBJECT_STRIDE * MAX_OBJECTS);
        let object_group = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &object_layout,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: BindingResource::Buffer(BufferBinding {
                    buffer: &object_buffer,
                    offset: 0,
                    size: BufferSize::new(std::mem::size_of::<ObjectData>() as u64),
                }),
            }],
        });
        let vertex_buffer = |size| {
            device.create_buffer(&BufferDescriptor { label: None, size, usage: BufferUsages::VERTEX | BufferUsages::COPY_DST, mapped_at_creation: false })
        };
        let (glyph_ink, tables) = assets::glyphs()?;
        let glyph_view = upload_ink(&device, &queue, &glyph_ink);
        let overlay_uniform = uniform(&device, 16);
        let overlay_group = group(&device, &overlay_pipeline, &[
            (0, overlay_uniform.as_entire_binding()),
            (1, BindingResource::TextureView(&glyph_view)),
            (2, BindingResource::Sampler(&shared.clamped)),
        ]);
        let panel_uniform = device.create_buffer_init(&util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&[PANEL_SIZE.x, PANEL_SIZE.y, 0.0, 0.0]),
            usage: BufferUsages::UNIFORM,
        });
        let panel_group = group(&device, &panel_pipeline, &[
            (0, panel_uniform.as_entire_binding()),
            (1, BindingResource::TextureView(&glyph_view)),
            (2, BindingResource::Sampler(&shared.clamped)),
        ]);
        let panel_shrink = shared.panel_levels[..PANEL_LEVELS as usize - 1]
            .iter()
            .map(|level| group(&device, &shrink_pipeline, &[(1, BindingResource::Sampler(&shared.clamped)), (2, BindingResource::TextureView(level))]))
            .collect();
        let mirror_buffers: Vec<Buffer> = (0..2).map(|_| uniform(&device, frame_size)).collect();
        let mirror_groups = mirror_buffers
            .iter()
            .map(|frame| {
                shared_group(&device, &layout, &shared, Variable {
                    frame,
                    shadow: &shared.shadow_all,
                    sky: &sky_cube.whole,
                    near: &near_cube.whole,
                    ao: &shared.open,
                    depth: &shared.blank_depth,
                    mirrors: &shared.white,
                })
            })
            .collect();
        let capture_depth = texture(&device, quality.capture_size, quality.capture_size, 1, 1, 1, DEPTH, drawn);
        settle(&device, &queue);
        let carried = std::cell::Cell::new(0);
        let eased = |span: Span| {
            carried.set(carried.get() + span.vertices.size() + span.indices.size());
            if carried.get() > STAGED {
                settle(&device, &queue);
                carried.set(0);
            }
            span
        };
        let ground_spans = world.ground.iter().map(|chunk| eased(ground_span(&device, chunk))).collect();
        let prop_spans = world.props.iter().chain([&world.hall.0]).filter(|_| !quality.bare).map(|c| eased(Span { from: c.from, reach: c.reach, after_dark: c.after_dark, ..object_span(&device, &c.vertices, &c.indices, c.bounds) })).collect();
        settle(&device, &queue);
        let renderer = Renderer {
            thin_ground: thin(&staged.nature, "ground_vertex", "ground_thin", &ground_buffers),
            thin_object: thin(&staged.things, "object_vertex", "object_thin", &object_buffers),
            thin_tree: thin(&staged.nature, "tree_vertex", "tree_thin", &plant_buffers),
            thin_near_tree: thin(&staged.nature, "near_tree_vertex", "near_tree_thin", &leaf_buffers),
            thin_people: forge.pipeline(Recipe { fragment: Some("person_thin"), ..person(1, false) }),
            shadow_people: forge.pipeline(Recipe { vertex: "person_shadow_vertex", fragment: None, target: None, depth: Some((CompareFunction::LessEqual, true)), bias: (2, 1.6), ..person(1, false) }),
            troupe: Troupe::new(&device, &queue, &people_layout, if quality.bare { &[] } else { &world.people }, quality.skip)?,
            people,
            people_captured,
            near_tree,
            shadow_object: shadow_recipe(&staged.things, "object_shadow_vertex", None, &object_buffers),
            shadow_tree: shadow_recipe(&staged.nature, "tree_shadow_vertex", Some("tree_shadow_fragment"), &plant_buffers),
            blended,
            grass,
            puff: forge.pipeline(Recipe {
                vertex: "puff_vertex",
                fragment: Some("puff_fragment"),
                buffers: &puff_buffers,
                blend: premultiplied,
                depth: Some((CompareFunction::Greater, false)),
                ..base()
            }),
            skid: forge.pipeline(Recipe {
                vertex: "skid_vertex",
                fragment: Some("skid_fragment"),
                buffers: &skid_buffers,
                blend: premultiplied,
                depth: Some((CompareFunction::GreaterEqual, false)),
                ..base()
            }),
            skid_buffer: vertex_buffer((CAPACITY * std::mem::size_of::<Mark>()) as u64),
            skid_seen: 0,
            skid_count: 0,
            guide_buffer: vertex_buffer((GUIDES * std::mem::size_of::<Mark>()) as u64),
            guide_count: 0,
            paintwork,
            dressed: None,
            outline: Outline::new(track),
            tarmac: Tarmac::of(&track.id),
            fans: Fans::packed(&track.id),
            grid_paint: {
                let paint = grid_paint(track);
                Vec4::new(paint.first, paint.gap, paint.offset, paint.half_width)
            },
            runoff: Vec4::new(track.surroundings.runoff.paved as u32 as f32, track.surroundings.runoff.coat as u32 as f32, track.surroundings.runoff.kerb as u32 as f32, if track.surroundings.neon { 1.0 } else if track.surroundings.urban { 0.25 } else if track.surroundings.limestone { -1.0 } else if track.surroundings.dunes > 0.0 { -0.5 } else { 0.0 }),
            hall: hall::frame(track).origin.extend(track.surroundings.dry + if track.surroundings.watered { 4.0 } else { 0.0 }),
            share: 1.0,
            lens: 1.0,
            probing: false,
            probe: Probe::new(&device, &queue),
            puddle_pipeline: post("puddle_fragment", HDR),
            pour_pipelines: [
                (BlendFactor::Zero, BlendFactor::One, BlendFactor::One, BlendFactor::OneMinusSrcAlpha),
                (BlendFactor::OneMinusDstAlpha, BlendFactor::DstAlpha, BlendFactor::Zero, BlendFactor::One),
            ].map(|(colour, under, share, kept)| forge.pipeline(Recipe {
                layout: None,
                module: &post_module,
                vertex: "screen_vertex",
                fragment: Some("pour_fragment"),
                buffers: &[],
                target: Some(HDR),
                blend: Some(BlendState {
                    color: BlendComponent { src_factor: colour, dst_factor: under, operation: BlendOperation::Add },
                    alpha: BlendComponent { src_factor: share, dst_factor: kept, operation: BlendOperation::Add },
                }),
                depth: None,
                samples: 1,
                ..base()
            })),
            ao_pipeline: post("occlusion_fragment", ao_format),
            ao_blur_pipeline: post("occlusion_blur_fragment", ao_format),
            motion_pipeline: post("motion_fragment", HDR),
            steady_pipeline: post("steady_fragment", HDR),
            focus_pipeline: post("focus_fragment", HDR),
            adapt_pipeline: post("adapt_fragment", HDR),
            shrink_pipeline,
            grow_pipeline: forge.pipeline(Recipe {
                layout: None,
                module: &post_module,
                vertex: "screen_vertex",
                fragment: Some("grow_fragment"),
                buffers: &[],
                blend: Some(BlendState {
                    color: BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add },
                    alpha: BlendComponent::REPLACE,
                }),
                depth: None,
                samples: 1,
                ..base()
            }),
            compose_pipeline: post("compose_fragment", output),
            overlay_pipeline,
            shrink_cube,
            soften_cube,
            post_buffer: uniform(&device, std::mem::size_of::<PostData>() as u64),
            ground_spans,
            prop_spans,
            car_spans,
            bays: world.bays.clone(),
            workshop,
            spoiled,
            whole,
            cloth,
            arrivals: 0,
            drawn: AtomicUsize::new(0),
            season,
            trees: plants(&device, &world.trees),
            near_trees: near_trees(&device, &world.trees)?,
            grass_plants: plants(&device, &world.grass),
            particle_buffer: vertex_buffer(MAX_PARTICLES * std::mem::size_of::<Particle>() as u64),
            overlay_buffer: vertex_buffer(MAX_HUD * std::mem::size_of::<HudVertex>() as u64),
            overlay_uniform,
            overlay_group,
            mirror_buffers,
            mirror_groups,
            mirror_depth: mirror_depth.create_view(&Default::default()),
            panel_pipeline,
            panel_buffer: vertex_buffer(MAX_PANEL * std::mem::size_of::<HudVertex>() as u64),
            panel_group,
            panel_shrink,
            hud: Hud::new(tables),
            targets: None,
            previous_view_proj: Mat4::ZERO,
            previous_objects: Vec::new(),
            from_map,
            sky_raw,
            time: time.clone(),
            effects: Effects::default(),
            settled: 0,
            middle: Distant::after(2),
            distant: Distant::default(),
            frames: 0,
            clock: 0.0,
            grid_line: track.length,
            half_width: track.half_width,
            cover: cover(track),
            marks: Vec4::new(world.marks.layers as f32, track.length / world.marks.layers as f32, HALF_SPAN, track.street as u32 as f32),
            capture_depth: capture_depth.create_view(&Default::default()),
            near_ready: false,
            next_face: 0,
            device,
            queue,
            quality,
            layout,
            shared,
            sky,
            frame_buffer,
            cascade_buffers,
            cascade_groups,
            cascade_views,
            face_buffers,
            face_groups,
            thin_group,
            object_buffer,
            object_group,
            main,
            capture,
            sky_cube,
            near_raw,
            near_cube,
        };
        renderer.pour_sky();
        settle(&renderer.device, &renderer.queue);
        Ok(renderer)
    }

    pub fn into_kit(self) -> Kit {
        Kit { cut: Cut::of(&self.quality), cloth: self.cloth, coats: self.shared.coats, car_spans: self.car_spans, workshop: self.workshop, spoiled: self.spoiled, whole: self.whole }
    }

    pub fn arrivals(&self) -> usize {
        self.arrivals
    }

    pub fn time(&self) -> &Time {
        &self.time
    }

    pub fn set_sky(&mut self, time: &Time, sky: Sky) {
        write_level(&self.queue, self.shared.textures[5].texture(), 0, 0, sky.width, sky.height, 4, bytemuck::cast_slice(&sky.packed));
        self.sky = sky;
        self.time = time.clone();
        self.pour_sky();
        self.forget();
    }

    fn pour_sky(&self) {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        for face in 0..6 {
            let g = self.sky.ground;
            let buffer = cube_uniform(&self.device, face, [self.sky.turn, g.x, g.y, g.z]);
            let binding = group(&self.device, &self.from_map, &[
                (0, buffer.as_entire_binding()),
                (1, BindingResource::Sampler(&self.shared.clamped)),
                (2, BindingResource::TextureView(&self.shared.textures[5])),
            ]);
            draw_to(&mut encoder, &self.sky_raw.levels[0][face], &self.from_map, &binding);
        }
        filter_cube(&self.device, &mut encoder, &self.shrink_cube, &self.soften_cube, &self.shared.clamped, &self.sky_raw, &self.sky_cube, SKY_SIZE, 160.0);
        self.queue.submit([encoder.finish()]);
    }

    pub fn device(&self) -> &Device {
        &self.device
    }

    pub fn queue(&self) -> &Queue {
        &self.queue
    }

    pub fn describe_light(&self) -> String {
        format!("sun {:?} colour {:?} ground {:?}", self.sky.sun_direction, self.sky.sun_colour, self.sky.ground)
    }

    pub fn forget(&mut self) {
        self.previous_view_proj = Mat4::ZERO;
        self.previous_objects.clear();
        self.near_ready = false;
        self.next_face = 0;
        self.settled = 0;
        (self.middle, self.distant) = (Distant::after(2), Distant::default());
        self.skid_seen = 0;
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let most = (self.quality.pixels / (width * height).max(1) as f32).sqrt();
        let scale = self.quality.scale.min(most) * self.share;
        let w = ((width as f32 * scale) as u32).max(16);
        let h = ((height as f32 * scale) as u32).max(16);
        let device = &self.device;
        let both = TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT;
        let make = |w: u32, h: u32, samples: u32, format| {
            let usage = if samples > 1 { TextureUsages::RENDER_ATTACHMENT } else { both };
            texture(device, w, h, 1, 1, samples, format, usage).create_view(&Default::default())
        };
        let thin = make(w, h, 1, HDR);
        let thin_depth = make(w, h, 1, DEPTH);
        let ao_raw = make(w, h, 1, HDR);
        let ao = make(w, h, 1, HDR);
        let steady = [(); 2].map(|_| make(w, h, 1, HDR));
        let level = [(); 2].map(|_| make(1, 1, 1, HDR));
        let focused = make(w, h, 1, HDR);
        let resolved = make(w, h, 1, HDR);
        let blurred = make(w, h, 1, HDR);
        let puddle = make(w.div_ceil(2), h.div_ceil(2), 1, HDR);
        let bloom: Vec<TextureView> = (1..=BLOOM_LEVELS).map(|k| make((w >> k).max(1), (h >> k).max(1), 1, HDR)).collect();
        let main_group = shared_group(device, &self.layout, &self.shared, Variable {
            frame: &self.frame_buffer,
            shadow: &self.shared.shadow_all,
            sky: &self.sky_cube.whole,
            near: &self.near_cube.whole,
            ao: &ao,
            depth: &thin_depth,
            mirrors: &self.shared.mirrors,
        });
        let view = |v| BindingResource::TextureView(v);
        let soft = BindingResource::Sampler(&self.shared.clamped);
        let post = self.post_buffer.as_entire_binding();
        let shrink_groups = (0..BLOOM_LEVELS)
            .map(|k| {
                let source = if k == 0 { &blurred } else { &bloom[k - 1] };
                group(device, &self.shrink_pipeline, &[(1, soft.clone()), (2, view(source))])
            })
            .collect();
        let grow_groups = (1..BLOOM_LEVELS)
            .map(|k| group(device, &self.grow_pipeline, &[(1, soft.clone()), (2, view(&bloom[k]))]))
            .collect();
        let pour_groups = [0, 1].map(|k| group(device, &self.pour_pipelines[k], &[(0, post.clone()), (2, view(&puddle))]));
        self.targets = Some(Targets {
            width: w,
            height: h,
            colour: make(w, h, 4, HDR),
            depth: make(w, h, 4, DEPTH),
            ao_group: [1, 0].map(|k| group(device, &self.ao_pipeline, &[(0, post.clone()), (1, soft.clone()), (2, view(&thin)), (4, view(&thin_depth)), (5, view(&steady[k]))])),
            puddle_group: [1, 0].map(|k| group(device, &self.puddle_pipeline, &[(0, post.clone()), (1, soft.clone()), (2, view(&thin)), (4, view(&thin_depth)), (5, view(&steady[k]))])),
            pour_groups,
            steady_group: [1, 0].map(|k| group(device, &self.steady_pipeline, &[(0, post.clone()), (1, soft.clone()), (2, view(&resolved)), (3, view(&thin)), (4, view(&thin_depth)), (5, view(&steady[k]))])),
            focus_group: [0, 1].map(|k| group(device, &self.focus_pipeline, &[(0, post.clone()), (1, soft.clone()), (2, view(&steady[k])), (4, view(&thin_depth))])),
            adapt_group: [1, 0].map(|k| group(device, &self.adapt_pipeline, &[(0, post.clone()), (1, soft.clone()), (2, view(&bloom[BLOOM_LEVELS - 1])), (3, view(&level[k]))])),
            ao_blur_group: group(device, &self.ao_blur_pipeline, &[(2, view(&ao_raw)), (4, view(&thin_depth))]),
            motion_group: group(device, &self.motion_pipeline, &[(0, post.clone()), (2, view(&focused)), (3, view(&thin)), (4, view(&thin_depth))]),
            compose_group: [0, 1].map(|k| group(device, &self.compose_pipeline, &[(0, post.clone()), (1, soft.clone()), (2, view(&blurred)), (3, view(&bloom[0])), (5, view(&level[k]))])),
            shrink_groups,
            grow_groups,
            main_group,
            steady,
            focused,
            level,
            puddle,
            resolved,
            thin,
            thin_depth,
            ao_raw,
            ao,
            blurred,
            bloom,
        });
        self.settled = 0;
        (self.middle, self.distant) = (Distant::after(2), Distant::default());
    }

    fn shadow_depth(&self) -> f32 {
        (TALLEST / self.sky.sun_direction.y.max(0.05)).clamp(160.0, 420.0)
    }

    fn cascades(&self, camera: &Camera, aspect: f32, car: Vec3) -> ([Mat4; 4], [f32; 4], Vec3) {
        let forward = (camera.target - camera.eye).normalize();
        let half = (camera.fov * 0.5).tan();
        let corner = Vec3::new(half * aspect, half, 1.0).length();
        let sun = self.sky.sun_direction;
        let mut matrices = [Mat4::IDENTITY; 4];
        let mut texels = [0.0; 4];
        let (mut start, mut last) = (0.0f32, Vec3::ZERO);
        for k in 0..4 {
            let end = CASCADE_ENDS[k];
            let middle = (start + end) * 0.5;
            let wide = (corner * corner - 1.0).sqrt() * end;
            let (radius, centre) = if k == 0 {
                (CAR_RADIUS, car)
            } else {
                ((wide * wide + (end - middle).powi(2)).sqrt().min(end * 1.25).ceil(), camera.eye + forward * middle)
            };
            let radius = if k == 3 || k == 2 && self.quality.phone { radius + SLACK } else { radius };
            last = centre;
            let texel = radius * 2.0 / self.quality.shadow_size as f32;
            let view = Mat4::look_to_rh(Vec3::ZERO, -sun, Vec3::Y);
            let mut place = view.transform_point3(centre);
            place.x = (place.x / texel).round() * texel;
            place.y = (place.y / texel).round() * texel;
            let project = Mat4::orthographic_rh(
                place.x - radius, place.x + radius, place.y - radius, place.y + radius, -place.z - radius - self.shadow_depth(), -place.z + radius,
            );
            matrices[k] = project * view;
            texels[k] = texel;
            start = end;
        }
        (matrices, texels, last)
    }

    pub fn car_triangles(&self) -> usize {
        self.drawn.load(Ordering::Relaxed)
    }

    pub fn memory(&self) -> [isize; 2] {
        let counted = self.device.get_internal_counters().hal;
        [counted.texture_memory.read(), counted.buffer_memory.read()]
    }

    pub fn has_bodies(&self, cars: &[CarView]) -> bool {
        self.quality.bare || cars.iter().all(|car| self.car_spans.contains_key(&(4 + car.team + if self.quality.sparing { SIMPLER } else { 0 })))
    }

    pub fn parked(&self, out: &[CarView], eye: Vec3) -> Vec<CarView> {
        if self.quality.bare { Vec::new() } else { crate::world::parked(&self.bays, out, eye) }
    }

    pub fn load_bodies(&mut self, cars: &[CarView]) {
        self.load_missing(cars);
        if let Some(wanted) = self.lacking(cars) {
            let made = self.workshop.make(wanted);
            self.adopt(wanted, made);
        }
    }

    fn load_missing(&mut self, cars: &[CarView]) {
        for car in cars {
            if !self.has_bodies(&[*car]) {
                self.arrivals += 1;
                self.car_spans.extend(self.workshop.make(car.team));
            }
        }
    }

    fn lacking(&self, cars: &[CarView]) -> Option<usize> {
        let first = cars.first().filter(|car| self.quality.sparing && !self.quality.phone && !self.car_spans.contains_key(&(4 + car.team)))?;
        Some(FULL + first.team).filter(|wanted| !self.spoiled.contains(wanted))
    }

    fn adopt(&mut self, wanted: usize, made: Vec<(usize, Span)>) {
        self.car_spans.extend(made);
        if wanted >= FULL {
            self.whole.push(wanted - FULL);
            if self.whole.len() > FULL_KEPT {
                let oldest = self.whole.remove(0);
                self.car_spans.remove(&(4 + oldest));
            }
        }
    }

    pub fn fetch_bodies(&mut self, cars: &[CarView]) {
        match self.workshop.take() {
            Some((wanted, Some(made))) => self.adopt(wanted, made),
            Some((wanted, None)) => self.spoiled.push(wanted),
            None => {}
        }
        if let Some(car) = cars.iter().find(|car| !self.has_bodies(&[**car]) && !self.spoiled.contains(&car.team)) {
            self.workshop.ask(car.team);
        }
    }

    fn upload_skids(&mut self, skids: &Skids) {
        let (marks, total) = (skids.marks(), skids.total());
        self.skid_count = marks.len() as u32;
        let fresh = if total < self.skid_seen { total } else { total - self.skid_seen };
        self.skid_seen = total;
        if fresh >= marks.len() as u64 {
            self.queue.write_buffer(&self.skid_buffer, 0, bytemuck::cast_slice(marks));
            return;
        }
        for number in total - fresh..total {
            let slot = (number % CAPACITY as u64) as usize;
            self.queue.write_buffer(&self.skid_buffer, (slot * std::mem::size_of::<Mark>()) as u64, bytemuck::bytes_of(&marks[slot]));
        }
    }

    fn upload_objects(&mut self, scene: &Scene, cars: &[CarView]) -> Vec<Draw> {
        let mut data = vec![0u8; (OBJECT_STRIDE * MAX_OBJECTS) as usize];
        let mut matrices = vec![Mat4::IDENTITY];
        let mut draws = Vec::new();
        let mut write = |slot: usize, model: Mat4, previous: Mat4, params: Vec4, soil: Vec4, pose: [Vec4; 2]| {
            let at = slot * OBJECT_STRIDE as usize;
            let object = ObjectData { model, previous, params, soil, pose: pose[0], flex: pose[1] };
            data[at..at + std::mem::size_of::<ObjectData>()].copy_from_slice(bytemuck::bytes_of(&object));
        };
        write(0, Mat4::IDENTITY, Mat4::IDENTITY, Vec4::ZERO, Vec4::ZERO, [Vec4::ZERO; 2]);
        for (index, car) in cars.iter().take((MAX_OBJECTS as usize - 1) / PARTS_PER_CAR).enumerate() {
            let old_body = self.previous_objects.get(matrices.len()).copied().filter(|old| old.w_axis.distance(car.body.w_axis) < LEAP).unwrap_or(car.body);
            let centre = car.body.transform_point3(Vec3::new(0.0, 0.5, 0.0));
            let bounds = Bounds { low: centre - Vec3::splat(3.6), high: centre + Vec3::splat(3.6) };
            let first = index == 0;
            let paint = (car.team * 2 + car.driver) as f32 + if first { 100.0 } else { 0.0 };
            let own = first && scene.own;
            let live = if first && scene.mirrors { 1.0 } else { 0.0 };
            let soil = Vec4::new(car.soil.dust, car.soil.mud, (car.team * 2 + car.driver) as f32, car.ghost as u8 as f32);
            let pose = [Vec4::new(car.wing, car.broken, car.lean.x, car.lean.z), Vec4::new((car.speed / TOP_SPEED).powi(2), car.lean.y, 1.0, if own { scene.glass.pillar } else { 0.0 })];
            let back = old_body * car.body.inverse();
            let level = if first && !self.quality.sparing { 0 } else if first && self.quality.phone { SIMPLER } else if self.quality.phone { crate::phone::level(centre.distance(scene.camera.eye)) * SIMPLER } else { detail::choose(centre.distance(scene.camera.eye) * self.quality.plainness * if first { OWN_PLAINNESS } else { 1.0 }, scene.camera.fov) * SIMPLER };
            let mut place = |part: usize, model: Mat4, params: Vec4, pose: [Vec4; 2], shown: bool| {
                let slot = matrices.len();
                write(slot, model, back * model, params, soil, pose);
                matrices.push(model);
                if shown {
                    draws.push(Draw { part, offset: (slot as u64 * OBJECT_STRIDE) as u32, bounds, own, ghost: car.ghost });
                }
            };
            let level_of_body = if self.car_spans.contains_key(&(4 + car.team + level)) { level } else { SIMPLER };
            place(4 + car.team + level_of_body, car.body, Vec4::new(live, car.left as u8 as f32, car.braking, paint), pose, true);
            for (k, wheel) in car.wheels.iter().enumerate() {
                let spin = if car.spin > 45.0 { 1.0 } else { 0.0 };
                let hand = wheel.x_axis.dot(car.body.x_axis).signum();
                let pressed = [car.body.y_axis.truncate().extend(car.squash[k]), Vec4::new(car.shear[k] * hand, car.worn, 2.0, 0.0)];
                place(k + level.min(3 * SIMPLER), *wheel, Vec4::new(spin, car.heat, car.compound, paint), pressed, true);
            }
            let away = centre.distance(scene.camera.eye);
            let near = away < if self.quality.phone { PHONE_COCKPIT } else { COCKPIT_DISTANCE };
            let inner = COCKPIT + detail::choose_inner(away * self.quality.plainness, scene.camera.fov).max(if !self.quality.phone { 0 } else if own { crate::phone::OWN_INNER } else { crate::phone::INNER }) * SIMPLER;
            let pose = cockpit::pose(car.turn);
            place(inner, car.body * pose.wheel, Vec4::new(car.lights, if first { 1.0 } else { 0.0 }, 0.0, paint), [Vec4::ZERO; 2], near);
            for (k, arm) in pose.arms.iter().enumerate().filter(|_| !car.left) {
                place(inner + 1 + k % 2, car.body * *arm, Vec4::new(0.0, 0.0, 0.0, paint), [Vec4::ZERO; 2], near);
            }
        }
        let extra = scene.works.wheels.iter().map(|(k, model, compound)| (*k, *model, *compound)).chain(scene.works.guns.iter().map(|model| (crew::GUN, *model, 0.0))).chain(scene.works.jacks.iter().map(|model| (crew::JACK, *model, 0.0))).chain(scene.works.props.iter().map(|(part, model)| (*part, *model, 0.0)));
        for (part, model, compound) in extra.take(MAX_OBJECTS as usize - matrices.len()) {
            let centre = model.w_axis.truncate();
            let reach = Vec3::splat(if part == PODIUM { 5.0 } else { 1.8 });
            let bounds = Bounds { low: centre - reach, high: centre + reach };
            let part = if part < 4 { part + detail::choose(centre.distance(scene.camera.eye) * self.quality.plainness, scene.camera.fov) * SIMPLER } else { part };
            let slot = matrices.len();
            write(slot, model, model, Vec4::new(0.0, 0.0, compound, 0.0), Vec4::ZERO, [Vec4::Y, Vec4::new(0.0, 0.0, 2.0, 0.0)]);
            matrices.push(model);
            draws.push(Draw { part, offset: (slot as u64 * OBJECT_STRIDE) as u32, bounds, own: false, ghost: false });
        }
        self.queue.write_buffer(&self.object_buffer, 0, &data);
        self.previous_objects = matrices;
        draws
    }

    fn draw_spans<'a>(&'a self, pass: &mut RenderPass<'a>, spans: &'a [Span], matrix: &Mat4, eye: Vec3, blended: bool) {
        let near = |span: &Span| {
            let away = eye.clamp(span.bounds.low, span.bounds.high).distance(eye);
            (span.bounds.high.y <= hall::ROOF) == (eye.y < hall::ROOF) && (!span.after_dark || self.time.lamps > 0.0) && away < self.quality.view_distance && (span.from..span.reach).contains(&detail::apparent(away, self.lens))
        };
        for span in spans.iter().filter(|span| near(span) && span.bounds.touches(matrix)) {
            let range = if blended { span.solid..span.count } else { 0..span.solid };
            if range.is_empty() {
                continue;
            }
            pass.set_vertex_buffer(0, span.vertices.slice(..));
            pass.set_index_buffer(span.indices.slice(..), span.format);
            pass.draw_indexed(range, 0, 0..1);
        }
    }

    fn shading_part(&self, part: usize, texel: f32) -> usize {
        let (kind, shown) = (part % SIMPLER, part / SIMPLER);
        let enough = if kind >= COCKPIT { detail::choose_inner_shaded(texel) } else { detail::choose_shaded(texel) };
        let found = kind + shown.max(enough).max(if self.quality.phone { 3 } else { self.quality.sparing as usize }) * SIMPLER;
        (part..=found).rev().step_by(SIMPLER).find(|part| self.car_spans.contains_key(part)).unwrap_or(part)
    }

    fn draw_cars<'a>(&'a self, pass: &mut RenderPass<'a>, draws: &[Draw], matrix: &Mat4, inside: bool, texel: Option<f32>) {
        for draw in draws {
            if !draw.bounds.touches(matrix) || draw.ghost && !inside {
                continue;
            }
            let span = &self.car_spans[&texel.map_or(draw.part, |texel| self.shading_part(draw.part, texel))];
            self.drawn.fetch_add(span.count as usize / 3, Ordering::Relaxed);
            pass.set_bind_group(1, &self.object_group, &[draw.offset]);
            pass.set_vertex_buffer(0, span.vertices.slice(..));
            pass.set_index_buffer(span.indices.slice(..), span.format);
            pass.draw_indexed(0..if inside && draw.own { span.solid } else { span.count }, 0, 0..1);
        }
        pass.set_bind_group(1, &self.object_group, &[0]);
    }

    fn choose_near_trees(&mut self, matrix: &Mat4, eye: Vec3, reach: f32) {
        let near = &mut self.near_trees;
        let mut picked: Vec<Vec<Plant>> = vec![Vec::new(); near.shapes.len()];
        for patch in near.patches.iter().filter(|p| eye.clamp(p.bounds.low, p.bounds.high).distance(eye) < reach && p.bounds.touches(matrix)) {
            for plant in &patch.plants {
                let root = Vec3::from(plant.pos);
                let wide = Vec3::splat(12.0);
                let bounds = Bounds { low: root - wide, high: root + wide + Vec3::Y * 14.0 };
                if (root - eye).with_y(0.0).length() < reach && bounds.touches(matrix) {
                    picked[plant.kind as usize].push(*plant);
                }
            }
        }
        let mut all: Vec<Plant> = Vec::new();
        near.counts.clear();
        for group in picked {
            let start = all.len() as u32;
            all.extend(group);
            all.truncate(MAX_NEAR_TREES);
            near.counts.push(start.min(all.len() as u32)..all.len() as u32);
        }
        self.queue.write_buffer(&near.chosen, 0, bytemuck::cast_slice(&all));
    }

    fn draw_near_trees<'a>(&'a self, pass: &mut RenderPass<'a>) {
        let near = &self.near_trees;
        pass.set_vertex_buffer(0, near.vertices.slice(..));
        pass.set_vertex_buffer(1, near.chosen.slice(..));
        pass.set_index_buffer(near.indices.slice(..), IndexFormat::Uint32);
        for ((base, range), count) in near.shapes.iter().zip(&near.counts).filter(|(_, count)| !count.is_empty()) {
            pass.draw_indexed(range.clone(), *base, count.clone());
        }
    }

    fn draw_plants<'a>(&'a self, pass: &mut RenderPass<'a>, plants: &'a Plants, vertices: u32, matrix: &Mat4, eye: Vec3, reach: f32) {
        if plants.patches.is_empty() {
            return;
        }
        pass.set_vertex_buffer(0, plants.buffer.slice(..));
        for (range, bounds) in plants.patches.iter().filter(|_| !self.quality.bare) {
            let nearest = eye.clamp(bounds.low, bounds.high);
            if nearest.distance(eye) < reach && bounds.touches(matrix) {
                pass.draw(0..vertices, range.clone());
            }
        }
    }

    pub fn costs(&self) -> Option<&[f32; STAGES.len()]> {
        self.probe.as_ref().filter(|_| self.probing)?.costs()
    }

    pub fn render(&mut self, output: &TextureView, size: (u32, u32), scene: &Scene) {
        if scene.fresh {
            self.forget();
        }
        let (width, height) = {
            let targets = self.targets.as_ref().expect("resize before render");
            (targets.width, targets.height)
        };
        let aspect = width as f32 / height as f32;
        let camera = scene.camera;
        let forward = (camera.target - camera.eye).normalize();
        let project = Mat4::perspective_infinite_reverse_rh(camera.fov, aspect, NEAR);
        let still = project * Mat4::look_to_rh(camera.eye, forward, camera.up);
        self.lens = camera.fov;
        if self.previous_view_proj == Mat4::ZERO {
            self.previous_view_proj = still;
        }
        let smooth = self.effects.has("smooth");
        let nudge = if smooth { jitter(self.frames) * 2.0 / Vec2::new(width as f32, height as f32) } else { Vec2::ZERO };
        let view_proj = Mat4::from_translation(nudge.extend(0.0)) * still;
        let phase = if smooth { (self.frames % 8) as f32 } else { 0.0 };
        let away = |car: &&CarView| car.body.w_axis.truncate().distance(camera.eye);
        let mut shaded: Vec<&CarView> = scene.cars.iter().filter(|car| away(car) < 90.0).collect();
        shaded.sort_by(|a, b| away(a).total_cmp(&away(b)));
        let mut shades = [Mat4::IDENTITY; SHADED_CARS];
        let mut shade_count = 0;
        for (slot, car) in shades.iter_mut().zip(shaded) {
            *slot = car.body.inverse();
            shade_count += 1;
        }
        let car = scene.cars.first().map_or(camera.target, |car| car.body.transform_point3(Vec3::new(0.0, 0.45, -0.3)));
        let (mut cascades, texels, far) = self.cascades(&camera, aspect, car);
        let phone = self.quality.phone;
        let mut due = [!phone, true, true, self.distant.settle(far, self.sky.sun_direction, &mut cascades[3])];
        if phone {
            cascades[0] = NOWHERE;
            due[2] = self.middle.settle(camera.eye, self.sky.sun_direction, &mut cascades[2]);
        }
        let indoors = camera.eye.y < hall::ROOF;
        let exposure = if indoors { INDOOR_EXPOSURE } else { self.time.exposure };
        let lit = if indoors { 1.0 } else { USUAL_EXPOSURE / self.time.exposure };
        let data = FrameData {
            view_proj,
            previous_view_proj: self.previous_view_proj,
            inverse_view_proj: view_proj.inverse(),
            cascades,
            cascade_ends: CASCADE_ENDS,
            cascade_texels: texels,
            eye: camera.eye.extend(self.sky.turn),
            sun_direction: self.sky.sun_direction.extend(self.time.disc),
            sun_colour: self.sky.sun_colour.extend(self.time.haze),
            irradiance: self.sky.irradiance,
            viewport: Vec4::new(width as f32, height as f32, self.quality.tree_distance * closer(camera.fov), scene.cars.first().map_or(0.0, |car| car.team as f32)),
            options: Vec4::new(1.0, 1.0, scene.time, scene.start_lights),
            blob: Vec4::new(self.half_width, shade_count as f32, phase, self.grid_line),
            forward: forward.extend(lit),
            marks: self.marks,
            lens: Vec4::new(nudge.x, nudge.y, self.shadow_depth(), self.time.lamps),
            shades,
            cover: self.cover,
            hall: self.hall,
            runoff: self.runoff,
            grid: self.grid_paint,
            weather: Vec4::new(scene.wet.water, scene.wet.rain, 0.0, 0.0),
            outline: self.outline.points,
            dots: self.outline.dots(scene.cars.iter().map(|car| (car.body.w_axis.truncate(), car.team)).filter(|(p, _)| p.y > hall::ROOF)),
            tarmac: self.tarmac.packed(),
            fans: self.fans,
        };
        self.queue.write_buffer(&self.frame_buffer, 0, bytemuck::bytes_of(&data));
        for (buffer, matrix) in self.cascade_buffers.iter().zip(cascades) {
            self.queue.write_buffer(buffer, 0, bytemuck::bytes_of(&FrameData { view_proj: matrix, ..data }));
        }
        let post = PostData {
            inverse_view_proj: view_proj.inverse(),
            view_proj: self.previous_view_proj,
            size: Vec4::new(width as f32, height as f32, nudge.x * 0.5, nudge.y * -0.5),
            look: Vec4::new(scene.shutter, exposure, scene.time.fract(), scene.glass.flare),
            extra: Vec4::new(height as f32 * 0.5 / (camera.fov * 0.5).tan(), 1.0 / (self.settled + 1) as f32, self.effects.bits() as f32, phase),
            grade: Vec4::new(self.time.contrast, self.time.saturation, self.time.shimmer, scene.time % 64.0),
            focus: Vec4::new(scene.glass.distance, scene.glass.blur, 1.0 - (-(scene.time - self.clock).clamp(0.0, 0.1) * 2.2).exp(), indoors as u8 as f32),
            cut: Vec4::new(scene.look.flash, scene.look.split, scene.look.dark, scene.look.grey * if self.time.lamps > 0.0 { NIGHT_GRADE } else { 1.0 }),
            beads: Vec4::new(scene.wet.rain * scene.glass.drops, scene.time % 512.0, scene.wet.motion.length(), scene.glass.visor as u8 as f32),
        };
        self.queue.write_buffer(&self.post_buffer, 0, bytemuck::bytes_of(&post));
        let mut particles = scene.particles.to_vec();
        if scene.wet.rain > 0.02 {
            particles.extend(rainfall(camera.eye, &scene.wet, scene.time));
        }
        particles.truncate(MAX_PARTICLES as usize);
        self.queue.write_buffer(&self.particle_buffer, 0, bytemuck::cast_slice(&particles));
        self.upload_skids(scene.skids);
        if let Some(own) = scene.cars.first() {
            let seat = own.team * 2 + own.driver;
            if self.dressed.as_ref().is_none_or(|(old, dress)| *old != seat || dress != scene.dress) {
                let place = self.season.teams.len() * 2 * HEADER * 16;
                self.queue.write_buffer(&self.shared.paint, place as u64, bytemuck::cast_slice(&dressed(&self.paintwork, seat, scene.dress)));
                self.dressed = Some((seat, scene.dress.clone()));
            }
        }
        let guide = &scene.guide[..scene.guide.len().min(GUIDES)];
        self.guide_count = guide.len() as u32;
        self.queue.write_buffer(&self.guide_buffer, 0, bytemuck::cast_slice(guide));
        let hud_count = self.hud.vertices.len().min(MAX_HUD as usize);
        self.queue.write_buffer(&self.overlay_buffer, 0, bytemuck::cast_slice(&self.hud.vertices[..hud_count]));
        let canvas = [size.0 as f32, size.1 as f32, 0.0, 0.0];
        self.queue.write_buffer(&self.overlay_uniform, 0, bytemuck::cast_slice(&canvas));
        self.load_missing(scene.cars);
        if let Some(wanted) = self.lacking(scene.cars) {
            self.workshop.ask(wanted);
        }
        self.choose_near_trees(&view_proj, camera.eye, self.quality.tree_distance * closer(camera.fov));
        self.troupe.gather(&self.queue, &self.quality, &view_proj, camera.eye, camera.fov, scene.works);
        let cars = if self.quality.bare { &[] } else { scene.cars };
        let draws = self.upload_objects(scene, cars);
        let panel_count = self.hud.panel.len().min(MAX_PANEL as usize);
        self.queue.write_buffer(&self.panel_buffer, 0, bytemuck::cast_slice(&self.hud.panel[..panel_count]));

        self.drawn.store(0, Ordering::Relaxed);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let mut probe = self.probe.take();
        let mut gauge = probe.as_mut().filter(|_| self.probing);
        if let Some(probe) = &mut gauge {
            probe.begin(&mut encoder);
        }
        let mut mark = |encoder: &mut CommandEncoder| if let Some(probe) = &mut gauge { probe.mark(encoder) };
        self.shadow_passes(&mut encoder, &cascades, due, &draws, camera.eye);
        mark(&mut encoder);
        let rests = self.quality.bare || phone && self.frames % PHONE_PAUSE != 0;
        if scene.refresh_reflections && !scene.cars.is_empty() && !(rests && self.near_ready) {
            self.reflection_passes(&mut encoder, &data, scene.cars[0].body);
        }
        mark(&mut encoder);
        self.panel_passes(&mut encoder, panel_count as u32);
        mark(&mut encoder);
        if scene.mirrors && !draws.is_empty() && !(phone && self.frames % PHONE_PAUSE != 2) {
            self.mirror_pass(&mut encoder, &data, scene.cars[0].body, &draws);
        }
        mark(&mut encoder);
        self.depth_passes(&mut encoder, &view_proj, &draws, camera.eye);
        mark(&mut encoder);
        self.scene_passes(&mut encoder, &view_proj, &draws, camera.eye, particles.len() as u32);
        mark(&mut encoder);
        if scene.wet.water > 0.05 && !self.quality.bare {
            self.puddle_pass(&mut encoder);
        }
        self.post_passes(&mut encoder, output, hud_count as u32);
        mark(&mut encoder);
        if let Some(probe) = &mut gauge {
            probe.end(&mut encoder);
        }
        self.queue.submit([encoder.finish()]);
        if let Some(probe) = &mut gauge {
            probe.collect();
        }
        self.probe = probe;
        self.previous_view_proj = still;
        self.clock = scene.time;
        self.settled += 1;
        self.frames += 1;
    }

    fn shadow_passes(&self, encoder: &mut CommandEncoder, cascades: &[Mat4; 4], due: [bool; 4], draws: &[Draw], eye: Vec3) {
        for (k, matrix) in cascades.iter().enumerate().filter(|(k, _)| due[*k]) {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                depth_stencil_attachment: Some(depth_attachment(&self.cascade_views[k], 1.0)),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.cascade_groups[k].things, &[]);
            pass.set_bind_group(1, &self.object_group, &[0]);
            pass.set_pipeline(&self.shadow_object);
            self.draw_spans(&mut pass, &self.prop_spans, matrix, eye, false);
            let texel = 2.0 / matrix.row(0).truncate().length() / self.quality.shadow_size as f32;
            if !self.quality.phone || k < 2 {
                self.draw_cars(&mut pass, draws, matrix, false, Some(texel));
            }
            pass.set_bind_group(0, &self.cascade_groups[k].nature, &[]);
            pass.set_pipeline(&self.shadow_tree);
            self.draw_plants(&mut pass, &self.trees, 6, matrix, eye, 700.0);
            if k < 3 && !self.quality.phone {
                self.troupe.draw(&mut pass, &self.shadow_people, &self.cascade_groups[k].people, Watched::Shaded);
            }
        }
    }

    fn reflection_passes(&mut self, encoder: &mut CommandEncoder, data: &FrameData, body: Mat4) {
        let eye = body.transform_point3(Vec3::new(0.0, 0.75, -0.2));
        let count = if self.near_ready { self.quality.capture_faces as usize } else { 6 };
        for _ in 0..count {
            let face = self.next_face;
            self.next_face = (face + 1) % 6;
            let matrix = face_matrix(face, eye);
            let face_data = FrameData {
                view_proj: matrix,
                inverse_view_proj: matrix.inverse(),
                eye: eye.extend(self.sky.turn),
                options: Vec4::new(0.0, 0.0, data.options.z, data.options.w),
                viewport: data.viewport * Vec4::W,
                lens: data.lens * Vec4::new(0.0, 0.0, 1.0, 1.0),
                ..*data
            };
            self.queue.write_buffer(&self.face_buffers[face], 0, bytemuck::bytes_of(&face_data));
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &self.near_raw.levels[0][face],
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Store },
                })],
                depth_stencil_attachment: Some(depth_attachment(&self.capture_depth, 0.0)),
                ..Default::default()
            });
            let shared = &self.face_groups[face];
            pass.set_bind_group(1, &self.object_group, &[0]);
            self.draw_world(&mut pass, &self.capture, shared, &matrix, eye);
            self.troupe.draw(&mut pass, &self.people_captured, &shared.people, Watched::Around);
            pass.set_bind_group(0, &shared.nature, &[]);
            pass.set_pipeline(&self.capture.sky);
            pass.draw(0..3, 0..1);
        }
        let size = self.quality.capture_size;
        filter_cube(&self.device, encoder, &self.shrink_cube, &self.soften_cube, &self.shared.clamped, &self.near_raw, &self.near_cube, size, 24.0);
        self.near_ready = true;
    }

    fn panel_passes(&self, encoder: &mut CommandEncoder, count: u32) {
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &self.shared.panel_levels[0],
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.panel_pipeline);
            pass.set_bind_group(0, &self.panel_group, &[]);
            pass.set_vertex_buffer(0, self.panel_buffer.slice(..));
            pass.draw(0..count, 0..1);
        }
        for (view, group) in self.shared.panel_levels[1..].iter().zip(&self.panel_shrink) {
            draw_to(encoder, view, &self.shrink_pipeline, group);
        }
    }

    fn mirror_pass(&self, encoder: &mut CommandEncoder, data: &FrameData, body: Mat4, draws: &[Draw]) {
        let views = [-1.0, 1.0].map(|side| {
            let (matrix, eye) = cockpit::mirror(side);
            (matrix * body.inverse(), body.transform_point3(eye))
        });
        for (buffer, (matrix, eye)) in self.mirror_buffers.iter().zip(views) {
            self.queue.write_buffer(buffer, 0, bytemuck::bytes_of(&FrameData {
                view_proj: matrix,
                previous_view_proj: matrix,
                inverse_view_proj: matrix.inverse(),
                eye: eye.extend(self.sky.turn),
                options: Vec4::new(0.0, 0.0, data.options.z, data.options.w),
                viewport: data.viewport * Vec4::W,
                lens: data.lens * Vec4::new(0.0, 0.0, 1.0, 1.0),
                forward: body.transform_vector3(Vec3::Z).extend(0.0),
                ..*data
            }));
        }
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &self.shared.mirrors,
                depth_slice: None,
                resolve_target: None,
                ops: Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Store },
            })],
            depth_stencil_attachment: Some(depth_attachment(&self.mirror_depth, 0.0)),
            ..Default::default()
        });
        let (width, height) = (self.quality.mirror_size as f32, (self.quality.mirror_size / 3) as f32);
        for (k, (matrix, eye)) in views.iter().enumerate() {
            pass.set_viewport(width * k as f32, 0.0, width, height, 0.0, 1.0);
            let shared = &self.mirror_groups[k];
            pass.set_bind_group(0, &shared.things, &[]);
            pass.set_bind_group(1, &self.object_group, &[0]);
            pass.set_pipeline(&self.capture.object);
            self.draw_cars(&mut pass, draws, matrix, false, None);
            self.draw_world(&mut pass, &self.capture, shared, matrix, *eye);
            self.troupe.draw(&mut pass, &self.people_captured, &shared.people, Watched::Around);
            pass.set_bind_group(0, &shared.nature, &[]);
            pass.set_pipeline(&self.capture.sky);
            pass.draw(0..3, 0..1);
        }
    }

    fn draw_world<'a>(&'a self, pass: &mut RenderPass<'a>, pipelines: &'a Pipelines, shared: &'a Parts<BindGroup>, matrix: &Mat4, eye: Vec3) {
        pass.set_bind_group(0, &shared.things, &[]);
        pass.set_pipeline(&pipelines.object);
        self.draw_spans(pass, &self.prop_spans, matrix, eye, false);
        pass.set_bind_group(0, &shared.nature, &[]);
        pass.set_pipeline(&pipelines.ground);
        self.draw_spans(pass, &self.ground_spans, matrix, eye, false);
        pass.set_pipeline(&pipelines.tree);
        self.draw_plants(pass, &self.trees, 6, matrix, eye, 4000.0);
    }

    fn depth_passes(&self, encoder: &mut CommandEncoder, matrix: &Mat4, draws: &[Draw], eye: Vec3) {
        let targets = self.targets.as_ref().unwrap();
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &targets.thin,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations { load: LoadOp::Clear(Color::TRANSPARENT), store: StoreOp::Store },
                })],
                depth_stencil_attachment: Some(depth_attachment(&targets.thin_depth, 0.0)),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.thin_group.things, &[]);
            pass.set_bind_group(1, &self.object_group, &[0]);
            pass.set_pipeline(&self.thin_object);
            self.draw_cars(&mut pass, draws, matrix, true, None);
            self.draw_spans(&mut pass, &self.prop_spans, matrix, eye, false);
            pass.set_bind_group(0, &self.thin_group.nature, &[]);
            if !self.quality.bare {
                pass.set_pipeline(&self.thin_ground);
                self.draw_spans(&mut pass, &self.ground_spans, matrix, eye, false);
            }
            pass.set_pipeline(&self.thin_tree);
            self.draw_plants(&mut pass, &self.trees, 6, matrix, eye, 4000.0);
            pass.set_pipeline(&self.thin_near_tree);
            self.draw_near_trees(&mut pass);
            if !self.quality.phone {
                self.troupe.draw(&mut pass, &self.thin_people, &self.thin_group.people, Watched::Seen);
            }
        }
        draw_to(encoder, &targets.ao_raw, &self.ao_pipeline, &targets.ao_group[self.frames % 2]);
        draw_to(encoder, &targets.ao, &self.ao_blur_pipeline, &targets.ao_blur_group);
    }

    fn scene_passes(&self, encoder: &mut CommandEncoder, matrix: &Mat4, draws: &[Draw], eye: Vec3, particles: u32) {
        let targets = self.targets.as_ref().unwrap();
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &targets.colour,
                depth_slice: None,
                resolve_target: Some(&targets.resolved),
                ops: Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Discard },
            })],
            depth_stencil_attachment: Some(depth_attachment(&targets.depth, 0.0)),
            ..Default::default()
        });
        let shared = &targets.main_group;
        pass.set_bind_group(0, &shared.things, &[]);
        pass.set_bind_group(1, &self.object_group, &[0]);
        pass.set_pipeline(&self.main.object);
        self.draw_cars(&mut pass, draws, matrix, true, None);
        self.draw_world(&mut pass, &self.main, shared, matrix, eye);
        pass.set_pipeline(&self.near_tree);
        self.draw_near_trees(&mut pass);
        self.troupe.draw(&mut pass, &self.people, &shared.people, Watched::Seen);
        pass.set_bind_group(0, &shared.nature, &[]);
        if self.skid_count > 0 {
            pass.set_pipeline(&self.skid);
            pass.set_vertex_buffer(0, self.skid_buffer.slice(..));
            pass.draw(0..6, 0..self.skid_count);
        }
        if self.guide_count > 0 {
            pass.set_pipeline(&self.skid);
            pass.set_vertex_buffer(0, self.guide_buffer.slice(..));
            pass.draw(0..6, 0..self.guide_count);
        }
        pass.set_pipeline(&self.grass);
        self.draw_plants(&mut pass, &self.grass_plants, 27, matrix, eye, self.quality.grass_distance);
        pass.set_pipeline(&self.main.sky);
        pass.draw(0..3, 0..1);
        pass.set_bind_group(0, &shared.things, &[]);
        pass.set_pipeline(&self.blended);
        self.draw_spans(&mut pass, &self.prop_spans, matrix, eye, true);
        if particles > 0 {
            pass.set_bind_group(0, &shared.nature, &[]);
            pass.set_pipeline(&self.puff);
            pass.set_vertex_buffer(0, self.particle_buffer.slice(..));
            pass.draw(0..6, 0..particles);
        }
    }

    fn puddle_pass(&self, encoder: &mut CommandEncoder) {
        let targets = self.targets.as_ref().unwrap();
        draw_to(encoder, &targets.puddle, &self.puddle_pipeline, &targets.puddle_group[self.frames % 2]);
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &targets.resolved,
                depth_slice: None,
                resolve_target: None,
                ops: Operations { load: LoadOp::Load, store: StoreOp::Store },
            })],
            ..Default::default()
        });
        for (pipeline, group) in self.pour_pipelines.iter().zip(&targets.pour_groups) {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    fn post_passes(&self, encoder: &mut CommandEncoder, output: &TextureView, hud_vertices: u32) {
        let targets = self.targets.as_ref().unwrap();
        let k = self.frames % 2;
        draw_to(encoder, &targets.steady[k], &self.steady_pipeline, &targets.steady_group[k]);
        draw_to(encoder, &targets.focused, &self.focus_pipeline, &targets.focus_group[k]);
        draw_to(encoder, &targets.blurred, &self.motion_pipeline, &targets.motion_group);
        for (view, group) in targets.bloom.iter().zip(&targets.shrink_groups) {
            draw_to(encoder, view, &self.shrink_pipeline, group);
        }
        draw_to(encoder, &targets.level[k], &self.adapt_pipeline, &targets.adapt_group[k]);
        for k in (0..BLOOM_LEVELS - 1).rev() {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &targets.bloom[k],
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations { load: LoadOp::Load, store: StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.grow_pipeline);
            pass.set_bind_group(0, &targets.grow_groups[k], &[]);
            pass.draw(0..3, 0..1);
        }
        draw_to(encoder, output, &self.compose_pipeline, &targets.compose_group[k]);
        if hud_vertices > 0 {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: output,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations { load: LoadOp::Load, store: StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.overlay_pipeline);
            pass.set_bind_group(0, &self.overlay_group, &[]);
            pass.set_vertex_buffer(0, self.overlay_buffer.slice(..));
            pass.draw(0..hud_vertices, 0..1);
        }
    }
}

fn depth_attachment(view: &TextureView, clear: f32) -> RenderPassDepthStencilAttachment<'_> {
    RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(Operations { load: LoadOp::Clear(clear), store: StoreOp::Store }),
        stencil_ops: None,
    }
}

#[allow(clippy::too_many_arguments)]
fn filter_cube(device: &Device, encoder: &mut CommandEncoder, shrink: &RenderPipeline, soften: &RenderPipeline, sampler: &Sampler, raw: &Cube, filtered: &Cube, size: u32, samples: f32) {
    let bind = |pipeline: &RenderPipeline, buffer: &Buffer, source: &TextureView| {
        group(device, pipeline, &[
            (0, buffer.as_entire_binding()),
            (1, BindingResource::Sampler(sampler)),
            (3, BindingResource::TextureView(source)),
        ])
    };
    for level in 1..raw.levels.len() {
        let source = cube_level(raw, level - 1);
        for face in 0..6 {
            let buffer = cube_uniform(device, face, [(size >> level) as f32, 0.0, 0.0, 0.0]);
            draw_to(encoder, &raw.levels[level][face], shrink, &bind(shrink, &buffer, &source));
        }
    }
    for level in 0..filtered.levels.len() {
        let roughness = level as f32 / (filtered.levels.len() - 1) as f32;
        for face in 0..6 {
            let buffer = cube_uniform(device, face, [roughness, size as f32, samples, 0.0]);
            draw_to(encoder, &filtered.levels[level][face], soften, &bind(soften, &buffer, &raw.whole));
        }
    }
}
