use super::scene::{within, Crowd, Cues, Ear, Scene, Seat, Source, State, Walls, MOST_OTHERS, OWN};
use crate::game::{Game, View};
use crate::pits::SERVICE;
use crate::race::{Phase, Race};
use crate::replay::Heard;
use crate::sim::Car;
use crate::track::{mix, smoothstep, Track};
use glam::Vec3;

const FAITHFUL: f32 = 0.85;
const EARSHOT: f32 = 700.0;
const STAND_STEP: f32 = 14.0;
const STAND_NEAR: f32 = 12.0;
const STAND_ROWS: f32 = 20.0;
const HUM: f32 = 0.35;
const LAST_LIGHTS: f32 = 4.0;
const ALL_LIGHTS: f32 = 5.0;
const READY_RPM: f32 = 10_200.0;
const STREET: f32 = 0.5;
const OPEN_AIR: f32 = 0.2;
const TUNNEL: f32 = 1.0;
const LONGEST_FRAME: f32 = 0.25;
const UNDO: f32 = SERVICE - 0.25;
const FASTEN: f32 = 0.85;

#[derive(Default)]
struct Stand {
    points: Vec<Vec3>,
    weight: f32,
}

#[derive(Default)]
struct Before {
    lights: f32,
    phase: Option<Phase>,
    service: Option<f32>,
    finished: usize,
}

#[derive(Default)]
pub struct Stage {
    track: String,
    stands: Vec<Stand>,
    kept: [Option<usize>; MOST_OTHERS],
    before: Before,
    time: f32,
    thrill: f32,
    ready: f32,
    cues: Cues,
}

fn seat(view: View) -> Seat {
    match view {
        View::Chase => Seat::Chase,
        View::Overhead => Seat::Overhead,
        View::Cockpit => Seat::Cockpit,
        View::Trackside => Seat::Trackside,
    }
}

fn stands(track: &Track) -> Vec<Stand> {
    track
        .surroundings
        .stands
        .iter()
        .map(|stand| {
            let count = (stand.length_m / STAND_STEP).ceil().max(1.0) as usize;
            let side = stand.side.index();
            let points = (0..=count).map(|k| {
                let sample = track.at((stand.at_m + stand.length_m * k as f32 / count as f32).rem_euclid(track.length));
                let away = (sample.barrier[side] + stand.gap_m + stand.rows as f32 * 0.3) * if side == 1 { 1.0 } else { -1.0 };
                sample.pos + sample.right * away + Vec3::Y * (stand.rows as f32 * 0.2)
            });
            Stand { points: points.collect(), weight: stand.rows as f32 / STAND_ROWS * STAND_STEP / STAND_NEAR }
        })
        .collect()
}

fn source(car: &Car, name: usize, eye: Vec3) -> Source {
    Source {
        car: Some(name),
        rpm: car.rpm,
        throttle: car.controls.throttle.max(car.clutch),
        gear: car.gear,
        limited: false,
        place: car.position - eye,
        velocity: car.velocity,
        facing: car.forward(),
    }
}

fn is_limited(track: &Track, race: &Race, racer: usize) -> bool {
    let racer = &race.racers[racer];
    let speed = racer.car.velocity.length();
    track.lane.is_some_and(|lane| lane.is_limited(racer.s, racer.d) && racer.service.is_none() && speed > lane.limit * 0.5 && speed < lane.limit + 2.0)
}

impl Stage {
    pub fn watch(&mut self, game: &Game) -> Scene {
        if self.track != game.track.id {
            self.track = game.track.id.clone();
            self.stands = stands(&game.track);
            self.kept = Default::default();
        }
        let dt = (game.time - self.time).clamp(0.0, LONGEST_FRAME);
        self.time = game.time;
        let camera = game.camera();
        let seat = seat(game.view);
        let ear = Ear {
            velocity: if seat == Seat::Trackside { Vec3::ZERO } else { game.car.velocity },
            right: (camera.target - camera.eye).cross(camera.up).normalize_or(Vec3::X),
        };
        let mut scene = Scene { own: State::of(&game.car), seat, ear, walls: walls(game), rain: game.rain(), water: game.water(), ..Default::default() };
        if let Some(race) = &game.race {
            self.pick(race, camera.eye);
            self.ready = if race.lights() >= LAST_LIGHTS { self.ready + dt } else { 0.0 };
            let ready = self.ready;
            for (slot, racer) in scene.sources.iter_mut().zip(self.kept) {
                *slot = racer.map_or(Source::default(), |racer| rival(&game.track, race, racer, camera.eye, ready));
            }
            scene.limited = race.player.is_some_and(|player| is_limited(&game.track, race, player));
        }
        if seat == Seat::Trackside {
            scene.sources[MOST_OTHERS] = Source { limited: scene.limited, ..source(&game.car, OWN, camera.eye) };
        }
        self.notice(game, dt);
        scene.cues = self.cues;
        scene.crowd = self.crowd(camera.eye, ear.right);
        scene
    }

    pub fn replay(&mut self, track: &Track, heard: &Heard, dt: f32) -> Scene {
        if self.track != track.id {
            self.track = track.id.clone();
            self.stands = stands(track);
        }
        self.thrill = mix(self.thrill, heard.thrill, 1.0 - (-dt * 2.0).exp());
        let ear = Ear { velocity: heard.velocity, right: heard.right };
        let walls = Walls { away: [track.half_width * 2.0; 2], hard: if track.street { STREET } else { OPEN_AIR } };
        let mut scene = Scene { seat: Seat::Trackside, ear, walls, rain: heard.air.wet.rain, water: heard.air.wet.water, ..Default::default() };
        let mut near: Vec<&Source> = heard.cars.iter().filter(|car| car.place.length() < EARSHOT).collect();
        near.sort_by(|a, b| a.place.length().total_cmp(&b.place.length()));
        near.truncate(MOST_OTHERS);
        self.kept = std::array::from_fn(|slot| self.kept[slot].filter(|kept| near.iter().any(|car| car.car == Some(*kept))));
        for car in near.iter().filter_map(|car| car.car) {
            if !self.kept.contains(&Some(car)) {
                if let Some(free) = self.kept.iter_mut().find(|slot| slot.is_none()) {
                    *free = Some(car);
                }
            }
        }
        for (slot, kept) in scene.sources.iter_mut().zip(self.kept) {
            *slot = near.iter().find(|car| kept.is_some() && car.car == kept).map_or(Source::default(), |car| **car);
        }
        let lights = heard.air.lights;
        if lights > self.before.lights {
            self.cues.light += 1;
        }
        if lights < self.before.lights && self.before.lights >= ALL_LIGHTS {
            self.cues.go += 1;
        }
        self.before = Before { lights, ..Default::default() };
        scene.cues = self.cues;
        scene.crowd = self.crowd(heard.eye, heard.right);
        scene
    }

    fn pick(&mut self, race: &Race, eye: Vec3) {
        let mut near: [(f32, Option<usize>); MOST_OTHERS] = [(EARSHOT, None); MOST_OTHERS];
        for (k, racer) in race.racers.iter().enumerate().filter(|(k, _)| Some(*k) != race.player) {
            let held = self.kept.contains(&Some(k));
            let distance = racer.car.position.distance(eye) * if held { FAITHFUL } else { 1.0 };
            let Some(at) = near.iter().position(|(other, _)| distance < *other) else { continue };
            near[at..].rotate_right(1);
            near[at] = (distance, Some(k));
        }
        self.kept = near.map(|(_, racer)| racer);
    }

    fn notice(&mut self, game: &Game, dt: f32) {
        let calm = (-dt / 7.0).exp();
        self.thrill *= calm;
        let Some(race) = &game.race else {
            self.before = Before::default();
            return;
        };
        let (lights, phase) = (race.lights(), race.phase());
        if lights > self.before.lights {
            self.cues.light += 1;
        }
        if phase == Phase::Green && self.before.phase == Some(Phase::Grid) && self.before.lights >= ALL_LIGHTS {
            self.cues.go += 1;
            self.thrill = 1.0;
        }
        let waiting = if phase == Phase::Grid { HUM + 0.08 * lights } else { 0.0 };
        self.thrill = self.thrill.max(waiting);
        let finished = race.racers.iter().filter(|racer| racer.finish.is_some()).count();
        if finished > self.before.finished {
            self.thrill = self.thrill.max(if finished < 4 { 1.0 } else { 0.7 });
        }
        let service = race.player.and_then(|player| race.racers[player].service);
        let passed = |mark: f32| matches!((self.before.service, service), (Some(was), Some(now)) if was > mark && now <= mark);
        if passed(UNDO) || passed(FASTEN) {
            self.cues.gun += 1;
        }
        if service.is_some() != self.before.service.is_some() {
            self.cues.jack += 1;
        }
        self.before = Before { lights, phase: Some(phase), service, finished };
    }

    fn crowd(&self, eye: Vec3, right: Vec3) -> Crowd {
        let (mut power, mut side) = (0.0, 0.0);
        for stand in &self.stands {
            for point in &stand.points {
                let away = *point - eye;
                let share = stand.weight * STAND_NEAR * STAND_NEAR / (away.length_squared() + STAND_NEAR * STAND_NEAR);
                power += share;
                side += share * away.normalize_or_zero().dot(right);
            }
        }
        let loud = (power / (1.0 + power)).sqrt();
        Crowd { level: loud * mix(HUM, 1.0, self.thrill), side: side / power.max(1e-6), thrill: within(self.thrill, 1.0) }
    }
}

fn rival(track: &Track, race: &Race, racer: usize, eye: Vec3, ready: f32) -> Source {
    let mut heard = Source { limited: is_limited(track, race, racer), ..source(&race.racers[racer].car, racer, eye) };
    if race.phase() == Phase::Grid {
        let late = racer as f32 * 0.61 % 1.0;
        let ready = smoothstep(late * 0.5, 0.7 + late * 0.5, ready);
        let hunt = (race.clock * (5.0 + late) * 2.0 + late * 9.0).sin();
        heard.rpm = mix(heard.rpm, READY_RPM + 900.0 * late + 350.0 * hunt, ready);
        heard.throttle = 0.45 * ready;
    }
    heard
}

fn walls(game: &Game) -> Walls {
    let track = &game.track;
    let found = track.locate(game.car.position.x, game.car.position.z, Some(game.car.track_index()));
    let sample = track.at(found.s);
    let hard = if track.in_tunnel(found.s, 0.0) { TUNNEL } else if track.street { STREET } else { OPEN_AIR };
    Walls { away: [sample.barrier[0] + found.d, sample.barrier[1] - found.d], hard }
}
