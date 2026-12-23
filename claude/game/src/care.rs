use crate::store::Store;
use serde::{Deserialize, Serialize};
use wgpu::{Backend, DeviceType};

pub const FILE: &str = "start.json";

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Step {
    pub light: bool,
    pub backend: Option<Backend>,
}

pub const STEPS: [Step; 5] = [
    Step { light: false, backend: None },
    Step { light: true, backend: None },
    Step { light: true, backend: Some(Backend::Dx12) },
    Step { light: true, backend: Some(Backend::Vulkan) },
    Step { light: true, backend: Some(Backend::Gl) },
];

#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Start {
    step: usize,
    unfinished: bool,
    #[serde(skip)]
    fell: bool,
}

pub fn fitting(kind: DeviceType) -> Option<&'static str> {
    matches!(kind, DeviceType::IntegratedGpu | DeviceType::Cpu | DeviceType::VirtualGpu).then_some("low")
}

impl Start {
    pub fn begin(store: &Store) -> Start {
        let kept: Start = store.load(FILE).ok().flatten().unwrap_or_default();
        let step = if kept.unfinished { (kept.step + 1) % STEPS.len() } else { kept.step % STEPS.len() };
        let start = Start { step, unfinished: true, fell: kept.unfinished && step > 0 };
        start.keep(store);
        start
    }

    pub fn step(&self) -> Step {
        STEPS[self.step]
    }

    pub fn fell(&self) -> bool {
        self.fell
    }

    pub fn next(&mut self, store: &Store) -> bool {
        if self.step + 1 >= STEPS.len() {
            return false;
        }
        (self.step, self.unfinished, self.fell) = (self.step + 1, true, true);
        self.keep(store);
        true
    }

    pub fn risk(&mut self, store: &Store) {
        self.mark(store, true);
    }

    pub fn settle(&mut self, store: &Store) {
        if self.unfinished && self.step().backend.is_none() {
            self.step = 0;
        }
        self.mark(store, false);
    }

    fn mark(&mut self, store: &Store, unfinished: bool) {
        if self.unfinished != unfinished {
            self.unfinished = unfinished;
            self.keep(store);
        }
    }

    fn keep(&self, store: &Store) {
        if let Err(error) = store.save(FILE, self) {
            eprintln!("{error}");
        }
    }
}
