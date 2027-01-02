use crate::game::Game;
use crate::race::Phase;
use crate::radio::Radio;
use crate::sim::Controls;
use crate::host::time::{Duration, Instant};

pub const PACES: [usize; 4] = [1, 2, 4, 8];
const SEEKING: usize = 90;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Speed {
    pub pace: usize,
    pub seeking: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
struct Scene {
    slowed: bool,
    inside: bool,
    last: bool,
    done: bool,
}

#[derive(Default)]
pub struct Haste {
    chosen: usize,
    seeking: Option<Scene>,
}

fn scene(game: &Game) -> Scene {
    let Some((race, own)) = game.race.as_ref().and_then(|race| Some((race, &race.racers[race.player?]))) else { return Scene::default() };
    Scene {
        slowed: race.flag(&game.track).is_some(),
        inside: game.track.lane.is_some_and(|lane| lane.holds(own.s, own.d)),
        last: own.lap(game.track.length) >= race.laps,
        done: race.is_done() || race.phase() == Phase::Over,
    }
}

fn is_running(game: &Game) -> bool {
    game.is_driven() && game.race.as_ref().is_some_and(|race| race.phase() == Phase::Green && !race.is_done())
}

impl Haste {
    pub fn turn(&mut self, by: i32) {
        self.seeking = None;
        self.chosen = (self.chosen as i32 + by).clamp(0, PACES.len() as i32 - 1) as usize;
    }

    pub fn seek(&mut self, game: &Game) -> bool {
        self.seeking = if self.seeking.is_none() && is_running(game) { Some(scene(game)) } else { None };
        self.seeking.is_some()
    }

    pub fn rest(&mut self) {
        self.seeking = None;
    }

    pub fn is_seeking(&self) -> bool {
        self.seeking.is_some()
    }

    pub fn shown(&self, game: &Game) -> Option<Speed> {
        is_running(game).then(|| Speed { pace: PACES[self.chosen], seeking: self.is_seeking() })
    }

    pub fn run(&mut self, game: &mut Game, radio: &mut Radio, wanted: Controls, dt: f32, budget: Duration) -> bool {
        let started = Instant::now();
        let mut rung = false;
        let mut done = 0;
        while done == 0 || started.elapsed() < budget {
            let steps = match self.shown(game) {
                Some(Speed { seeking: true, .. }) => SEEKING,
                Some(Speed { pace, .. }) => pace,
                None => 1,
            };
            if done >= steps {
                break;
            }
            game.advance(wanted, dt);
            let called = radio.listen(game, dt);
            rung |= called;
            done += 1;
            if self.seeking.is_some_and(|before| called || before != scene(game)) {
                self.seeking = None;
                break;
            }
        }
        radio.linger((done - 1) as f32 * dt);
        rung
    }
}
