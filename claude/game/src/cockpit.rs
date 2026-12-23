use crate::assets::{self, Pixels};
use crate::driver::LapTimer;
use crate::hud::clock;
use crate::livery::colour;
use crate::sim::{Car, MAX_RPM, MAX_STEER};
use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Mat4, Vec3, Vec4};
use serde::Deserialize;

pub const EYE: Vec3 = Vec3::new(0.0, 0.752, -0.285);
pub const LOOK: Vec3 = Vec3::new(0.0, 0.622, -1.285);
pub const FIELD: f32 = 74.0;
pub const MIRROR: Vec3 = Vec3::new(0.585, 0.722, -0.794);
pub const MIRROR_HALF: [f32; 2] = [0.098, 0.030];
pub const UPPER_ARM: f32 = 0.290;
pub const FORE_ARM: f32 = 0.260;
const SHOULDER: Vec3 = Vec3::new(0.178, 0.500, -0.165);
const ELBOW_AWAY: Vec3 = Vec3::new(0.22, -1.0, -0.10);
const COLUMN: Vec3 = Vec3::new(0.0, 0.575, -0.680);
const TILT: f32 = 0.33;
const FULL_TURN: f32 = 1.72;
const FIRST_LIGHT: f32 = 7000.0;
const LAST_LIGHT: f32 = 12_400.0;
const MIRROR_BULGE: f32 = 0.42;
const MIRROR_CLEAR: f32 = 0.07;

extern "C" {
    fn apex_wrist(point: *mut [f32; 3]);
}

pub struct Pose {
    pub wheel: Mat4,
    pub arms: [Mat4; 4],
}

pub fn wrist() -> Vec3 {
    let mut point = [0.0; 3];
    unsafe { apex_wrist(&mut point) };
    point.into()
}

pub fn turn(steer: f32) -> f32 {
    let share = (steer / MAX_STEER).clamp(-1.0, 1.0);
    share.signum() * (1.0 - (1.0 - share.abs()).powf(2.6)) * FULL_TURN
}

fn limb(from: Vec3, to: Vec3) -> Mat4 {
    let back = (from - to).normalize();
    let right = Vec3::Y.cross(back).normalize_or(Vec3::X);
    Mat4::from_translation(from) * Mat4::from_mat3(Mat3::from_cols(right, back.cross(right), back))
}

pub fn pose(turn: f32) -> Pose {
    let wheel = Mat4::from_translation(COLUMN) * Mat4::from_rotation_x(-TILT) * Mat4::from_rotation_z(-turn);
    let mut arms = [Mat4::IDENTITY; 4];
    for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let mirror = Vec3::new(side, 1.0, 1.0);
        let hand = wheel.transform_point3(wrist() * mirror);
        let mut shoulder = SHOULDER * mirror;
        let longest = (UPPER_ARM + FORE_ARM) * 0.985;
        let reach = hand - shoulder;
        if reach.length() > longest {
            shoulder = hand - reach.normalize() * longest;
        }
        let reach = hand - shoulder;
        let distance = reach.length();
        let along = reach / distance;
        let share = (UPPER_ARM * UPPER_ARM - FORE_ARM * FORE_ARM + distance * distance) / (2.0 * distance);
        let height = (UPPER_ARM * UPPER_ARM - share * share).max(0.0).sqrt();
        let away = (ELBOW_AWAY * mirror).reject_from(along).normalize();
        let elbow = shoulder + along * share + away * height;
        arms[k * 2] = limb(shoulder, elbow);
        arms[k * 2 + 1] = limb(elbow, hand);
    }
    Pose { wheel, arms }
}

pub fn lights(rpm: f32) -> f32 {
    ((rpm - FIRST_LIGHT) / (LAST_LIGHT.min(MAX_RPM) - FIRST_LIGHT)).clamp(0.0, 1.0)
}

pub fn mirror(side: f32) -> (Mat4, Vec3) {
    let centre = MIRROR * Vec3::new(side, 1.0, 1.0);
    let seen = (centre - EYE).normalize();
    let wanted = Vec3::new(side * 0.10, -0.035, 1.0).normalize();
    let normal = (wanted - seen).normalize();
    let behind = (EYE - centre) - normal * 2.0 * (EYE - centre).dot(normal);
    let eye = centre + behind * MIRROR_BULGE;
    let right = Vec3::Y.cross(normal).normalize();
    let up = normal.cross(right);
    let near = (centre - eye).dot(normal);
    let offset = [(centre - eye).dot(right), (centre - eye).dot(up)];
    let depth = normal.extend(-normal.dot(eye));
    let row = |axis: Vec3, k: usize| (axis.extend(-axis.dot(eye)) * near - depth * offset[k]) / MIRROR_HALF[k];
    (Mat4::from_cols(row(right, 0), row(up, 1), Vec4::new(0.0, 0.0, 0.0, near + MIRROR_CLEAR), depth).transpose(), eye)
}

pub struct Readout {
    pub gear: String,
    pub speed: String,
    pub rpm: String,
    pub lap: String,
    pub current: String,
    pub last: String,
    pub best: String,
}

impl Readout {
    pub fn new(car: &Car, timer: &LapTimer) -> Readout {
        let time = |value: Option<f32>| value.map_or("-:--.---".to_string(), clock);
        Readout {
            gear: (car.gear + 1).to_string(),
            speed: format!("{:.0}", car.speed_kph()),
            rpm: format!("{:.0}", (car.rpm / 10.0).round() * 10.0),
            lap: format!("LAP {}", timer.lap.max(1)),
            current: clock(timer.current),
            last: time(timer.last),
            best: time(timer.best),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Button,
    Dial,
    Encoder,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Control {
    pub kind: Kind,
    pub at: [f32; 2],
    pub size: f32,
    pub colour: String,
    pub cap: String,
    pub label: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Lights {
    pub count: u32,
    pub y: f32,
    pub from: f32,
    pub to: f32,
    pub size: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Layout {
    pub face: [f32; 2],
    pub screen: [f32; 4],
    pub lights: Lights,
    pub controls: Vec<Control>,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Fitting {
    pub at: [f32; 2],
    pub size: f32,
    pub colour: f32,
    pub kind: u32,
}

const LIGHT: u32 = 3;
const DISPLAY: u32 = 4;
const WHITE: [u8; 3] = [226, 228, 232];
const DOTS_PER_MM: f32 = 2048.0 / 300.0;

impl Layout {
    pub fn load() -> Result<Layout, String> {
        serde_json::from_str(include_str!("../data/cockpit.json")).map_err(|e| format!("cockpit.json: {e}"))
    }

    pub fn fittings(&self) -> Result<Vec<Fitting>, String> {
        let mut all = Vec::new();
        for control in &self.controls {
            colour(&control.colour)?;
            let [r, g, b] = bytes(&control.colour);
            all.push(Fitting {
                at: control.at.map(|v| v * 0.001),
                size: control.size * 0.001,
                colour: (r as u32 * 65536 + g as u32 * 256 + b as u32) as f32,
                kind: control.kind as u32,
            });
        }
        let lights = &self.lights;
        for k in 0..lights.count {
            let x = lights.from + (lights.to - lights.from) * k as f32 / (lights.count - 1) as f32;
            all.push(Fitting { at: [x * 0.001, lights.y * 0.001], size: lights.size * 0.001, colour: k as f32, kind: LIGHT });
        }
        let [x, y, w, h] = self.screen.map(|v| v * 0.001);
        all.push(Fitting { at: [x, y], size: w, colour: h, kind: DISPLAY });
        Ok(all)
    }

    pub fn legend(&self) -> Result<Pixels, String> {
        let [w, h] = self.face.map(|v| (v * DOTS_PER_MM).round() as usize);
        let mut art = Art { width: w, height: h, data: vec![0; w * h * 4], font: assets::font("font_bold.ttf")? };
        for control in &self.controls {
            let [x, y] = control.at;
            let ink = bytes(&control.colour);
            match control.kind {
                Kind::Button => {
                    let light = ink.map(|c| c as u32).iter().sum::<u32>() > 400;
                    let height = if control.cap.len() > 2 { 3.1 } else { 4.4 } * control.size / 6.4;
                    art.text(&control.cap, x, y, height, if light { [14, 14, 16] } else { [244, 244, 246] });
                    art.ring(x, y, control.size + 2.2, control.size + 2.8, ink, |_| true);
                    art.text(&control.label, x, y - control.size - 4.6, 2.3, WHITE);
                }
                Kind::Encoder => {
                    art.ring(x, y, control.size + 1.6, control.size + 2.4, ink, |_| true);
                    art.text(&control.label, x, y - control.size - 5.2, 2.7, WHITE);
                }
                Kind::Dial => {
                    let r = control.size;
                    art.ring(x, y, r + 1.4, r + 2.6, ink, |a| !(-2.0..=-1.14).contains(&a));
                    for mark in 0..11 {
                        let angle = (225.0 - mark as f32 * 27.0).to_radians();
                        let (sin, cos) = angle.sin_cos();
                        art.text(&mark.to_string(), x + cos * (r + 5.0), y + sin * (r + 5.0), 2.3, WHITE);
                    }
                    art.text(&control.label, x, y - r - 5.0, 3.1, ink);
                }
            }
        }
        let y = self.screen[1] + self.screen[3];
        art.text("APEX", 0.0, y + 13.6, 3.0, [150, 152, 158]);
        Ok(assets::chain(art.data, w as u32, h as u32, 7))
    }
}

struct Art {
    width: usize,
    height: usize,
    data: Vec<u8>,
    font: fontdue::Font,
}

impl Art {
    fn dot(&mut self, x: i32, y: i32, ink: [u8; 3], cover: u8) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 || cover == 0 {
            return;
        }
        let at = (y as usize * self.width + x as usize) * 4;
        self.data[at..at + 3].copy_from_slice(&ink);
        self.data[at + 3] = self.data[at + 3].max(cover);
    }

    fn text(&mut self, text: &str, x: f32, y: f32, tall: f32, ink: [u8; 3]) {
        let size = tall * DOTS_PER_MM / 0.70;
        let wide: f32 = text.chars().map(|c| self.font.metrics(c, size).advance_width).sum();
        let mut pen = self.width as f32 * 0.5 + x * DOTS_PER_MM - wide * 0.5;
        let base = self.height as f32 * 0.5 - (y - tall * 0.5) * DOTS_PER_MM;
        for c in text.chars() {
            let (metrics, coverage) = self.font.rasterize(c, size);
            let top = base - metrics.ymin as f32 - metrics.height as f32;
            for (k, cover) in coverage.iter().enumerate() {
                let (dx, dy) = ((k % metrics.width) as f32, (k / metrics.width) as f32);
                self.dot((pen + metrics.xmin as f32 + dx) as i32, (top + dy) as i32, ink, *cover);
            }
            pen += metrics.advance_width;
        }
    }

    fn ring(&mut self, x: f32, y: f32, inner: f32, outer: f32, ink: [u8; 3], kept: impl Fn(f32) -> bool) {
        let (cx, cy) = (self.width as f32 * 0.5 + x * DOTS_PER_MM, self.height as f32 * 0.5 - y * DOTS_PER_MM);
        let reach = (outer * DOTS_PER_MM) as i32 + 2;
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                let r = (dx as f32).hypot(dy as f32);
                let edge = (r - inner * DOTS_PER_MM).min(outer * DOTS_PER_MM - r) + 0.5;
                if edge > 0.0 && kept((-dy as f32).atan2(dx as f32)) {
                    self.dot(cx as i32 + dx, cy as i32 + dy, ink, (edge.min(1.0) * 255.0) as u8);
                }
            }
        }
    }
}

fn bytes(hex: &str) -> [u8; 3] {
    let value = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    [(value >> 16) as u8, (value >> 8) as u8, value as u8]
}
