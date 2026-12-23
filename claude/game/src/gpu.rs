use crate::probe;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use wgpu::*;

pub struct Gpu {
    pub adapter: Adapter,
    pub device: Device,
    pub queue: Queue,
    pub lost: Arc<AtomicBool>,
    pub kind: DeviceType,
}

const RANKS: [DeviceType; 4] = [DeviceType::DiscreteGpu, DeviceType::IntegratedGpu, DeviceType::VirtualGpu, DeviceType::Other];

fn rank(adapter: &Adapter) -> usize {
    let kind = adapter.get_info().device_type;
    RANKS.iter().position(|known| *known == kind).unwrap_or(RANKS.len())
}

impl Gpu {
    pub fn open(instance: &Instance, surface: Option<&Surface>) -> Result<Gpu, String> {
        let first = pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::HighPerformance,
            compatible_surface: surface,
            ..Default::default()
        }))
        .map_err(|e| format!("쓸 수 있는 그래픽 카드를 찾지 못했습니다. DirectX 12나 Vulkan을 지원하는 그래픽 카드가 있어야 합니다. 그래픽 드라이버를 최신으로 바꿔 보세요.\n{e}"))?;
        let chosen = first.get_info();
        let mut reasons = Vec::new();
        match Gpu::start(first) {
            Ok(gpu) => return Ok(gpu),
            Err(reason) => reasons.push(reason),
        }
        let mut others = instance.enumerate_adapters(Backends::all());
        others.retain(|adapter| adapter.get_info() != chosen && surface.is_none_or(|surface| adapter.is_surface_supported(surface)));
        others.sort_by_key(rank);
        for adapter in others {
            match Gpu::start(adapter) {
                Ok(gpu) => return Ok(gpu),
                Err(reason) => reasons.push(reason),
            }
        }
        Err(format!("그래픽 카드를 열지 못했습니다. 그래픽 드라이버를 최신으로 바꿔 보세요.\n{}", reasons.join("\n")))
    }

    fn start(adapter: Adapter) -> Result<Gpu, String> {
        let card = adapter.get_info();
        let name = format!("{} {:?} {:?} {}", card.name, card.backend, card.device_type, card.driver_info);
        let (device, queue) = pollster::block_on(adapter.request_device(&DeviceDescriptor {
            required_limits: Limits { max_sampled_textures_per_shader_stage: 24, ..Default::default() },
            required_features: adapter.features() & (Features::TEXTURE_COMPRESSION_BC | probe::NEEDS),
            memory_hints: MemoryHints::MemoryUsage,
            ..Default::default()
        }))
        .map_err(|error| {
            eprintln!("graphics {name}: {error}");
            format!("{name}: {error}")
        })?;
        println!("graphics {name}");
        let lost = Arc::new(AtomicBool::new(false));
        let flag = lost.clone();
        device.set_device_lost_callback(move |reason, message| {
            if reason != DeviceLostReason::Destroyed || !message.is_empty() {
                eprintln!("device lost: {message}");
            }
            flag.store(true, Ordering::Relaxed);
        });
        let flag = lost.clone();
        device.on_uncaptured_error(Box::new(move |error| {
            if !flag.load(Ordering::Relaxed) {
                panic!("{error}");
            }
        }));
        Ok(Gpu { adapter, device, queue, lost, kind: card.device_type })
    }
}
