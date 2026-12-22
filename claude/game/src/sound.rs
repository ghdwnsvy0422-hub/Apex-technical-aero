mod contact;
#[cfg(feature = "sound")]
mod device;
mod engine;
mod recording;
mod tone;

use crate::sim::{lateral_grip, longitudinal_grip, Car};
use crate::track::Surface;
use contact::{Contact, Crash, Wind};
use engine::Engine;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, LazyLock};
use tone::Ease;

const TUNE_EVERY: usize = 32;
const LOUDEST: f32 = 0.98;
const DEFAULT_VOLUME: f32 = 0.8;
const STALE_SECONDS: f32 = 0.25;
const SURFACES: [Surface; 5] = [Surface::Road, Surface::Kerb, Surface::Asphalt, Surface::Gravel, Surface::Grass];
const TOUCHING: u32 = 1 << 8;
const FIELDS: usize = 17;

static PEAK_RATIO: LazyLock<f32> = LazyLock::new(|| peak(longitudinal_grip));
static PEAK_ANGLE: LazyLock<f32> = LazyLock::new(|| peak(lateral_grip));

fn peak(grip: fn(f32) -> f32) -> f32 {
    (1..1000).map(|k| k as f32 * 0.001).max_by(|a, b| grip(*a).total_cmp(&grip(*b))).unwrap()
}

#[derive(Clone, Copy, Debug)]
pub struct Tyre {
    pub slip: f32,
    pub sliding: f32,
    pub surface: Surface,
    pub grounded: bool,
}

impl Default for Tyre {
    fn default() -> Tyre {
        Tyre { slip: 0.0, sliding: 0.0, surface: Surface::Road, grounded: false }
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct State {
    pub rpm: f32,
    pub throttle: f32,
    pub gear: usize,
    pub speed: f32,
    pub impact: f32,
    pub tyres: [Tyre; 4],
}

fn within(value: f32, most: f32) -> f32 {
    if value.is_nan() { 0.0 } else { value.clamp(0.0, most) }
}

impl State {
    pub fn of(car: &Car) -> State {
        State {
            rpm: car.rpm,
            throttle: car.controls.throttle,
            gear: car.gear,
            speed: car.velocity.length(),
            impact: car.impact,
            tyres: car.wheels.map(|wheel| Tyre {
                slip: (wheel.slip_ratio / *PEAK_RATIO).hypot(wheel.slip_angle / *PEAK_ANGLE),
                sliding: wheel.sliding,
                surface: wheel.surface,
                grounded: wheel.grounded,
            }),
        }
    }

    fn sane(&self) -> State {
        State {
            rpm: within(self.rpm, 18_000.0),
            throttle: within(self.throttle, 1.0),
            gear: self.gear,
            speed: within(self.speed, 130.0),
            impact: within(self.impact, 100.0),
            tyres: self.tyres.map(|tyre| Tyre { slip: within(tyre.slip, 20.0), sliding: within(tyre.sliding, 200.0), ..tyre }),
        }
    }

    fn packed(&self) -> [u32; FIELDS] {
        let mut all = [0; FIELDS];
        all[..5].copy_from_slice(&[self.rpm.to_bits(), self.throttle.to_bits(), self.gear as u32, self.speed.to_bits(), self.impact.to_bits()]);
        for (part, tyre) in all[5..].chunks_exact_mut(3).zip(&self.tyres) {
            let surface = SURFACES.iter().position(|surface| *surface == tyre.surface).unwrap_or(0) as u32;
            part.copy_from_slice(&[tyre.slip.to_bits(), tyre.sliding.to_bits(), surface | if tyre.grounded { TOUCHING } else { 0 }]);
        }
        all
    }

    fn unpacked(all: [u32; FIELDS]) -> State {
        State {
            rpm: f32::from_bits(all[0]),
            throttle: f32::from_bits(all[1]),
            gear: all[2] as usize,
            speed: f32::from_bits(all[3]),
            impact: f32::from_bits(all[4]),
            tyres: std::array::from_fn(|k| {
                let part = &all[5 + k * 3..];
                Tyre {
                    slip: f32::from_bits(part[0]),
                    sliding: f32::from_bits(part[1]),
                    surface: SURFACES[(part[2] & 0xff) as usize],
                    grounded: part[2] & TOUCHING != 0,
                }
            }),
        }
    }
}

fn limited(sample: f32) -> f32 {
    let square = sample * sample;
    LOUDEST * sample / (1.0 + square * square).sqrt().sqrt()
}

pub struct Synth {
    engine: Engine,
    contact: Contact,
    wind: Wind,
    crash: Crash,
    count: usize,
}

impl Synth {
    pub fn new(rate: f32) -> Synth {
        Synth { engine: Engine::new(rate), contact: Contact::new(rate), wind: Wind::new(rate), crash: Crash::new(rate), count: 0 }
    }

    pub fn fill(&mut self, state: &State, frames: &mut [[f32; 2]]) {
        let state = state.sane();
        self.engine.shift(state.gear);
        self.crash.strike(state.impact);
        for frame in frames {
            if self.count == 0 {
                self.engine.tune();
                self.contact.tune();
                self.wind.tune();
            }
            self.count = (self.count + 1) % TUNE_EVERY;
            let (engine, contact, wind) = (self.engine.next(&state), self.contact.next(&state), self.wind.next(&state));
            let crash = self.crash.next(&state);
            *frame = std::array::from_fn(|k| limited(engine[k] + contact[k] + wind[k] + crash));
        }
    }
}

pub struct Shared {
    fields: [AtomicU32; FIELDS],
    beat: AtomicU32,
    volume: AtomicU32,
    muted: AtomicBool,
    away: AtomicBool,
}

impl Default for Shared {
    fn default() -> Shared {
        Shared {
            fields: Default::default(),
            beat: AtomicU32::new(0),
            volume: AtomicU32::new(DEFAULT_VOLUME.to_bits()),
            muted: AtomicBool::new(false),
            away: AtomicBool::new(false),
        }
    }
}

impl Shared {
    pub fn publish(&self, state: &State) {
        for (field, value) in self.fields.iter().zip(state.packed()) {
            field.store(value, Relaxed);
        }
        self.beat.fetch_add(1, Relaxed);
    }

    pub fn volume(&self) -> f32 {
        f32::from_bits(self.volume.load(Relaxed))
    }

    pub fn set_volume(&self, volume: f32) {
        self.volume.store(within(volume, 1.0).to_bits(), Relaxed);
    }

    pub fn is_muted(&self) -> bool {
        self.muted.load(Relaxed)
    }

    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Relaxed);
    }

    pub fn set_focused(&self, focused: bool) {
        self.away.store(!focused, Relaxed);
    }
}

pub struct Player {
    synth: Synth,
    shared: Arc<Shared>,
    gain: Ease,
    beat: u32,
    left: usize,
    fresh: usize,
}

impl Player {
    pub fn new(rate: f32, shared: Arc<Shared>) -> Player {
        let beat = shared.beat.load(Relaxed);
        Player { synth: Synth::new(rate), shared, gain: Ease::new(rate, 0.030), beat, left: 0, fresh: (rate * STALE_SECONDS) as usize }
    }

    pub fn fill(&mut self, frames: &mut [[f32; 2]]) {
        let beat = self.shared.beat.load(Relaxed);
        if beat != self.beat {
            self.beat = beat;
            self.left = self.fresh;
        }
        let audible = self.left > 0 && !self.shared.is_muted() && !self.shared.away.load(Relaxed);
        self.left = self.left.saturating_sub(frames.len());
        let target = if audible { self.shared.volume() } else { 0.0 };
        if target == 0.0 && self.gain.value() < 1e-6 {
            frames.fill([0.0; 2]);
            return;
        }
        let state = State::unpacked(std::array::from_fn(|k| self.shared.fields[k].load(Relaxed)));
        self.synth.fill(&state, frames);
        for frame in frames {
            let gain = self.gain.to(target);
            *frame = frame.map(|sample| sample * gain);
        }
    }
}

pub struct Sound {
    shared: Arc<Shared>,
    _playing: Sender<()>,
}

impl Sound {
    pub fn open() -> Sound {
        let shared = Arc::new(Shared::default());
        let (playing, ended) = channel();
        #[cfg(feature = "sound")]
        device::start(shared.clone(), ended);
        #[cfg(not(feature = "sound"))]
        drop(ended);
        Sound { shared, _playing: playing }
    }

    pub fn follow(&self, car: &Car) {
        self.shared.publish(&State::of(car));
    }

    pub fn focus(&self, focused: bool) {
        self.shared.set_focused(focused);
    }

    pub fn set_volume(&self, volume: f32) {
        self.shared.set_volume(volume);
    }

    pub fn volume(&self) -> f32 {
        self.shared.volume()
    }

    pub fn is_muted(&self) -> bool {
        self.shared.is_muted()
    }

    pub fn toggle_mute(&self) -> bool {
        let muted = !self.is_muted();
        self.shared.set_muted(muted);
        muted
    }
}
