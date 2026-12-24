use crate::sim::Car;
use crate::track::Surface;
use glam::Vec3;
use serde::{Deserialize, Serialize};

pub const MOST_OTHERS: usize = 8;
pub const SOURCES: usize = MOST_OTHERS + 1;
pub const OWN: usize = 99;
pub const FIELDS: usize = 21 + 2 + 6 + SOURCES * 14 + 3 + 3 + 4 + 2;
const SURFACES: [Surface; 5] = [Surface::Road, Surface::Kerb, Surface::Asphalt, Surface::Gravel, Surface::Grass];
const FARTHEST: f32 = 5000.0;
const FASTEST: f32 = 150.0;

#[derive(Clone, Copy, Debug)]
pub struct Tyre {
    pub slip: f32,
    pub sliding: f32,
    pub surface: Surface,
    pub grounded: bool,
}

impl Default for Tyre {
    fn default() -> Tyre {
        Tyre { slip: 0.0, sliding: 0.0, surface: Surface::Road, grounded: false }
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct State {
    pub rpm: f32,
    pub throttle: f32,
    pub gear: usize,
    pub speed: f32,
    pub impact: f32,
    pub tyres: [Tyre; 4],
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Seat {
    #[default]
    Open,
    Cockpit,
    Overhead,
    Chase,
    Trackside,
}

const SEATS: [Seat; 5] = [Seat::Open, Seat::Cockpit, Seat::Overhead, Seat::Chase, Seat::Trackside];

#[derive(Clone, Copy, Debug)]
pub struct Ear {
    pub velocity: Vec3,
    pub right: Vec3,
}

impl Default for Ear {
    fn default() -> Ear {
        Ear { velocity: Vec3::ZERO, right: Vec3::X }
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Source {
    pub car: Option<usize>,
    pub rpm: f32,
    pub throttle: f32,
    pub gear: usize,
    pub limited: bool,
    pub place: Vec3,
    pub velocity: Vec3,
    pub facing: Vec3,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Walls {
    pub away: [f32; 2],
    pub hard: f32,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Crowd {
    pub level: f32,
    pub side: f32,
    pub thrill: f32,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Cues {
    pub light: u32,
    pub go: u32,
    pub jack: u32,
    pub gun: u32,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Scene {
    pub own: State,
    pub limited: bool,
    pub seat: Seat,
    pub ear: Ear,
    pub sources: [Source; SOURCES],
    pub walls: Walls,
    pub crowd: Crowd,
    pub cues: Cues,
    pub rain: f32,
    pub water: f32,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Mix {
    pub master: f32,
    pub engine: f32,
    pub others: f32,
    pub effects: f32,
    pub crowd: f32,
    pub music: f32,
}

impl Default for Mix {
    fn default() -> Mix {
        Mix { master: 0.8, ..Mix::FULL }
    }
}

impl Mix {
    pub const FULL: Mix = Mix { master: 1.0, engine: 1.0, others: 1.0, effects: 1.0, crowd: 1.0, music: 1.0 };

    pub fn sane(&self) -> Mix {
        Mix::from(self.parts().map(|part| within(part, 1.0)))
    }

    pub fn parts(&self) -> [f32; 6] {
        [self.master, self.engine, self.others, self.effects, self.crowd, self.music]
    }
}

impl From<[f32; 6]> for Mix {
    fn from([master, engine, others, effects, crowd, music]: [f32; 6]) -> Mix {
        Mix { master, engine, others, effects, crowd, music }
    }
}

pub fn within(value: f32, most: f32) -> f32 {
    if value.is_nan() { 0.0 } else { value.clamp(0.0, most) }
}

fn bounded(value: Vec3, most: f32) -> Vec3 {
    Vec3::from_array(value.to_array().map(|part| if part.is_nan() { 0.0 } else { part.clamp(-most, most) }))
}

impl State {
    pub fn of(car: &Car) -> State {
        State {
            rpm: car.rpm,
            throttle: car.controls.throttle.max(car.clutch),
            gear: car.gear,
            speed: car.velocity.length(),
            impact: car.impact,
            tyres: car.wheels.map(|wheel| Tyre {
                slip: wheel.strain(),
                sliding: wheel.sliding,
                surface: wheel.surface,
                grounded: wheel.grounded,
            }),
        }
    }

    fn sane(&self) -> State {
        State {
            rpm: within(self.rpm, 18_000.0),
            throttle: within(self.throttle, 1.0),
            gear: self.gear,
            speed: within(self.speed, 130.0),
            impact: within(self.impact, 100.0),
            tyres: self.tyres.map(|tyre| Tyre { slip: within(tyre.slip, 20.0), sliding: within(tyre.sliding, 200.0), ..tyre }),
        }
    }
}

impl Source {
    fn sane(&self) -> Source {
        Source {
            rpm: within(self.rpm, 18_000.0),
            throttle: within(self.throttle, 1.0),
            place: bounded(self.place, FARTHEST),
            velocity: bounded(self.velocity, FASTEST),
            facing: bounded(self.facing, 1.0),
            ..*self
        }
    }
}

type Turn<'a> = &'a mut dyn FnMut(&mut f32);

fn whole(value: &mut usize, turn: Turn) {
    let mut number = *value as f32;
    turn(&mut number);
    *value = number as usize;
}

fn count(value: &mut u32, turn: Turn) {
    let mut number = (*value & 0xffff) as f32;
    turn(&mut number);
    *value = number as u32;
}

fn flag(value: &mut bool, turn: Turn) {
    let mut number = *value as u8 as f32;
    turn(&mut number);
    *value = number > 0.5;
}

fn choice<T: Copy + PartialEq>(value: &mut T, all: &[T], turn: Turn) {
    let mut index = all.iter().position(|one| one == value).unwrap_or(0);
    whole(&mut index, turn);
    *value = all[index.min(all.len() - 1)];
}

fn arrow(value: &mut Vec3, turn: Turn) {
    value.as_mut().iter_mut().for_each(turn);
}

impl Scene {
    pub fn alone(own: &State) -> Scene {
        Scene { own: *own, ..Default::default() }
    }

    pub fn sane(&self) -> Scene {
        Scene {
            own: self.own.sane(),
            ear: Ear { velocity: bounded(self.ear.velocity, FASTEST), right: bounded(self.ear.right, 1.0) },
            sources: self.sources.map(|source| source.sane()),
            walls: Walls { away: self.walls.away.map(|away| within(away, 100.0)), hard: within(self.walls.hard, 1.0) },
            rain: within(self.rain, 1.0),
            water: within(self.water, 1.0),
            crowd: Crowd { level: within(self.crowd.level, 1.0), side: within(self.crowd.side + 1.0, 2.0) - 1.0, thrill: within(self.crowd.thrill, 1.0) },
            ..*self
        }
    }

    fn each(&mut self, turn: Turn) {
        let State { rpm, throttle, gear, speed, impact, tyres } = &mut self.own;
        [rpm, throttle, speed, impact].into_iter().for_each(&mut *turn);
        whole(gear, turn);
        for tyre in tyres {
            turn(&mut tyre.slip);
            turn(&mut tyre.sliding);
            choice(&mut tyre.surface, &SURFACES, turn);
            flag(&mut tyre.grounded, turn);
        }
        flag(&mut self.limited, turn);
        choice(&mut self.seat, &SEATS, turn);
        arrow(&mut self.ear.velocity, turn);
        arrow(&mut self.ear.right, turn);
        for source in &mut self.sources {
            let mut car = source.car.map_or(0, |car| car + 1);
            whole(&mut car, turn);
            source.car = car.checked_sub(1);
            [&mut source.rpm, &mut source.throttle].into_iter().for_each(&mut *turn);
            whole(&mut source.gear, turn);
            flag(&mut source.limited, turn);
            arrow(&mut source.place, turn);
            arrow(&mut source.velocity, turn);
            arrow(&mut source.facing, turn);
        }
        self.walls.away.iter_mut().for_each(&mut *turn);
        turn(&mut self.walls.hard);
        [&mut self.crowd.level, &mut self.crowd.side, &mut self.crowd.thrill].into_iter().for_each(&mut *turn);
        [&mut self.cues.light, &mut self.cues.go, &mut self.cues.jack, &mut self.cues.gun].into_iter().for_each(|cue| count(cue, turn));
        [&mut self.rain, &mut self.water].into_iter().for_each(&mut *turn);
    }

    pub fn packed(&self) -> [u32; FIELDS] {
        let mut all = [0; FIELDS];
        let mut slots = all.iter_mut();
        self.clone().each(&mut |value| *slots.next().expect("field") = value.to_bits());
        all
    }

    pub fn unpacked(all: &[u32; FIELDS]) -> Scene {
        let mut scene = Scene::default();
        let mut slots = all.iter();
        scene.each(&mut |value| *value = f32::from_bits(*slots.next().expect("field")));
        scene
    }
}
