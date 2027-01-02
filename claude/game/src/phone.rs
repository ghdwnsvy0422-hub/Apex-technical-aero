use crate::detail;
use crate::mesh::Mesh;
use crate::render::Quality;
use crate::teams::Shape;
use std::path::Path;

pub const CELLS: [f32; 4] = [0.035, 0.07, 0.16, 0.28];
const FAR: [f32; 2] = [14.0, 45.0];
pub const INNER: usize = 4;
pub const OWN_INNER: usize = 5;
pub const INNER_CELL: f32 = 0.0085;
pub const WHEEL: f32 = 0.13;
const PIXELS: [(&str, f32); 4] = [("low", 0.7e6), ("medium", 1.1e6), ("high", 1.8e6), ("ultra", 3.0e6)];

pub fn fitted(name: &str) -> Quality {
    let pixels = PIXELS.iter().find(|(own, _)| *own == name).map_or(PIXELS[0].1, |(_, pixels)| *pixels);
    Quality { pixels, scale: 1.0, ..Quality::named("phone") }
}

pub fn car(folder: &Path, shape: &Shape, cell: f32, whole: impl FnOnce() -> Mesh) -> Vec<Mesh> {
    let steps: String = CELLS.iter().map(|cell| format!("{:.0}_", cell * 1000.0)).collect();
    Mesh::cached(folder, &format!("phone_{}_{steps}{}", detail::name(shape, cell), env!("THIN_KEY")), || {
        let simpler = detail::cached_from(folder, &detail::name(shape, cell), whole);
        CELLS.iter().map(|cell| detail::thinned(&simpler[0], *cell)).collect()
    })
}

pub fn level(away: f32) -> usize {
    2 + FAR.iter().take_while(|far| away > **far).count()
}
