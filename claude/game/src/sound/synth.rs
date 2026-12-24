use super::contact::{Contact, Crash, Shower, Wind};
use super::engine::Engine;
use super::scene::{Mix, Scene, Seat, State, MOST_OTHERS};
use super::signal::{Signals, Stands};
use super::tone::{Ease, Filter, Glide};
use super::voice::{Field, SPEED_OF_SOUND, TUNE_EVERY};

const LOUDEST: f32 = 0.98;
const ECHO: usize = 8192;
const NEAREST_WALL: f32 = 1.0;
const SLAP: f32 = 3.0;
const GAINS: usize = 10;
const TAIL: f32 = 0.083;
const SCRAPE_REACH: f32 = 7.0;

#[derive(Clone, Copy)]
struct Place {
    engine: f32,
    body: f32,
    contact: f32,
    wind: f32,
    others: f32,
    crowd: f32,
    shut: f32,
    lid: f32,
}

const OPEN: Place = Place { engine: 1.0, body: 0.0, contact: 1.0, wind: 1.0, others: 1.0, crowd: 1.0, shut: 0.0, lid: 0.0 };
const COCKPIT: Place = Place { engine: 0.85, body: 1.1, contact: 0.95, wind: 0.8, others: 0.30, crowd: 0.45, shut: 0.55, lid: 0.9 };
const OVERHEAD: Place = Place { body: 0.2, contact: 0.85, wind: 1.1, others: 0.30, crowd: 0.6, lid: 0.25, ..OPEN };
const CHASE: Place = Place { engine: 0.85, contact: 0.85, wind: 0.6, others: 0.38, crowd: 0.8, ..OPEN };
const TRACKSIDE: Place = Place { engine: 0.0, contact: 0.0, wind: 0.0, others: 2.2, ..OPEN };
const PASSING: f32 = 2.4;
const OWN_LID: f32 = 3600.0;
const LID: f32 = 1500.0;
const BODY: f32 = 150.0;

fn limited(sample: f32) -> f32 {
    let square = sample * sample;
    LOUDEST * sample / (1.0 + square * square).sqrt().sqrt()
}

fn place(scene: &Scene) -> Place {
    match scene.seat {
        Seat::Open => OPEN,
        Seat::Cockpit => COCKPIT,
        Seat::Overhead => OVERHEAD,
        Seat::Chase => CHASE,
        Seat::Trackside => {
            let distance = scene.sources[MOST_OTHERS].place.length();
            Place { contact: (SCRAPE_REACH / distance.max(1.0)).min(1.0), ..TRACKSIDE }
        }
    }
}

struct Slap {
    rate: f32,
    past: Vec<f32>,
    head: usize,
    late: [Ease; 2],
    hard: Ease,
    dull: [Glide; 2],
}

impl Slap {
    fn new(rate: f32) -> Slap {
        Slap { rate, past: vec![0.0; ECHO], head: 0, late: [Ease::new(rate, 0.12); 2], hard: Ease::new(rate, 0.12), dull: [Glide::new(rate, 0.00006); 2] }
    }

    fn next(&mut self, sound: f32, scene: &Scene) -> [f32; 2] {
        let hard = self.hard.to(scene.walls.hard);
        let tunnel = (hard * 2.0 - 1.0).max(0.0);
        let ring = tunnel * 0.55;
        let tail = self.past[(self.head + ECHO - (TAIL * self.rate) as usize % ECHO) % ECHO];
        self.past[self.head] = sound + tail * ring;
        let back = std::array::from_fn(|k| {
            let away = scene.walls.away[k].max(NEAREST_WALL);
            let late = self.late[k].to(2.0 * away / SPEED_OF_SOUND * self.rate).clamp(2.0, ECHO as f32 - 4.0);
            let (whole, part) = (late as usize, late.fract());
            let [near, far] = [0, 1].map(|more| self.past[(self.head + ECHO - whole - more) % ECHO]);
            self.dull[k].to(near + (far - near) * part) * SLAP * hard * (1.0 + tunnel) / (1.0 + late / self.rate * SPEED_OF_SOUND)
        });
        self.head = (self.head + 1) % ECHO;
        let [left, right]: [f32; 2] = back;
        [left + 0.35 * right, right + 0.35 * left]
    }
}

pub struct Synth {
    scene: Scene,
    mix: Mix,
    place: Place,
    settled: bool,
    engine: Engine,
    contact: Contact,
    wind: Wind,
    shower: Shower,
    crash: Crash,
    slap: Slap,
    field: Field,
    signals: Signals,
    stands: Stands,
    gains: [Ease; GAINS],
    body: Filter,
    own: [Filter; 2],
    lids: [Filter; 2],
    count: usize,
}

impl Synth {
    pub fn new(rate: f32) -> Synth {
        Synth {
            scene: Scene::default(),
            mix: Mix::FULL,
            place: OPEN,
            settled: false,
            engine: Engine::new(rate),
            contact: Contact::new(rate),
            wind: Wind::new(rate),
            shower: Shower::new(rate),
            crash: Crash::new(rate),
            slap: Slap::new(rate),
            field: Field::new(rate),
            signals: Signals::new(rate),
            stands: Stands::new(rate),
            gains: [Ease::new(rate, 0.040); GAINS],
            body: Filter::new(rate, BODY, 0.8),
            own: std::array::from_fn(|_| Filter::new(rate, OWN_LID, 0.7)),
            lids: std::array::from_fn(|_| Filter::new(rate, LID, 0.7)),
            count: 0,
        }
    }

    pub fn hear(&mut self, scene: &Scene) {
        self.scene = scene.sane();
        self.place = place(&self.scene);
        self.engine.shift(self.scene.own.gear);
        self.engine.limit(self.scene.limited);
        self.crash.strike(self.scene.own.impact);
        self.field.hear(&self.scene.sources, &self.scene.ear);
        self.signals.hear(&self.scene.cues);
        self.stands.hear(&self.scene.crowd);
    }

    pub fn miss(&mut self, scene: &Scene) {
        self.signals.miss(&scene.cues);
    }

    pub fn set_mix(&mut self, mix: &Mix) {
        self.mix = mix.sane();
    }

    pub fn fill(&mut self, state: &State, frames: &mut [[f32; 2]]) {
        self.play(&Scene::alone(state), frames);
    }

    pub fn play(&mut self, scene: &Scene, frames: &mut [[f32; 2]]) {
        self.hear(scene);
        self.run(frames);
    }

    fn targets(&self) -> [f32; GAINS] {
        let (place, mix) = (&self.place, &self.mix);
        [
            place.engine * mix.engine,
            place.body * mix.engine,
            place.contact * mix.effects,
            place.wind * mix.effects,
            place.others * mix.others,
            mix.engine * PASSING,
            mix.effects,
            place.crowd * mix.crowd,
            place.shut,
            place.lid,
        ]
    }

    pub fn run(&mut self, frames: &mut [[f32; 2]]) {
        let targets = self.targets();
        if !std::mem::replace(&mut self.settled, true) {
            self.gains.iter_mut().zip(targets).for_each(|(gain, target)| gain.set(target));
        }
        let state = self.scene.own;
        for frame in frames {
            if self.count == 0 {
                self.engine.tune();
                self.contact.tune();
                self.wind.tune();
                self.field.tune();
            }
            self.count = (self.count + 1) % TUNE_EVERY;
            let mut gains = [0.0; GAINS];
            gains.iter_mut().zip(self.gains.iter_mut().zip(targets)).for_each(|(gain, (ease, target))| *gain = ease.to(target));
            let [engine, body, contact, wind, others, passing, signals, crowd, shut, lid] = gains;

            let motor = self.engine.next(&state);
            let echo = self.slap.next((motor[0] + motor[1]) * 0.5, &self.scene);
            let shake = self.body.run((motor[0] + motor[1]) * 0.5).band * body;
            let (rubber, rush) = (self.contact.next(&state), self.wind.next(&state));
            let crash = self.crash.next(&state);
            let wet = self.shower.next(self.scene.rain, self.scene.water, state.speed);
            let [rivals, mine] = self.field.next();
            let (pit, beep) = self.signals.next();
            let stands = self.stands.next();
            *frame = std::array::from_fn(|k| {
                let near = (motor[k] + echo[k]) * engine + (rubber[k] + crash + pit[k]) * contact;
                let near = near + (self.own[k].run(near).low - near) * shut;
                let far = rivals[k] * others + stands[k] * crowd;
                let far = far + (self.lids[k].run(far).low - far) * lid;
                limited(near + shake + rush[k] * wind + wet[k] * signals * (1.0 - 0.5 * lid) + far + mine[k] * passing + beep * signals)
            });
        }
    }
}
