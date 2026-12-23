use crate::assets::{self, SURFACES};
use crate::cockpit::Layout;
use crate::detail;
use crate::light::times;
use crate::livery::FONTS;
use crate::mesh::{fingerprint, Mesh};
use crate::people;
use crate::render::COATS;
use crate::teams::Team;
use std::path::Path;

const TREES: [&str; 5] = ["trees.bin", "trees_albedo.png", "trees_normal.png", "leaves_albedo.png", "leaves_normal.png"];

const COCKPIT_PIECES: usize = 3;

fn stored(name: &str) -> String {
    format!("{name}_{}.bin", env!("SHAPE_KEY"))
}

fn simpler(name: &str) -> String {
    stored(&format!("{name}_{}", detail::LEVELS.map(|level| format!("{:.0}", level.cell * 1000.0)).join("_")))
}

pub fn models(teams: &[Team], cells: &[f32]) -> Result<Vec<String>, String> {
    let fittings = Layout::load()?.fittings()?;
    let mut names = vec![stored("wheels"), stored(&format!("cockpit_{:016x}", fingerprint(bytemuck::cast_slice(&fittings))))];
    names.extend((0..4).map(|k| simpler(&format!("simpler_wheel_{k}"))));
    let steps = detail::INNER.map(|cell| format!("{:.0}", cell * 1000.0)).join("_");
    names.extend((0..COCKPIT_PIECES).map(|k| stored(&format!("simpler_cockpit_{k}_{steps}"))));
    for team in teams {
        let key = fingerprint(bytemuck::bytes_of(&team.shape));
        for cell in cells {
            names.push(stored(&format!("body_{key:016x}_{:.1}", cell * 1000.0)));
            names.push(simpler(&detail::name(&team.shape, *cell)));
        }
    }
    Ok(names)
}

pub fn files(teams: &[Team], cells: &[f32]) -> Result<Vec<String>, String> {
    let mut names: Vec<String> = TREES.map(String::from).to_vec();
    for time in times() {
        if !names.contains(&time.sky) {
            names.push(time.sky);
        }
    }
    names.extend(FONTS.iter().chain(&["medium"]).map(|font| format!("font_{font}.ttf")));
    for team in teams {
        for (suffix, ..) in COATS {
            names.extend(["right", "left"].map(|hand| format!("livery/{}_{hand}{suffix}.png", team.sheet)));
        }
    }
    names.push(crate::logos::FILE.into());
    names.push(people::FILE.into());
    names.push(people::clothes_name(people::stamp()?, true));
    names.extend(SURFACES.map(|name| format!("cache/surface_{name}_packed.bin")));
    names.extend(models(teams, cells)?.into_iter().map(|name| format!("cache/{name}")));
    Ok(names)
}

pub fn build(cache: &Path, teams: &[Team], cells: &[f32]) -> Result<(), String> {
    let wheels = Mesh::wheels(cache);
    for (k, part) in Mesh::cockpit(cache, &Layout::load()?.fittings()?).iter().enumerate() {
        detail::cached_inner(cache, &format!("simpler_cockpit_{k}"), part);
    }
    for (k, wheel) in wheels.iter().enumerate() {
        detail::cached(cache, &format!("simpler_wheel_{k}"), wheel);
    }
    for team in teams {
        for cell in cells {
            let body = Mesh::body(cache, &team.shape, *cell, &wheels);
            detail::cached(cache, &detail::name(&team.shape, *cell), &body);
        }
    }
    Ok(())
}

pub fn prepare(teams: &[Team], cells: &[f32]) -> Result<Vec<String>, String> {
    for name in SURFACES {
        assets::surface(name, true)?;
    }
    people::clothes(people::stamp()?, true)?;
    let folder = assets::folder();
    build(&folder.join("cache"), teams, cells)?;
    let names = files(teams, cells)?;
    match names.iter().find(|name| !folder.join(name).is_file()) {
        Some(missing) => Err(format!("{}: 만들어지지 않았습니다", folder.join(missing).display())),
        None => Ok(names),
    }
}
