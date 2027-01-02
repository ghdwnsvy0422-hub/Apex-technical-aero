use crate::assets::{self, Pixels, TreeShape};
use glam::{Vec2, Vec3};
use std::f32::consts::TAU;

pub const VIEWS: usize = 8;
const TILE: usize = 384;
const FINE: usize = 2;
const LEAF_CUT: f32 = 0.42;
const BARK: Vec3 = Vec3::new(0.120, 0.092, 0.068);
const EDITION: u32 = 4;
const REACHES: [usize; 3] = [3, 9, 27];

struct Spot {
    colour: Vec3,
    normal: Vec3,
    open: f32,
    depth: f32,
}

fn crevices(spots: &mut [Spot], size: usize, scale: f32) {
    let row = size + 1;
    let mut sums = vec![(0.0f64, 0u32); row * row];
    for y in 0..size {
        let mut line = (0.0, 0);
        for x in 0..size {
            let depth = spots[y * size + x].depth;
            if depth > f32::MIN {
                line = (line.0 + depth as f64, line.1 + 1);
            }
            let above = sums[y * row + x + 1];
            sums[(y + 1) * row + x + 1] = (above.0 + line.0, above.1 + line.1);
        }
    }
    let ahead = |x: usize, y: usize, reach: usize| {
        let (left, right) = (x.saturating_sub(reach), (x + reach + 1).min(size));
        let (top, low) = (y.saturating_sub(reach * 3 / 2), (y + reach / 2 + 1).min(size));
        let [a, b, c, d] = [(top, left), (top, right), (low, left), (low, right)].map(|(y, x)| sums[y * row + x]);
        ((d.0 - b.0 - c.0 + a.0) / (d.1 + a.1 - b.1 - c.1).max(1) as f64) as f32
    };
    for y in 0..size {
        for x in 0..size {
            let k = y * size + x;
            if spots[k].depth > f32::MIN {
                let sunk: f32 = REACHES.iter().map(|reach| ((ahead(x, y, *reach) - spots[k].depth) * scale / *reach as f32).clamp(-0.5, 1.5)).sum();
                spots[k].open = (spots[k].open * (1.0 - 0.30 * sunk)).clamp(0.0, 1.0);
            }
        }
    }
}

fn pick(sheet: &Pixels, level: usize, uv: Vec2) -> [f32; 4] {
    let (wide, high) = ((sheet.width as usize >> level).max(1), (sheet.height as usize >> level).max(1));
    let at = |v: f32, size: usize| ((v.clamp(0.0, 0.9999) * size as f32) as usize).min(size - 1);
    let k = (at(uv.y, high) * wide + at(uv.x, wide)) * 4;
    [0, 1, 2, 3].map(|c| sheet.levels[level][k + c] as f32 / 255.0)
}

fn plate(shape: &TreeShape, span: f32, view: usize, leaves: &Pixels) -> Vec<Spot> {
    let size = TILE * FINE;
    let turn = view as f32 / VIEWS as f32 * TAU;
    let (right, toward) = (Vec3::new(turn.cos(), 0.0, -turn.sin()), Vec3::new(turn.sin(), 0.0, turn.cos()));
    let mut spots: Vec<Spot> = (0..size * size).map(|_| Spot { colour: Vec3::ZERO, normal: Vec3::Z, open: 0.0, depth: f32::MIN }).collect();
    let scale = size as f32 / span;
    for face in shape.indices.chunks_exact(3) {
        let corners = [0, 1, 2].map(|k| &shape.vertices[face[k] as usize]);
        let places = corners.map(|v| Vec3::from_slice(&v[..3]));
        let flat = places.map(|p| Vec2::new((p.dot(right) + span * 0.5) * scale, (span - p.y) * scale));
        let whole = (flat[1] - flat[0]).perp_dot(flat[2] - flat[0]);
        if whole.abs() < 1e-4 {
            continue;
        }
        let uvs = corners.map(|v| Vec2::new(v[6], v[7]));
        let texels = (uvs[1] - uvs[0]).perp_dot(uvs[2] - uvs[0]).abs() * (leaves.width * leaves.height) as f32 / whole.abs();
        let level = (texels.max(1.0).log2() * 0.5).round() as usize;
        let level = level.saturating_sub(1).min(leaves.levels.len() - 1);
        let leafy = corners[0][9] > 0.0;
        let low = flat[0].min(flat[1]).min(flat[2]).floor().max(Vec2::ZERO);
        let high = flat[0].max(flat[1]).max(flat[2]).ceil().min(Vec2::splat(size as f32 - 1.0));
        for y in low.y as usize..=high.y.max(0.0) as usize {
            for x in low.x as usize..=high.x.max(0.0) as usize {
                let at = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let b = (at - flat[0]).perp_dot(flat[2] - flat[0]) / whole;
                let c = (flat[1] - flat[0]).perp_dot(at - flat[0]) / whole;
                let a = 1.0 - b - c;
                if a < 0.0 || b < 0.0 || c < 0.0 {
                    continue;
                }
                let depth = (places[0] * a + places[1] * b + places[2] * c).dot(toward);
                let spot = &mut spots[y * size + x];
                if depth <= spot.depth {
                    continue;
                }
                let colour = if leafy {
                    let texel = pick(leaves, level, uvs[0] * a + uvs[1] * b + uvs[2] * c);
                    if texel[3] < LEAF_CUT {
                        continue;
                    }
                    Vec3::new(texel[0], texel[1], texel[2]).powf(2.2)
                } else {
                    BARK * (0.75 + 0.5 * crate::track::value_noise(at.x * 0.35, at.y * 0.06))
                };
                let blend = |first: usize| {
                    let part = |k: usize| Vec3::from_slice(&corners[k][first..first + 3]);
                    part(0) * a + part(1) * b + part(2) * c
                };
                let normal = blend(3).normalize_or(toward);
                let open = corners[0][8] * a + corners[1][8] * b + corners[2][8] * c;
                *spot = Spot { colour, normal: Vec3::new(normal.dot(right), normal.y, normal.dot(toward)), open, depth };
            }
        }
    }
    crevices(&mut spots, size, scale);
    spots
}

fn bake(shapes: &[TreeShape], spans: &[f32], leaves: &Pixels) -> (Vec<u8>, Vec<u8>) {
    let wide = TILE * VIEWS;
    let (mut colours, mut normals) = (vec![0u8; wide * TILE * shapes.len() * 4], vec![0u8; wide * TILE * shapes.len() * 4]);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let work = || {
        let turn = || next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        std::iter::from_fn(|| Some(turn()).filter(|k| *k < shapes.len() * VIEWS)).map(|k| (k, plate(&shapes[k / VIEWS], spans[k / VIEWS], k % VIEWS, leaves))).collect::<Vec<_>>()
    };
    let threads = crate::host::thread::available_parallelism().map_or(4, |n| n.get());
    let made: Vec<(usize, Vec<Spot>)> = crate::host::thread::scope(|scope| {
        let jobs: Vec<_> = (0..threads).map(|_| scope.spawn(&work)).collect();
        jobs.into_iter().flat_map(|job| job.join().unwrap()).collect()
    });
    for (k, spots) in made {
        let (row, column) = (k / VIEWS, k % VIEWS);
        let filled = spots.iter().filter(|spot| spot.depth > f32::MIN);
        let (sum, count) = filled.fold((Vec3::ZERO, 0.0), |(sum, count), spot| (sum + spot.colour, count + 1.0));
        let usual = sum / f32::max(count, 1.0);
        for y in 0..TILE {
            for x in 0..TILE {
                let around = (0..FINE * FINE).map(|i| &spots[(y * FINE + i / FINE) * TILE * FINE + x * FINE + i % FINE]).filter(|spot| spot.depth > f32::MIN);
                let (mut colour, mut normal, mut open, mut seen) = (Vec3::ZERO, Vec3::ZERO, 0.0, 0.0);
                for spot in around {
                    colour += spot.colour;
                    normal += spot.normal;
                    open += spot.open;
                    seen += 1.0;
                }
                let at = ((row * TILE + y) * wide + column * TILE + x) * 4;
                let (colour, normal, open) = if seen > 0.0 { (colour / seen, normal.normalize_or(Vec3::Z), open / seen) } else { (usual, Vec3::Z, 0.7) };
                let ink = colour.powf(1.0 / 2.2).to_array();
                let lean = (normal * 0.5 + 0.5).to_array();
                for c in 0..3 {
                    colours[at + c] = (ink[c].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                    normals[at + c] = (lean[c].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                }
                colours[at + 3] = (seen / (FINE * FINE) as f32 * 255.0 + 0.5) as u8;
                normals[at + 3] = (open.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        }
    }
    (colours, normals)
}

pub fn trees(shapes: &[TreeShape], spans: &[f32]) -> Result<(Pixels, Pixels), String> {
    let (wide, high) = ((TILE * VIEWS) as u32, (TILE * shapes.len()) as u32);
    let bytes = (wide * high * 4) as usize;
    let kept = assets::folder().join("cache").join(format!("plates_{EDITION}.bin"));
    let stored = crate::host::fs::read(&kept).ok().filter(|data| data.len() == bytes * 2);
    let (colour, normal) = match stored {
        Some(mut colour) => {
            let normal = colour.split_off(bytes);
            (colour, normal)
        }
        None => {
            let (leaves, _) = assets::atlas("leaves")?;
            let (colour, normal) = bake(shapes, spans, &leaves);
            (0..EDITION).for_each(|old| drop(crate::host::fs::remove_file(kept.with_file_name(format!("plates_{old}.bin")))));
            let saved = crate::host::fs::create_dir_all(kept.parent().unwrap()).and_then(|_| crate::host::fs::write(&kept, [&colour[..], &normal[..]].concat()));
            if let Err(error) = saved {
                eprintln!("{}: {error}", kept.display());
            }
            (colour, normal)
        }
    };
    Ok((assets::chain(colour, wide, high, 6), assets::plain_chain(normal, wide, high, 6)))
}
