use crate::coat::Coat;
use crate::light::Time;
use glam::{Vec2, Vec3};
use std::path::{Path, PathBuf};

pub const SURFACES: [&str; 18] = [
    "asphalt_track", "leafy_grass", "gravel_floor_02", "concrete_wall_008", "asphalt_pit_lane", "asphalt_04", "aerial_asphalt_01",
    "withered_grass", "park_dirt", "concrete_wall_006", "plastered_wall_04", "patterned_paving", "clay_roof_tiles_02",
    "yellow_stone_wall", "concrete_floor_worn_001", "sparse_grass", "pine_bark", "forest_ground_04",
];
pub const SURFACE_SIZE: u32 = 2048;
pub const SURFACE_LEVELS: u32 = 12;
pub const SKY_TURN_TARGET: f32 = 3.95;

pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub levels: Vec<Vec<u8>>,
}

pub struct Sky {
    pub width: u32,
    pub height: u32,
    pub packed: Vec<u32>,
    pub turn: f32,
    pub sun_direction: Vec3,
    pub sun_colour: Vec3,
    pub irradiance: [[f32; 4]; 9],
    pub ground: Vec3,
}

pub fn folder() -> PathBuf {
    let beside = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|p| p.join("assets")));
    let places = [beside.clone(), Some("assets".into()), (!cfg!(windows)).then(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"))];
    places.into_iter().flatten().find(|p| crate::host::fs::exists(p.join("sky.hdr")).unwrap_or(false)).or(beside).unwrap_or_else(|| "assets".into())
}

pub fn check(folder: &Path) -> Result<(), String> {
    if crate::host::fs::exists(folder.join("sky.hdr")).unwrap_or(false) {
        return Ok(());
    }
    Err(format!("게임 자료를 찾지 못했습니다: {}\n압축 파일을 모두 푼 다음, 푼 폴더 안에서 실행해 주세요.", folder.display()))
}

pub fn open(name: &str) -> Result<image::DynamicImage, String> {
    let path = folder().join(name);
    let data = crate::host::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(data))
        .with_guessed_format()
        .map_err(|error| error.to_string())?;
    reader.no_limits();
    reader.decode().map_err(|error| format!("{}: {error}", path.display()))
}

fn to_linear(v: u8) -> f32 {
    let x = v as f32 / 255.0;
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

fn to_srgb(x: f32) -> u8 {
    let y = if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 };
    (y.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

fn mip_chain(base: Vec<u8>, width: u32, height: u32, srgb: bool, cutout: bool, limit: usize) -> Pixels {
    let table: Vec<f32> = (0..256).map(|v| if srgb { to_linear(v as u8) } else { v as f32 / 255.0 }).collect();
    let mut levels = vec![base];
    let (mut w, mut h) = (width as usize, height as usize);
    while (w > 1 || h > 1) && levels.len() < limit {
        let source = levels.last().unwrap();
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![0u8; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                let mut total = [0f32; 4];
                let mut weight = 0.0;
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let k = ((y * 2 + dy).min(h - 1) * w + (x * 2 + dx).min(w - 1)) * 4;
                    let alpha = source[k + 3] as f32 / 255.0;
                    let share = if cutout { alpha + 0.001 } else { 1.0 };
                    (0..3).for_each(|c| total[c] += table[source[k + c] as usize] * share);
                    total[3] += alpha;
                    weight += share;
                }
                let k = (y * nw + x) * 4;
                for c in 0..3 {
                    let value = total[c] / weight;
                    next[k + c] = if srgb { to_srgb(value) } else { (value * 255.0 + 0.5) as u8 };
                }
                next[k + 3] = (total[3] * 0.25 * 255.0 + 0.5) as u8;
            }
        }
        levels.push(next);
        (w, h) = (nw, nh);
    }
    Pixels { width, height, levels }
}

pub fn chain(base: Vec<u8>, width: u32, height: u32, limit: usize) -> Pixels {
    mip_chain(base, width, height, true, true, limit)
}

pub fn plain_chain(base: Vec<u8>, width: u32, height: u32, limit: usize) -> Pixels {
    mip_chain(base, width, height, false, false, limit)
}

extern "C" {
    fn apex_surface_size(size: u32, levels: u32, packed: u32) -> u64;
    fn apex_surface(colour: *const u8, normal: *const u8, size: u32, levels: u32, packed: u32, colour_out: *mut u8, normal_out: *mut u8);
    fn apex_sheet_size(width: u32, height: u32, levels: u32, packed: u32) -> u64;
    fn apex_sheet(rgba: *const u8, width: u32, height: u32, levels: u32, packed: u32, out: *mut u8);
}

pub struct Sheet {
    pub width: u32,
    pub height: u32,
    pub levels: u32,
    pub data: Vec<u8>,
}

pub fn sheet(name: &str, size: (u32, u32), levels: u32, coat: Coat) -> Result<Sheet, String> {
    if coat == Coat::Phone {
        return Ok(Sheet { width: size.0, height: size.1, levels, data: coat.kept(&format!("livery_{name}"))? });
    }
    let packed = coat.packed();
    let image = open(&format!("livery/{name}.png")).map_err(|e| format!("{e} (run tools/livery.py)"))?.to_rgba8();
    let (width, height) = image.dimensions();
    let packed = packed as u32;
    let mut data = vec![0u8; unsafe { apex_sheet_size(width, height, levels, packed) } as usize];
    unsafe { apex_sheet(image.as_ptr(), width, height, levels, packed, data.as_mut_ptr()) };
    Ok(Sheet { width, height, levels, data })
}

pub struct Covering {
    pub colour: Sheet,
    pub normal: Sheet,
}

pub fn surface(name: &str, coat: Coat) -> Result<Covering, String> {
    if coat == Coat::Phone {
        let mut colour = coat.kept(&format!("surface_{name}"))?;
        let normal = colour.split_off(colour.len() / 2);
        let whole = |data| Sheet { width: SURFACE_SIZE >> coat.pared(), height: SURFACE_SIZE >> coat.pared(), levels: SURFACE_LEVELS - coat.pared(), data };
        return Ok(Covering { colour: whole(colour), normal: whole(normal) });
    }
    let packed = coat.packed();
    let bytes = unsafe { apex_surface_size(SURFACE_SIZE, SURFACE_LEVELS, packed as u32) } as usize;
    let whole = |data| Sheet { width: SURFACE_SIZE, height: SURFACE_SIZE, levels: SURFACE_LEVELS, data };
    let kept = folder().join("cache").join(format!("surface_{name}_{}.bin", if packed { "packed" } else { "plain" }));
    if let Some(mut colour) = crate::host::fs::read(&kept).ok().filter(|data| data.len() == bytes * 2) {
        let normal = colour.split_off(bytes);
        return Ok(Covering { colour: whole(colour), normal: whole(normal) });
    }
    let load = |suffix: &str| {
        open(&format!("{name}_{suffix}.jpg")).map(|image| {
            let same = image.width() == SURFACE_SIZE && image.height() == SURFACE_SIZE;
            let image = if same { image } else { image.resize_exact(SURFACE_SIZE, SURFACE_SIZE, image::imageops::FilterType::Triangle) };
            image.to_rgba8()
        })
    };
    let (mut colour, rough, normal) = (load("diff")?, load("rough")?, load("nor")?);
    for (pixel, rough) in colour.pixels_mut().zip(rough.pixels()) {
        pixel[3] = rough[0];
    }
    let mut made = vec![0u8; bytes * 2];
    let (first, second) = made.split_at_mut(bytes);
    unsafe { apex_surface(colour.as_ptr(), normal.as_ptr(), SURFACE_SIZE, SURFACE_LEVELS, packed as u32, first.as_mut_ptr(), second.as_mut_ptr()) };
    let stored = crate::host::fs::create_dir_all(kept.parent().unwrap()).and_then(|_| crate::host::fs::write(&kept, &made));
    if let Err(error) = stored {
        eprintln!("{}: {error}", kept.display());
    }
    let normal = made.split_off(bytes);
    Ok(Covering { colour: whole(made), normal: whole(normal) })
}

pub fn atlas(name: &str) -> Result<(Pixels, Pixels), String> {
    let colour = open(&format!("{name}_albedo.png"))?.to_rgba8();
    let normal = open(&format!("{name}_normal.png"))?.to_rgba8();
    let (w, h) = colour.dimensions();
    Ok((
        mip_chain(colour.into_raw(), w, h, true, true, 6),
        mip_chain(normal.into_raw(), w, h, false, false, 6),
    ))
}

const GROUNDED: f32 = 0.05;
const JOINED: f32 = 0.028;

pub struct TreeShape {
    pub vertices: Vec<[f32; 10]>,
    pub indices: Vec<u32>,
}

fn rooted(mut shape: TreeShape) -> TreeShape {
    fn head(parents: &mut [u32], mut k: u32) -> u32 {
        while parents[k as usize] != k {
            parents[k as usize] = parents[parents[k as usize] as usize];
            k = parents[k as usize];
        }
        k
    }
    let tall = shape.vertices.iter().map(|v| v[1]).fold(0.0, f32::max);
    let woody = |t: &[u32]| shape.vertices[t[0] as usize][9] <= 0.0;
    let mut parents: Vec<u32> = (0..shape.vertices.len() as u32).collect();
    for t in shape.indices.chunks(3).filter(|t| woody(t)) {
        for k in [t[1], t[2]] {
            let (a, b) = (head(&mut parents, t[0]), head(&mut parents, k));
            parents[b as usize] = a;
        }
    }
    let mut pieces: std::collections::BTreeMap<u32, Vec<Vec3>> = Default::default();
    for t in shape.indices.chunks(3).filter(|t| woody(t)) {
        for k in t {
            pieces.entry(head(&mut parents, *k)).or_default().push(Vec3::from_slice(&shape.vertices[*k as usize][..3]));
        }
    }
    let (mut fresh, mut loose): (Vec<_>, Vec<_>) = pieces.into_iter().partition(|(_, points)| points.iter().any(|p| p.y < tall * GROUNDED));
    let mut held = std::collections::HashSet::new();
    while !fresh.is_empty() {
        held.extend(fresh.iter().map(|(name, _)| *name));
        let touches = |points: &Vec<Vec3>| points.iter().any(|p| fresh.iter().any(|(_, others)| others.iter().any(|q| p.distance_squared(*q) < (tall * JOINED).powi(2))));
        let (next, rest): (Vec<_>, Vec<_>) = loose.into_iter().partition(|(_, points)| touches(points));
        (fresh, loose) = (next, rest);
    }
    let kept: Vec<u32> = shape.indices.chunks(3).filter(|t| !woody(t) || held.contains(&head(&mut parents, t[0]))).flatten().copied().collect();
    shape.indices = kept;
    shape
}

pub fn tree_shapes() -> Result<Vec<TreeShape>, String> {
    let path = folder().join("trees.bin");
    let data = crate::host::fs::read(&path).map_err(|e| format!("{}: {e} (run the bake_trees tool)", path.display()))?;
    let broken = || format!("{} is damaged", path.display());
    let mut rest = &data[..];
    let mut take = |bytes: usize| -> Result<Vec<u8>, String> {
        let (head, tail) = rest.split_at_checked(bytes).ok_or_else(broken)?;
        rest = tail;
        Ok(head.to_vec())
    };
    let number = |bytes: &[u8]| u32::from_le_bytes(bytes.try_into().unwrap()) as usize;
    let count = number(&take(4)?);
    (0..count)
        .map(|_| {
            let (vertices, indices) = (number(&take(4)?), number(&take(4)?));
            Ok(rooted(TreeShape {
                vertices: bytemuck::pod_collect_to_vec(&take(vertices * 40)?),
                indices: bytemuck::pod_collect_to_vec(&take(indices * 4)?),
            }))
        })
        .collect()
}

fn pack(c: Vec3) -> u32 {
    let c = c.clamp(Vec3::ZERO, Vec3::splat(65408.0));
    let peak = c.max_element();
    if peak < 1e-9 {
        return 0;
    }
    let mut exponent = (peak.log2().floor() as i32 + 16).clamp(0, 31);
    let mut scale = 2f32.powi(24 - exponent);
    if (peak * scale + 0.5).floor() >= 512.0 {
        exponent += 1;
        scale *= 0.5;
    }
    let q = |v: f32| ((v * scale + 0.5) as u32).min(511);
    q(c.x) | q(c.y) << 9 | q(c.z) << 18 | (exponent as u32) << 27
}

const GLOWING: f32 = 0.26;
const VEILED: f32 = 0.30;
const DUST: Vec3 = Vec3::new(1.10, 0.99, 0.84);

fn sky_direction(u: f32, v: f32, turn: f32) -> Vec3 {
    let angle = (u - 0.5) * std::f32::consts::TAU - turn;
    let (sy, cy) = (v * std::f32::consts::PI).sin_cos();
    Vec3::new(angle.sin() * sy, cy, -angle.cos() * sy)
}

fn luma(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

fn lifted(texels: &[Vec3], width: u32, height: f32, wanted: f32, sun: u32) -> Vec<Vec3> {
    let quarter = height * 0.5;
    let (from, to) = (1.0 - (sun as f32 + 0.5) / quarter, wanted / std::f32::consts::FRAC_PI_2);
    let bend = ((from - to) / (to * (1.0 - to))).clamp(-0.9, 0.9);
    let row = |y: usize| &texels[y * width as usize..(y + 1) * width as usize];
    let mut made = Vec::with_capacity(texels.len());
    for y in 0..height as usize {
        let up = 1.0 - (y as f32 + 0.5) / quarter;
        if up <= 0.0 {
            made.extend_from_slice(row(y));
            continue;
        }
        let at = ((1.0 - (up + bend * up * (1.0 - up))) * quarter - 0.5).clamp(0.0, height - 1.001);
        let (a, b) = (row(at as usize), row(at as usize + 1));
        made.extend(a.iter().zip(b).map(|(a, b)| a.lerp(*b, at.fract())));
    }
    made
}

impl Sky {
    pub fn load(time: &Time, street: bool) -> Result<Sky, String> {
        let image = open(&time.sky)?.into_rgb32f();
        let (width, height) = image.dimensions();
        let mut texels: Vec<Vec3> = image.pixels().map(|p| Vec3::from(p.0) * time.scale).collect();
        let glare = 45.0 * time.scale;
        let peak = |texels: &[Vec3]| (0..texels.len()).max_by(|a, b| luma(texels[*a]).total_cmp(&luma(texels[*b]))).unwrap() as u32;
        let (raised, towards) = time.sun();
        if let Some(height) = raised {
            texels = lifted(&texels, width, image.height() as f32, height, peak(&texels) / width);
        }
        let brightest = peak(&texels);
        let (bx, by) = (brightest % width, brightest / width);
        let u = (bx as f32 + 0.5) / width as f32;
        let turn = (u - 0.5) * std::f32::consts::TAU - towards;
        let sun_direction = sky_direction(u, (by as f32 + 0.5) / height as f32, turn);

        if let Some(air) = time.air.filter(|air| air.veil > 0.0 && time.name != "night") {
            for (k, texel) in texels.iter_mut().enumerate() {
                let up = ((k as u32 / width) as f32 + 0.5) / height as f32 * std::f32::consts::PI;
                let share = air.veil * (0.45 + 0.55 * (-up.cos().max(0.0) / VEILED).exp());
                *texel = texel.lerp(DUST * luma(*texel), share);
            }
        }
        if let Some(glow) = time.glow {
            let level = Vec3::new(sun_direction.x, 0.0, sun_direction.z).normalize_or(Vec3::X);
            for (k, texel) in texels.iter_mut().enumerate() {
                let (x, y) = (k as u32 % width, k as u32 / width);
                let d = sky_direction((x as f32 + 0.5) / width as f32, (y as f32 + 0.5) / height as f32, turn);
                let near = 0.5 + 0.5 * d.dot(level);
                *texel *= Vec3::ONE.lerp(Vec3::from(glow), (-d.y.max(0.0) / GLOWING).exp() * (0.55 + 0.45 * near));
            }
        }
        let at = |x: u32, y: u32| texels[(y * width + x % width) as usize];

        let step = std::f32::consts::PI / height as f32;
        let mut sun = Vec3::ZERO;
        let mut coefficients = [Vec3::ZERO; 9];
        let mut upward = Vec3::ZERO;
        let skip = 4;
        let basis = |d: Vec3| {
            [
                0.282095,
                0.488603 * d.y,
                0.488603 * d.z,
                0.488603 * d.x,
                1.092548 * d.x * d.y,
                1.092548 * d.y * d.z,
                0.315392 * (3.0 * d.z * d.z - 1.0),
                1.092548 * d.x * d.z,
                0.546274 * (d.x * d.x - d.y * d.y),
            ]
        };
        let reach = (0.03 / step) as i32;
        for dy in -reach..=reach {
            for dx in -reach * 3..=reach * 3 {
                let y = (by as i32 + dy).clamp(0, height as i32 - 1) as u32;
                let x = (bx as i32 + dx).rem_euclid(width as i32) as u32;
                let v = (y as f32 + 0.5) / height as f32;
                let d = sky_direction((x as f32 + 0.5) / width as f32, v, turn);
                if d.dot(sun_direction) > 0.9995 {
                    let excess = (at(x, y) - Vec3::splat(glare)).max(Vec3::ZERO);
                    sun += excess * step * step * (v * std::f32::consts::PI).sin();
                }
            }
        }
        let area = (skip * skip) as f32 * step * step;
        let mut rows = Vec::new();
        for y in (0..height).step_by(skip as usize) {
            let v = (y as f32 + 0.5) / height as f32;
            let weight = area * (v * std::f32::consts::PI).sin();
            for x in (0..width).step_by(skip as usize) {
                let d = sky_direction((x as f32 + 0.5) / width as f32, v, turn);
                if d.y > 0.0 {
                    let c = at(x, y).min(Vec3::splat(glare));
                    upward += c * weight * d.y;
                    rows.push((d, c * weight));
                } else {
                    rows.push((d, Vec3::splat(-weight)));
                }
            }
        }
        let measured = luma(sun) * sun_direction.y;
        let low = raised.map_or(0.0, |height| ((0.9 - height) / 0.45).clamp(0.0, 1.0));
        let warm = Vec3::from(time.tint) * Vec3::new(1.0, 1.0 - 0.05 * low, 1.0 - 0.15 * low);
        let strength = (luma(upward) * time.balance).max(measured.min(luma(upward) * time.ceiling)) / sun_direction.y / luma(warm);
        let sun_colour = warm * strength;
        let ground = (upward + sun_colour * sun_direction.y * 0.8 + Vec3::splat(time.lamps * 0.6)) * if street { Vec3::new(0.118, 0.108, 0.094) } else { Vec3::new(0.095, 0.105, 0.075) } / std::f32::consts::PI;
        for (d, c) in rows {
            let light = if d.y > 0.0 { c } else { ground * -c.x };
            for (k, value) in basis(d).into_iter().enumerate() {
                coefficients[k] += light * value;
            }
        }
        let spread = [3.141593, 2.094395, 2.094395, 2.094395, 0.785398, 0.785398, 0.785398, 0.785398, 0.785398];
        let ones = [0.282095, 0.488603, 0.488603, 0.488603, 1.092548, 1.092548, 0.315392, 1.092548, 0.546274];
        let mut irradiance = [[0f32; 4]; 9];
        for k in 0..9 {
            irradiance[k] = (coefficients[k] * spread[k] * ones[k]).extend(0.0).into();
        }
        let packed = texels.iter().map(|c| pack(c.min(Vec3::splat(120.0)))).collect();
        Ok(Sky { width, height, packed, turn, sun_direction, sun_colour, irradiance, ground })
    }
}

pub struct Ink {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl Ink {
    pub fn new(width: u32, height: u32) -> Ink {
        Ink { width, height, data: vec![0; (width * height) as usize] }
    }

    pub fn grow(&mut self, height: u32) {
        self.height = height;
        self.data.resize((self.width * height) as usize, 0);
    }

    pub fn stamp(&mut self, x: i32, y: i32, w: usize, coverage: &[u8]) {
        for (k, &value) in coverage.iter().enumerate() {
            let (px, py) = (x + (k % w) as i32, y + (k / w) as i32);
            if px >= 0 && py >= 0 && px < self.width as i32 && py < self.height as i32 {
                let cell = &mut self.data[py as usize * self.width as usize + px as usize];
                *cell = (*cell).max(value);
            }
        }
    }
}

pub fn font(name: &str) -> Result<fontdue::Font, String> {
    let path = folder().join(name);
    let bytes = crate::host::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    fontdue::Font::from_bytes(bytes, fontdue::FontSettings { scale: 100.0, ..Default::default() }).map_err(str::to_string)
}

fn fit_text(ink: &mut Ink, font: &fontdue::Font, text: &str, cell: [u32; 4], fill: f32) {
    let [x, y, w, h] = cell;
    let measure = |size: f32| -> f32 { text.chars().map(|c| font.metrics(c, size).advance_width).sum() };
    let mut size = h as f32 * fill / 0.66;
    let wide = measure(size);
    if wide > w as f32 * 0.94 {
        size *= w as f32 * 0.94 / wide;
    }
    let mut pen = x as f32 + (w as f32 - measure(size)) * 0.5;
    let baseline = y as f32 + h as f32 * 0.5 + size * 0.33;
    for c in text.chars() {
        let (metrics, coverage) = font.rasterize(c, size);
        let top = baseline - metrics.ymin as f32 - metrics.height as f32;
        if metrics.width > 0 {
            ink.stamp((pen + metrics.xmin as f32) as i32, top as i32, metrics.width, &coverage);
        }
        pen += metrics.advance_width;
    }
}

#[derive(serde::Deserialize)]
pub struct Sign {
    pub text: String,
    pub font: String,
    pub back: String,
    pub ink: String,
}

pub fn signs() -> Result<Vec<Sign>, String> {
    serde_json::from_str(include_str!("../data/signs.json")).map_err(|e| format!("signs.json: {e}"))
}

pub fn decals(title: &str) -> Result<Ink, String> {
    let bold = font("font_bold.ttf")?;
    let wide = font("font_wide.ttf")?;
    let mut ink = Ink::new(2048, 18 * 128);
    for (row, sign) in signs()?.iter().enumerate() {
        fit_text(&mut ink, &font(&format!("font_{}.ttf", sign.font))?, &sign.text.replace("{TRACK}", &title.to_uppercase()), [0, row as u32 * 128, 2048, 128], 0.66);
    }
    fit_text(&mut ink, &wide, &title.to_uppercase(), [0, 16 * 128, 2048, 128], 0.62);
    for (k, text) in ["50", "100", "150", "200"].iter().enumerate() {
        fit_text(&mut ink, &bold, text, [k as u32 * 512, 17 * 128, 512, 128], 0.80);
    }
    Ok(ink)
}

#[derive(Clone, Copy, Default)]
pub struct Glyph {
    pub low: Vec2,
    pub high: Vec2,
    pub offset: Vec2,
    pub size: Vec2,
    pub advance: f32,
}

pub const GLYPH_SIZES: [f32; 3] = [26.0, 46.0, 104.0];

pub fn glyphs() -> Result<(Ink, Vec<Vec<Glyph>>), String> {
    let mut ink = Ink::new(1024, 1024);
    let fonts = [font("font_medium.ttf")?, font("font_bold.ttf")?, font("font_bold.ttf")?];
    let (mut x, mut y, mut line) = (2u32, 2u32, 0u32);
    let mut tables = Vec::new();
    for (font, size) in fonts.iter().zip(GLYPH_SIZES) {
        let mut table = Vec::new();
        for code in 32u8..127 {
            let (metrics, coverage) = font.rasterize(code as char, size);
            let (w, h) = (metrics.width as u32, metrics.height as u32);
            if x + w + 2 > ink.width {
                x = 2;
                y += line + 2;
                line = 0;
            }
            if w > 0 {
                ink.stamp(x as i32, y as i32, metrics.width, &coverage);
            }
            let sheet = Vec2::new(ink.width as f32, ink.height as f32);
            table.push(Glyph {
                low: Vec2::new(x as f32, y as f32) / sheet,
                high: Vec2::new((x + w) as f32, (y + h) as f32) / sheet,
                offset: Vec2::new(metrics.xmin as f32, -(metrics.ymin as f32) - h as f32),
                size: Vec2::new(w as f32, h as f32),
                advance: metrics.advance_width,
            });
            x += w + 2;
            line = line.max(h);
        }
        tables.push(table);
    }
    Ok((ink, tables))
}
