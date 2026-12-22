use crate::canvas::{Canvas, SHEET};
use crate::hud::HudVertex;
use crate::{logos, render};
use wgpu::*;

const FIRST_ROOM: u64 = 16_384;
const ATTRIBUTES: [VertexAttribute; 3] = vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4];
const BACKGROUND: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };

pub struct Overlay {
    device: Device,
    queue: Queue,
    pipeline: RenderPipeline,
    sheet: Texture,
    size: Buffer,
    group: BindGroup,
    vertices: Buffer,
    room: u64,
}

fn vertex_room(device: &Device, count: u64) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some("menu"),
        size: count * std::mem::size_of::<HudVertex>() as u64,
        usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Overlay {
    pub fn new(device: &Device, queue: &Queue, format: TextureFormat) -> Result<Overlay, String> {
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("menu"),
            source: ShaderSource::Wgsl(include_str!("../shaders/overlay.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("menu"),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("overlay_vertex"),
                compilation_options: Default::default(),
                buffers: &[VertexBufferLayout {
                    array_stride: std::mem::size_of::<HudVertex>() as u64,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &ATTRIBUTES,
                }],
            },
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("menu_fragment"),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState { format, blend: Some(BlendState::ALPHA_BLENDING), write_mask: ColorWrites::ALL })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let sheet = device.create_texture(&TextureDescriptor {
            label: Some("menu"),
            size: Extent3d { width: SHEET, height: SHEET, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::R8Unorm,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let size = device.create_buffer(&BufferDescriptor {
            label: Some("menu"),
            size: 16,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, mipmap_filter: FilterMode::Linear, ..Default::default() });
        let pictures = render::upload(device, queue, &logos::small()?, TextureFormat::Rgba8UnormSrgb);
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("menu"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry { binding: 0, resource: size.as_entire_binding() },
                BindGroupEntry { binding: 1, resource: BindingResource::TextureView(&sheet.create_view(&Default::default())) },
                BindGroupEntry { binding: 2, resource: BindingResource::Sampler(&sampler) },
                BindGroupEntry { binding: 3, resource: BindingResource::TextureView(&pictures) },
            ],
        });
        let vertices = vertex_room(device, FIRST_ROOM);
        Ok(Overlay { device: device.clone(), queue: queue.clone(), pipeline, sheet, size, group, vertices, room: FIRST_ROOM })
    }

    pub fn draw(&mut self, target: &TextureView, size: (u32, u32), canvas: &mut Canvas, fresh: bool) {
        if std::mem::take(&mut canvas.stale) {
            self.queue.write_texture(
                self.sheet.as_image_copy(),
                &canvas.ink.data,
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(SHEET), rows_per_image: None },
                self.sheet.size(),
            );
        }
        let count = canvas.vertices.len() as u64;
        if count > self.room {
            self.room = count.next_power_of_two();
            self.vertices = vertex_room(&self.device, self.room);
        }
        self.queue.write_buffer(&self.vertices, 0, bytemuck::cast_slice(&canvas.vertices));
        self.queue.write_buffer(&self.size, 0, bytemuck::cast_slice(&[size.0 as f32, size.1 as f32, 0.0, 0.0]));
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("menu"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations { load: if fresh { LoadOp::Clear(BACKGROUND) } else { LoadOp::Load }, store: StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.group, &[]);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.draw(0..count as u32, 0..1);
        }
        self.queue.submit([encoder.finish()]);
    }
}
