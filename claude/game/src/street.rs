use crate::city::City;
use crate::light::Lamp;
use crate::mesh::Vertex;
use crate::track::Track;
use crate::world::{patches, planted, Chunk, PlantPatch, Random};
use glam::Vec2;

pub struct Berth {
    pub centre: Vec2,
    pub ahead: Vec2,
    pub length: f32,
    pub beam: f32,
}

impl Berth {
    pub fn outline(&self) -> [Vec2; 4] {
        let (along, across) = (self.ahead * self.length * 0.5, self.ahead.perp() * self.beam * 0.5);
        [self.centre + along + across, self.centre + along - across, self.centre - along - across, self.centre - along + across]
    }
}

#[derive(Default)]
pub struct Street {
    pub props: Vec<Chunk<Vertex>>,
    pub lamps: Vec<Lamp>,
    pub berths: Vec<Berth>,
}

pub fn build(_track: &Track, _city: &City) -> Street {
    Street::default()
}

pub fn trees(track: &Track, city: &City) -> Vec<PlantPatch> {
    let mut random = Random::new(3);
    let plants = city
        .trees
        .iter()
        .filter(|(p, _)| {
            let located = track.locate(p.x, p.y, None);
            let sample = track.interpolated(located.index, located.blend);
            located.d.abs() > sample.barrier[(located.d > 0.0) as usize] + 1.5
        })
        .map(|(p, _)| {
            let kind = 3.0 + (random.next() * 3.0).floor();
            let size = random.range(0.6, 1.1);
            planted([p.x, track.terrain_height(p.x, p.y).0 - 0.1, p.y], kind, size, &mut random)
        })
        .collect();
    patches(plants, 160.0, 14.0)
}
