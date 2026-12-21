use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;
use wgpu::*;

const CELL: u32 = 384;
const VIEWS: u32 = 8;
const SPECIES: [(&str, usize); 6] = [
    ("fir_tree_01", 0),
    ("fir_tree_01", 1),
    ("fir_tree_01", 2),
    ("jacaranda_tree", 0),
    ("tree_small_02", 0),
    ("island_tree_01", 0),
];

const SHADER: &str = r#"
struct View { matrix: mat4x4f, turn: mat4x4f, uv: vec4f }
@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var albedo: texture_2d<f32>;
@group(0) @binding(2) var tiled: sampler;
struct Out { @builtin(position) clip: vec4f, @location(0) normal: vec3f, @location(1) uv: vec2f }
@vertex fn vs(@location(0) p: vec3f, @location(1) n: vec3f, @location(2) uv: vec2f) -> Out {
  var out: Out;
  out.clip = view.matrix * vec4f(p, 1.0);
  out.normal = (view.turn * vec4f(n, 0.0)).xyz;
  out.uv = uv * view.uv.xy + view.uv.zw;
  return out;
}
struct Pair { @location(0) albedo: vec4f, @location(1) normal: vec4f }
@fragment fn fs(in: Out) -> Pair {
  var n = normalize(in.normal);
  if (n.z < 0.0) { n = -n; }
  return Pair(vec4f(textureSample(albedo, tiled, in.uv).rgb, 1.0), vec4f(n * 0.5 + 0.5, 1.0));
}
"#;

struct Primitive {
    vertices: Vec<[f32; 8]>,
    indices: Vec<u32>,
    texture: image::RgbaImage,
    uv: [f32; 4],
}

fn load(name: &str, node: usize) -> (Vec<Primitive>, Vec3, Vec3) {
    let folder = std::path::Path::new("assets_raw").join(name);
    let gltf = gltf::Gltf::open(folder.join(format!("{name}.gltf"))).expect("gltf opens");
    let buffers = gltf::import_buffers(&gltf.document, Some(&folder), None).expect("buffers load");
    let mesh = gltf.nodes().nth(node).unwrap().mesh().unwrap();
    let mut low = Vec3::splat(f32::MAX);
    let mut high = Vec3::splat(f32::MIN);
    let primitives = mesh
        .primitives()
        .map(|primitive| {
            let bounds = primitive.bounding_box();
            low = low.min(Vec3::from(bounds.min));
            high = high.max(Vec3::from(bounds.max));
            let info = primitive.material().pbr_metallic_roughness().base_color_texture().unwrap();
            let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
            let normals = reader.read_normals().unwrap();
            let uvs: Vec<[f32; 2]> = match reader.read_tex_coords(info.tex_coord()) {
                Some(uvs) => uvs.into_f32().collect(),
                None => reader.read_positions().unwrap().map(|p| [p[0].atan2(p[2]) / 3.0, p[1] / 2.0]).collect(),
            };
            let vertices = reader
                .read_positions()
                .unwrap()
                .zip(normals)
                .zip(uvs)
                .map(|((p, n), t)| [p[0], p[1], p[2], n[0], n[1], n[2], t[0], t[1]])
                .collect();
            let gltf::image::Source::Uri { uri, .. } = info.texture().source().source() else {
                panic!("embedded image");
            };
            Primitive {
                vertices,
                indices: reader.read_indices().unwrap().into_u32().collect(),
                texture: image::open(folder.join(uri)).unwrap().to_rgba8(),
                uv: [1.0, 1.0, 0.0, 0.0],
            }
        })
        .collect();
    (primitives, low, high)
}

fn target(device: &Device, format: TextureFormat, samples: u32, usage: TextureUsages) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d { width: CELL * VIEWS, height: CELL, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: samples,
        dimension: TextureDimension::D2,
        format,
        usage: usage | TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    })
}

fn read_back(device: &Device, queue: &Queue, texture: &Texture) -> image::RgbaImage {
    let row = CELL * VIEWS * 4;
    let buffer = device.create_buffer(&BufferDescriptor {
        label: None,
        size: (row * CELL) as u64,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        TexelCopyBufferInfo {
            buffer: &buffer,
            layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
        },
        texture.size(),
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(MapMode::Read, |result| result.unwrap());
    device.poll(PollType::Wait).unwrap();
    let data = buffer.slice(..).get_mapped_range().to_vec();
    image::RgbaImage::from_raw(CELL * VIEWS, CELL, data).unwrap()
}

fn spread_colour(image: &mut image::RgbaImage) {
    for _ in 0..10 {
        let source = image.clone();
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            if pixel[3] > 0 || pixel[0] as u32 + pixel[1] as u32 + pixel[2] as u32 > 0 {
                continue;
            }
            let mut total = [0u32; 3];
            let mut count = 0;
            for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (1, -1), (-1, 1)] {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx < 0 || ny < 0 || nx >= source.width() as i32 || ny >= source.height() as i32 {
                    continue;
                }
                let near = source.get_pixel(nx as u32, ny as u32);
                if near[0] as u32 + near[1] as u32 + near[2] as u32 > 0 {
                    (0..3).for_each(|c| total[c] += near[c] as u32);
                    count += 1;
                }
            }
            if count > 0 {
                (0..3).for_each(|c| pixel[c] = (total[c] / count) as u8);
            }
        }
    }
}

fn unpremultiply(image: &mut image::RgbaImage, linear: bool) {
    let decode = |v: f32| if linear { v } else { v.powf(2.2) };
    let encode = |v: f32| if linear { v } else { v.powf(1.0 / 2.2) };
    for pixel in image.pixels_mut() {
        let alpha = pixel[3] as f32 / 255.0;
        if alpha > 0.0 && alpha < 1.0 {
            for c in 0..3 {
                pixel[c] = (encode((decode(pixel[c] as f32 / 255.0) / alpha).min(1.0)) * 255.0) as u8;
            }
        }
    }
}

fn main() {
    let instance = Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = pollster::block_on(adapter.request_device(&DeviceDescriptor {
        required_limits: Limits { max_buffer_size: 1 << 30, ..Default::default() },
        ..Default::default()
    }))
    .unwrap();
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: None,
        source: ShaderSource::Wgsl(SHADER.into()),
    });
    let formats = [TextureFormat::Rgba8UnormSrgb, TextureFormat::Rgba8Unorm];
    let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[VertexBufferLayout {
                array_stride: 32,
                step_mode: VertexStepMode::Vertex,
                attributes: &vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
            }],
        },
        primitive: Default::default(),
        depth_stencil: Some(DepthStencilState {
            format: TextureFormat::Depth32Float,
            depth_write_enabled: true,
            depth_compare: CompareFunction::Less,
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: MultisampleState { count: 4, ..Default::default() },
        fragment: Some(FragmentState {
            module: &module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(formats[0].into()), Some(formats[1].into())],
        }),
        multiview: None,
        cache: None,
    });
    let sampler = device.create_sampler(&SamplerDescriptor {
        address_mode_u: AddressMode::Repeat,
        address_mode_v: AddressMode::Repeat,
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        ..Default::default()
    });
    let mut sheets = [
        image::RgbaImage::new(CELL * VIEWS, CELL * SPECIES.len() as u32),
        image::RgbaImage::new(CELL * VIEWS, CELL * SPECIES.len() as u32),
    ];
    let mut sizes = Vec::new();
    for (row, (name, node)) in SPECIES.iter().enumerate() {
        let (primitives, low, high) = load(name, *node);
        let reach = low.x.abs().max(high.x).max(low.z.abs()).max(high.z);
        let size = (high.y * 1.02).max(reach * 2.04);
        sizes.push(size);
        let resolved = formats.map(|f| target(&device, f, 1, TextureUsages::COPY_SRC));
        let sampled = formats.map(|f| target(&device, f, 4, TextureUsages::empty()));
        let depth = target(&device, TextureFormat::Depth32Float, 4, TextureUsages::empty());
        let views = resolved.each_ref().map(|t| t.create_view(&Default::default()));
        let multi = sampled.each_ref().map(|t| t.create_view(&Default::default()));
        let depth = depth.create_view(&Default::default());
        for (k, primitive) in primitives.iter().enumerate() {
            let last = k + 1 == primitives.len();
            let vertices = device.create_buffer_init(&util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::cast_slice(&primitive.vertices),
                usage: BufferUsages::VERTEX,
            });
            let indices = device.create_buffer_init(&util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::cast_slice(&primitive.indices),
                usage: BufferUsages::INDEX,
            });
            let texture = device.create_texture_with_data(
                &queue,
                &TextureDescriptor {
                    label: None,
                    size: Extent3d {
                        width: primitive.texture.width(),
                        height: primitive.texture.height(),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: TextureFormat::Rgba8UnormSrgb,
                    usage: TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                Default::default(),
                &primitive.texture,
            );
            let groups: Vec<BindGroup> = (0..VIEWS)
                .map(|view| {
                    let turn = Mat4::from_rotation_y(-(view as f32) / VIEWS as f32 * std::f32::consts::TAU);
                    let half = size * 0.5;
                    let project = Mat4::orthographic_rh(-half, half, 0.0, size, -60.0, 60.0);
                    let mut data = [0f32; 36];
                    data[..16].copy_from_slice(&(project * turn).to_cols_array());
                    data[16..32].copy_from_slice(&turn.to_cols_array());
                    data[32..].copy_from_slice(&primitive.uv);
                    let uniform = device.create_buffer_init(&util::BufferInitDescriptor {
                        label: None,
                        contents: bytemuck::cast_slice(&data),
                        usage: BufferUsages::UNIFORM,
                    });
                    device.create_bind_group(&BindGroupDescriptor {
                        label: None,
                        layout: &pipeline.get_bind_group_layout(0),
                        entries: &[
                            BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                            BindGroupEntry {
                                binding: 1,
                                resource: BindingResource::TextureView(&texture.create_view(&Default::default())),
                            },
                            BindGroupEntry { binding: 2, resource: BindingResource::Sampler(&sampler) },
                        ],
                    })
                })
                .collect();
            let first = k == 0;
            let mut encoder = device.create_command_encoder(&Default::default());
            {
                let attachment = |i: usize| {
                    Some(RenderPassColorAttachment {
                        view: &multi[i],
                        depth_slice: None,
                        resolve_target: last.then_some(&views[i]),
                        ops: Operations {
                            load: if first { LoadOp::Clear(Color::TRANSPARENT) } else { LoadOp::Load },
                            store: StoreOp::Store,
                        },
                    })
                };
                let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                    color_attachments: &[attachment(0), attachment(1)],
                    depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                        view: &depth,
                        depth_ops: Some(Operations {
                            load: if first { LoadOp::Clear(1.0) } else { LoadOp::Load },
                            store: StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                pass.set_pipeline(&pipeline);
                pass.set_vertex_buffer(0, vertices.slice(..));
                pass.set_index_buffer(indices.slice(..), IndexFormat::Uint32);
                for (view, group) in groups.iter().enumerate() {
                    pass.set_viewport((view as u32 * CELL) as f32, 0.0, CELL as f32, CELL as f32, 0.0, 1.0);
                    pass.set_bind_group(0, group, &[]);
                    pass.draw_indexed(0..primitive.indices.len() as u32, 0, 0..1);
                }
            }
            queue.submit([encoder.finish()]);
            device.poll(PollType::Wait).unwrap();
        }
        for (i, texture) in resolved.iter().enumerate() {
            let mut strip = read_back(&device, &queue, texture);
            unpremultiply(&mut strip, i == 1);
            spread_colour(&mut strip);
            image::imageops::replace(&mut sheets[i], &strip, 0, (row as u32 * CELL) as i64);
        }
        println!("{name}/{node}: {size:.2} m");
    }
    sheets[0].save("assets/trees_albedo.png").unwrap();
    image::DynamicImage::ImageRgba8(sheets[1].clone())
        .to_rgb8()
        .save("assets/trees_normal.png")
        .unwrap();
    std::fs::write("data/trees.json", serde_json::to_string(&sizes).unwrap()).unwrap();
}
