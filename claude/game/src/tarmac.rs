use glam::Vec4;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tarmac {
    pub tone: f32,
    pub warm: f32,
    pub stone: f32,
    pub age: f32,
    pub patches: f32,
    pub blotch: f32,
    pub rough: f32,
}

const USUAL: Tarmac = Tarmac { tone: 1.0, warm: 0.0, stone: 0.5, age: 0.45, patches: 0.24, blotch: 0.6, rough: 0.4 };

impl Tarmac {
    pub fn of(circuit: &str) -> Tarmac {
        static KNOWN: LazyLock<HashMap<String, Tarmac>> = LazyLock::new(|| serde_json::from_str(include_str!("../data/roads.json")).expect("data/roads.json"));
        KNOWN.get(circuit).copied().unwrap_or(USUAL)
    }

    pub fn packed(&self) -> [Vec4; 2] {
        [Vec4::new(self.tone, self.warm, self.stone, self.age), Vec4::new(self.patches, self.blotch, 0.0, 0.0)]
    }
}
