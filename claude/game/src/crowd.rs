use crate::mesh::Bounds;
use crate::people::{table, Head, Held, Person};
use glam::{Mat4, Vec3};
use std::collections::BTreeMap;
use std::ops::Range;

pub const LEVELS: usize = 6;
pub const EXTRAS: usize = 6;
const CELL: f32 = 24.0;
const CLOSE: f32 = 40.0;
const SPARED: u32 = 3;
const ROOM: Vec3 = Vec3::new(1.0, 2.4, 1.0);
const PLAIN_EXTRA: usize = 2;
const LAST_EXTRA: usize = 3;

pub struct Crowd {
    people: Vec<Person>,
    patches: Vec<(Range<usize>, Bounds)>,
}

#[derive(Clone, Copy)]
pub struct View {
    pub eye: Vec3,
    pub matrix: Option<Mat4>,
    pub zoom: f32,
    pub finest: usize,
    pub reach: f32,
    pub sparse: f32,
}

pub struct Order {
    pub instances: Vec<Person>,
    pub runs: Vec<(usize, Range<u32>)>,
}

pub fn extra(kind: usize, plain: bool) -> usize {
    table().figures.len() * LEVELS + kind * 2 + plain as usize
}

pub fn shapes() -> usize {
    extra(EXTRAS, false)
}

fn around(person: &Person) -> Bounds {
    let spot = person.spot();
    Bounds { low: spot - Vec3::new(ROOM.x, 0.6, ROOM.z), high: spot + ROOM }
}

impl Crowd {
    pub fn new(people: &[Person]) -> Crowd {
        let mut cells: BTreeMap<(i32, i32), Vec<Person>> = BTreeMap::new();
        for person in people {
            let cell = |x: f32| (x / CELL).floor() as i32;
            cells.entry((cell(person.place[0]), cell(person.place[2]))).or_default().push(*person);
        }
        let mut all = Vec::with_capacity(people.len());
        let patches = cells
            .into_values()
            .map(|group| {
                let bounds = group.iter().map(around).reduce(|a, b| Bounds { low: a.low.min(b.low), high: a.high.max(b.high) }).unwrap();
                let from = all.len();
                all.extend(group);
                (from..all.len(), bounds)
            })
            .collect();
        Crowd { people: all, patches }
    }

    pub fn order(&self, view: &View, guests: &[Person]) -> Order {
        let reach = &table().reach;
        let last = view.reach.min(reach[LEVELS - 1] * view.zoom);
        let mut groups: Vec<Vec<Person>> = vec![Vec::new(); shapes()];
        let seen = |bounds: &Bounds, away: f32| away < CLOSE || view.matrix.is_none_or(|matrix| bounds.touches(&matrix));
        let mut place = |person: &Person| {
            let away = person.spot().distance(view.eye);
            if away >= last || away > view.sparse && person.place[0].to_bits() % SPARED != 0 || !seen(&around(person), away) {
                return;
            }
            let level = reach.iter().position(|far| away < far * view.zoom).unwrap_or(LEVELS - 1).max(view.finest);
            groups[person.figure() * LEVELS + level].push(*person);
            if level > LAST_EXTRA {
                return;
            }
            let worn = [Head::Cap, Head::Headset, Head::Helmet].iter().position(|head| *head == person.head());
            let held = [Held::Phone, Held::Cup, Held::Flag].iter().position(|held| *held == person.held()).map(|k| k + 3);
            for kind in [worn, held].into_iter().flatten() {
                groups[extra(kind, level >= PLAIN_EXTRA)].push(*person);
            }
        };
        for (range, bounds) in &self.patches {
            let away = view.eye.clamp(bounds.low, bounds.high).distance(view.eye);
            if away >= last || !seen(bounds, away) {
                continue;
            }
            self.people[range.clone()].iter().for_each(|person| place(person));
        }
        guests.iter().for_each(|person| place(person));
        let mut order = Order { instances: Vec::new(), runs: Vec::new() };
        for (shape, group) in groups.into_iter().enumerate().filter(|(_, group)| !group.is_empty()) {
            let from = order.instances.len() as u32;
            order.instances.extend(group);
            order.runs.push((shape, from..order.instances.len() as u32));
        }
        order
    }
}
