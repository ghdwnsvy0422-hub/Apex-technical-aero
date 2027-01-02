mod chime;
mod contact;
#[cfg(all(feature = "sound", not(target_arch = "wasm32")))]
mod device;
#[cfg(target_arch = "wasm32")]
#[path = "browser/device.rs"]
mod device;
#[cfg(target_arch = "wasm32")]
pub use device::pump;
mod engine;
mod music;
mod recording;
mod scene;
mod signal;
mod stage;
mod synth;
mod tone;
mod voice;

pub use chime::Chime;
pub use music::{score, Tune};
pub use scene::{Crowd, Cues, Ear, Mix, Scene, Seat, Source, State, Tyre, Walls, MOST_OTHERS, OWN};
pub use stage::Stage;
pub use synth::Synth;

use crate::game::Game;
use crate::replay::Heard;
use crate::sim::Car;
use crate::track::Track;
use chime::Bell;
use music::Band;
use scene::FIELDS;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::{AcqRel, Acquire, Relaxed, Release}};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use tone::Ease;

const STALE_SECONDS: f32 = 0.25;
const FRESH: usize = 4;

struct Post {
    pages: [[AtomicU32; FIELDS]; 3],
    middle: AtomicUsize,
    writing: AtomicUsize,
    reading: AtomicUsize,
}

impl Default for Post {
    fn default() -> Post {
        Post {
            pages: std::array::from_fn(|_| std::array::from_fn(|_| AtomicU32::new(0))),
            middle: AtomicUsize::new(1),
            writing: AtomicUsize::new(0),
            reading: AtomicUsize::new(2),
        }
    }
}

impl Post {
    fn send(&self, scene: &Scene) {
        let page = self.writing.load(Relaxed);
        for (field, value) in self.pages[page].iter().zip(scene.packed()) {
            field.store(value, Relaxed);
        }
        self.writing.store(self.middle.swap(page | FRESH, AcqRel) & !FRESH, Relaxed);
    }

    fn take(&self) -> Option<Scene> {
        if self.middle.load(Relaxed) & FRESH == 0 {
            return None;
        }
        let page = self.middle.swap(self.reading.load(Relaxed), AcqRel) & !FRESH;
        self.reading.store(page, Relaxed);
        Some(Scene::unpacked(&std::array::from_fn(|k| self.pages[page][k].load(Relaxed))))
    }
}

const WAITING: usize = 4;

pub struct Shared {
    post: Post,
    mix: [AtomicU32; 6],
    muted: AtomicBool,
    away: AtomicBool,
    rung: AtomicUsize,
    chimes: [AtomicUsize; WAITING],
    tune: AtomicUsize,
}

impl Default for Shared {
    fn default() -> Shared {
        Shared {
            post: Post::default(),
            mix: Mix::default().parts().map(|part| AtomicU32::new(part.to_bits())),
            muted: AtomicBool::new(false),
            away: AtomicBool::new(false),
            rung: AtomicUsize::new(0),
            chimes: Default::default(),
            tune: AtomicUsize::new(0),
        }
    }
}

impl Shared {
    pub fn publish(&self, state: &State) {
        self.show(&Scene::alone(state));
    }

    pub fn show(&self, scene: &Scene) {
        self.post.send(scene);
    }

    pub fn ring(&self, chime: Chime) {
        let turn = self.rung.load(Relaxed);
        self.chimes[turn % WAITING].store(chime as usize, Relaxed);
        self.rung.store(turn.wrapping_add(1), Release);
    }

    pub fn score(&self, tune: Option<Tune>) {
        self.tune.store(tune.map_or(0, |tune| tune.number() + 1), Relaxed);
    }

    pub fn mix(&self) -> Mix {
        Mix::from(std::array::from_fn(|k| f32::from_bits(self.mix[k].load(Relaxed))))
    }

    pub fn set_mix(&self, mix: &Mix) {
        for (field, part) in self.mix.iter().zip(mix.sane().parts()) {
            field.store(part.to_bits(), Relaxed);
        }
    }

    pub fn volume(&self) -> f32 {
        self.mix().master
    }

    pub fn set_volume(&self, volume: f32) {
        self.set_mix(&Mix { master: volume, ..self.mix() });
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
    left: usize,
    fresh: usize,
    bell: Bell,
    rung: usize,
    band: Band,
}

impl Player {
    pub fn new(rate: f32, shared: Arc<Shared>) -> Player {
        shared.post.take();
        let rung = shared.rung.load(Relaxed);
        Player { bell: Bell::new(rate), band: Band::new(rate), rung, synth: Synth::new(rate), shared, gain: Ease::new(rate, 0.030), left: 0, fresh: (rate * STALE_SECONDS) as usize }
    }

    pub fn fill(&mut self, frames: &mut [[f32; 2]]) {
        self.world(frames);
        let rung = self.shared.rung.load(Acquire);
        let mix = self.shared.mix();
        let open = if self.shared.is_muted() || self.shared.away.load(Relaxed) { 0.0 } else { mix.master };
        let tune = self.shared.tune.load(Relaxed).checked_sub(1).and_then(Tune::at);
        self.band.add(tune, open * mix.music, frames);
        let loud = open * mix.effects;
        let waiting = rung.wrapping_sub(std::mem::replace(&mut self.rung, rung)).min(WAITING);
        for turn in (1..=waiting).rev().map(|back| rung.wrapping_sub(back)) {
            self.bell.ring(Chime::ALL[self.shared.chimes[turn % WAITING].load(Relaxed)]);
        }
        for frame in frames {
            if self.bell.is_quiet() {
                break;
            }
            let sound = self.bell.next() * loud;
            *frame = frame.map(|sample| over(sample, sound));
        }
    }

    fn world(&mut self, frames: &mut [[f32; 2]]) {
        let scene = self.shared.post.take();
        if scene.is_some() {
            self.left = self.fresh;
        }
        let mix = self.shared.mix();
        let audible = self.left > 0 && !self.shared.is_muted() && !self.shared.away.load(Relaxed);
        self.left = self.left.saturating_sub(frames.len());
        let target = if audible { mix.master } else { 0.0 };
        let silent = target == 0.0 && self.gain.value() < 1e-6;
        if let Some(scene) = scene {
            if silent { self.synth.miss(&scene) } else { self.synth.hear(&scene) }
        }
        if silent {
            frames.fill([0.0; 2]);
            return;
        }
        self.synth.set_mix(&mix);
        self.synth.run(frames);
        for frame in frames {
            let gain = self.gain.to(target);
            *frame = frame.map(|sample| sample * gain);
        }
    }
}

fn over(world: f32, added: f32) -> f32 {
    (world + added * (1.0 - world.abs())).clamp(-1.0, 1.0)
}

pub struct Sound {
    shared: Arc<Shared>,
    stage: Stage,
    _playing: Sender<()>,
}

impl Sound {
    pub fn open() -> Sound {
        let shared = Arc::new(Shared::default());
        let (playing, ended) = channel();
        crate::host::thread::spawn(|| Tune::ALL.map(|tune| tune.load().inspect_err(|error| eprintln!("{error}"))));
        #[cfg(any(feature = "sound", target_arch = "wasm32"))]
        device::start(shared.clone(), ended);
        #[cfg(not(any(feature = "sound", target_arch = "wasm32")))]
        drop(ended);
        Sound { shared, stage: Stage::default(), _playing: playing }
    }

    pub fn hear(&mut self, game: &Game) {
        self.shared.show(&self.stage.watch(game));
    }

    pub fn replay(&mut self, track: &Track, heard: &Heard, dt: f32) {
        self.shared.show(&self.stage.replay(track, heard, dt));
    }

    pub fn ring(&self, chime: Chime) {
        self.shared.ring(chime);
    }

    pub fn score(&self, tune: Option<Tune>) {
        self.shared.score(tune);
    }

    pub fn mix(&self) -> Mix {
        self.shared.mix()
    }

    pub fn set_mix(&self, mix: Mix) {
        self.shared.set_mix(&mix);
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
