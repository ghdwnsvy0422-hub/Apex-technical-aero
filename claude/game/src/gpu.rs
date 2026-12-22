use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use wgpu::*;

pub struct Gpu {
    pub adapter: Adapter,
    pub device: Device,
    pub queue: Queue,
    pub lost: Arc<AtomicBool>,
}

impl Gpu {
    pub fn open(instance: &Instance, surface: Option<&Surface>) -> Result<Gpu, String> {
        let adapter = pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::HighPerformance,
            compatible_surface: surface,
            ..Default::default()
        }))
        .map_err(|e| e.to_string())?;
        let (device, queue) = pollster::block_on(adapter.request_device(&DeviceDescriptor {
            required_limits: Limits { max_sampled_textures_per_shader_stage: 24, ..Default::default() },
            required_features: adapter.features() & Features::TEXTURE_COMPRESSION_BC,
            ..Default::default()
        }))
        .map_err(|e| e.to_string())?;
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
        Ok(Gpu { adapter, device, queue, lost })
    }
}
