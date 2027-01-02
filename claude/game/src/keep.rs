use crate::game::standing;
use crate::light::Lamp;
use crate::marks::Marks;
use crate::mesh::Bounds;
use crate::screens::Screens;
use crate::sim::Car;
use crate::street::Berth;
use crate::track::Track;
use crate::world::{Chunk, PlantPatch, World};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3};

const EDITION: u32 = 1;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Head {
    low: [f32; 3],
    high: [f32; 3],
    from: f32,
    reach: f32,
    after_dark: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Bay {
    body: [f32; 16],
    wheels: [[f32; 16]; 4],
    team: u32,
    driver: u32,
    compound: u32,
}

fn stamp(track: &Track) -> [u32; 3] {
    let name = track.id.bytes().fold(0x811c_9dc5u32, |sum, byte| (sum ^ byte as u32).wrapping_mul(0x0100_0193));
    [EDITION, name, track.length.to_bits()]
}

#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    fn list<T: Pod>(&mut self, list: &[T]) {
        self.0.extend((list.len() as u32).to_le_bytes());
        self.0.extend(bytemuck::cast_slice::<T, u8>(list));
    }

    fn chunks<V: Pod>(&mut self, chunks: &[Chunk<V>]) {
        self.list(&[chunks.len() as u32]);
        for c in chunks {
            self.list(&[Head { low: c.bounds.low.into(), high: c.bounds.high.into(), from: c.from, reach: c.reach, after_dark: c.after_dark as u32 }]);
            self.list(&c.vertices);
            self.list(&c.indices);
        }
    }

    fn plants(&mut self, patches: &[PlantPatch]) {
        self.list(&[patches.len() as u32]);
        for patch in patches {
            self.list(&[patch.bounds.low.to_array(), patch.bounds.high.to_array()]);
            self.list(&patch.plants);
        }
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn list<T: Pod>(&mut self) -> Option<Vec<T>> {
        let (count, rest) = self.0.split_at_checked(4)?;
        let size = (u32::from_le_bytes(count.try_into().ok()?) as usize).checked_mul(std::mem::size_of::<T>())?;
        let (own, rest) = rest.split_at_checked(size)?;
        self.0 = rest;
        Some(bytemuck::pod_collect_to_vec(own))
    }

    fn one<T: Pod>(&mut self) -> Option<T> {
        self.list()?.first().copied()
    }

    fn chunks<V: Pod>(&mut self) -> Option<Vec<Chunk<V>>> {
        let count: u32 = self.one()?;
        (0..count)
            .map(|_| {
                let head: Head = self.one()?;
                let (vertices, indices) = (self.list()?, self.list()?);
                let bounds = Bounds { low: head.low.into(), high: head.high.into() };
                Some(Chunk { vertices, indices, bounds, from: head.from, reach: head.reach, after_dark: head.after_dark != 0 })
            })
            .collect()
    }

    fn plants(&mut self) -> Option<Vec<PlantPatch>> {
        let count: u32 = self.one()?;
        (0..count)
            .map(|_| {
                let ends: Vec<[f32; 3]> = self.list()?;
                let bounds = Bounds { low: Vec3::from(*ends.first()?), high: Vec3::from(*ends.get(1)?) };
                Some(PlantPatch { plants: self.list()?, bounds })
            })
            .collect()
    }
}

impl World {
    pub fn pack(&self, track: &Track) -> Vec<u8> {
        let mut out = Writer::default();
        out.list(&stamp(track));
        out.chunks(&self.ground);
        out.chunks(&self.props);
        out.chunks(std::slice::from_ref(&self.hall.0));
        out.list(&self.hall.1);
        out.list(&self.lamps);
        out.list(&self.people);
        out.plants(&self.trees);
        out.plants(&self.grass);
        out.list(&[self.marks.layers as u32]);
        out.list(&self.marks.data);
        out.list(&self.berths.iter().map(|b| [b.centre.x, b.centre.y, b.ahead.x, b.ahead.y, b.length, b.beam]).collect::<Vec<[f32; 6]>>());
        let bay = |car: &crate::render::CarView| Bay {
            body: car.body.to_cols_array(),
            wheels: car.wheels.map(|wheel| wheel.to_cols_array()),
            team: car.team as u32,
            driver: car.driver as u32,
            compound: car.compound as u32,
        };
        out.list(&self.bays.iter().map(bay).collect::<Vec<_>>());
        out.list(&track.screens.get_or_init(|| Screens::new(track, &self.props)).cells());
        out.0
    }

    pub fn unpack(bytes: &[u8], track: &Track) -> Option<World> {
        let mut from = Reader(bytes);
        if from.list::<u32>()? != stamp(track) {
            return None;
        }
        let (ground, props) = (from.chunks()?, from.chunks()?);
        let hall = (from.chunks()?.pop()?, from.list::<Lamp>()?);
        let (lamps, people) = (from.list()?, from.list()?);
        let (trees, grass) = (from.plants()?, from.plants()?);
        let marks = Marks::kept(from.one::<u32>()? as usize, from.list()?, track)?;
        let berths = from.list::<[f32; 6]>()?.into_iter().map(|[x, z, along, across, length, beam]| Berth { centre: Vec2::new(x, z), ahead: Vec2::new(along, across), length, beam }).collect();
        let bays: Vec<Bay> = from.list()?;
        let car = Car::on_grid(track, 0.0, 0.0);
        let bays = bays
            .iter()
            .map(|bay| {
                let mut view = standing(&car, (bay.team as usize, bay.driver as usize), bay.compound as usize);
                view.body = Mat4::from_cols_array(&bay.body);
                view.wheels = bay.wheels.map(|wheel| Mat4::from_cols_array(&wheel));
                view
            })
            .collect();
        let cells: Vec<[i16; 3]> = from.list()?;
        track.screens.get_or_init(|| Screens::of(cells));
        Some(World { marks, ground, props, trees, grass, lamps, hall, people, berths, bays })
    }

    pub fn ready(track: &Track) -> World {
        let kept = crate::host::fs::read(format!("assets/circuits/{}.bin", track.id)).ok();
        kept.and_then(|bytes| World::unpack(&bytes, track)).unwrap_or_else(|| World::build(track))
    }
}
