use crate::assets::{self, Pixels};
use crate::livery::colour;
use crate::mesh::{material as m, Frame, Mesh, Vertex};
use glam::{Vec2, Vec3};
use serde::Deserialize;

pub const FILE: &str = "logos.png";
pub const CELL: (u32, u32) = (1024, 512);
const LEVELS: usize = 6;
const SKIPPED: usize = 1;
pub const TEAMS: usize = 11;
const SPAN: Vec2 = Vec2::new(64.0, 8.0);
const NOWHERE: f32 = -20.0;
const PRINTED: f32 = 4.0;
const DARK: [f32; 3] = [0.007, 0.0075, 0.0085];
const LIGHT: [f32; 3] = [0.62, 0.63, 0.64];
const BRIGHT: f32 = 0.30;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ground {
    Dark,
    Light,
    Wall,
    Trim,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Garage {
    pub logo: String,
    pub dark: String,
    pub light: String,
    pub wall: String,
    pub trim: String,
}

#[derive(Deserialize)]
struct Garages {
    teams: Vec<Garage>,
}

pub fn garages() -> Result<Vec<Garage>, String> {
    let read: Garages = serde_json::from_str(include_str!("../data/garages.json")).map_err(|error| format!("garages.json: {error}"))?;
    for garage in &read.teams {
        colour(&garage.wall).and(colour(&garage.trim)).map_err(|error| format!("garages.json: {error}"))?;
    }
    Ok(read.teams)
}

pub fn sheet() -> Result<Pixels, String> {
    let image = assets::open(FILE).map_err(|error| format!("{error} (run tools/logos.py)"))?.to_rgba8();
    let (width, height) = image.dimensions();
    Ok(assets::chain(image.into_raw(), width, height, LEVELS))
}

pub fn small() -> Result<Pixels, String> {
    let mut whole = sheet()?;
    whole.levels.drain(..SKIPPED);
    Ok(Pixels { width: whole.width >> SKIPPED, height: whole.height >> SKIPPED, ..whole })
}

pub fn dark(team: usize) -> [Vec2; 2] {
    let cell = Vec2::new(0.5, 1.0 / TEAMS as f32);
    [Vec2::new(0.0, team as f32) * cell, Vec2::new(1.0, team as f32 + 1.0) * cell]
}

pub fn tone(garage: &Garage, ground: Ground) -> [f32; 3] {
    match ground {
        Ground::Dark => DARK,
        Ground::Light => LIGHT,
        Ground::Wall => colour(&garage.wall).unwrap_or(DARK),
        Ground::Trim => colour(&garage.trim).unwrap_or(LIGHT),
    }
}

pub fn column(garage: &Garage, ground: Ground) -> usize {
    let [r, g, b] = tone(garage, ground);
    (r * 0.2126 + g * 0.7152 + b * 0.0722 > BRIGHT) as usize
}

pub fn table() -> Result<String, String> {
    let rows = garages()?.iter().map(|garage| {
        let show = |ground| {
            let [r, g, b] = tone(garage, ground);
            format!("vec4f({r:.4}, {g:.4}, {b:.4}, {}.0)", column(garage, ground))
        };
        format!("array<vec4f, 4>({})", [Ground::Dark, Ground::Light, Ground::Wall, Ground::Trim].map(show).join(", "))
    }).collect::<Vec<_>>();
    Ok(format!("array<array<vec4f, 4>, {}>({})", rows.len(), rows.join(", ")))
}

pub fn plain(ground: Ground, team: f32) -> [f32; 2] {
    write(ground, team, Vec2::new(NOWHERE, 0.0)).into()
}

fn write(ground: Ground, team: f32, at: Vec2) -> Vec2 {
    (Vec2::new(ground as u32 as f32, team) + 0.5) * SPAN + at
}

pub fn read(uv: [f32; 2]) -> (usize, f32) {
    let place = Vec2::from(uv) / SPAN;
    ((place.y + 1e-4) as usize, (place.x.fract() - 0.5) * SPAN.x)
}

impl Mesh {
    pub fn emblem(&mut self, corners: [Vec3; 4], ground: Ground, team: f32, share: f32) {
        let (wide, tall) = (corners[0].distance(corners[1]), corners[1].distance(corners[2]));
        let reach = Vec2::new(wide / (tall * share * CELL.0 as f32 / CELL.1 as f32), 1.0 / share) * 0.5;
        let at = |x: f32, y: f32| write(ground, team, Vec2::new(0.5 + x * reach.x, 0.5 + y * reach.y));
        self.quad(corners, [at(-1.0, 1.0), at(1.0, 1.0), at(1.0, -1.0), at(-1.0, -1.0)], m::EMBLEM);
    }

    pub fn slab(&mut self, frame: Frame, low: Vec3, high: Vec3, ground: Ground, team: f32) {
        let first = self.vertices.len();
        self.block(frame, low, high, m::EMBLEM);
        self.vertices[first..].iter_mut().for_each(|vertex| vertex.uv = plain(ground, team));
    }

    pub fn print(&mut self, grid: &[Vec<(Vec3, Vec3)>], team: f32) {
        let tall = grid.len() - 1;
        for (j, line) in grid.iter().enumerate() {
            let base = self.vertices.len() as u32;
            let wide = line.len() - 1;
            for (i, (place, normal)) in line.iter().enumerate() {
                let uv = (Vec2::new(PRINTED, team) + 0.5) * SPAN + Vec2::new(i as f32 / wide as f32, j as f32 / tall as f32);
                self.vertices.push(Vertex { pos: (*place).into(), normal: (*normal).into(), uv: uv.into(), material: m::EMBLEM });
            }
            if j < tall {
                for i in 0..wide as u32 {
                    let (a, down) = (base + i, base + i + wide as u32 + 1);
                    self.indices.extend([a, down, a + 1, a + 1, down, down + 1]);
                }
            }
        }
    }

    pub fn sheet(&mut self, corners: [Vec3; 4], ground: Ground, team: f32) {
        self.quad(corners, [plain(ground, team).into(); 4], m::EMBLEM);
    }
}
