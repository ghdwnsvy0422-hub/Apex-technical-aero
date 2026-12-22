use crate::assets::{self, Glyph, Ink};
use crate::hud::HudVertex;
use fontdue::{Font, FontSettings};
use glam::Vec2;
use std::collections::{BTreeSet, HashMap};

pub const SHEET: u32 = 2048;
const GAP: u32 = 2;
const SMALLEST: f32 = 4.0;
const LONGEST_MITRE: f32 = 2.0;
const FEATHER: f32 = 1.2;
const SOLID: Vec2 = Vec2::splat(-1.0);

pub type Colour = [f32; 4];

pub fn linear(value: f32) -> f32 {
    if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
}

pub fn hex(code: u32, alpha: f32) -> Colour {
    let part = |shift: u32| linear((code >> shift & 255) as f32 / 255.0);
    [part(16), part(8), part(0), alpha]
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Face {
    Text,
    Title,
    Number,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Area {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Area {
        Area { x, y, w, h }
    }

    pub fn middle(&self) -> Vec2 {
        Vec2::new(self.x + self.w * 0.5, self.y + self.h * 0.5)
    }

    pub fn holds(&self, p: Vec2) -> bool {
        p.x >= self.x && p.x < self.x + self.w && p.y >= self.y && p.y < self.y + self.h
    }

    pub fn meets(&self, other: &Area) -> bool {
        self.x < other.x + other.w && other.x < self.x + self.w && self.y < other.y + other.h && other.y < self.y + self.h
    }
}

pub struct Canvas {
    pub vertices: Vec<HudVertex>,
    pub written: Vec<(Area, String)>,
    pub missing: BTreeSet<char>,
    pub ink: Ink,
    pub stale: bool,
    faces: [Font; 3],
    glyphs: HashMap<(Face, u32, char), Glyph>,
    pen: [u32; 3],
    full: bool,
}

fn bundled(bytes: &[u8]) -> Result<Font, String> {
    Font::from_bytes(bytes, FontSettings { scale: 60.0, ..Default::default() }).map_err(str::to_string)
}

impl Canvas {
    pub fn new() -> Result<Canvas, String> {
        Ok(Canvas {
            vertices: Vec::new(),
            written: Vec::new(),
            missing: BTreeSet::new(),
            ink: Ink::new(SHEET, SHEET),
            stale: true,
            faces: [
                bundled(include_bytes!("../data/fonts/menu_text.otf"))?,
                bundled(include_bytes!("../data/fonts/menu_title.otf"))?,
                assets::font("font_bold.ttf")?,
            ],
            glyphs: HashMap::new(),
            pen: [GAP, GAP, 0],
            full: false,
        })
    }

    pub fn begin(&mut self) {
        self.vertices.clear();
        self.written.clear();
        if std::mem::take(&mut self.full) || self.pen[1] > SHEET / 2 {
            self.ink.data.fill(0);
            self.glyphs.clear();
            self.pen = [GAP, GAP, 0];
        }
    }

    fn glyph(&mut self, letter: char, face: Face, size: f32) -> Glyph {
        let key = (face, size as u32, letter);
        if let Some(found) = self.glyphs.get(&key) {
            return *found;
        }
        let font = &self.faces[face as usize];
        if font.lookup_glyph_index(letter) == 0 {
            self.missing.insert(letter);
        }
        let (metrics, coverage) = font.rasterize(letter, size);
        let (w, h) = (metrics.width as u32, metrics.height as u32);
        let [mut x, mut y, mut line] = self.pen;
        if x + w + GAP > SHEET {
            (x, y, line) = (GAP, y + line + GAP, 0);
        }
        if y + h + GAP > SHEET {
            self.full = true;
            return Glyph { advance: metrics.advance_width, ..Default::default() };
        }
        if w > 0 {
            self.ink.stamp(x as i32, y as i32, metrics.width, &coverage);
            self.stale = true;
        }
        let made = Glyph {
            low: Vec2::new(x as f32, y as f32) / SHEET as f32,
            high: Vec2::new((x + w) as f32, (y + h) as f32) / SHEET as f32,
            offset: Vec2::new(metrics.xmin as f32, -(metrics.ymin as f32) - h as f32),
            size: Vec2::new(w as f32, h as f32),
            advance: metrics.advance_width,
        };
        self.pen = [x + w + GAP, y, line.max(h)];
        self.glyphs.insert(key, made);
        made
    }

    fn step(&self, letter: char, face: Face, size: f32) -> (f32, f32) {
        let own = |letter: char| self.faces[face as usize].metrics(letter, size).advance_width;
        let advance = own(letter);
        if letter.is_ascii_digit() {
            let widest = ('0'..='9').map(own).fold(0.0, f32::max);
            return (widest, (widest - advance) * 0.5);
        }
        (advance, 0.0)
    }

    pub fn width(&mut self, text: &str, face: Face, size: f32) -> f32 {
        let size = size.round().max(SMALLEST);
        text.chars().map(|c| self.step(c, face, size).0).sum()
    }

    pub fn fit(&mut self, text: &str, face: Face, size: f32, room: f32) -> f32 {
        let size = size.round().max(SMALLEST);
        let wide = self.width(text, face, size);
        if wide > room { (size * room / wide).floor().max(SMALLEST) } else { size }
    }

    pub fn text(&mut self, text: &str, at: Vec2, face: Face, size: f32, align: f32, colour: Colour) -> f32 {
        let size = size.round().max(SMALLEST);
        let wide = self.width(text, face, size);
        let (start, baseline) = (at.x - wide * align, at.y.round());
        let mut x = start;
        let (mut low, mut high) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for letter in text.chars() {
            let (advance, inset) = self.step(letter, face, size);
            let glyph = self.glyph(letter, face, size);
            let corner = Vec2::new((x + inset).round(), baseline) + glyph.offset;
            if glyph.size.x > 0.0 {
                let end = corner + glyph.size;
                self.quad(
                    [corner, Vec2::new(end.x, corner.y), end, Vec2::new(corner.x, end.y)],
                    [glyph.low, Vec2::new(glyph.high.x, glyph.low.y), glyph.high, Vec2::new(glyph.low.x, glyph.high.y)],
                    [colour; 4],
                );
                (low, high) = (low.min(corner), high.max(end));
            }
            x += advance;
        }
        if low.x < high.x {
            self.written.push((Area::new(low.x, low.y, high.x - low.x, high.y - low.y), text.into()));
        }
        wide
    }

    fn quad(&mut self, corners: [Vec2; 4], uv: [Vec2; 4], colours: [Colour; 4]) {
        for i in [0, 1, 2, 0, 2, 3] {
            self.vertices.push(HudVertex { pos: corners[i].into(), uv: uv[i].into(), colour: colours[i] });
        }
    }

    pub fn shade(&mut self, area: Area, colours: [Colour; 4]) {
        let (low, high) = (Vec2::new(area.x, area.y), Vec2::new(area.x + area.w, area.y + area.h));
        self.quad([low, Vec2::new(high.x, low.y), high, Vec2::new(low.x, high.y)], [SOLID; 4], colours);
    }

    pub fn fill(&mut self, area: Area, colour: Colour) {
        let (x, y) = (area.x.round(), area.y.round());
        let (w, h) = ((area.x + area.w).round() - x, (area.y + area.h).round() - y);
        self.shade(Area::new(x, y, w.max(1.0), h.max(1.0)), [colour; 4]);
    }

    pub fn disc(&mut self, middle: Vec2, radius: f32, width: f32, colour: Colour) {
        let points: Vec<Vec2> = (0..40).map(|k| middle + Vec2::from_angle(k as f32 / 40.0 * std::f32::consts::TAU) * radius).collect();
        self.ribbon(&points, width, colour);
    }

    pub fn ribbon(&mut self, points: &[Vec2], width: f32, colour: Colour) {
        let n = points.len();
        let sides: Vec<Vec2> = (0..n)
            .map(|k| {
                let before = (points[k] - points[(k + n - 1) % n]).normalize_or_zero();
                let after = (points[(k + 1) % n] - points[k]).normalize_or_zero();
                let side = (before + after).normalize_or(after).perp();
                side / side.dot(after.perp()).max(1.0 / LONGEST_MITRE)
            })
            .collect();
        let clear = [colour[0], colour[1], colour[2], 0.0];
        let half = width * 0.5;
        for (from, to, shades) in [(-half, half, [colour, colour]), (half, half + FEATHER, [colour, clear]), (-half - FEATHER, -half, [clear, colour])] {
            for k in 0..n {
                let next = (k + 1) % n;
                let at = |k: usize, out: f32| points[k] + sides[k] * out;
                self.quad([at(k, from), at(next, from), at(next, to), at(k, to)], [SOLID; 4], [shades[0], shades[0], shades[1], shades[1]]);
            }
        }
    }
}
