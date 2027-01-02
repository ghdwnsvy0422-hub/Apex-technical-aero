use crate::input::{Action, Keys};
use crate::broadcast;
use crate::assist::{call, guide, help_beside, slowing, trusted, Aids, Call, Cue, FREE, PRESSED};
use crate::cockpit;
use crate::crew::{self, Visit, Works};
use crate::driver::{autopilot, LapTimer, Smoother};
use crate::growth::Growth;
use crate::hud::{Beside, Board, Briefing, PitCall, Row, Sign};
use crate::mesh::{update_particles, Particle};
use crate::profile::{Duel, Outcome};
use crate::phantom::{Phantom, Reference};
use crate::replay::Tape;
use crate::rules::MILD;
use crate::race::{Kind, Phase, Race, Racer, TANK};
use crate::setup::{tested, Setup, Tune};
use crate::testing::lost;
use crate::rival::{Ladder, Rival};
use crate::skids::{Mark, Skids};
use crate::style::Style;
use crate::teams::Season;
use crate::shop::Dress;
use crate::spray::{Spray, Wet, BREEZE};
use crate::weather::{Sky, Weather};
use crate::render::{Glass, Camera, CarView};
use crate::sim::{Car, Controls, TICK};
use crate::track::{mix, Track};
use crate::tyres::{Compound, Law, Tyres};
use glam::{Mat4, Vec2, Vec3};
use std::cell::Cell;
use std::sync::Arc;

const PASSING: f32 = 4.0;
const APPROACH: f32 = 188.0;
const APPROACH_SPEED: f32 = 45.0;
const START_BACK: f32 = 12.0;
const HEAD_LEAN: f32 = 0.06;
const LONGEST_LEAN: f32 = 0.03;
const FORESIGHT: f32 = 600.0;
const CHOOSING: f32 = 15.0;
const BRIEFING: f32 = 30.0;
const FLYING: f32 = 250.0;
const FLYING_SHARE: f32 = 0.9;
const READING: f32 = 9.0;
const SECTOR_SECONDS: f32 = 3.5;
const HURRIED: usize = 480;
const HOLDING: f32 = 0.6;
const STANDING: f32 = 0.8;
const LOST: f32 = 10.0;
const HELPED: (f32, f32) = (0.12, 0.35);
const LONGEST_FRAME: f32 = 0.1;
const CLOSE_UP: f32 = 2.5;
const BATTLE: f32 = 4.0;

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

#[derive(Clone, Copy, PartialEq)]
enum Shot {
    Road(usize),
    Pit(i32),
}

pub struct Game {
    pub track: Track,
    pub car: Car,
    pub timer: LapTimer,
    phantom: Phantom,
    pub tape: Tape,
    fresh: bool,
    pub particles: Vec<Particle>,
    pub autopilot: bool,
    chauffeur: Option<Rival>,
    planned: Option<Arc<Ladder>>,
    carried: bool,
    late: bool,
    pub team: usize,
    pub driver: usize,
    pub tyre: usize,
    pub view: View,
    pub behind: bool,
    pub time: f32,
    pub race: Option<Race>,
    pub level: f32,
    easiest: f32,
    pub setup: Setup,
    fitted: Setup,
    pub aids: Aids,
    strayed: f32,
    after: Option<u32>,
    opening: Option<(u32, u32, bool)>,
    fate: u32,
    redraw: Option<u32>,
    rest: f32,
    counted: bool,
    fastest: Option<f32>,
    ladder: Option<Arc<Ladder>>,
    names: Vec<[(String, [f32; 3]); 2]>,
    others: Vec<Car>,
    before: Car,
    shown: Car,
    post: Cell<Option<(Shot, bool, Vec3)>>,
    safe: f32,
    smoother: Smoother,
    hurry: bool,
    held: f32,
    back: bool,
    leftover: f32,
    heading: Vec3,
    lag: Vec3,
    raised: f32,
    spray: Spray,
    pub skids: Skids,
    pub dress: Dress,
    pub shake: bool,
    pub field: f32,
    pub pillar: f32,
    pub pit_key: &'static str,
    pub go_key: &'static str,
    pub order_keys: [&'static str; 2],
    pub reset_key: &'static str,
    pub brake_key: &'static str,
    pub cue: Cue,
    helped: f32,
    pub free: bool,
    pub strict: bool,
    pub growth: Growth,
    pub opposed: Growth,
    eventful: bool,
    pub formed: bool,
    pub cast: Vec<usize>,
    pub duel: Option<Duel>,
    traded: Option<[usize; 2]>,
    kept: Option<(Option<f32>, Vec<f32>)>,
    ranks: Vec<[f32; 2]>,
    pub sky: Sky,
    pub weather: Weather,
}

fn plan(planned: &mut Option<Arc<Ladder>>, track: &Track, tune: &Tune) -> Arc<Ladder> {
    let ladder = planned.take().filter(|ladder| ladder.tune == *tune).unwrap_or_else(|| Arc::new(Ladder::tuned(track, tune)));
    *planned = Some(ladder.clone());
    ladder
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
            phantom: Phantom::default(),
            tape: Tape::default(),
            fresh: false,
            heading: car.forward(),
            lag: Vec3::ZERO,
            raised: 0.0,
            race: None,
            level: 60.0,
            easiest: 60.0,
            setup: Setup::default(),
            fitted: Setup::default(),
            aids: Aids::default(),
            strayed: 0.0,
            after: None,
            opening: None,
            fate: 0,
            redraw: None,
            rest: 0.0,
            counted: false,
            fastest: None,
            ladder: None,
            names: Vec::new(),
            others: Vec::new(),
            before: car.clone(),
            shown: car.clone(),
            post: Cell::new(None),
            safe: s.rem_euclid(track.length),
            track,
            car,
            particles: Vec::new(),
            autopilot: false,
            chauffeur: None,
            planned: None,
            carried: false,
            late: false,
            team: 0,
            driver: 0,
            tyre: 0,
            view: View::Chase,
            behind: false,
            time: 0.0,
            smoother: Smoother::default(),
            hurry: false,
            held: 0.0,
            back: false,
            leftover: 0.0,
            spray: Spray::default(),
            skids: Skids::default(),
            dress: Dress::default(),
            shake: true,
            field: cockpit::FIELD,
            pillar: 0.5,
            pit_key: "P",
            go_key: "Enter",
            order_keys: ["Q", "E"],
            reset_key: "R",
            brake_key: "S",
            cue: Cue::default(),
            helped: 0.0,
            free: true,
            strict: false,
            growth: Growth::default(),
            opposed: Growth::default(),
            eventful: false,
            formed: false,
            cast: Vec::new(),
            duel: None,
            traded: None,
            kept: None,
            ranks: Vec::new(),
            sky: Sky::Dry,
            weather: Weather::default(),
        }
    }

    pub fn line_up(&mut self, count: usize, level: f32, laps: u32, seed: u32) {
        let mut race = Race::new(&self.track, count, Some(count - 1), level, laps, seed);
        race.develop(&self.track, self.opposed);
        self.traded = None;
        let met = race.nemesis().map(|k| self.seat_from(k, count - 1)).map(|(team, driver)| team * 2 + driver);
        let foe = self.duel.filter(|duel| !duel.is_decided() && !self.formed && duel.foe < 22 && duel.foe != self.team * 2 + self.driver);
        self.traded = met.zip(foe).map(|(met, duel)| [met, duel.foe]);
        let teams = Season::load().map(|season| season.teams).unwrap_or_default();
        let styles: Vec<Style> = (0..count).map(|k| teams.get(self.seat_from(k, count - 1).0).map_or(Style::Even, |team| team.style)).collect();
        race.lean(&self.track, &styles);
        self.fate = self.redraw.take().unwrap_or(seed);
        self.weather = Weather::new(self.sky.over(&self.track.id, self.fate), race.ladder.lap(1.0) * laps as f32, self.fate);
        race.expect(self.weather.clone());
        (self.level, self.easiest) = (level, level);
        self.names = teams.iter().map(name_plates).collect();
        self.ranks = teams.iter().map(|team| std::array::from_fn(|k| team.drivers.get(k).map_or(0.0, |driver| driver.rank as f32))).collect();
        self.enter(race);
    }

    pub fn begin(&mut self, count: usize, level: f32, laps: u32, seed: u32, qualifying: bool) {
        self.line_up(count, level, laps, seed);
        self.opening = Some((laps, seed, qualifying));
        self.eventful = true;
        self.after = qualifying.then_some(laps);
        if qualifying {
            let mut race = Race::qualifying(&self.track, count, Some(count - 1), level, seed);
            race.develop(&self.track, self.opposed);
            let styles = self.race.as_ref().map_or(Vec::new(), |lined| (0..count).map(|k| lined.style(k)).collect());
            race.lean(&self.track, &styles);
            race.expect(self.weather.at_first());
            race.prepare(BRIEFING);
            self.enter(race);
        } else if let Some(mut race) = self.race.take() {
            let behind = self.opposed.gain(&self.track.id) - self.growth.gain(&self.track.id);
            race.place_by_setup(&self.track, lost(&self.track.id, &self.setup, tested(level, false)).unwrap_or(0.0) + behind);
            race.prepare(CHOOSING);
            race.tempt_fate();
            self.enter(race);
        }
    }

    fn go_easy(&mut self) {
        let mild = !self.strict && self.level <= MILD;
        if let Some(race) = self.race.as_mut().filter(|race| race.kind == Kind::Race) {
            race.racers[race.player.unwrap_or(0)].conduct.mild = mild;
        }
    }

    pub fn proceed(&mut self) {
        let Some(race) = &mut self.race else { return };
        if race.kind == Kind::Race {
            race.skip();
            self.hurry = race.is_done();
        } else if race.is_resting() {
            race.skip();
        } else if race.phase() == Phase::Over {
            if let Some(laps) = self.after.take() {
                let mut next = race.grid(&self.track, laps);
                next.expect(self.weather.clone());
                if self.eventful {
                    next.tempt_fate();
                }
                next.prepare(CHOOSING);
                let carried = self.carried;
                self.enter(next);
                self.carried |= carried;
            }
        }
    }

    pub fn outcome(&mut self) -> Option<Outcome> {
        let race = self.race.as_ref().filter(|race| race.kind == Kind::Race && race.phase() == Phase::Over)?;
        if std::mem::replace(&mut self.counted, true) {
            return None;
        }
        let player = race.player?;
        let place = race.order().iter().position(|k| *k == player)? + 1;
        Some(Outcome { circuit: self.track.id.clone(), place, from: race.lined_up(player), of: race.racers.len(), best: race.racers[player].best.filter(|_| !self.carried), laps: race.laps, level: self.easiest, beaten: race.beaten(), pace: race.measured().filter(|_| !self.carried), carried: self.carried, late: self.late, foe: self.foe() })
    }

    pub fn settle(&mut self) -> bool {
        let Some(race) = self.race.as_mut().filter(|race| !self.counted && race.kind == Kind::Race && race.is_done()) else { return false };
        race.conclude(&self.track);
        true
    }

    pub fn abandoned(&self, of: usize) -> Outcome {
        let place = self.race.as_ref().filter(|race| race.kind == Kind::Race).and_then(|race| {
            let player = race.player?;
            race.racers[player].finish?;
            race.order().iter().position(|k| *k == player)
        });
        Outcome { circuit: self.track.id.clone(), place: place.map_or(of, |at| at + 1), from: 0, of, best: self.timer.best.filter(|_| !self.carried), laps: self.race.as_ref().map_or(0, |race| race.laps), level: self.level, beaten: self.race.as_ref().filter(|_| place.is_some()).and_then(Race::beaten), pace: None, carried: self.carried && place.is_some(), late: self.late, foe: self.foe() }
    }

    pub fn given_up(&self) -> Option<Outcome> {
        let race = self.race.as_ref().filter(|race| race.kind == Kind::Race && race.phase() == Phase::Green)?;
        let player = race.player.filter(|player| race.racers[*player].finish.is_none() && race.order().last() == Some(player))?;
        let own = &race.racers[player];
        if self.carried || own.rival.is_some() || own.turns.is_empty() && own.best.is_none() {
            return None;
        }
        let owed = |racer: &Racer| own.stops.saturating_sub(racer.stops) as f32 * race.toll;
        let behind = |racer: &Racer| (racer.distance - own.distance) / race.ladder.length * race.ladder.lap(1.0);
        let stopped_alone = race.racers.iter().enumerate().any(|(k, racer)| k != player && !racer.retired && behind(racer) < owed(racer));
        if stopped_alone || race.measured().is_some_and(|pace| pace >= self.level) {
            return None;
        }
        Some(Outcome { pace: race.measured(), level: self.easiest, ..self.abandoned(race.racers.len()) })
    }

    pub fn fresh_best(&mut self) -> Option<f32> {
        let best = self.timer.best.filter(|_| self.chauffeur.is_none()).filter(|best| self.fastest.is_none_or(|before| *best < before))?;
        self.fastest = Some(best);
        Some(best)
    }

    pub fn recall(&mut self, reference: Reference) {
        if (reference.length - self.track.length).abs() < 1.0 && reference.marks.iter().chain(reference.trail.iter().flatten()).all(|value| value.is_finite()) && reference.marks.windows(2).all(|pair| pair[0] <= pair[1]) && reference.marks.first().is_none_or(|first| *first >= 0.0) {
            if let Some((_, marks)) = &mut self.kept {
                marks.clone_from(&reference.marks);
            }
            self.timer.recall(reference.marks);
            self.phantom.recall(&reference.trail, &reference.wheels, portrait(&self.car, (self.team, self.driver), self.tyre));
        }
    }

    pub fn fresh_reference(&mut self) -> Option<Reference> {
        let fresh = std::mem::take(&mut self.fresh) && !self.autopilot && self.chauffeur.is_none();
        let (trail, wheels) = self.phantom.saved();
        fresh.then(|| Reference { length: self.track.length, marks: self.timer.marks().to_vec(), trail, wheels })
    }

    pub fn is_helping(&self) -> bool {
        self.helped > 0.0 && self.is_steered()
    }

    fn is_steered(&self) -> bool {
        self.race.as_ref().is_none_or(|race| race.phase() != Phase::Grid && race.player.is_some_and(|own| !race.racers[own].pitting && race.racers[own].finish.is_none()))
    }

    fn allowed(&self, s: f32) -> f32 {
        self.race.as_ref().and_then(|race| race.allowed(s)).unwrap_or(f32::MAX)
    }

    fn guided(&self) -> Option<&Ladder> {
        self.ladder.as_deref().filter(|_| self.is_steered() && self.aids.line && !self.autopilot && !self.back && !self.is_driven())
    }

    fn called(&self) -> Call {
        let Some(ladder) = self.guided() else { return Call::default() };
        let place = self.track.locate(self.car.position.x, self.car.position.z, Some(self.car.track_index()));
        let speed = self.car.velocity.length().max(1.0);
        let held = |s: f32| self.race.as_ref().filter(|race| race.phase() == Phase::Green).and_then(|race| race.held_up_after(&self.track, (s - place.s) / speed)).unwrap_or(f32::MAX);
        call(&self.car, ladder, &self.track, place.s, &self.aids, |s| self.allowed(s).min(held(s)))
    }

    pub fn slowing(&self) -> f32 {
        let Some(ladder) = self.guided() else { return 0.0 };
        let place = self.track.locate(self.car.position.x, self.car.position.z, Some(self.car.track_index()));
        slowing(&self.car, ladder, &self.track, place.s, trusted(&self.car, ladder, &self.aids), |s| self.allowed(s))
    }

    pub fn guide(&self) -> Vec<Mark> {
        let Some(ladder) = self.ladder.as_ref().filter(|_| self.aids.line) else { return Vec::new() };
        let place = self.track.locate(self.shown.position.x, self.shown.position.z, Some(self.shown.track_index()));
        guide(&self.track, ladder, place.s, self.shown.velocity.length(), trusted(&self.car, ladder, &self.aids), |s| self.allowed(s))
    }

    pub fn foretell(&mut self, omen: u32) {
        self.redraw = Some(omen);
    }

    pub fn restart(&mut self) {
        if let (Some(race), Some((laps, seed, qualifying))) = (&self.race, self.opening) {
            let count = race.racers.len();
            let over = race.kind == Kind::Race && (race.is_done() || race.phase() == Phase::Over);
            self.redraw = Some(self.fate).filter(|_| self.formed || !over);
            return self.begin(count, self.level, laps, seed.wrapping_add(1), qualifying);
        }
        if let Some(race) = &self.race {
            let mut again = race.again(&self.track, self.level);
            again.expect(self.weather.clone());
            self.enter(again);
        }
    }

    pub fn venture(&mut self, sky: Sky, seconds: f32, seed: u32) {
        self.weather = Weather::new(sky.over(&self.track.id, seed), seconds, seed);
        let water = self.weather.water(0.0);
        let right = Compound::nth(self.tyre).suited_to(water);
        self.tyre = right.index();
        let tune = self.car.tune;
        let law = Arc::new(Law::practice(&plan(&mut self.planned, &self.track, &tune)));
        self.alter(|car| {
            car.water = water;
            car.tyres = Tyres::new(right, law.clone());
        });
    }

    pub fn endure(&mut self, weather: Weather) {
        self.weather = weather;
        self.car.water = self.water();
        if let Some(race) = &mut self.race {
            race.expect(self.weather.clone());
            let player = race.player.unwrap_or(0);
            race.dress_for_the_weather(player);
            self.car = race.racers[player].car.clone();
        }
    }

    fn moment(&self) -> f32 {
        self.race.as_ref().map_or(self.time, |race| race.green().max(0.0))
    }

    fn sky_above(&self) -> &Weather {
        self.race.as_ref().map_or(&self.weather, |race| &race.weather)
    }

    pub fn water(&self) -> f32 {
        self.sky_above().water(self.moment())
    }

    pub fn rain(&self) -> f32 {
        self.sky_above().rain(self.moment())
    }

    fn sign(&self) -> Option<Sign> {
        let (sky, now) = (self.sky_above(), self.moment());
        let (rain, water) = (sky.rain(now), sky.water(now));
        let turn = if rain > 0.05 { sky.stops(now) } else { sky.starts(now) };
        (!sky.is_dry()).then(|| Sign { rain, water, turn: turn.filter(|seconds| *seconds < FORESIGHT) })
    }

    pub fn is_fair(&self) -> bool {
        self.sky_above().is_dry()
    }

    pub fn wet(&self) -> Wet {
        Wet { water: self.water(), rain: self.rain(), motion: if self.view == View::Trackside { Vec3::ZERO } else { self.shown.velocity } }
    }

    pub fn is_hurrying(&self) -> bool {
        self.hurry && self.race.as_ref().is_some_and(|race| race.phase() != Phase::Over)
    }

    pub fn is_carried(&self) -> bool {
        self.carried
    }

    pub fn set_level(&mut self, level: f32) {
        self.level = level;
        self.easiest = self.easiest.min(level);
        if let Some(race) = &mut self.race {
            race.set_difficulty(level);
        }
        self.go_easy();
    }

    pub fn set_setup(&mut self, setup: Setup) {
        (self.setup, self.fitted) = (setup, setup);
        self.car.fit(self.tuned(&setup));
        self.shown.tune = self.car.tune;
        if let Some(race) = &mut self.race {
            race.tune(race.player.unwrap_or(0), self.car.tune);
        }
        if self.chauffeur.is_some() {
            self.chauffeur = Some(Rival::steady(Arc::new(plan(&mut self.planned, &self.track, &self.car.tune).pace(self.level))));
        }
    }

    pub fn tuned(&self, setup: &Setup) -> Tune {
        self.growth.on(setup.tune())
    }

    pub fn fly(&mut self, setup: Setup) {
        self.set_setup(setup);
        let tune = self.tuned(&setup);
        let ladder = plan(&mut self.planned, &self.track, &tune);
        let s = self.track.length - FLYING;
        let mut car = self.car.placed(&self.track, s, self.track.at(s).line);
        car.roll(ladder.fastest(s) * FLYING_SHARE);
        (car.charge, car.boost, car.damage) = (1.0, TANK * tune.surge, Default::default());
        (car.tyres.used, car.tyres.heat) = ([0.0; 4], Tyres::default().heat);
        (self.car, self.safe) = (car, s);
        self.timer = LapTimer::new(s);
        self.chauffeur = self.aids.auto.then(|| Rival::steady(Arc::new(ladder.pace(self.level))));
        self.phantom.finish(false);
        self.skids = Skids::default();
        self.stand();
    }

    pub fn plan_setup(&mut self, setup: Setup) {
        self.setup = setup;
    }

    pub fn raced_setup(&self) -> Setup {
        self.fitted
    }

    pub fn set_aids(&mut self, aids: Aids) {
        self.aids = aids;
        (self.car.aided, self.car.manual) = (aids.grip, !aids.gears);
        self.study();
        if let Some(race) = &mut self.race {
            let racer = &mut race.racers[race.player.unwrap_or(0)];
            (racer.car.aided, racer.car.manual) = (aids.grip, !aids.gears && racer.finish.is_none());
        }
        self.hand_over();
    }

    fn study(&mut self) {
        let aids = &self.aids;
        if (aids.brake || aids.steer || aids.line || aids.keys) && self.ladder.as_ref().is_none_or(|ladder| ladder.tune != self.car.tune) {
            self.ladder = Some(plan(&mut self.planned, &self.track, &self.car.tune));
        }
    }

    fn study_again(&mut self) {
        if self.ladder.is_some() {
            self.study();
        }
    }

    fn hand_over(&mut self) {
        let auto = self.aids.auto;
        if auto != self.chauffeur.is_some() {
            let tune = self.tuned(&self.fitted);
            self.chauffeur = auto.then(|| Rival::steady(Arc::new(plan(&mut self.planned, &self.track, &tune).pace(self.level))));
            self.smoother = Smoother::default();
            self.back = false;
            (self.timer.valid, self.fresh) = (false, false);
            if auto {
                self.kept = Some((self.timer.best, self.timer.marks().to_vec()));
            } else if let Some((best, marks)) = self.kept.take() {
                self.timer.best = best;
                self.timer.recall(marks);
            }
        }
        self.late |= auto && !self.carried && self.race.as_ref().is_some_and(|race| race.kind == Kind::Race && race.phase() == Phase::Green);
        self.carried |= auto;
        if let Some(race) = &mut self.race {
            race.drive_itself(auto, |tune| plan(&mut self.planned, &self.track, tune));
            if auto {
                race.racers[race.player.unwrap_or(0)].car.manual = false;
            }
            race.lead_to_the_pits((self.aids.pits || self.aids.steer) && !auto, self.aids.steer && self.aids.brake && !auto);
        }
        self.car.manual &= !auto;
    }

    fn learn(&mut self) {
        let strayed = std::mem::take(&mut self.strayed);
        let steady = self.race.as_ref().is_none_or(|race| race.neutral().is_none() && !race.is_guided());
        let Some(ladder) = &self.ladder else { return };
        if self.aids.brake && self.timer.lap > 1 && steady && !self.autopilot && !self.is_driven() && self.water() == 0.0 {
            let own = ladder.lap(ladder.grip(self.aids.trust as f32));
            self.aids.learn(strayed, self.timer.clean, own);
        }
    }

    pub fn is_driven(&self) -> bool {
        self.chauffeur.is_some()
    }

    pub fn shift(&mut self, by: i32) {
        match &mut self.race {
            Some(race) if race.is_guided() => {}
            Some(race) if race.takes_orders() => race.push(by),
            Some(race) => race.racers[race.player.unwrap_or(0)].car.shift(by),
            None => self.car.shift(by),
        }
    }

    pub fn call_pit(&mut self) -> Option<Compound> {
        let race = self.race.as_mut()?;
        if race.is_resting() {
            let optional = !self.strict;
            if let Some((laps, seed, _)) = self.opening.filter(|_| optional) {
                let count = race.racers.len();
                self.redraw = Some(self.fate);
                self.begin(count, self.level, laps, seed, false);
                self.opening = Some((laps, seed, true));
            }
            return None;
        }
        if race.phase() == Phase::Grid {
            let player = race.player?;
            let choice = race.choice();
            let at = choice.iter().position(|compound| *compound == race.racers[player].car.tyres.compound).map_or(0, |at| at + 1);
            let compound = choice[at % choice.len()];
            self.tyre = compound.index();
            race.fit(player, compound);
            self.car = race.racers[player].car.clone();
            self.stand();
            return Some(compound);
        }
        if race.kind == Kind::Qualifying {
            return None;
        }
        let player = race.player?;
        let first = race.advised(player);
        let turn = std::iter::once(first).chain(race.choice().iter().copied().filter(|compound| *compound != first));
        let next = match race.racers[player].call {
            None => Some(first),
            Some(now) => turn.skip_while(|compound| *compound != now).nth(1),
        };
        let trusted = race.racers[player].call.is_none();
        race.call(next);
        if trusted {
            race.trust();
        }
        next
    }

    fn compound(&self) -> usize {
        if self.race.is_some() { self.car.tyres.compound.index() } else { self.tyre }
    }

    fn enter(&mut self, mut race: Race) {
        let player = race.player.unwrap_or(0);
        if race.kind == Kind::Race {
            race.fit(player, Compound::nth(self.tyre));
        }
        race.dress_for_the_weather(player);
        self.rest = 0.0;
        self.hurry = false;
        self.counted = false;
        self.fastest = None;
        self.fitted = self.setup;
        race.tune(player, self.tuned(&self.fitted));
        race.racers[player].car.aided = self.aids.grip;
        race.racers[player].car.manual = !self.aids.gears;
        for k in 0..race.racers.len() {
            let (team, driver) = self.seat_from(k, player);
            race.racers[k].stall = team * 2 + driver;
        }
        if self.formed {
            let strength: Vec<f32> = (0..race.racers.len()).map(|k| self.seat_from(k, player)).map(|(team, driver)| -self.ranks.get(team).map_or(0.0, |ranks| ranks[driver])).collect();
            race.rank_by(&strength);
        }
        let racer = &race.racers[race.player.unwrap_or(0)];
        self.car = racer.car.clone();
        self.safe = racer.s;
        let marks = self.timer.marks().to_vec();
        self.timer = LapTimer::new(racer.s);
        self.timer.recall(marks);
        self.kept = self.kept.take().map(|(_, marks)| (None, marks));
        self.phantom.finish(false);
        self.skids = Skids::default();
        self.smoother = Smoother::default();
        self.others = race.racers.iter().map(|r| r.car.clone()).collect();
        self.tape = Tape::default();
        self.race = Some(race);
        (self.carried, self.late) = (false, false);
        self.go_easy();
        self.study_again();
        self.hand_over();
        self.stand();
    }

    pub fn seats(&self) -> (Vec<usize>, usize) {
        let Some(race) = &self.race else { return (Vec::new(), 0) };
        let order = race.order().into_iter().map(|k| self.seat(k)).map(|(team, driver)| team * 2 + driver).collect();
        (order, race.classified(self.track.length))
    }

    pub fn seat(&self, racer: usize) -> (usize, usize) {
        self.seat_from(racer, self.race.as_ref().and_then(|race| race.player).unwrap_or(0))
    }

    fn seat_from(&self, racer: usize, player: usize) -> (usize, usize) {
        if self.formed {
            let place = (player + 22 - racer) % 22;
            let own = self.team * 2 + self.driver;
            if let Some(seat) = place.checked_sub(1).and_then(|k| self.cast.iter().filter(|seat| **seat != own).nth(k)) {
                return (seat / 2, seat % 2);
            }
            return ((self.team + place / 2 * 4) % 11, (self.driver + place) % 2);
        }
        let mine = self.team * 2 + self.driver;
        let ahead = (racer + 22 - player) % 22;
        let seat = (mine + ahead * 5) % 22;
        let seat = match self.traded {
            Some([met, foe]) if seat == met => foe,
            Some([met, foe]) if seat == foe => met,
            _ => seat,
        };
        (seat / 2, seat % 2)
    }

    pub fn foe(&self) -> Option<usize> {
        self.race.as_ref().filter(|_| !self.formed).and_then(Race::nemesis).map(|k| self.seat(k)).map(|(team, driver)| team * 2 + driver)
    }

    pub fn code(&self, racer: usize) -> String {
        let (team, driver) = self.seat(racer);
        self.names.get(team).map_or(String::new(), |seats| seats[driver].0.clone())
    }

    fn briefing(&self, race: &Race) -> Option<Briefing> {
        let (first, middle) = race.hopes();
        race.is_resting().then(|| Briefing { first, middle, own: self.timer.goal(), optional: !self.strict })
    }

    pub fn board(&self) -> Option<Board> {
        let race = self.race.as_ref()?;
        let order = race.order();
        let first = &race.racers[order[0]];
        let rows = order
            .iter()
            .map(|&k| {
                let racer = &race.racers[k];
                let (team, driver) = self.seat(k);
                let (code, colour) = self.names.get(team).map_or((String::new(), [1.0; 3]), |seats| seats[driver].clone());
                let gap = match (racer.finish, first.finish) {
                    (Some(time), Some(best)) => time + racer.conduct.penalty - best - first.conduct.penalty,
                    _ => race.gap(order[0], k),
                };
                let pitting = self.track.lane.is_some_and(|lane| lane.encloses(racer.s, racer.d));
                Row { nemesis: race.kind == Kind::Race && race.nemesis() == Some(k), code, team, colour, gap, lapped: if racer.finish.is_some() { racer.lapped } else { 0 }, compound: Some(racer.car.tyres.compound).filter(|_| Some(k) == race.player || race.phase() != Phase::Grid), time: racer.finish.map(|time| time + racer.conduct.penalty), penalty: racer.conduct.penalty, pitting, place: Vec2::new(racer.car.position.x, racer.car.position.z), player: Some(k) == race.player, finished: racer.finish.is_some(), out: racer.retired }
            })
            .collect::<Vec<_>>();
        let mut held = 0.0f32;
        let rows = rows
            .into_iter()
            .map(|mut row| {
                held = held.max(row.gap);
                row.gap = held;
                row
            })
            .collect();
        let pit = race.player.map(|k| &race.racers[k]).zip(self.track.lane).map_or(PitCall::default(), |(racer, lane)| {
            let inside = lane.encloses(racer.s, racer.d);
            PitCall {
                call: racer.call.or(racer.plan.first().map(|(_, compound)| *compound).filter(|_| racer.pitting && !racer.served)),
                away: (racer.call.is_some() || racer.pitting || inside).then(|| lane.stall(racer.stall).0 - lane.along(racer.s)).filter(|away| *away > -6.0 && *away < 1500.0),
                service: racer.service,
                beside: race.beside(&lane),
                inside,
                limited: lane.is_limited(racer.s, racer.d),
            }
        });
        let lap = ((first.distance / self.track.length).max(0.0) as u32 + 1).min(race.laps);
        let duel = race.duel().map(|(rival, ahead, gaps)| {
            let (team, driver) = self.seat(rival);
            Beside { code: self.names.get(team).map_or(String::new(), |seats| seats[driver].0.clone()), ahead, gaps }
        });
        Some(Board { rows, qualifying: race.kind == Kind::Qualifying, waiting: race.waiting(), briefing: self.briefing(race), handover: race.handover(), driven: self.is_driven(), order: race.takes_orders().then(|| race.order_given()), stop: race.next_stop().filter(|_| !pit.inside && race.player.is_some_and(|k| race.racers[k].finish.is_none())), speed: None, sector: race.player.and_then(|k| race.sector(k)).filter(|sector| sector.since < SECTOR_SECONDS), verdict: race.player.and_then(|k| race.racers[k].conduct.last).map(|(verdict, _)| verdict), pit, lap, laps: race.laps, lights: race.lights(), grid: race.kind == Kind::Race && race.phase() == Phase::Grid, over: race.phase() == Phase::Over, done: race.kind == Kind::Race && race.is_done(), free: self.free, flag: race.flag(&self.track), allowed: race.player.and_then(|k| race.allowed(race.racers[k].s)), level: self.level, pit_key: self.pit_key, go_key: self.go_key, order_keys: self.order_keys, sign: self.sign(), duel })
    }

    pub fn name_keys(&mut self, keys: &Keys, pad: bool) {
        let name = |action: Action, button: &'static str| if pad { button } else { keys.name(action) };
        self.order_keys = [name(Action::GearDown, "LB"), name(Action::GearUp, "RB")];
        (self.pit_key, self.reset_key, self.brake_key) = (name(Action::Pit, "X"), name(Action::Reset, "BACK"), name(Action::Brake, "왼쪽 트리거"));
        self.go_key = if pad { "A" } else { "Enter" };
    }

    pub fn name_touches(&mut self) {
        (self.pit_key, self.reset_key, self.brake_key, self.go_key) = ("피트", "복귀", "제동", "화면 터치");
    }

    pub fn reset(&mut self) {
        if let Some(race) = &mut self.race {
            race.recover(&self.track);
            self.car = race.racers[race.player.unwrap_or(0)].car.clone();
        } else {
            let tyres = self.car.tyres.swapped(self.car.tyres.compound);
            self.car = Car::on_grid(&self.track, self.safe, self.track.at(self.safe).line * 0.5);
            self.car.tyres = tyres;
        }
        self.car.fit(self.tuned(&self.fitted));
        let over = self.race.as_ref().is_some_and(|race| race.racers[race.player.unwrap_or(0)].finish.is_some());
        (self.car.aided, self.car.manual) = (self.aids.grip, !self.aids.gears && !self.aids.auto && !over);
        if let Some(race) = &mut self.race {
            race.racers[race.player.unwrap_or(0)].car = self.car.clone();
        }
        self.timer.valid = false;
        self.stand();
    }

    fn stand(&mut self) {
        self.before = self.car.clone();
        self.shown = self.car.clone();
        self.heading = self.car.forward();
        self.lag = Vec3::ZERO;
        self.raised = 0.0;
        self.particles.clear();
    }

    pub fn advance(&mut self, wanted: Controls, dt: f32) {
        let dt = dt.min(LONGEST_FRAME);
        self.time += dt;
        if self.after.is_some() && self.race.as_ref().is_some_and(|race| race.phase() == Phase::Over) {
            self.rest += dt;
            if self.rest > READING {
                self.proceed();
            }
        }
        if self.hurry && self.race.is_some() {
            for _ in 0..HURRIED {
                let Some(race) = self.race.as_mut().filter(|race| race.phase() != Phase::Over) else { break };
                race.step(&self.track, Controls::default());
                self.film();
            }
            if let Some(race) = &self.race {
                self.car = race.racers[race.player.unwrap_or(0)].car.clone();
            }
        }
        self.study_again();
        self.cue.follow(self.called(), wanted.brake > PRESSED, dt);
        self.leftover += dt;
        let mut before = None;
        while self.leftover >= TICK {
            self.leftover -= TICK;
            self.helped -= TICK;
            if self.car.needs_rescue() {
                self.reset();
                self.strayed += LOST;
            }
            before = Some(self.car.clone());
            let controls = if self.autopilot {
                autopilot(&self.car, &self.track)
            } else if let Some(chauffeur) = &mut self.chauffeur {
                if self.race.is_some() { Controls::default() } else { chauffeur.alone(&self.car, &self.track) }
            } else {
                let wanted = self.smoother.advance(wanted, TICK);
                let guided = self.race.as_ref().is_some_and(Race::is_guided);
                self.choose_direction(&wanted);
                let halted = !self.back && wanted.throttle < PRESSED && self.track.lane.as_ref().zip(self.race.as_ref()).is_some_and(|(lane, race)| race.is_rolling_back_into_its_box(lane));
                match &self.ladder {
                    _ if guided => wanted,
                    _ if halted => Controls { throttle: 0.0, brake: 1.0, ..wanted },
                    _ if self.back => Controls { throttle: wanted.brake, brake: wanted.throttle, back: true, ..wanted },
                    Some(ladder) => {
                        let free = self.race.as_ref().map_or(FREE, |race| race.free(&self.track));
                        let given = help_beside(&self.car, &self.track, ladder, &self.aids, wanted, self.race.as_ref().and_then(|race| [race.allowed(self.safe), race.held_up(&self.track)].into_iter().flatten().min_by(f32::total_cmp)), free);
                        self.helped = if given.brake > wanted.brake + HELPED.0 { HELPED.1 } else { self.helped };
                        given
                    }
                    None => wanted,
                }
            };
            let home = self.race.as_ref().and_then(|race| race.racers[race.player?].finish).is_some();
            if let Some(race) = &mut self.race {
                if self.leftover < TICK {
                    self.others.clear();
                    self.others.extend(race.racers.iter().map(|r| r.car.clone()));
                }
                race.step(&self.track, controls);
                for (k, racer) in race.racers.iter().enumerate() {
                    let right = racer.car.rotation * Vec3::X;
                    if Some(k) != race.player {
                        self.skids.record(k + 1, &racer.car.wheels, right, racer.car.velocity);
                    }
                }
                self.car = race.racers[race.player.unwrap_or(0)].car.clone();
                self.film();
            } else {
                self.car.controls = controls;
                self.car.water = self.weather.water(self.time);
                self.car.step(&self.track);
            }
            let located = self.track.locate(self.car.position.x, self.car.position.z, Some(self.car.track_index()));
            self.safe = located.s;
            if !home && self.race.as_ref().is_none_or(|race| race.phase() != Phase::Grid) {
                let (lap, goal) = (self.timer.lap, self.timer.goal());
                self.timer.advance(located.s, self.track.length, TICK);
                if self.timer.lap != lap {
                    self.learn();
                    let better = self.timer.goal() != goal;
                    self.phantom.finish(better && self.chauffeur.is_none());
                    self.fresh |= better;
                    if self.race.is_none() {
                        self.car.boost = TANK * self.car.tune.surge;
                    }
                }
                if self.timer.lap > 0 && self.phantom.due(self.timer.current) {
                    self.phantom.note(portrait(&self.car, (self.team, self.driver), self.tyre));
                }
                if self.track.is_outside(&located) {
                    self.strayed += TICK;
                    self.timer.valid = false;
                }
            }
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
        let (water, eye) = (self.water(), self.camera().eye);
        let own = self.race.is_none().then_some(&self.car);
        self.spray.mist(self.race.iter().flat_map(|race| race.racers.iter().map(|racer| &racer.car)).chain(own), eye, water, &mut self.particles, dt);
        update_particles(&mut self.particles, BREEZE, dt);
        let speed = self.car.velocity.length();
        let drawn = 0.35 * crate::track::smoothstep(5.0, 12.0, speed);
        let along = self.car.forward().lerp(self.car.velocity / speed.max(1.0), drawn).normalize();
        self.heading = self.heading.lerp(along, 1.0 - (-dt * 7.5).exp()).normalize();
        let halted = self.race.as_ref().and_then(|race| race.racers[race.player?].service).is_some();
        self.raised += (halted as u8 as f32 - self.raised) * (1.0 - (-dt * if halted { 5.0 } else { 2.5 }).exp());
        self.lag = self.lag.lerp(self.car.acceleration * 0.011, 1.0 - (-dt * 5.0).exp());
    }

    fn film(&mut self) {
        let Some(race) = self.race.as_ref().filter(|race| self.tape.is_due(race)) else { return };
        let mut tape = std::mem::take(&mut self.tape);
        tape.note(race, &self.track, |k| {
            let racer = &race.racers[k];
            portrait(&racer.car, self.seat(k), racer.car.tyres.compound.index())
        });
        self.tape = tape;
    }

    fn choose_direction(&mut self, wanted: &Controls) {
        let racing = self.race.as_ref().is_none_or(|race| race.phase() != Phase::Grid && race.racers[race.player.unwrap_or(0)].service.is_none());
        let asked = racing && wanted.brake > 0.5 && wanted.throttle < 0.05;
        self.held = if asked && self.car.velocity.length() < STANDING { self.held + TICK } else { 0.0 };
        self.back = racing && wanted.throttle < 0.05 && wanted.brake > 0.05 && (self.back || self.held > HOLDING);
    }

    pub fn alter(&mut self, change: impl Fn(&mut Car)) {
        [&mut self.car, &mut self.before, &mut self.shown].into_iter().for_each(change);
    }

    pub fn car_view(&self) -> CarView {
        let mut view = portrait(&self.shown, (self.team, self.driver), self.compound());
        if let Some(racer) = self.race.as_ref().and_then(|race| Some(&race.racers[race.player?])) {
            crew::handle(&mut view, &racer.into());
        }
        view
    }

    pub fn approach_the_pits(&mut self) {
        let Some(lane) = self.track.lane else { return };
        self.put(lane.at(-APPROACH), 0.0, APPROACH_SPEED);
    }

    pub fn put(&mut self, s: f32, d: f32, speed: f32) {
        let Some(race) = &mut self.race else { return };
        let racer = &mut race.racers[race.player.unwrap_or(0)];
        racer.put(&self.track, s, d);
        racer.car.roll(speed);
        self.car = racer.car.clone();
        self.before = self.car.clone();
        self.shown = self.car.clone();
    }

    pub fn wheel(&self, k: usize) -> Mat4 {
        self.shown.wheel_transform(k)
    }

    pub fn works(&self, eye: Vec3) -> Works {
        let mut works = Works::default();
        let (Some(race), Some(lane)) = (&self.race, &self.track.lane) else { return works };
        let place = |racer: &Racer| self.track.at(lane.at(lane.stall(racer.stall).0)).pos.distance(eye);
        let mut busy: Vec<(usize, f32)> = race.racers.iter().enumerate().filter(|(_, racer)| crew::is_wanted(&Visit::from(*racer), lane)).map(|(k, racer)| (k, place(racer))).filter(|(_, away)| *away < crew::SEEN).collect();
        busy.sort_by(|a, b| race.racers[b.0].service.is_some().cmp(&race.racers[a.0].service.is_some()).then(a.1.total_cmp(&b.1)));
        for (k, _) in busy.into_iter().take(crew::MOST) {
            crew::gang(&mut works, &self.track, lane, &(&race.racers[k]).into(), self.seat(k).0, eye);
        }
        works
    }

    pub fn views(&self) -> Vec<CarView> {
        let mut cars = vec![self.car_view()];
        if self.race.as_ref().is_none_or(|race| race.kind == Kind::Qualifying && race.phase() == Phase::Green) {
            let away = |ghost: &CarView| ghost.body.w_axis.distance(cars[0].body.w_axis) > PASSING;
            let ghost = self.phantom.at(self.timer.current).filter(|ghost| self.timer.lap > 0 && away(ghost));
            cars.extend(ghost);
        }
        let Some(race) = &self.race else { return cars };
        let share = self.leftover / TICK;
        for (k, (racer, before)) in race.racers.iter().zip(&self.others).enumerate() {
            if Some(k) != race.player && !(racer.retired && race.neutral().is_none()) {
                let mut view = portrait(&before.towards(&racer.car, share), self.seat(k), racer.car.tyres.compound.index());
                crew::handle(&mut view, &racer.into());
                cars.push(view);
            }
        }
        cars
    }

    pub fn looks_behind(&self) -> bool {
        self.behind && self.view != View::Trackside
    }

    pub fn camera(&self) -> Camera {
        let body = self.shown.body_transform();
        let origin = body.transform_point3(Vec3::ZERO);
        let speed = self.shown.velocity.length();
        let harsh = if self.shake { (speed / 85.0).powi(2) } else { 0.0 };
        let attached = |eye: Vec3, look: Vec3, fov: f32| Camera {
            eye: body.transform_point3(eye),
            target: body.transform_point3(look),
            up: self.shown.up(),
            fov: fov.to_radians(),
        };
        let wide = self.field / cockpit::FIELD;
        if self.looks_behind() {
            return attached(Vec3::new(0.0, 1.45, 1.6), Vec3::new(0.0, 0.55, 12.0), 58.0 * wide);
        }
        match self.view {
            View::Chase => {
                let flat = Vec3::new(self.heading.x, self.heading.y * 0.6, self.heading.z).normalize();
                let shake = Vec3::new((self.time * 71.0).sin(), (self.time * 93.0).sin(), 0.0) * harsh * 0.006;
                let aside = flat.cross(Vec3::Y) * -self.track.lane.map_or(0.0, |lane| lane.sign());
                Camera {
                    eye: origin - flat * (5.35 + speed * 0.006 + self.raised * 0.5) + aside * self.raised * 2.4 + Vec3::Y * (1.62 + self.raised * 0.95) - self.lag + shake,
                    target: origin + flat * (4.0 - self.raised * 3.6) + Vec3::Y * (0.28 + 0.34 * (speed / 45.0).min(1.0)),
                    up: Vec3::Y,
                    fov: ((50.0 + speed * 0.13) * wide).to_radians(),
                }
            }
            View::Overhead => {
                let buzz = Vec3::new((self.time * 97.0).sin(), (self.time * 121.0).sin(), 0.0) * harsh * 0.0022;
                let mut camera = attached(Vec3::new(0.0, 1.04, -0.02), Vec3::new(0.0, 0.50, -4.0), 58.0 * wide);
                camera.eye += buzz;
                camera
            }
            View::Cockpit => {
                let buzz = Vec3::new((self.time * 83.0).sin(), (self.time * 107.0).sin(), 0.0) * harsh * 0.0008;
                let mut camera = attached(cockpit::EYE, cockpit::LOOK, self.field);
                camera.eye += buzz - (self.lag * HEAD_LEAN).clamp_length_max(LONGEST_LEAN);
                camera
            }
            View::Trackside => {
                let located = self.track.locate(self.shown.position.x, self.shown.position.z, Some(self.shown.track_index()));
                let stall = self.race.as_ref().and_then(|race| race.player.map(|k| race.racers[k].stall));
                let lane = self.track.lane.filter(|lane| lane.encloses(located.s, located.d)).zip(stall);
                let shot = match lane {
                    Some((lane, stall)) => Shot::Pit(broadcast::pit_shot(&lane, lane.along(located.s), stall)),
                    None => Shot::Road(broadcast::segment(&self.track, located.s)),
                };
                let settled = self.track.screens.get().is_some();
                let eye = match (self.post.get(), shot, lane) {
                    (Some((known, before, eye)), ..) if known == shot && before == settled => eye,
                    (_, Shot::Pit(shot), Some((lane, stall))) => broadcast::pit_post(&self.track, &lane, shot, stall),
                    _ => broadcast::post(&self.track, broadcast::segment(&self.track, located.s)),
                };
                self.post.set(Some((shot, settled, eye)));
                let target = origin + Vec3::Y * 0.5;
                let distance = eye.distance(target);
                Camera { eye, target, up: Vec3::Y, fov: (2.0 * (self.framing() / distance).atan()).clamp(0.06, 0.95) }
            }
        }
    }

    fn framing(&self) -> f32 {
        let Some(race) = &self.race else { return CLOSE_UP };
        let here = self.shown.position;
        let nearest = race.racers.iter().enumerate().filter(|(k, racer)| Some(*k) != race.player && !racer.retired).map(|(_, racer)| racer.car.position.distance(here)).fold(f32::MAX, f32::min);
        mix(BATTLE, CLOSE_UP, ((nearest - 12.0) / 24.0).clamp(0.0, 1.0))
    }

    pub fn glass(&self) -> Glass {
        match self.view {
            _ if self.looks_behind() => Glass { flare: 0.7, drops: 0.7, ..Default::default() },
            View::Chase => Glass { flare: 0.7, drops: 0.7, ..Default::default() },
            View::Overhead => Glass { flare: 1.0, drops: 1.0, ..Default::default() },
            View::Cockpit => Glass { flare: 0.3, drops: 1.0, visor: true, pillar: self.pillar, ..Default::default() },
            View::Trackside => {
                let camera = self.camera();
                Glass { flare: 1.0, distance: camera.eye.distance(camera.target), blur: 4.5, drops: 0.6, ..Default::default() }
            }
        }
    }

    pub fn orbit(&self, yaw: f32, pitch: f32, distance: f32, focus: Vec3, fov: f32) -> Camera {
        orbit(self.shown(), yaw, pitch, distance, focus, fov)
    }

    pub fn shown(&self) -> Mat4 {
        self.shown.body_transform()
    }
}

fn name_plates(team: &crate::teams::Team) -> [(String, [f32; 3]); 2] {
    let digits = u32::from_str_radix(team.paint.base.trim_start_matches('#'), 16).unwrap_or(0xffffff);
    let part = |shift: u32| ((digits >> shift & 255) as f32 / 255.0).powf(2.2);
    let colour = [part(16), part(8), part(0)];
    std::array::from_fn(|k| (team.drivers.get(k).map_or(String::new(), |d| d.code.clone()), colour))
}

pub(crate) fn portrait(car: &Car, seat: (usize, usize), tyre: usize) -> CarView {
    CarView {
        ghost: false,
        body: car.body_transform() * Mat4::from_translation(Vec3::Y * car.tune.stance),
        wheels: std::array::from_fn(|k| car.wheel_transform(k)),
        spin: car.wheels.iter().map(|w| w.spin.abs()).fold(0.0, f32::max),
        heat: car.wheels[0].brake_heat(),
        braking: if car.controls.brake > 0.05 { 1.0 } else { 0.0 },
        team: seat.0,
        driver: seat.1,
        compound: tyre as f32,
        turn: cockpit::turn(car.wheels[0].steer),
        lights: cockpit::lights(car.rpm),
        soil: car.soil,
        wing: mix(car.tune.flaps(), 1.0, car.wing),
        broken: car.damage.wing as f32 * if car.damage.corner < 0.0 { -1.0 } else { 1.0 },
        lean: car.lean(),
        speed: car.velocity.length(),
        squash: std::array::from_fn(|k| car.wheels[k].squash()),
        shear: std::array::from_fn(|k| car.wheels[k].shear()),
        worn: car.tyres.wear(),
        left: false,
    }
}

pub fn orbit(body: Mat4, yaw: f32, pitch: f32, distance: f32, focus: Vec3, fov: f32) -> Camera {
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

pub fn standing(car: &Car, seat: (usize, usize), tyre: usize) -> CarView {
    CarView { heat: 0.0, braking: 0.0, lights: 0.0, ..portrait(car, seat, tyre) }
}

pub fn parade(game: &Game, count: usize) -> Vec<CarView> {
    if game.race.is_some() || count < 2 {
        return game.views();
    }
    let mut cars = vec![game.car_view()];
    for k in 1..count {
        let s = game.track.length - START_BACK - k as f32 * 8.0;
        let d = game.track.grid_offset() * if k % 2 == 1 { 1.0 } else { -1.0 };
        let car = Car::on_grid(&game.track, s, d);
        cars.push(standing(&car, ((game.team + k / 2 + k % 2) % 11, k % 2), k % 5 % 3));
    }
    cars
}
