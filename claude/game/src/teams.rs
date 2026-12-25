use crate::canvas::hex;
use crate::style::Style;
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use serde::Deserialize;

const DIMMEST: f32 = 0.13;

#[repr(C)]
#[derive(Clone, Copy, Debug, Deserialize, Pod, Zeroable)]
#[serde(default, deny_unknown_fields)]
pub struct Shape {
    pub nose_width: f32,
    pub nose_short: f32,
    pub nose_lift: f32,
    pub nose_square: f32,
    pub inlet_width: f32,
    pub inlet_height: f32,
    pub inlet_square: f32,
    pub inlet_rise: f32,
    pub lip: f32,
    pub sweep: f32,
    pub pod_width: f32,
    pub pod_drop: f32,
    pub pod_tail: f32,
    pub undercut: f32,
    pub undercut_end: f32,
    pub slide: f32,
    pub airbox_width: f32,
    pub airbox_height: f32,
    pub airbox_point: f32,
    pub horns: f32,
    pub spine_width: f32,
    pub fin_height: f32,
    pub fin_start: f32,
    pub fin_step: f32,
    pub pullrod: f32,
    pub anti_dive: f32,
    pub single_pylon: f32,
    pub second_mount: f32,
}

impl Default for Shape {
    fn default() -> Shape {
        Shape {
            nose_width: 1.0,
            nose_short: 0.0,
            nose_lift: 0.0,
            nose_square: 0.0,
            inlet_width: 1.0,
            inlet_height: 1.0,
            inlet_square: 0.0,
            inlet_rise: 0.0,
            lip: 0.075,
            sweep: 0.13,
            pod_width: 1.0,
            pod_drop: 0.0,
            pod_tail: 1.0,
            undercut: 1.0,
            undercut_end: 3.0,
            slide: 0.0,
            airbox_width: 1.0,
            airbox_height: 1.0,
            airbox_point: 0.0,
            horns: 0.0,
            spine_width: 1.0,
            fin_height: 1.0,
            fin_start: 0.20,
            fin_step: 0.0,
            pullrod: 0.0,
            anti_dive: 0.5,
            single_pylon: 0.0,
            second_mount: 0.0,
        }
    }
}

fn one() -> f32 {
    1.0
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub colour: String,
    #[serde(default)]
    pub metal: f32,
    pub plane: [f32; 3],
    pub lo: f32,
    pub hi: f32,
    pub x: Option<[f32; 2]>,
    pub y: Option<[f32; 2]>,
    pub z: Option<[f32; 2]>,
    pub part: Option<String>,
    #[serde(default)]
    pub sided: bool,
    pub centre: Option<[f32; 2]>,
    #[serde(default)]
    pub disc: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stamp {
    pub text: String,
    pub font: String,
    pub view: String,
    pub at: [f32; 2],
    pub height: f32,
    pub colour: String,
    #[serde(default)]
    pub tilt: f32,
    #[serde(default = "one")]
    pub squeeze: f32,
    pub x: Option<[f32; 2]>,
    pub z: Option<[f32; 2]>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Paint {
    pub base: String,
    #[serde(default)]
    pub depth: f32,
    #[serde(default)]
    pub metal: f32,
    pub coat: f32,
    pub mirror: String,
    pub accent: String,
    pub nut: String,
    pub suit: String,
    pub cover: Option<String>,
    pub layers: Vec<Layer>,
    pub decals: Vec<Stamp>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Driver {
    pub name: String,
    pub code: String,
    pub number: u32,
    pub rank: u32,
    pub face: usize,
    pub helmet: [String; 4],
}

#[derive(Clone, Debug, Deserialize)]
pub struct Team {
    pub name: String,
    pub short: String,
    pub sheet: String,
    pub chassis: String,
    pub power_unit: String,
    #[serde(default)]
    pub style: Style,
    #[serde(default)]
    pub shape: Shape,
    #[serde(flatten)]
    pub paint: Paint,
    pub drivers: Vec<Driver>,
}

impl Team {
    pub fn tint(&self) -> [f32; 3] {
        let read = |code: &str| {
            let [r, g, b, _] = hex(u32::from_str_radix(code.trim_start_matches('#'), 16).unwrap_or(0xffffff), 1.0);
            Vec3::new(r, g, b)
        };
        let vivid = |c: Vec3| 1.0 - c.min_element() / c.max_element().max(1e-3) > 0.5;
        let own = [&self.paint.base, &self.paint.accent].map(|code| read(code)).into_iter().find(|c| vivid(*c)).unwrap_or(read(&self.paint.base));
        let light = own.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        if light >= DIMMEST {
            return own.into();
        }
        let bright = own * (DIMMEST / light).min(1.0 / own.max_element());
        let light = light * bright.max_element() / own.max_element();
        bright.lerp(Vec3::ONE, (DIMMEST - light) / (1.0 - light)).into()
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Season {
    pub season: u32,
    pub teams: Vec<Team>,
}

impl Season {
    pub fn load() -> Result<Season, String> {
        serde_json::from_str(include_str!("../data/teams.json")).map_err(|e| format!("teams.json: {e}"))
    }
}
