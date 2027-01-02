use crate::assist::Aids;
use crate::championship::Championship;
use crate::course::BUNDLED;
use crate::pits::STALLS;
use crate::game::Game;
use crate::growth::POWERS;
use crate::hud::clock;
use crate::rating::{artificial, Rating};
use crate::report::{report, Measured, Report};
use crate::race::SPREAD;
use crate::radio::Verdict;
use crate::rival::{Course, HARDEST};
use crate::setup::{changes, step, tested, Lost, Setup, Step};
use crate::testing::{chosen, Bench, Day};
use crate::shop::Wallet;
use crate::store::Store;
use crate::style::Style;
use crate::teams::Season;
use crate::tyres::Compound;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const FILE: &str = "profile.json";
const REMEMBERED: usize = 6;
const RARE: f32 = 0.08;
const SHOWING_UP: u32 = 60;
const PER_RIVAL: u32 = 12;
const WINNING: u32 = 36;
const NEMESIS: u32 = 30;
const REACHED: u32 = 24;
const CROWD: f32 = 0.6;
const EDGE: f32 = 3.0;
const EASIER: (f32, f32) = (2.0, 6.0);
const HARDER: (f32, f32) = (1.0, 3.0);
const TAKEN: f32 = 0.4;
const CHASED: (f32, f32) = (0.5, 12.0);
const RUN: u32 = 2;
const OLDER: usize = 5;
const UNKNOWN: f32 = 4.0;
const NARROW: [&str; 1] = ["monaco"];
const CLOSE: [&str; 5] = ["shanghai", "mexico", "madrid", "austin", "silverstone"];

pub fn goal(circuit: &str, from: usize, of: usize) -> usize {
    let better = match circuit {
        _ if is_narrow(circuit) => from / 8,
        _ if CLOSE.contains(&circuit) => (from / 7).max(1),
        _ => (from / 4).max(1),
    };
    from.saturating_sub(better).min(of.saturating_sub(1)).max(1)
}

pub fn passing(circuit: &str) -> Option<&'static str> {
    match circuit {
        _ if is_narrow(circuit) => Some("추월이 거의 없어 목표가 가장 낮음"),
        _ if CLOSE.contains(&circuit) => Some("추월이 적어 목표가 낮음"),
        _ => None,
    }
}

fn is_narrow(circuit: &str) -> bool {
    NARROW.contains(&circuit)
}

impl Outcome {
    pub fn has_reached(&self) -> Option<bool> {
        (self.from > 0 && self.of > 1).then(|| self.place <= goal(&self.circuit, self.from, self.of))
    }
}

pub fn followed(level: f32, outcome: &Outcome) -> f32 {
    if outcome.carried || outcome.of < 2 || outcome.place > 1 && outcome.has_reached() == Some(true) {
        return level;
    }
    let share = (outcome.place - 1) as f32 / (outcome.of - 1) as f32;
    let Some(pace) = outcome.pace else { return if share > CROWD { (level - UNKNOWN).round().max(0.0) } else { level } };
    let away = pace + SPREAD * (outcome.of - 1) as f32 * 0.5 - EDGE - level;
    let next = match outcome.place {
        1 if away > 0.0 => level + (away * TAKEN).clamp(HARDER.0, HARDER.1),
        _ if share > CROWD && is_narrow(&outcome.circuit) && away >= 0.0 => return level,
        _ if share > CROWD => level - (-away * TAKEN).clamp(EASIER.0, EASIER.1),
        _ => return level,
    };
    next.round().clamp(0.0, HARDEST)
}

const EASY: f32 = 15.0;

pub fn chased(level: f32, outcome: &Outcome, run: u32) -> f32 {
    let next = followed(level, outcome);
    match outcome.pace {
        Some(pace) if run >= RUN && next > level => {
            let away = pace + SPREAD * (outcome.of - 1) as f32 * 0.5 - EDGE - level;
            next.max((level + (away * CHASED.0).min(CHASED.1)).round()).min(HARDEST)
        }
        _ => next,
    }
}

const DUEL: u32 = 150;
pub const DECIDING: u32 = 3;
const USUAL_LAPS: f32 = 5.0;
const LONGEST: f32 = 4.0;
const ALIKE: f32 = 0.5;
const FELT: i32 = 2;
const AS_WET: f32 = 0.06;

#[derive(Clone, Copy, PartialEq, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub races: u32,
    pub place: Option<usize>,
    pub lap: Option<f32>,
    pub last: Option<Past>,
    pub older: [Option<Past>; OLDER],
}

impl Record {
    pub fn races(&self) -> Vec<Past> {
        self.last.into_iter().chain(self.older.into_iter().flatten()).collect()
    }
}

#[derive(Clone, Copy, PartialEq, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Past {
    pub setup: Setup,
    pub lap: f32,
    pub level: f32,
    pub carried: bool,
    pub laps: u32,
    pub cars: usize,
    #[serde(default)]
    pub water: f32,
    pub measured: Option<Measured>,
    pub tyre: Option<usize>,
    pub aids: Option<Aids>,
    pub growth: [u32; POWERS],
    pub place: usize,
    pub strayed: bool,
}

impl Past {
    pub fn of(game: &Game) -> Option<Past> {
        let race = game.race.as_ref()?;
        let own = &race.racers[race.player?];
        let driven = own.turns.iter().map(|turn| turn.time).min_by(f32::total_cmp);
        Some(Past { strayed: own.best.is_none(), setup: game.raced_setup(), lap: own.best.or(driven)?, level: game.level, carried: game.is_carried(), laps: race.laps, cars: race.racers.len(), water: race.mean_water(), measured: own.trace.fastest(), tyre: own.quickest_on().map(|compound| compound.index()), aids: Some(game.aids).filter(|_| !game.is_carried()), growth: game.growth.powers(), place: race.order().iter().position(|k| Some(*k) == race.player).map_or(0, |at| at + 1) })
    }

    pub fn is_like(&self, other: &Past) -> bool {
        self.unlike(other).is_none()
    }

    pub fn unlike(&self, other: &Past) -> Option<&'static str> {
        [
            (self.carried != other.carried, "운전한 사람이"),
            (self.strayed != other.strayed, "트랙 이탈 여부가"),
            (self.carried && (self.level - other.level).abs() >= ALIKE, "상대 실력이"),
            (self.laps != other.laps, "바퀴 수가"),
            (self.cars != other.cars, "차 대수가"),
            ((self.water - other.water).abs() >= AS_WET, "날씨가"),
            (self.growth != other.growth, "차 개발 단계가"),
        ]
        .into_iter()
        .find_map(|(changed, what)| changed.then_some(what))
    }

    pub fn helped(&self, before: &Past) -> Option<&'static str> {
        let (own, old) = self.aids.zip(before.aids)?;
        match own.trust as i32 - old.trust as i32 {
            _ if !own.is_like(&old) => Some("운전 보조가 달랐습니다."),
            more if own.brake && more >= FELT => Some("제동 보조도 더 늦게 밟았습니다."),
            more if own.brake && more <= -FELT => Some("제동 보조는 더 일찍 밟았습니다."),
            _ => None,
        }
    }
}

#[derive(Clone, PartialEq, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub rating: Rating,
    pub races: u32,
    pub wins: u32,
    pub podiums: u32,
    pub circuits: BTreeMap<String, Record>,
    pub recent: Vec<String>,
    pub wallet: Wallet,
    pub lessons: BTreeSet<usize>,
    pub staked: Option<Stake>,
    pub drawn: Option<String>,
    pub championship: Option<Championship>,
    pub greeted: bool,
    pub duel: Option<Duel>,
    pub duels: u32,
    pub run: u32,
    pub low: u32,
    #[serde(skip)]
    pub prize: u32,
    #[serde(skip)]
    pub unread: bool,
    #[serde(skip)]
    pub damaged: bool,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Duel {
    pub foe: usize,
    pub won: u32,
    pub lost: u32,
}

impl Duel {
    pub fn is_decided(&self) -> bool {
        self.won.max(self.lost) >= DECIDING
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Stake {
    pub circuit: String,
    pub level: f32,
    pub of: usize,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Outcome {
    pub circuit: String,
    pub place: usize,
    pub from: usize,
    pub of: usize,
    pub best: Option<f32>,
    pub level: f32,
    pub laps: u32,
    pub beaten: Option<bool>,
    pub pace: Option<f32>,
    pub carried: bool,
    pub late: bool,
    pub foe: Option<usize>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    pub team: usize,
    pub code: String,
    pub colour: [f32; 3],
    pub time: String,
    pub player: bool,
    pub nemesis: bool,
    pub best: Option<f32>,
    pub quickest: bool,
    pub stops: u32,
    pub tyres: Vec<Compound>,
    pub penalty: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Summary {
    pub circuit: String,
    pub report: Report,
    pub rows: Vec<Line>,
    pub ahead: Option<String>,
    pub style: Style,
    pub gained: Option<f32>,
    pub credits: u32,
    pub grown: u32,
    pub moved: Option<[f32; 2]>,
    pub eased: bool,
    pub trusted: Option<[u32; 2]>,
    pub stopped: Option<Verdict>,
    pub beaten: Option<bool>,
    pub duel: Option<Duel>,
    pub record: bool,
    pub carried: bool,
    pub step: Option<Step>,
    pub told: f32,
    pub now: Option<Past>,
    pub past: Option<Past>,
    pub ago: usize,
    pub hoped: f32,
    pub sides: [f32; 3],
    pub aided: bool,
    pub level: f32,
    pub day: Day,
    pub alike: bool,
    pub testing: bool,
}

impl Summary {
    pub fn of(game: &Game, gained: Option<f32>, credits: u32, record: bool, past: Option<Past>) -> Option<Summary> {
        let race = game.race.as_ref()?;
        let board = game.board()?;
        let report = report(race)?;
        let order = race.order();
        let ahead = report.against.and_then(|k| order.iter().position(|at| *at == k)).map(|at| board.rows[at].code.clone());
        let style = report.against.map_or(Style::Even, |k| race.style(k));
        let shown = |(k, row): (usize, &crate::hud::Row)| Line {
            team: row.team,
            code: row.code.clone(),
            colour: row.colour,
            time: match row.time.filter(|_| k == 0) {
                Some(time) => clock(time),
                None if row.out => "리타이어".into(),
                None if row.lapped > 0 => format!("+{}바퀴", row.lapped),
                None => format!("+{:.3}", row.gap),
            },
            player: row.player,
            nemesis: row.nemesis,
            best: race.racers[order[k]].best,
            quickest: race.racers[order[k]].best.is_some_and(|best| race.racers.iter().filter_map(|racer| racer.best).all(|other| best <= other)),
            stops: race.racers[order[k]].stops,
            tyres: race.racers[order[k]].used.clone(),
            penalty: race.racers[order[k]].conduct.penalty,
        };
        let now = Past::of(game);
        let level = tested(game.level, game.is_carried());
        let day = Day { level, laps: race.laps, water: race.mean_water(), growth: game.growth.powers() };
        let alike = past.zip(now).is_some_and(|(past, now)| now.is_like(&past));
        let course = Course::new(&game.track);
        let lap = |setup: &Setup| course.forecast(&game.tuned(setup), level).lap;
        let told = lap(&game.raced_setup());
        let hoped = past.map_or(0.0, |past| told - lap(&past.setup));
        Some(Summary { circuit: game.track.id.clone(), report, rows: board.rows.iter().enumerate().map(shown).collect(), ahead, style, gained, credits, grown: 0, moved: None, eased: false, trusted: None, stopped: None, beaten: race.beaten(), duel: None, record, carried: game.is_carried(), step: step(&course, &game.raced_setup(), level), told, now, past, ago: 1, hoped, sides: [hoped, 0.0, 0.0], aided: game.aids.brake, level: game.level, day, alike, testing: false })
    }

    pub fn wishes(&self) -> Vec<Setup> {
        let Some(now) = &self.now else { return Vec::new() };
        let others = changes(&now.setup).into_iter().map(|change| change.on(now.setup));
        std::iter::once(now.setup).chain(self.past.map(|past| past.setup)).chain(others).collect()
    }

    pub fn lost(&self) -> Option<Lost> {
        let (own, other) = self.report.own.zip(self.report.other)?;
        Lost::between(own.bends - other.bends, own.straights - other.straights)
    }

    pub fn learn(&mut self, bench: &Bench) {
        let Some(now) = self.now else { return };
        let of = |setup: &Setup| bench.told(&self.circuit, setup, &self.day);
        self.testing = self.wishes().iter().any(|setup| !bench.has_tried(&self.circuit, setup, &self.day));
        if self.testing && bench.is_idle() {
            bench.want(&self.circuit, &self.wishes(), &self.day);
        }
        let Some(told) = of(&now.setup).filter(|_| !self.testing) else { return };
        (self.told, self.step) = (told.lap, chosen(bench.steps(&self.circuit, &now.setup, &self.day), self.lost()));
        if let Some(before) = self.past.and_then(|past| of(&past.setup)) {
            self.hoped = told.lap - before.lap;
            self.sides = [told.bends - before.bends, told.straights - before.straights, told.tyres - before.tyres];
        }
    }
}

impl Profile {
    pub fn is_new(&self) -> bool {
        let Profile { races, circuits, lessons, championship, greeted, unread, damaged, .. } = self;
        *races == 0 && circuits.is_empty() && lessons.is_empty() && championship.is_none() && !greeted && !unread && !damaged
    }

    pub fn load(store: &Store) -> Profile {
        match store.mended(FILE) {
            Ok((known, damaged)) => {
                let mut known = Profile { damaged, ..known.unwrap_or_default() };
                for past in known.circuits.values_mut().flat_map(|record| record.last.iter_mut().chain(record.older.iter_mut().flatten())) {
                    past.setup = past.setup.sane();
                }
                for record in known.circuits.values_mut() {
                    record.lap = record.lap.filter(|lap| *lap > 0.0);
                }
                let teams = Season::load().map_or(0, |season| season.teams.len());
                if known.championship.as_ref().is_some_and(|season| teams > 0 && !season.is_sound(teams)) {
                    eprintln!("시즌 기록이 손상되어 따로 두고 새로 시작합니다");
                    store.copy_aside(FILE);
                    (known.championship, known.damaged) = (None, true);
                }
                known
            }
            Err(error) => {
                eprintln!("기록을 읽을 수 없어 새로 시작합니다: {error}");
                let unread = crate::host::fs::exists(store.folder().join(FILE)).unwrap_or(false);
                Profile { unread, damaged: !unread, ..Default::default() }
            }
        }
    }

    pub fn save(&self, store: &Store) -> Result<(), String> {
        if self.unread {
            return Err("기록 파일을 읽지 못해 덮어쓰지 않습니다".into());
        }
        store.save(FILE, self)
    }

    pub fn lap(&mut self, circuit: &str, time: f32) -> bool {
        let record = self.circuits.entry(circuit.into()).or_default();
        let better = record.lap.is_none_or(|best| time < best);
        record.lap = Some(record.lap.map_or(time, |best| best.min(time)));
        better
    }

    pub fn remember(&mut self, circuit: &str, now: Past) -> Option<Past> {
        let record = self.circuits.entry(circuit.into()).or_default();
        let before = record.races();
        record.older = std::array::from_fn(|k| before.get(k).copied());
        record.last = Some(now);
        before.iter().find(|past| now.is_like(past)).or(before.first()).copied()
    }

    pub fn notebook(&self) -> BTreeMap<String, Vec<Past>> {
        self.circuits.iter().map(|(id, record)| (id.clone(), record.races())).filter(|(_, races)| !races.is_empty()).collect()
    }

    pub fn level(&self) -> f32 {
        let easiest = artificial(0.0);
        ((self.rating.value - easiest) / (artificial(HARDEST) - easiest) * HARDEST).clamp(0.0, HARDEST)
    }

    pub fn taught(&mut self, level: f32) -> bool {
        let fresh = self.rating.races == 0;
        if fresh {
            self.rating.value = artificial(level);
            self.rating.peak = self.rating.value;
        }
        fresh
    }

    pub fn draw(&mut self, chance: f32) -> String {
        let weight = |id: &str| if self.recent.iter().any(|known| known == id) { RARE } else { 1.0 };
        let mut left = chance.clamp(0.0, 1.0) * BUNDLED.iter().map(|(id, _)| weight(id)).sum::<f32>();
        let found = BUNDLED.iter().find(|(id, _)| {
            left -= weight(id);
            left < 0.0
        });
        let circuit = found.unwrap_or(&BUNDLED[BUNDLED.len() - 1]).0.to_string();
        self.recent.push(circuit.clone());
        self.recent.drain(..self.recent.len().saturating_sub(REMEMBERED));
        circuit
    }

    pub fn matched(&mut self, chance: f32) -> String {
        if let Some(drawn) = self.drawn.as_ref().filter(|drawn| BUNDLED.iter().any(|(id, _)| id == drawn)) {
            return drawn.clone();
        }
        let circuit = self.draw(chance);
        self.drawn = Some(circuit.clone());
        circuit
    }

    pub fn stake(&mut self, circuit: &str, level: f32, of: usize) {
        self.staked = Some(Stake { circuit: circuit.into(), level, of });
    }

    pub fn settle(&mut self) -> Option<f32> {
        let Stake { circuit, level, of } = self.staked.take()?;
        let of = of.clamp(1, STALLS);
        self.count(&Outcome { circuit, place: of, from: 0, of, best: None, level, laps: 0, beaten: None, pace: None, carried: false, late: false, foe: None }, true)
    }

    pub fn reward(outcome: &Outcome, ranked: bool) -> u32 {
        let beaten = outcome.of.saturating_sub(outcome.place) as u32;
        let usual = SHOWING_UP + beaten * PER_RIVAL + if outcome.place == 1 { WINNING } else { 0 } + if outcome.beaten == Some(true) { NEMESIS } else { 0 } + if outcome.has_reached() == Some(true) { REACHED } else { 0 };
        if ranked {
            return usual;
        }
        let share = (outcome.laps as f32 / USUAL_LAPS).min(LONGEST) * (0.6 + 0.8 * outcome.level / HARDEST);
        (usual as f32 * 0.5 * share).round() as u32
    }

    pub fn finish(&mut self, outcome: &Outcome, ranked: bool) -> Option<f32> {
        self.prize = self.fight(outcome);
        self.wallet.earn(Profile::reward(outcome, ranked) + self.prize);
        self.count(outcome, ranked)
    }

    pub fn streak(&mut self, outcome: &Outcome) -> u32 {
        if !outcome.carried && outcome.of > 1 {
            self.run = if outcome.place == 1 { self.run + 1 } else { 0 };
            self.low = if outcome.place * 2 > outcome.of { self.low + 1 } else { 0 };
        }
        self.run
    }

    pub fn is_struggling(&self, level: f32) -> bool {
        self.low >= RUN && level <= EASY
    }

    pub fn opponent(&self) -> Option<usize> {
        self.duel.filter(|duel| !duel.is_decided()).map(|duel| duel.foe)
    }

    fn fight(&mut self, outcome: &Outcome) -> u32 {
        let (Some(foe), Some(beaten)) = (outcome.foe, outcome.beaten) else { return 0 };
        let mut duel = self.duel.filter(|duel| !duel.is_decided()).unwrap_or(Duel { foe, won: 0, lost: 0 });
        if duel.foe != foe {
            return 0;
        }
        duel.won += beaten as u32;
        duel.lost += !beaten as u32;
        self.duel = Some(duel);
        let taken = duel.won >= DECIDING;
        self.duels += taken as u32;
        if taken { DUEL } else { 0 }
    }

    pub fn withholds(&self, circuit: &str) -> bool {
        self.drawn.as_deref() == Some(circuit)
    }

    pub fn leave(&mut self, outcome: &Outcome, done: bool) {
        if done {
            self.finish(outcome, true);
        } else {
            self.forfeit(outcome);
        }
    }

    pub fn forfeit(&mut self, outcome: &Outcome) {
        self.count(outcome, true);
    }

    fn count(&mut self, outcome: &Outcome, ranked: bool) -> Option<f32> {
        self.races += 1;
        if ranked {
            (self.staked, self.drawn) = (None, None);
        }
        let record = self.circuits.entry(outcome.circuit.clone()).or_default();
        record.races += 1;
        if outcome.carried {
            let mut after = self.rating.clone();
            let lost = after.finish(outcome.place, &vec![artificial(outcome.level); outcome.of.saturating_sub(1)]);
            if ranked && outcome.late && lost < 0.0 {
                self.rating = after;
                return Some(lost);
            }
            return ranked.then_some(0.0);
        }
        self.wins += (outcome.place == 1) as u32;
        self.podiums += (outcome.place <= 3) as u32;
        record.place = Some(record.place.map_or(outcome.place, |best| best.min(outcome.place)));
        if let Some(best) = outcome.best {
            self.lap(&outcome.circuit, best);
        }
        ranked.then(|| {
            let gained = self.rating.finish(outcome.place, &vec![artificial(outcome.level); outcome.of.saturating_sub(1)]);
            let shown = outcome.pace.filter(|level| gained < 0.0 || artificial(*level) > self.rating.value);
            gained + shown.map_or(0.0, |level| self.rating.learn(level))
        })
    }
}
