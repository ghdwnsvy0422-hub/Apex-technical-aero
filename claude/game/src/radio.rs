use crate::game::Game;
use crate::race::{Kind, Phase, Racer};

const SHOWN: f32 = 6.0;
const SPACING: f32 = 4.0;
const WORN: f32 = 0.25;
const EMPTY: f32 = 0.12;
const CLOSE: f32 = 1.0;
const APART: f32 = 2.0;
const HURRY: f32 = 25.0;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Call {
    Damaged,
    WornTyres,
    FlatBattery,
    LastLap,
    Attack,
    Defend,
    Gained,
    Lost,
    Fastest,
    Flag,
}

const CALLS: usize = Call::Flag as usize + 1;

#[derive(Clone, PartialEq, Debug)]
pub struct Message {
    pub text: String,
    pub age: f32,
}

#[derive(Default)]
pub struct Radio {
    waiting: Vec<(Call, String)>,
    current: Option<Message>,
    quiet: f32,
    armed: [bool; CALLS],
    place: Option<usize>,
    best: Option<f32>,
    settled: f32,
}

fn gap(ahead: &Racer, behind: &Racer) -> f32 {
    (ahead.distance - behind.distance) / behind.car.velocity.length().max(HURRY)
}

impl Radio {
    pub fn message(&self) -> Option<&Message> {
        self.current.as_ref()
    }

    fn call(&mut self, call: Call, now: bool, text: impl FnOnce() -> String) {
        let armed = std::mem::replace(&mut self.armed[call as usize], !now);
        if now && armed {
            self.waiting.retain(|(known, _)| *known != call);
            self.waiting.push((call, text()));
            self.waiting.sort_by_key(|(call, _)| *call);
        }
    }

    pub fn listen(&mut self, game: &Game, dt: f32) -> bool {
        self.quiet -= dt;
        if let Some(message) = &mut self.current {
            message.age += dt;
        }
        self.current.take_if(|message| message.age > SHOWN);
        let race = game.race.as_ref().filter(|race| race.kind == Kind::Race && race.phase() == Phase::Green);
        let Some((race, player)) = race.and_then(|race| Some((race, race.player?))).filter(|(race, player)| race.racers[*player].finish.is_none()) else {
            let done = game.race.as_ref().filter(|race| race.kind == Kind::Race && race.is_done());
            let place = done.and_then(|race| race.order().iter().position(|k| Some(*k) == race.player));
            let news = place.filter(|_| self.place.is_some()).map(|at| Message { text: format!("THAT IS THE FLAG   P{}   WELL DONE", at + 1), age: 0.0 });
            let rung = news.is_some();
            *self = Radio { current: news.or(self.current.take()), armed: [true; CALLS], ..Default::default() };
            return rung;
        };
        let own = &race.racers[player];
        let order = race.order();
        let place = order.iter().position(|k| *k == player).unwrap_or(0);
        let name = |at: usize| game.code(order[at]);
        let lap = own.lap(game.track.length);
        let working = own.service.is_none() && !own.pitting;

        let damage = own.car.damage;
        self.call(Call::Damaged, damage.is_serious(), || "CAR IS DAMAGED   BOX FOR REPAIRS".into());
        let left = race.laps.saturating_sub(lap);
        self.call(Call::WornTyres, own.car.tyres.life() < WORN && left > 0, || "TYRES ARE GONE   BOX WHEN YOU CAN".into());
        self.call(Call::FlatBattery, own.car.charge < EMPTY, || "BATTERY IS EMPTY   LIFT EARLY TO CHARGE".into());
        self.call(Call::LastLap, lap == race.laps && race.laps > 1, || "LAST LAP   EVERYTHING YOU HAVE".into());
        let ahead = place.checked_sub(1).map(|at| (at, gap(&race.racers[order[at]], own)));
        let behind = Some(place + 1).filter(|at| *at < order.len()).map(|at| (at, gap(own, &race.racers[order[at]])));
        if lap > 1 && working {
            for (call, near) in [(Call::Attack, ahead), (Call::Defend, behind)] {
                match near {
                    Some((at, seconds)) if seconds < CLOSE => self.call(call, true, || match call {
                        Call::Attack => format!("{} IS {seconds:.1} AHEAD   USE THE BOOST", name(at)),
                        _ => format!("{} IS {seconds:.1} BEHIND   COVER THE INSIDE", name(at)),
                    }),
                    Some((_, seconds)) if seconds < APART => {}
                    _ => self.call(call, false, String::new),
                }
            }
        }
        self.settled = if self.place == Some(place) { 0.0 } else { self.settled + dt };
        if self.place.is_none() {
            self.place = Some(place);
        } else if self.settled > 2.0 {
            let better = self.place.is_some_and(|old| place < old);
            let call = if better { Call::Gained } else { Call::Lost };
            self.armed[call as usize] = true;
            if lap > 1 {
                self.call(call, true, || if better { format!("GOOD MOVE   P{}", place + 1) } else { format!("WE ARE P{}   GET IT BACK", place + 1) });
            }
            self.place = Some(place);
        }
        if own.best != self.best {
            let fastest = own.best.is_some_and(|best| race.racers.iter().enumerate().all(|(k, racer)| k == player || racer.best.is_none_or(|other| other > best)));
            self.armed[Call::Fastest as usize] = true;
            self.call(Call::Fastest, fastest && self.best.is_some(), || "FASTEST LAP OF THE RACE".into());
            self.best = own.best;
        }
        if self.current.is_some() || self.quiet > 0.0 || self.waiting.is_empty() {
            return false;
        }
        let (_, text) = self.waiting.remove(0);
        self.current = Some(Message { text, age: 0.0 });
        self.quiet = SHOWN + SPACING;
        true
    }
}
