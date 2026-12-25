use crate::livery::colour;
use glam::{Vec3, Vec4};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fans {
    pub team: Option<usize>,
    pub colour: Option<String>,
    pub share: f32,
}

impl Fans {
    pub fn known() -> &'static HashMap<String, Fans> {
        static KNOWN: LazyLock<HashMap<String, Fans>> = LazyLock::new(|| serde_json::from_str(include_str!("../data/fans.json")).expect("data/fans.json"));
        &KNOWN
    }

    pub fn packed(circuit: &str) -> Vec4 {
        let Some(fans) = Fans::known().get(circuit) else { return Vec4::ZERO };
        match (&fans.team, &fans.colour) {
            (Some(team), _) => Vec4::new(*team as f32, 0.0, 0.0, -fans.share),
            (_, Some(hex)) => colour(hex).map_or(Vec4::ZERO, |[r, g, b]| Vec3::new(r, g, b).extend(fans.share)),
            _ => Vec4::ZERO,
        }
    }
}
