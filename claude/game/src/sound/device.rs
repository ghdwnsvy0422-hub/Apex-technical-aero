use super::{Player, Shared};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Error, ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::Arc;
use crate::host::thread;
use crate::host::time::Duration;

const BLOCK: usize = 256;
const CHECK: Duration = Duration::from_millis(250);
const REOPEN: Duration = Duration::from_secs(2);
const RARELY: Duration = Duration::from_secs(15);
const MOST_REOPENS: u32 = 5;

pub fn start(shared: Arc<Shared>, ended: Receiver<()>) {
    let spawned = thread::Builder::new().name("sound".into()).spawn(move || keep(&shared, &ended));
    if let Err(error) = spawned {
        eprintln!("소리 없이 진행합니다: {error}");
    }
}

fn keep(shared: &Arc<Shared>, ended: &Receiver<()>) {
    let mut failures = 0;
    let mut heard = false;
    loop {
        let broken = Arc::new(AtomicBool::new(false));
        match open(shared, &broken) {
            Ok(_stream) => {
                (heard, failures) = (true, 0);
                while !broken.load(Ordering::Relaxed) {
                    if ended.recv_timeout(CHECK) == Err(RecvTimeoutError::Disconnected) {
                        return;
                    }
                }
            }
            Err(error) => {
                failures += 1;
                if !heard && failures == 1 || failures == MOST_REOPENS {
                    eprintln!("소리 장치를 열 수 없어 소리 없이 진행합니다: {error}");
                }
            }
        }
        if ended.recv_timeout(if !heard || failures > MOST_REOPENS { RARELY } else { REOPEN }) == Err(RecvTimeoutError::Disconnected) {
            return;
        }
    }
}

fn open(shared: &Arc<Shared>, broken: &Arc<AtomicBool>) -> Result<Stream, Error> {
    let device = cpal::default_host().default_output_device().ok_or(ErrorKind::DeviceNotAvailable)?;
    let supported = device.default_output_config()?;
    let (format, config) = (supported.sample_format(), supported.config());
    let build = match format {
        SampleFormat::I8 => stream::<i8>,
        SampleFormat::I16 => stream::<i16>,
        SampleFormat::I24 => stream::<cpal::I24>,
        SampleFormat::I32 => stream::<i32>,
        SampleFormat::U8 => stream::<u8>,
        SampleFormat::U16 => stream::<u16>,
        SampleFormat::U32 => stream::<u32>,
        SampleFormat::F32 => stream::<f32>,
        SampleFormat::F64 => stream::<f64>,
        _ => return Err(ErrorKind::UnsupportedConfig.into()),
    };
    let stream = build(&device, config, shared.clone(), broken.clone())?;
    stream.play()?;
    Ok(stream)
}

fn stream<T: SizedSample + FromSample<f32>>(device: &cpal::Device, config: StreamConfig, shared: Arc<Shared>, broken: Arc<AtomicBool>) -> Result<Stream, Error> {
    let channels = config.channels.max(1) as usize;
    let mut player = Player::new(config.sample_rate as f32, shared);
    let mut block = [[0.0; 2]; BLOCK];
    device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            for part in data.chunks_mut(BLOCK * channels) {
                let frames = &mut block[..part.len().div_ceil(channels)];
                player.fill(frames);
                for (out, [left, right]) in part.chunks_mut(channels).zip(frames) {
                    out.fill(T::EQUILIBRIUM);
                    match out {
                        [only] => *only = T::from_sample((*left + *right) * 0.5),
                        [first, second, ..] => (*first, *second) = (T::from_sample(*left), T::from_sample(*right)),
                        [] => {}
                    }
                }
            }
        },
        move |error| {
            if !matches!(error.kind(), ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged) {
                broken.store(true, Ordering::Relaxed);
            }
        },
        None,
    )
}
