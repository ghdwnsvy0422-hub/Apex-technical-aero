use crate::crowd::{extra, Crowd, Order, View, EXTRAS, LEVELS};
use crate::people::{self, Cast, Person, Shape, Skinned, FRAMES, SHEET, SHEET_LEVELS, SLOTS};
use crate::coat::{Coat, Use};
use crate::render::{settle, texture, write_coat, write_level, Quality};
use crate::crew::Works;
use crate::limbs::{halved, Rig};
use crate::{assets, crew, detail, wear};
use glam::{Mat4, Vec3};
use std::ops::Range;
use wgpu::util::DeviceExt;
use wgpu::*;

pub const SKINNED: [VertexAttribute; 6] = vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Snorm8x4, 3 => Unorm16x2, 4 => Uint8x4, 5 => Unorm8x4];
pub const PERSON: [VertexAttribute; 3] = vertex_attr_array![6 => Float32x4, 7 => Float32x4, 8 => Float32x4];
const EACH: usize = 3;
const AROUND: f32 = 150.0;
const SHADED: f32 = 190.0;
const SPARSE: f32 = 90.0;
const PHONE_ZOOM: f32 = 0.3;

#[derive(Clone, Copy, PartialEq)]
pub enum Watched {
    Seen,
    Around,
    Shaded,
}

struct List {
    buffer: Buffer,
    runs: Vec<(usize, Range<u32>)>,
}

pub struct Troupe {
    crowd: Crowd,
    vertices: Buffer,
    indices: Buffer,
    shapes: Vec<(i32, Range<u32>)>,
    group: BindGroup,
    rigs: Vec<Option<Rig>>,
    palette: Texture,
    lists: [List; 3],
}

pub fn layout(device: &Device) -> BindGroupLayout {
    let entry = |binding, visibility, filterable, view_dimension| BindGroupLayoutEntry {
        binding,
        visibility,
        ty: BindingType::Texture { sample_type: TextureSampleType::Float { filterable }, view_dimension, multisampled: false },
        count: None,
    };
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("people"),
        entries: &[
            entry(0, ShaderStages::FRAGMENT, true, TextureViewDimension::D2Array),
            entry(1, ShaderStages::FRAGMENT, true, TextureViewDimension::D2Array),
            entry(2, ShaderStages::VERTEX, false, TextureViewDimension::D2),
        ],
    })
}

fn sheets(device: &Device, queue: &Queue, stamp: u64, skip: u32) -> Result<[TextureView; 2], String> {
    let coat = Coat::of(device);
    let skip = skip.max(coat.pared());
    let data = people::clothes(stamp, coat)?;
    let formats = [coat.format(Use::Cover), coat.format(Use::Relief)];
    let layers = people::table().figures.len() as u32;
    let targets = formats.map(|format| texture(device, SHEET.0 >> skip, SHEET.1 >> skip, layers, SHEET_LEVELS - skip, 1, format, TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST));
    let each = data.len() / (layers as usize * 2);
    for (k, part) in data.chunks(each).enumerate() {
        let sheet = assets::Sheet { width: SHEET.0 >> coat.pared(), height: SHEET.1 >> coat.pared(), levels: SHEET_LEVELS - coat.pared(), data: part.to_vec() };
        write_coat(queue, &targets[k % 2], k as u32 / 2, &sheet, skip - coat.pared());
        if k % 8 == 7 {
            settle(device, queue);
        }
    }
    Ok(targets.map(|target| target.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() })))
}

impl Troupe {
    pub fn new(device: &Device, queue: &Queue, layout: &BindGroupLayout, people: &[Person], skip: u32) -> Result<Troupe, String> {
        let cast = Cast::load()?;
        let extras = wear::shapes();
        assert_eq!((extra(0, false), extras.len()), (cast.figures.len() * LEVELS, EXTRAS * 2));
        let (mut vertices, mut indices, mut shapes): (Vec<Skinned>, Vec<u16>, _) = (Vec::new(), Vec::new(), Vec::new());
        for Shape { vertices: points, indices: corners } in cast.figures.iter().flat_map(|figure| &figure.levels).chain(&extras) {
            let first = indices.len() as u32;
            indices.extend(corners);
            shapes.push((vertices.len() as i32, first..indices.len() as u32));
            vertices.extend(points);
        }
        if indices.len() % 2 == 1 {
            indices.push(0);
        }
        let rigs = Rig::all(&cast, "suit");
        let moves: Vec<u16> = cast.figures.iter().flat_map(|figure| &figure.moves).copied().collect();
        let across = FRAMES * SLOTS * 3;
        let rows = (moves.len() / (across * 4)) as u32;
        assert_eq!(rows as usize, people::count_of_rows());
        let led = (crew::MOST * crew::EACH).div_ceil(FRAMES) as u32;
        let palette = texture(device, across as u32, rows + led, 1, 1, 1, TextureFormat::Rgba16Float, TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST);
        write_level(queue, &palette, 0, 0, across as u32, rows, 8, bytemuck::cast_slice(&moves));
        let [colour, relief] = sheets(device, queue, cast.stamp, skip)?;
        let sight = palette.create_view(&Default::default());
        let views = [&colour, &relief, &sight];
        let entries: Vec<BindGroupEntry> = views.iter().enumerate().map(|(k, view)| BindGroupEntry { binding: k as u32, resource: BindingResource::TextureView(view) }).collect();
        let fixed = |contents: &[u8], usage| device.create_buffer_init(&util::BufferInitDescriptor { label: Some("people"), contents, usage });
        let list = || List {
            buffer: device.create_buffer(&BufferDescriptor {
                label: Some("people seen"),
                size: ((people.len() + crew::MOST * crew::EACH) * EACH * std::mem::size_of::<Person>()) as u64,
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            runs: Vec::new(),
        };
        Ok(Troupe {
            crowd: Crowd::new(people),
            vertices: fixed(bytemuck::cast_slice(&vertices), BufferUsages::VERTEX),
            indices: fixed(bytemuck::cast_slice(&indices), BufferUsages::INDEX),
            shapes,
            rigs,
            palette,
            group: device.create_bind_group(&BindGroupDescriptor { label: Some("people"), layout, entries: &entries }),
            lists: [list(), list(), list()],
        })
    }

    pub fn gather(&mut self, queue: &Queue, quality: &Quality, matrix: &Mat4, eye: Vec3, fov: f32, works: &Works) {
        self.lead(queue, works);
        let guests = &works.people;
        let zoom = 1.0 / (detail::apparent(1.0, fov) * quality.plainness);
        let sparse = if quality.phone { SPARSE } else { f32::MAX };
        let zoom = if quality.phone { PHONE_ZOOM / detail::apparent(1.0, fov) } else { zoom };
        let views = [
            View { eye, matrix: Some(*matrix), zoom, finest: 0, reach: quality.view_distance, sparse },
            View { eye, matrix: None, zoom: 1.0, finest: 3, reach: AROUND, sparse },
            View { eye, matrix: None, zoom: 1.0, finest: 2, reach: SHADED, sparse },
        ];
        for (list, view) in self.lists.iter_mut().zip(&views).take(if quality.phone { 1 } else { views.len() }) {
            let Order { instances, runs } = self.crowd.order(view, guests);
            queue.write_buffer(&list.buffer, 0, bytemuck::cast_slice(&instances));
            list.runs = runs;
        }
    }

    fn lead(&self, queue: &Queue, works: &Works) {
        for (k, (person, motion)) in works.people.iter().zip(&works.motions).enumerate() {
            let Some(rig) = &self.rigs[person.figure()] else { continue };
            let at = Origin3d { x: (k % FRAMES * SLOTS * 3) as u32, y: (people::count_of_rows() + k / FRAMES) as u32, z: 0 };
            let cells: Vec<u16> = rig.pose(person, motion).palette.iter().flatten().map(|value| halved(*value)).collect();
            queue.write_texture(
                TexelCopyTextureInfo { texture: &self.palette, mip_level: 0, origin: at, aspect: TextureAspect::All },
                bytemuck::cast_slice(&cells),
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(cells.len() as u32 * 2), rows_per_image: None },
                Extent3d { width: cells.len() as u32 / 4, height: 1, depth_or_array_layers: 1 },
            );
        }
    }

    pub fn draw<'a>(&'a self, pass: &mut RenderPass<'a>, pipeline: &'a RenderPipeline, shared: &'a BindGroup, watched: Watched) {
        let list = &self.lists[watched as usize];
        if list.runs.is_empty() {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, shared, &[]);
        pass.set_bind_group(2, &self.group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, list.buffer.slice(..));
        pass.set_index_buffer(self.indices.slice(..), IndexFormat::Uint16);
        for (shape, count) in &list.runs {
            let (base, range) = &self.shapes[*shape];
            pass.draw_indexed(range.clone(), *base, count.clone());
        }
    }
}
