use glam::{Mat4, Vec3};
use std::collections::{HashMap, HashSet};
use wgpu::util::DeviceExt;
use wgpu::*;

const CELL: u32 = 384;
const VIEWS: u32 = 8;
const SPECIES: [(&str, usize); 8] = [
    ("fir_tree_01", 0),
    ("fir_tree_01", 1),
    ("fir_tree_01", 2),
    ("jacaranda_tree", 0),
    ("tree_small_02", 0),
    ("island_tree_01", 0),
    ("searsia_burchellii", 0),
    ("searsia_lucida", 0),
];
const CLUMP_CELL: u32 = 256;
const CLUMPS: u32 = 8;
const CELL_SHARE: [f32; 8] = [0.050, 0.055, 0.058, 0.040, 0.058, 0.062, 0.090, 0.098];
const CARDS: usize = 3;
const STOUT: f32 = 0.55;
const FIRS: usize = 3;
const SPRUCE: usize = 0;
const MOST_BARK: usize = 5200;

const SHADER: &str = r#"
struct View { matrix: mat4x4f, turn: mat4x4f, uv: vec4f, ball: vec4f }
@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var albedo: texture_2d<f32>;
@group(0) @binding(2) var tiled: sampler;
struct Out { @builtin(position) clip: vec4f, @location(0) normal: vec3f, @location(1) uv: vec2f, @location(2) place: vec3f }
@vertex fn vs(@location(0) p: vec3f, @location(1) n: vec3f, @location(2) uv: vec2f) -> Out {
  var out: Out;
  out.clip = view.matrix * vec4f(p, 1.0);
  out.normal = (view.turn * vec4f(n, 0.0)).xyz;
  out.place = p;
  out.uv = uv * view.uv.xy + view.uv.zw;
  return out;
}
struct Pair { @location(0) albedo: vec4f, @location(1) normal: vec4f }
@fragment fn fs(in: Out) -> Pair {
  let texel = textureSample(albedo, tiled, in.uv);
  if (texel.a < 0.5) { discard; }
  var depth = 1.0;
  if (view.ball.w > 0.0) {
    let q = (in.place - view.ball.xyz) / view.ball.w;
    let ragged = 0.78 + 0.24 * sin(q.x * 7.0 + 1.0) * sin(q.y * 9.0 + q.z * 5.0) + 0.10 * sin(q.x * 27.0) * sin(q.y * 31.0 + q.z * 17.0);
    if (sin(q.x * 19.0 + q.z * 7.0 + 2.0) * sin(q.y * 17.0 + q.z * 13.0) > 0.86 - 0.35 * length(q)) { discard; }
    if (length(q) > ragged) { discard; }
    let toward = (view.turn * vec4f(q, 0.0)).z;
    depth = mix(0.16, 1.0, smoothstep(-0.55, 0.45, toward + 0.25 * q.y));
  }
  var n = normalize(in.normal);
  if (n.z < 0.0) { n = -n; }
  return Pair(vec4f(texel.rgb * depth, 1.0), vec4f(n * 0.5 + 0.5, 1.0));
}
"#;

struct Primitive {
    vertices: Vec<[f32; 8]>,
    indices: Vec<u32>,
    texture: image::RgbaImage,
    uv: [f32; 4],
    leafy: bool,
    thick: bool,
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
            let mut texture = image::open(folder.join(uri)).unwrap().to_rgba8();
            let title = primitive.material().name().unwrap_or("").to_string();
            let mask = folder.join("alpha.png");
            if primitive.material().alpha_mode() != gltf::material::AlphaMode::Opaque && mask.exists() {
                let mask = image::open(mask).unwrap().resize_exact(texture.width(), texture.height(), image::imageops::FilterType::Triangle).to_luma8();
                for (pixel, mask) in texture.pixels_mut().zip(mask.pixels()) {
                    pixel[3] = mask[0];
                }
            }
            let leafy = title.contains("leaves") || title.contains("twig");
            if leafy && !folder.join("alpha.png").exists() {
                for pixel in texture.pixels_mut().filter(|p| (p[0] as u32 + p[1] as u32 + p[2] as u32) < 36) {
                    pixel[3] = 0;
                }
            }
            Primitive {
                leafy,
                thick: !leafy && !title.contains("branch") && !title.contains("searsia"),
                vertices,
                indices: reader.read_indices().unwrap().into_u32().collect(),
                texture,
                uv: [1.0, 1.0, 0.0, 0.0],
            }
        })
        .collect();
    (primitives, low, high)
}

fn target(device: &Device, cell: u32, format: TextureFormat, samples: u32, usage: TextureUsages) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d { width: cell * VIEWS, height: cell, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: samples,
        dimension: TextureDimension::D2,
        format,
        usage: usage | TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    })
}

fn read_back(device: &Device, queue: &Queue, texture: &Texture) -> image::RgbaImage {
    let (width, height) = (texture.width(), texture.height());
    let row = width * 4;
    let buffer = device.create_buffer(&BufferDescriptor {
        label: None,
        size: (row * height) as u64,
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
    image::RgbaImage::from_raw(width, height, data).unwrap()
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

struct Shot {
    matrix: Mat4,
    turn: Mat4,
    ball: [f32; 4],
}

struct Studio {
    device: Device,
    queue: Queue,
    pipeline: RenderPipeline,
    sampler: Sampler,
}

const FORMATS: [TextureFormat; 2] = [TextureFormat::Rgba8UnormSrgb, TextureFormat::Rgba8Unorm];

impl Studio {
    fn open() -> Studio {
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
            targets: &[Some(FORMATS[0].into()), Some(FORMATS[1].into())],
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
        Studio { device, queue, pipeline, sampler }
    }

    fn strip(&self, primitives: &[&Primitive], shots: &[Shot], cell: u32) -> [image::RgbaImage; 2] {
        let (device, queue) = (&self.device, &self.queue);
        let resolved = FORMATS.map(|f| target(device, cell, f, 1, TextureUsages::COPY_SRC));
        let sampled = FORMATS.map(|f| target(device, cell, f, 4, TextureUsages::empty()));
        let depth = target(device, cell, TextureFormat::Depth32Float, 4, TextureUsages::empty());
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
                queue,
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
            let groups: Vec<BindGroup> = shots
                .iter()
                .map(|shot| {
                    let mut data = [0f32; 40];
                    data[..16].copy_from_slice(&shot.matrix.to_cols_array());
                    data[16..32].copy_from_slice(&shot.turn.to_cols_array());
                    data[32..36].copy_from_slice(&primitive.uv);
                    data[36..].copy_from_slice(&shot.ball);
                    let uniform = device.create_buffer_init(&util::BufferInitDescriptor {
                        label: None,
                        contents: bytemuck::cast_slice(&data),
                        usage: BufferUsages::UNIFORM,
                    });
                    device.create_bind_group(&BindGroupDescriptor {
                        label: None,
                        layout: &self.pipeline.get_bind_group_layout(0),
                        entries: &[
                            BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                            BindGroupEntry {
                                binding: 1,
                                resource: BindingResource::TextureView(&texture.create_view(&Default::default())),
                            },
                            BindGroupEntry { binding: 2, resource: BindingResource::Sampler(&self.sampler) },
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
                pass.set_pipeline(&self.pipeline);
                pass.set_vertex_buffer(0, vertices.slice(..));
                pass.set_index_buffer(indices.slice(..), IndexFormat::Uint32);
                for (view, group) in groups.iter().enumerate() {
                    pass.set_viewport((view as u32 * cell) as f32, 0.0, cell as f32, cell as f32, 0.0, 1.0);
                    pass.set_bind_group(0, group, &[]);
                    pass.draw_indexed(0..primitive.indices.len() as u32, 0, 0..1);
                }
            }
            queue.submit([encoder.finish()]);
            device.poll(PollType::Wait).unwrap();
        }
        let mut linear = false;
        resolved.each_ref().map(|texture| {
            let mut strip = read_back(device, queue, texture);
            unpremultiply(&mut strip, linear);
            spread_colour(&mut strip);
            linear = true;
            strip
        })
    }
}

struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}

struct Clump {
    key: [i32; 3],
    centre: Vec3,
    area: f32,
}

fn place(v: &[f32; 8]) -> Vec3 {
    Vec3::new(v[0], v[1], v[2])
}

fn clumps(primitives: &[Primitive], cell: f32) -> Vec<Clump> {
    let mut cells: HashMap<[i32; 3], (Vec3, f32)> = HashMap::new();
    for primitive in primitives.iter().filter(|p| p.leafy) {
        for t in primitive.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| place(&primitive.vertices[t[k] as usize]));
            let middle = (a + b + c) / 3.0;
            let area = (b - a).cross(c - a).length() * 0.5;
            let entry = cells.entry((middle / cell).floor().as_ivec3().to_array()).or_default();
            entry.0 += middle * area;
            entry.1 += area;
        }
    }
    let mut clumps: Vec<Clump> = cells.into_iter().filter(|(_, (_, area))| *area > 0.0).map(|(key, (sum, area))| Clump { key, centre: sum / area, area }).collect();
    clumps.sort_by(|a, b| b.area.total_cmp(&a.area).then(a.key.cmp(&b.key)));
    clumps
}

fn shelter(taken: &HashSet<[i32; 3]>, key: [i32; 3]) -> f32 {
    let mut blocked = 0.0;
    let mut total = 0.0;
    for x in -1i32..=1 {
        for y in -1i32..=1 {
            for z in -1i32..=1 {
                if [x, y, z] == [0; 3] {
                    continue;
                }
                let weight = if y > 0 { 1.6 } else if y == 0 { 1.0 } else { 0.4 };
                for step in 1..=4 {
                    total += weight;
                    if taken.contains(&[key[0] + x * step, key[1] + y * step, key[2] + z * step]) {
                        blocked += weight;
                    }
                }
            }
        }
    }
    1.0 - blocked / total
}

#[derive(Default)]
struct Shape {
    vertices: Vec<[f32; 10]>,
    indices: Vec<u32>,
}

fn slim(p: Vec3, size: f32) -> Vec3 {
    let up = ((p.y / size - 0.12) / 0.38).clamp(0.0, 1.0);
    let share = STOUT + (1.0 - STOUT) * up * up * (3.0 - 2.0 * up);
    Vec3::new(p.x * share, p.y, p.z * share)
}

fn bark(primitives: &[Primitive], size: f32, slender: bool) -> Shape {
    let mut grain = size * 0.0035;
    loop {
        let mut shape = Shape::default();
        let mut names: HashMap<[i32; 3], u32> = HashMap::new();
        let mut sums: Vec<([f32; 6], f32)> = Vec::new();
        let mut seen = HashSet::new();
        for primitive in primitives.iter().filter(|p| !p.leafy) {
            let ids: Vec<u32> = primitive
                .vertices
                .iter()
                .map(|v| {
                    let p = place(v);
                    let key = [(p.x / grain).round() as i32, (p.y / (grain * 2.6)).round() as i32, (p.z / grain).round() as i32];
                    let id = *names.entry(key).or_insert_with(|| {
                        sums.push(([0.0; 6], 0.0));
                        sums.len() as u32 - 1
                    });
                    let sum = &mut sums[id as usize];
                    (0..6).for_each(|k| sum.0[k] += v[k]);
                    sum.1 += 1.0;
                    id
                })
                .collect();
            for t in primitive.indices.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|k| ids[t[k] as usize]);
                let mut key = [a, b, c];
                key.sort();
                if a != b && b != c && a != c && seen.insert(key) {
                    shape.indices.extend([a, b, c]);
                }
            }
        }
        if shape.indices.len() / 3 > MOST_BARK {
            grain *= 1.18;
            continue;
        }
        shape.vertices = sums
            .iter()
            .map(|(sum, count)| {
                let p = Vec3::new(sum[0], sum[1], sum[2]) / *count;
                let p = if slender { p } else { slim(p, size) };
                let n = Vec3::new(sum[3], sum[4], sum[5]).normalize_or(Vec3::Y);
                let shade = 0.45 + 0.55 * (1.0 - (p.y / size).clamp(0.0, 1.0));
                [p.x, p.y, p.z, n.x, n.y, n.z, 0.0, 0.0, shade, 0.0]
            })
            .collect();
        return shape;
    }
}

fn foliage(shape: &mut Shape, clumps: &[Clump], cell: f32, row: usize) {
    let taken: HashSet<[i32; 3]> = clumps.iter().map(|c| c.key).collect();
    let whole: f32 = clumps.iter().map(|c| c.area).sum();
    let heart = clumps.iter().map(|c| c.centre * c.area).sum::<Vec3>() / whole;
    let typical = clumps[clumps.len() / 3].area;
    let mut dice = Dice(row as u64 + 5);
    for clump in clumps.iter().filter(|c| c.area > typical * 0.05) {
        let out = (clump.centre - Vec3::new(heart.x, clump.centre.y * 0.45 + heart.y * 0.55, heart.z)).normalize_or(Vec3::Y);
        let open = shelter(&taken, clump.key);
        let half = cell * 1.02 * (clump.area / typical).powf(0.33).clamp(0.45, 1.1);
        let start = dice.next() * std::f32::consts::TAU;
        for k in 0..CARDS {
            let yaw = start + k as f32 * 2.1 + dice.range(-0.3, 0.3);
            let lift: f32 = if k + 1 == CARDS { dice.range(0.7, 1.1) } else { dice.range(-0.35, 0.35) };
            let facing = Vec3::new(yaw.cos() * lift.cos(), lift.sin(), yaw.sin() * lift.cos());
            let right = Vec3::Y.cross(facing).normalize();
            let up = facing.cross(right);
            let (sin, cos) = dice.range(-0.35, 0.35).sin_cos();
            let (right, up) = (right * cos + up * sin, up * cos - right * sin);
            let middle = clump.centre + Vec3::new(dice.range(-0.2, 0.2), dice.range(-0.15, 0.15), dice.range(-0.2, 0.2)) * cell;
            let pick = (dice.next() * CLUMPS as f32) as u32 % CLUMPS;
            let flip = dice.next() > 0.5;
            let base = shape.vertices.len() as u32;
            for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let p = middle + (right * x + up * y) * half;
                let n = (out * 0.8 + (right * x + up * y) * 0.45).normalize();
                let u = (pick as f32 + 0.5 + if flip { -x } else { x } * 0.492) / CLUMPS as f32;
                let v = (row as f32 + 0.5 - y * 0.492) / SPECIES.len() as f32;
                let flex = (Vec3::new(p.x, 0.0, p.z).length() + (p.y - heart.y).max(0.0) * 0.5) * 0.02 + 0.01;
                shape.vertices.push([p.x, p.y, p.z, n.x, n.y, n.z, u, v, open, flex]);
            }
            shape.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
        }
    }
}

fn spruce(shape: &mut Shape, size: f32) {
    let mut dice = Dice(41);
    let top = size * 0.985;
    let mut y = size * 0.045;
    while y < top {
        let up = y / top;
        let reach = size * 0.172 * (1.0 - up).powf(0.86) + size * 0.006;
        let round = dice.range(0.86, 1.10);
        let count = (5.0 + 5.0 * (1.0 - up)).round() as usize;
        let start = dice.next() * std::f32::consts::TAU;
        for k in 0..count {
            let yaw = start + (k as f32 + dice.range(-0.28, 0.28)) / count as f32 * std::f32::consts::TAU;
            let long = reach * round * dice.range(0.74, 1.14);
            let out = Vec3::new(yaw.cos(), 0.0, yaw.sin());
            let droop = dice.range(0.20, 0.42) * (1.0 - up * 1.35);
            let along = (out - Vec3::Y * droop).normalize();
            let side = Vec3::Y.cross(out).normalize();
            let root = Vec3::new(0.0, y + dice.range(-0.010, 0.010) * size, 0.0);
            for (sheet, wide) in [(0, long * 0.36 + size * 0.010), (1, long * 0.20 + size * 0.008)] {
                let roll: f32 = if sheet == 0 { dice.range(-0.35, 0.35) } else { std::f32::consts::FRAC_PI_2 + dice.range(-0.3, 0.3) };
                let across = side * roll.cos() + along.cross(side) * roll.sin();
                let pick = (dice.next() * CLUMPS as f32) as u32 % CLUMPS;
                let flip = if dice.next() > 0.5 { -1.0 } else { 1.0 };
                let base = shape.vertices.len() as u32;
                for (x, share) in [(-1.0f32, 0.02f32), (1.0, 0.02), (1.0, 1.06), (-1.0, 1.06)] {
                    let p = root + along * long * share + across * x * wide;
                    let n = (out * (0.35 + 0.45 * share) + Vec3::Y * 0.55 + across * x * 0.25).normalize();
                    let u = (pick as f32 + 0.5 + x * flip * 0.440) / CLUMPS as f32;
                    let v = (0.5 - (share * 2.0 - 1.08) * 0.440) / SPECIES.len() as f32;
                    shape.vertices.push([p.x, p.y, p.z, n.x, n.y, n.z, u, v, 0.30 + 0.70 * share.min(1.0), (long * share + y * 0.10) * 0.014 + 0.008]);
                }
                shape.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
            }
        }
        y += size * (0.030 - 0.014 * up);
    }
}

fn main() {
    let studio = Studio::open();
    let rows = SPECIES.len() as u32;
    let mut sheets = [(); 2].map(|_| image::RgbaImage::new(CELL * VIEWS, CELL * rows));
    let mut leaves = [(); 2].map(|_| image::RgbaImage::new(CLUMP_CELL * CLUMPS, CLUMP_CELL * rows));
    let mut sizes = Vec::new();
    let mut packed: Vec<u8> = (rows).to_le_bytes().to_vec();
    for (row, (name, node)) in SPECIES.iter().enumerate() {
        let (primitives, low, high) = load(name, *node);
        let reach = low.x.abs().max(high.x).max(low.z.abs()).max(high.z);
        let size = (high.y * 1.02).max(reach * 2.04);
        sizes.push(size);
        let around: Vec<Shot> = (0..VIEWS)
            .map(|view| {
                let turn = Mat4::from_rotation_y(-(view as f32) / VIEWS as f32 * std::f32::consts::TAU);
                let half = size * 0.5;
                Shot { matrix: Mat4::orthographic_rh(-half, half, 0.0, size, -60.0, 60.0) * turn, turn, ball: [0.0; 4] }
            })
            .collect();
        let whole: Vec<&Primitive> = primitives.iter().collect();
        let thin: Vec<&Primitive> = primitives.iter().filter(|p| !p.thick).collect();
        for (sheet, strip) in sheets.iter_mut().zip(studio.strip(&whole, &around, CELL)) {
            image::imageops::replace(sheet, &strip, 0, (row as u32 * CELL) as i64);
        }
        let cell = size * CELL_SHARE[row];
        let clumps = clumps(&primitives, cell);
        let close: Vec<Shot> = (0..CLUMPS as usize)
            .map(|k| {
                let clump = &clumps[k * (clumps.len() / 6) / CLUMPS as usize];
                let turn = Mat4::from_rotation_y(k as f32 * 2.4);
                let view = turn * Mat4::from_translation(-clump.centre);
                let r = cell * 1.0;
                Shot { matrix: Mat4::orthographic_rh(-r, r, -r, r, -r, r) * view, turn, ball: clump.centre.extend(r * 0.96).to_array() }
            })
            .collect();
        for (sheet, strip) in leaves.iter_mut().zip(studio.strip(&thin, &close, CLUMP_CELL)) {
            image::imageops::replace(sheet, &strip, 0, (row as u32 * CLUMP_CELL) as i64);
        }
        let mut shape = bark(&primitives, size, row < FIRS);
        let wood = shape.indices.len() / 3;
        if row == SPRUCE {
            spruce(&mut shape, size);
        } else {
            foliage(&mut shape, &clumps, cell, row);
        }
        packed.extend((shape.vertices.len() as u32).to_le_bytes());
        packed.extend((shape.indices.len() as u32).to_le_bytes());
        packed.extend(bytemuck::cast_slice::<_, u8>(&shape.vertices));
        packed.extend(bytemuck::cast_slice::<_, u8>(&shape.indices));
        println!("{name}/{node}: {size:.2} m, {wood} bark and {} leaf triangles", shape.indices.len() / 3 - wood);
    }
    let save = |[colour, normal]: &[image::RgbaImage; 2], name: &str| {
        colour.save(format!("assets/{name}_albedo.png")).unwrap();
        image::DynamicImage::ImageRgba8(normal.clone()).to_rgb8().save(format!("assets/{name}_normal.png")).unwrap();
    };
    save(&sheets, "trees");
    save(&leaves, "leaves");
    std::fs::write("assets/trees.bin", packed).unwrap();
    std::fs::write("data/trees.json", serde_json::to_string(&sizes).unwrap()).unwrap();
}
