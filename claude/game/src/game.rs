use crate::cockpit;
use crate::driver::{autopilot, LapTimer, Smoother};
use crate::mesh::{update_particles, Particle};
use crate::skids::Skids;
use crate::spray::Spray;
use crate::render::{Glass, Camera, CarView};
use crate::sim::{Car, Controls, TICK};
use crate::track::Track;
use glam::{Mat4, Quat, Vec3};

const START_BACK: f32 = 12.0;
const HEAD_LEAN: f32 = 0.06;
const LONGEST_LEAN: f32 = 0.03;
const LONGEST_FRAME: f32 = 0.1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    Chase,
    Overhead,
    Cockpit,
    Trackside,
}

impl View {
    pub fn named(name: &str) -> View {
        match name {
            "tcam" => View::Overhead,
            "cockpit" => View::Cockpit,
            "tv" => View::Trackside,
            _ => View::Chase,
        }
    }

    pub fn next(self) -> View {
        match self {
            View::Chase => View::Overhead,
            View::Overhead => View::Cockpit,
            View::Cockpit => View::Trackside,
            View::Trackside => View::Chase,
        }
    }
}

pub struct Game {
    pub track: Track,
    pub car: Car,
    pub timer: LapTimer,
    pub particles: Vec<Particle>,
    pub autopilot: bool,
    pub team: usize,
    pub driver: usize,
    pub tyre: usize,
    pub view: View,
    pub time: f32,
    before: Car,
    shown: Car,
    safe: f32,
    smoother: Smoother,
    leftover: f32,
    heading: Vec3,
    lag: Vec3,
    spray: Spray,
    pub skids: Skids,
}

impl Game {
    pub fn new(start: Option<f32>) -> Game {
        Game::on(Track::aurora(), start)
    }

    pub fn on(track: Track, start: Option<f32>) -> Game {
        let s = start.unwrap_or(track.length - START_BACK);
        let car = Car::on_grid(&track, s, if start.is_some() { 0.0 } else { -track.grid_offset() });
        Game {
            timer: LapTimer::new(s.rem_euclid(track.length)),
            heading: car.forward(),
            lag: Vec3::ZERO,
            before: car.clone(),
            shown: car.clone(),
            safe: s.rem_euclid(track.length),
            track,
            car,
            particles: Vec::new(),
            autopilot: false,
            team: 0,
            driver: 0,
            tyre: 0,
            view: View::Chase,
            time: 0.0,
            smoother: Smoother::default(),
            leftover: 0.0,
            spray: Spray::default(),
            skids: Skids::default(),
        }
    }

    pub fn reset(&mut self) {
        self.car = Car::on_grid(&self.track, self.safe, self.track.at(self.safe).line * 0.5);
        self.before = self.car.clone();
        self.shown = self.car.clone();
        self.heading = self.car.forward();
        self.lag = Vec3::ZERO;
        self.timer.valid = false;
        self.particles.clear();
    }

    pub fn advance(&mut self, wanted: Controls, dt: f32) {
        let dt = dt.min(LONGEST_FRAME);
        self.time += dt;
        self.leftover += dt;
        let mut before = None;
        while self.leftover >= TICK {
            self.leftover -= TICK;
            if self.car.needs_rescue() {
                self.reset();
            }
            before = Some(self.car.clone());
            self.car.controls = if self.autopilot {
                autopilot(&self.car, &self.track)
            } else {
                self.smoother.advance(wanted, TICK)
            };
            self.car.step(&self.track);
            let located = self.track.locate(self.car.position.x, self.car.position.z, Some(self.car.track_index()));
            self.safe = located.s;
            self.timer.advance(located.s, self.track.length, TICK);
            let right = self.car.rotation * Vec3::X;
            self.skids.record(0, &self.car.wheels, right, self.car.velocity);
        }
        if self.car.needs_rescue() {
            self.reset();
            before = None;
        }
        if let Some(before) = before {
            self.before = before;
        }
        self.shown = self.before.towards(&self.car, self.leftover / TICK);
        self.spray.emit(&self.car, self.safe, &mut self.particles, dt);
        update_particles(&mut self.particles, Vec3::new(1.4, 0.0, 0.6), dt);
        let speed = self.car.velocity.length();
        let along = if speed > 6.0 {
            (self.car.forward() * 0.65 + self.car.velocity / speed * 0.35).normalize()
        } else {
            self.car.forward()
        };
        self.heading = self.heading.lerp(along, 1.0 - (-dt * 7.5).exp()).normalize();
        self.lag = self.lag.lerp(self.car.acceleration * 0.011, 1.0 - (-dt * 5.0).exp());
    }

    pub fn car_view(&self) -> CarView {
        let wheels = std::array::from_fn(|k| self.shown.wheel_transform(k));
        let spin = self.shown.wheels.iter().map(|w| w.spin.abs()).fold(0.0, f32::max);
        CarView {
            body: self.shown.body_transform(),
            wheels,
            spin,
            heat: self.shown.wheels[0].brake_heat(),
            braking: if self.shown.controls.brake > 0.05 { 1.0 } else { 0.0 },
            team: self.team,
            driver: self.driver,
            compound: self.tyre as f32,
            turn: cockpit::turn(self.shown.wheels[0].steer),
            lights: cockpit::lights(self.shown.rpm),
        }
    }

    pub fn camera(&self) -> Camera {
        let body = self.shown.body_transform();
        let origin = body.transform_point3(Vec3::ZERO);
        let speed = self.shown.velocity.length();
        let attached = |eye: Vec3, look: Vec3, fov: f32| Camera {
            eye: body.transform_point3(eye),
            target: body.transform_point3(look),
            up: self.shown.up(),
            fov: fov.to_radians(),
        };
        match self.view {
            View::Chase => {
                let flat = Vec3::new(self.heading.x, self.heading.y * 0.6, self.heading.z).normalize();
                let shake = Vec3::new((self.time * 71.0).sin(), (self.time * 93.0).sin(), 0.0) * (speed / 85.0).powi(2) * 0.006;
                Camera {
                    eye: origin - flat * (5.35 + speed * 0.006) + Vec3::Y * 1.62 - self.lag + shake,
                    target: origin + flat * 4.0 + Vec3::Y * 0.62,
                    up: Vec3::Y,
                    fov: (50.0 + speed * 0.13).to_radians(),
                }
            }
            View::Overhead => {
                let buzz = Vec3::new((self.time * 97.0).sin(), (self.time * 121.0).sin(), 0.0) * (speed / 85.0).powi(2) * 0.0022;
                let mut camera = attached(Vec3::new(0.0, 1.04, -0.02), Vec3::new(0.0, 0.50, -4.0), 58.0);
                camera.eye += buzz;
                camera
            }
            View::Cockpit => {
                let buzz = Vec3::new((self.time * 83.0).sin(), (self.time * 107.0).sin(), 0.0) * (speed / 85.0).powi(2) * 0.0008;
                let mut camera = attached(cockpit::EYE, cockpit::LOOK, cockpit::FIELD);
                camera.eye += buzz - (self.lag * HEAD_LEAN).clamp_length_max(LONGEST_LEAN);
                camera
            }
            View::Trackside => {
                let located = self.track.locate(self.shown.position.x, self.shown.position.z, Some(self.shown.track_index()));
                let post = ((located.s + 40.0) / 170.0).floor() * 170.0 + 60.0;
                let sample = self.track.at(post);
                let side = if sample.curvature > 0.0 { 0 } else { 1 };
                let sign = if side == 0 { -1.0 } else { 1.0 };
                let d = sign * (sample.barrier[side] - 1.4).min(12.0);
                let (height, _) = self.track.profile(&sample, d);
                let place = sample.pos + sample.right * d;
                let eye = Vec3::new(place.x, height + 1.9, place.z);
                let target = origin + Vec3::Y * 0.5;
                let distance = eye.distance(target);
                Camera { eye, target, up: Vec3::Y, fov: (2.0 * (4.2 / distance).atan()).clamp(0.09, 0.95) }
            }
        }
    }

    pub fn glass(&self) -> Glass {
        match self.view {
            View::Chase => Glass { flare: 0.7, ..Default::default() },
            View::Overhead => Glass { flare: 1.0, ..Default::default() },
            View::Cockpit => Glass { flare: 0.3, ..Default::default() },
            View::Trackside => {
                let camera = self.camera();
                Glass { flare: 1.0, distance: camera.eye.distance(camera.target), blur: 7.0 }
            }
        }
    }

    pub fn orbit(&self, yaw: f32, pitch: f32, distance: f32, focus: Vec3, fov: f32) -> Camera {
        let body = self.shown.body_transform();
        let (sy, cy) = yaw.to_radians().sin_cos();
        let (sp, cp) = pitch.to_radians().sin_cos();
        let offset = Vec3::new(sy * cp, sp, cy * cp) * distance;
        Camera {
            eye: body.transform_point3(focus + offset),
            target: body.transform_point3(focus),
            up: Vec3::Y,
            fov: fov.to_radians(),
        }
    }
}

pub fn parade(game: &Game, count: usize) -> Vec<CarView> {
    let mut cars = vec![game.car_view()];
    for k in 1..count {
        let s = game.track.length - START_BACK - k as f32 * 8.0;
        let d = game.track.grid_offset() * if k % 2 == 1 { 1.0 } else { -1.0 };
        let car = Car::on_grid(&game.track, s, d);
        let turned = |m: Mat4| m * Mat4::from_quat(Quat::IDENTITY);
        cars.push(CarView {
            body: car.body_transform(),
            wheels: std::array::from_fn(|i| turned(car.wheel_transform(i))),
            spin: 0.0,
            heat: 0.0,
            braking: 0.0,
            team: (game.team + k / 2 + k % 2) % 11,
            driver: k % 2,
            compound: (k % 5 % 3) as f32,
            turn: 0.0,
            lights: 0.0,
        });
    }
    cars
}
