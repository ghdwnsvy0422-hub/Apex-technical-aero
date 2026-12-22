use serde::Deserialize;
use std::collections::HashMap;

const KINDS: [&str; 12] = ["band", "jag", "stars", "triangles", "word", "spot", "feathers", "fern", "tower", "chilli", "cross", "swirl"];
const VIEWS: [&str; 4] = ["side", "top", "back", "front"];
pub const WORD: usize = 4;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Trim {
    pub kind: String,
    pub colour: String,
    pub dir: [f32; 3],
    pub range: [f32; 2],
    pub mirror: bool,
    pub wave: [f32; 2],
    pub y: Option<[f32; 2]>,
    pub z: Option<[f32; 2]>,
    pub view: String,
    pub at: [f32; 2],
    pub size: [f32; 2],
    pub tilt: f32,
    pub text: Option<String>,
    pub font: Option<String>,
}

impl Trim {
    pub fn kind(&self) -> Option<usize> {
        KINDS.iter().position(|kind| *kind == self.kind)
    }

    pub fn view(&self) -> usize {
        VIEWS.iter().position(|view| *view == self.view).unwrap_or(0)
    }
}

#[derive(Debug)]
pub struct Lids {
    all: HashMap<String, Vec<Trim>>,
}

pub fn parse(text: &str) -> Result<Lids, String> {
    let all: HashMap<String, Vec<Trim>> = serde_json::from_str(text).map_err(|e| format!("lids.json: {e}"))?;
    for (code, trims) in &all {
        if let Some(trim) = trims.iter().find(|trim| trim.kind().is_none()) {
            return Err(format!("{code}: unknown helmet shape {}", trim.kind));
        }
    }
    Ok(Lids { all })
}

impl Lids {
    pub fn load() -> Result<Lids, String> {
        parse(include_str!("../data/lids.json"))
    }

    pub fn of(&self, code: &str) -> &[Trim] {
        self.all.get(code).map_or(&[], Vec::as_slice)
    }

    pub fn len(&self) -> usize {
        self.all.len()
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
}
