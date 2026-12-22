use crate::assets::{self, Ink};
use crate::badges;
use crate::lids::{Lids, Trim, WORD};
use crate::shop::{Dress, Goods, Kind};
use crate::teams::{Layer, Season, Stamp, Team};
use std::collections::HashMap;

pub const HEADER: usize = 17;
const USED: usize = 12;
const SHEET: u32 = 4096;
const ROW: u32 = 160;
const CAPS: f32 = 96.0;
pub const FONTS: [&str; 5] = ["bold", "wide", "slant", "narrow", "round"];
const OPEN: [f32; 2] = [-9.0, 9.0];

pub struct Paintwork {
    pub ink: Ink,
    pub data: Vec<[f32; 4]>,
}

struct Sheet {
    ink: Ink,
    fonts: HashMap<String, fontdue::Font>,
    cells: HashMap<(String, String), [u32; 4]>,
    pen: (u32, u32),
}

impl Sheet {
    fn new() -> Result<Sheet, String> {
        let fonts = FONTS
            .iter()
            .map(|name| Ok((name.to_string(), assets::font(&format!("font_{name}.ttf"))?)))
            .collect::<Result<_, String>>()?;
        Ok(Sheet { ink: Ink::new(SHEET, ROW), fonts, cells: HashMap::new(), pen: (0, 0) })
    }

    fn word(&mut self, text: &str, name: &str, squeeze: f32) -> Result<[u32; 4], String> {
        let key = (text.to_string(), name.to_string());
        if let Some(cell) = self.cells.get(&key) {
            return Ok(*cell);
        }
        if let Some(badge) = text.strip_prefix('@') {
            let badge = badges::find(badge).ok_or(format!("unknown badge {badge}"))?;
            let (w, coverage) = badges::draw(badge, CAPS as usize);
            return Ok(self.place(key, w as u32 + 16, &[(8.0, (ROW as f32 - CAPS) * 0.5, w, coverage)]));
        }
        let font = self.fonts.get(name).ok_or(format!("unknown font {name}"))?;
        let size = CAPS * 100.0 / font.metrics('H', 100.0).height as f32;
        let mut pen = 8.0;
        let mut glyphs = Vec::new();
        for c in text.chars() {
            let (metrics, coverage) = font.rasterize(c, size);
            let top = ROW as f32 * 0.5 + CAPS * 0.5 - metrics.ymin as f32 - metrics.height as f32;
            glyphs.push((pen + metrics.xmin as f32, top, metrics.width, coverage));
            pen += metrics.advance_width * squeeze;
        }
        let end = glyphs.iter().map(|(x, _, w, _)| x + *w as f32).fold(pen, f32::max);
        Ok(self.place(key, (end + 8.0).ceil() as u32, &glyphs))
    }

    fn place(&mut self, key: (String, String), width: u32, glyphs: &[(f32, f32, usize, Vec<u8>)]) -> [u32; 4] {
        if self.pen.0 + width > SHEET {
            self.pen = (0, self.pen.1 + ROW);
            self.ink.grow(self.pen.1 + ROW);
        }
        let (x, y) = self.pen;
        for (left, top, w, coverage) in glyphs.iter().filter(|g| g.2 > 0) {
            self.ink.stamp(x as i32 + *left as i32, y as i32 + *top as i32, *w, coverage);
        }
        self.pen.0 += width;
        let cell = [x, y, width, ROW];
        self.cells.insert(key, cell);
        cell
    }
}

pub fn colour(hex: &str) -> Result<[f32; 3], String> {
    let value = u32::from_str_radix(hex.trim_start_matches('#'), 16).map_err(|_| format!("bad colour {hex}"))?;
    Ok([16, 8, 0].map(|shift| {
        let c = (value >> shift & 255) as f32 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    }))
}

fn with(rgb: [f32; 3], w: f32) -> [f32; 4] {
    [rgb[0], rgb[1], rgb[2], w]
}

fn pack_layer(layer: &Layer) -> Result<[[f32; 4]; 5], String> {
    let part = match layer.part.as_deref() {
        None | Some("body") => 0.0,
        Some("front_wing") => 1.0,
        Some("rear_wing") => 2.0,
        Some("all") => 3.0,
        Some(other) => return Err(format!("unknown part {other}")),
    };
    let [x, y, z] = [layer.x, layer.y, layer.z].map(|range| range.unwrap_or(OPEN));
    let centre = layer.centre.unwrap_or_default();
    Ok([
        with(colour(&layer.colour)?, layer.metal),
        with(layer.plane, layer.disc),
        [layer.lo, layer.hi, part, if layer.sided { 1.0 } else { 0.0 }],
        [x[0], x[1], y[0], y[1]],
        [z[0], z[1], centre[0], centre[1]],
    ])
}

pub fn span(stamp: &Stamp) -> Result<f32, String> {
    let cell = Sheet::new()?.word(&stamp.text, &stamp.font, stamp.squeeze)?;
    Ok(stamp.height * (cell[2] as f32 - 16.0) / CAPS)
}

fn pack_stamp(stamp: &Stamp, number: u32, sheet: &mut Sheet) -> Result<[[f32; 4]; 5], String> {
    let text = if stamp.text == "#" { number.to_string() } else { stamp.text.clone() };
    let cell = sheet.word(&text, &stamp.font, stamp.squeeze)?;
    let view = match stamp.view.as_str() {
        "side" => 0.0,
        "top" => 1.0,
        "front" => 2.0,
        "back" => 3.0,
        "inside" => 4.0,
        other => return Err(format!("unknown view {other}")),
    };
    let half = stamp.height * ROW as f32 / CAPS * 0.5;
    let (sin, cos) = stamp.tilt.to_radians().sin_cos();
    let [x, z] = [stamp.x, stamp.z].map(|range| range.unwrap_or(OPEN));
    Ok([
        with(colour(&stamp.colour)?, view),
        [stamp.at[0], stamp.at[1], half * cell[2] as f32 / ROW as f32, half],
        [cos, sin, x[0], x[1]],
        [z[0], z[1], 0.0, 0.0],
        cell.map(|v| v as f32),
    ])
}

fn pack_trim(trim: &Trim, sheet: &mut Sheet) -> Result<[[f32; 4]; 5], String> {
    let kind = trim.kind().ok_or(format!("unknown helmet shape {}", trim.kind))?;
    let [y, z] = [trim.y, trim.z].map(|range| range.unwrap_or(OPEN));
    let (sin, cos) = trim.tilt.to_radians().sin_cos();
    let (mut cell, mut size) = ([0; 4], trim.size);
    if kind == WORD {
        cell = sheet.word(trim.text.as_deref().unwrap_or(""), trim.font.as_deref().unwrap_or("bold"), 1.0)?;
        let half = trim.size[1] * ROW as f32 / CAPS * 0.5;
        size = [half * cell[2] as f32 / ROW as f32, half];
    }
    let shape = if kind < 2 { with(trim.dir, if trim.mirror { 1.0 } else { 0.0 }) } else { [trim.at[0], trim.at[1], cos, sin] };
    let extent = if kind < 2 { trim.wave } else { size };
    Ok([
        with(colour(&trim.colour)?, (kind * 10 + trim.view()) as f32),
        shape,
        [trim.range[0], trim.range[1], extent[0], extent[1]],
        [y[0], y[1], z[0], z[1]],
        cell.map(|v| v as f32),
    ])
}

fn visor_name(name: &str) -> Trim {
    let height = 0.0105 * (9.0 / name.len() as f32).min(1.0);
    Trim { kind: "word".into(), colour: "#f2f3f4".into(), view: "front".into(), at: [0.0, 0.0405], size: [0.0, height], text: Some(name.to_uppercase()), font: Some("wide".into()), ..Default::default() }
}

fn halo_name(name: &str, side: f32) -> Stamp {
    Stamp {
        text: name.to_uppercase(),
        font: "wide".into(),
        view: "inside".into(),
        at: [side * 0.148, 0.8865],
        height: 0.0148 * (8.0 / name.len() as f32).min(1.0),
        colour: "#f2f3f4".into(),
        tilt: 0.0,
        squeeze: 1.06,
        x: None,
        z: Some([-0.95, -0.55]),
    }
}

fn pack_car(team: &Team, driver: usize, lids: &Lids, sheet: &mut Sheet, tail: &mut Vec<[f32; 4]>, base: usize) -> Result<Vec<[f32; 4]>, String> {
    let paint = &team.paint;
    let first_layer = base + tail.len();
    for layer in &paint.layers {
        tail.extend(pack_layer(layer)?);
    }
    let first_stamp = base + tail.len();
    let decals: Vec<Stamp> = paint.decals.iter().cloned().chain([-1.0, 1.0].map(|side| halo_name(&team.short, side))).collect();
    for stamp in &decals {
        tail.extend(pack_stamp(stamp, team.drivers[driver].number, sheet)?);
    }
    let first_trim = base + tail.len();
    let trims = lids.of(&team.drivers[driver].code);
    for trim in trims.iter().chain([&visor_name(&team.short)]) {
        tail.extend(pack_trim(trim, sheet)?);
    }
    let mut head = vec![
        with(colour(&paint.base)?, paint.metal),
        [paint.coat, first_layer as f32, paint.layers.len() as f32, first_stamp as f32],
        [decals.len() as f32, driver as f32, first_trim as f32, (trims.len() + 1) as f32],
        with(colour(&paint.mirror)?, paint.depth),
        with(colour(&paint.accent)?, 0.0),
        with(colour(&paint.nut)?, 0.0),
        with(colour(&paint.suit)?, 0.0),
    ];
    for hex in &team.drivers[driver].helmet {
        head.push(with(colour(hex)?, 0.0));
    }
    head.push(match &paint.cover {
        Some(hex) => with(colour(hex)?, 1.0),
        None => [0.0; 4],
    });
    Ok(head)
}

impl Paintwork {
    pub fn build(season: &Season) -> Result<Paintwork, String> {
        let mut sheet = Sheet::new()?;
        let lids = Lids::load()?;
        let base = (season.teams.len() * 2 + 1) * HEADER;
        let (mut data, mut tail) = (Vec::new(), Vec::new());
        for team in &season.teams {
            if team.drivers.len() != 2 {
                return Err(format!("{} needs two drivers", team.name));
            }
            for driver in 0..2 {
                let head = pack_car(team, driver, &lids, &mut sheet, &mut tail, base).map_err(|e| format!("{}: {e}", team.name))?;
                assert_eq!(head.len(), USED);
                data.extend(head);
                data.extend([[0.0; 4]; HEADER - USED]);
            }
        }
        data.extend([[0.0; 4]; HEADER]);
        data.extend(tail);
        Ok(Paintwork { ink: sheet.ink, data })
    }
}

pub fn dressed(paint: &Paintwork, seat: usize, dress: &Dress) -> [[f32; 4]; HEADER] {
    let mut head: [[f32; 4]; HEADER] = std::array::from_fn(|k| paint.data[seat * HEADER + k]);
    let tone = |goods: &Goods, k: usize| goods.colours.get(k).and_then(|hex| colour(hex).ok()).unwrap_or_default();
    if let Some(goods) = dress.get(Kind::Finish) {
        let old = head[0];
        let ground: [f32; 3] = std::array::from_fn(|k| old[k] + (tone(goods, 0)[k] - old[k]) * goods.strength);
        head[0] = with(ground, goods.metal);
        head[1][0] = goods.coat;
        head[USED] = with(tone(goods, 0), goods.strength);
        head[USED + 1] = [goods.metal, goods.rough, goods.coat, 1.0];
    }
    if let Some(goods) = dress.get(Kind::Helmet) {
        (0..4).for_each(|k| head[7 + k] = with(tone(goods, k), 0.0));
        head[2][3] = 0.0;
    }
    if let Some(goods) = dress.get(Kind::Suit) {
        head[6] = with(tone(goods, 0), 0.0);
    }
    if let Some(goods) = dress.get(Kind::Wheels) {
        head[5] = with(tone(goods, 0), 0.0);
        head[11] = with(tone(goods, 0), 1.0);
    }
    for (kind, slot) in [(Kind::Sparks, USED + 2), (Kind::Smoke, USED + 3)] {
        if let Some(goods) = dress.get(kind) {
            head[slot] = with(tone(goods, 0), 1.0);
        }
    }
    if let Some(goods) = dress.get(Kind::Crew) {
        head[USED + 4] = with(tone(goods, 0), (seat / 2) as f32 + 1.0);
    }
    head
}
