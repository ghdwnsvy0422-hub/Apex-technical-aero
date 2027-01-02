use crate::gpu::Gpu;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use crate::host::time::Instant;
use wgpu::*;

pub const HDR: TextureFormat = TextureFormat::Rgba16Float;
pub const DEPTH: TextureFormat = TextureFormat::Depth32Float;

#[derive(Clone)]
pub struct Parts<T> {
    pub things: T,
    pub nature: T,
    pub people: T,
}

#[derive(Clone)]
pub struct Moulds {
    pub scene: ShaderModule,
    pub post: ShaderModule,
    pub cube: ShaderModule,
    pub overlay: ShaderModule,
    pub shared: Parts<BindGroupLayout>,
    pub object: BindGroupLayout,
    pub people: BindGroupLayout,
    pub staged: Parts<PipelineLayout>,
}

pub struct Recipe<'a> {
    pub layout: Option<&'a PipelineLayout>,
    pub module: &'a ShaderModule,
    pub vertex: &'a str,
    pub fragment: Option<&'a str>,
    pub buffers: &'a [VertexBufferLayout<'a>],
    pub target: Option<TextureFormat>,
    pub blend: Option<BlendState>,
    pub depth: Option<(CompareFunction, bool)>,
    pub samples: u32,
    pub cutout: bool,
    pub mirrored: bool,
    pub bias: (i32, f32),
    pub alone: bool,
}

pub struct Forge {
    pub device: Device,
    pub queue: Queue,
    careful: bool,
    turn: Mutex<()>,
    moulds: OnceLock<Result<Moulds, String>>,
    pipelines: Mutex<HashMap<String, RenderPipeline>>,
    stage: Mutex<(&'static str, Instant)>,
}

impl Forge {
    pub fn new(gpu: &Gpu) -> Forge {
        Forge {
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
            careful: gpu.kind == DeviceType::IntegratedGpu,
            turn: Mutex::new(()),
            moulds: OnceLock::new(),
            pipelines: Mutex::new(HashMap::new()),
            stage: Mutex::new(("", Instant::now())),
        }
    }

    pub fn moulds(&self, make: impl FnOnce(&Device) -> Result<Moulds, String>) -> Result<Moulds, String> {
        self.moulds.get_or_init(|| make(&self.device)).clone()
    }

    pub fn made(&self) -> usize {
        self.pipelines.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub fn enter(&self, name: &'static str) {
        let mut stage = self.stage.lock().unwrap_or_else(|e| e.into_inner());
        if cfg!(any(windows, target_arch = "wasm32")) {
            println!("stage {name} after {:.1} s", stage.1.elapsed().as_secs_f32());
        }
        *stage = (name, Instant::now());
    }

    pub fn stage(&self) -> &'static str {
        self.stage.lock().unwrap_or_else(|e| e.into_inner()).0
    }

    pub fn pipeline(&self, recipe: Recipe) -> RenderPipeline {
        let Recipe { vertex, fragment, samples, target, blend, depth, cutout, mirrored, bias, .. } = recipe;
        let name = format!("{vertex} {fragment:?} {samples} {target:?} {blend:?} {depth:?} {cutout} {mirrored} {bias:?}");
        let known = || self.pipelines.lock().unwrap_or_else(|e| e.into_inner()).get(&name).cloned();
        if let Some(pipeline) = known() {
            return pipeline;
        }
        let _alone = (self.careful || recipe.alone).then(|| self.turn.lock().unwrap_or_else(|e| e.into_inner()));
        if cfg!(any(windows, target_arch = "wasm32")) {
            println!("shader {vertex} {} x{samples}", fragment.unwrap_or("-"));
        }
        let made = shape(&self.device, recipe);
        self.pipelines.lock().unwrap_or_else(|e| e.into_inner()).insert(name, made.clone());
        made
    }
}

fn shape(device: &Device, recipe: Recipe) -> RenderPipeline {
    let targets = [recipe.target.map(|format| ColorTargetState { format, blend: recipe.blend, write_mask: ColorWrites::ALL })];
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(recipe.vertex),
        layout: recipe.layout,
        vertex: VertexState {
            module: recipe.module,
            entry_point: Some(recipe.vertex),
            compilation_options: Default::default(),
            buffers: recipe.buffers,
        },
        primitive: PrimitiveState {
            front_face: if recipe.mirrored { FrontFace::Cw } else { FrontFace::Ccw },
            ..Default::default()
        },
        depth_stencil: recipe.depth.map(|(depth_compare, depth_write_enabled)| DepthStencilState {
            format: DEPTH,
            depth_write_enabled,
            depth_compare,
            stencil: Default::default(),
            bias: DepthBiasState { constant: recipe.bias.0, slope_scale: recipe.bias.1, clamp: 0.0 },
        }),
        multisample: MultisampleState { count: recipe.samples, mask: !0, alpha_to_coverage_enabled: recipe.cutout },
        fragment: recipe.fragment.map(|entry| FragmentState {
            module: recipe.module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: if recipe.target.is_some() { &targets } else { &[] },
        }),
        multiview: None,
        cache: None,
    })
}
