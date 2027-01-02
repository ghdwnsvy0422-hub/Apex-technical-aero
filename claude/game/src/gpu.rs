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

#[cfg(not(target_arch = "wasm32"))]
const RANKS: [DeviceType; 4] = [DeviceType::DiscreteGpu, DeviceType::IntegratedGpu, DeviceType::VirtualGpu, DeviceType::Other];

#[cfg(not(target_arch = "wasm32"))]
fn rank(adapter: &Adapter) -> usize {
    let kind = adapter.get_info().device_type;
    RANKS.iter().position(|known| *known == kind).unwrap_or(RANKS.len())
}

pub async fn request(adapter: &Adapter) -> Result<(Device, Queue), RequestDeviceError> {
    adapter
        .request_device(&DeviceDescriptor {
            required_features: adapter.features() & (Features::TEXTURE_COMPRESSION_BC | if cfg!(target_arch = "wasm32") { Features::TEXTURE_COMPRESSION_ASTC } else { Features::empty() } | probe::NEEDS),
            memory_hints: MemoryHints::MemoryUsage,
            ..Default::default()
        })
        .await
}

impl Gpu {
    #[cfg(not(target_arch = "wasm32"))]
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

    #[cfg(not(target_arch = "wasm32"))]
    fn start(adapter: Adapter) -> Result<Gpu, String> {
        let card = adapter.get_info();
        let name = format!("{} {:?} {:?} {}", card.name, card.backend, card.device_type, card.driver_info);
        let (device, queue) = pollster::block_on(request(&adapter)).map_err(|error| {
            eprintln!("graphics {name}: {error}");
            format!("{name}: {error}")
        })?;
        Ok(Gpu::guard(adapter, device, queue))
    }

    #[cfg(target_arch = "wasm32")]
    pub fn given() -> Result<(Instance, Gpu), String> {
        let (instance, adapter, device, queue) = crate::browser::ready().ok_or("그래픽 장치가 아직 준비되지 않았습니다")?;
        Ok((instance, Gpu::guard(adapter, device, queue)))
    }

    fn guard(adapter: Adapter, device: Device, queue: Queue) -> Gpu {
        let card = adapter.get_info();
        let name = format!("{} {:?} {:?} {}", card.name, card.backend, card.device_type, card.driver_info);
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
        Gpu { adapter, device, queue, lost, kind: card.device_type }
    }
}
