use crate::race::{Cause, Race, Turn};
use crate::sim::{Car, TICK};
use crate::track::Track;
use serde::{Deserialize, Serialize};

const BENT: f32 = 0.0045;
const JOINED: f32 = 45.0;
const LEAST_TURN: f32 = 0.28;
const APART: f32 = 8.0;
const SLOWER: f32 = 1.5;
const STUCK: f32 = 0.5;
const HELD: f32 = 0.6;
const POINTS: usize = 256;
const WHOLE: f32 = 0.97;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Corner {
    pub number: usize,
    pub from: f32,
    pub to: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Passage {
    pub time: f32,
    pub slowest: f32,
    pub brake: Option<f32>,
    pub power: Option<f32>,
    pub held: f32,
}

impl Default for Passage {
    fn default() -> Passage {
        Passage { time: 0.0, slowest: f32::MAX, brake: None, power: None, held: 0.0 }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tip {
    BrakeLater,
    BrakeEarlier,
    MoreSpeed,
    PowerEarlier,
    Traffic,
}

impl Tip {
    pub fn text(self) -> &'static str {
        match self {
            Tip::BrakeLater => "브레이크를 더 늦게 밟으세요.",
            Tip::BrakeEarlier => "일찍 줄이고 일찍 가속하세요.",
            Tip::MoreSpeed => "코너 가운데 속도를 더 높이세요.",
            Tip::PowerEarlier => "가속 페달을 더 일찍 밟으세요.",
            Tip::Traffic => "앞차에 막힌 코너입니다.",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Loss {
    pub number: usize,
    pub place: [f32; 2],
    pub seconds: f32,
    pub tip: Tip,
    pub slower: f32,
}

#[derive(Clone, Copy, PartialEq, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Measured {
    pub top: f32,
    pub bends: f32,
    pub straights: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Report {
    pub from: usize,
    pub behind: Option<Behind>,
    pub place: usize,
    pub of: usize,
    pub best: Option<f32>,
    pub against: Option<usize>,
    pub worst: Option<Loss>,
    pub own: Option<Measured>,
    pub other: Option<Measured>,
    pub laps: Option<[Vec<[f32; 2]>; 2]>,
    pub bends: Vec<(usize, f32)>,
    pub turns: [Vec<Turn>; 2],
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Behind {
    pub ahead: usize,
    pub gap: f32,
    pub start: f32,
    pub traffic: f32,
    pub pits: f32,
    pub mishap: f32,
    pub neutral: f32,
    pub tyres: f32,
    pub choice: f32,
    pub pace: f32,
    pub clear: usize,
}

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Spent {
    pub time: f32,
    pub tyres: f32,
    pub choice: f32,
    pub cause: Cause,
    pub held: f32,
}

impl Behind {
    pub fn split(ahead: usize, gap: f32, penalties: f32, own: &[Spent], first: &[Spent]) -> Behind {
        let mut told = Behind { ahead, gap, start: 0.0, traffic: 0.0, pits: penalties, mishap: 0.0, neutral: 0.0, tyres: 0.0, choice: 0.0, pace: 0.0, clear: 0 };
        for (own, first) in own.iter().zip(first).skip(1) {
            let lost = own.time - first.time;
            let cause = own.cause.max(first.cause);
            if let Some(share) = match cause {
                Cause::Stop => Some(&mut told.pits),
                Cause::Mishap => Some(&mut told.mishap),
                Cause::Neutral => Some(&mut told.neutral),
                Cause::Driven => None,
            } {
                *share += lost;
            } else if own.held > own.time * STUCK && lost > 0.0 {
                told.traffic += lost;
            } else {
                let tyres = own.tyres - first.tyres;
                let choice = own.choice - first.choice;
                told.tyres += tyres;
                told.choice += choice;
                told.pace += lost - tyres - choice;
                told.clear += 1;
            }
        }
        told.start = gap - told.pits - told.mishap - told.neutral - told.traffic - told.tyres - told.choice - told.pace;
        told
    }
}

fn behind(race: &Race, player: usize, ahead: usize) -> Option<Behind> {
    let [own, first] = [player, ahead].map(|k| &race.racers[k]);
    if own.lapped > first.lapped || own.retired {
        return None;
    }
    let gap = own.finish? + own.conduct.penalty - first.finish? - first.conduct.penalty;
    let spent = |racer: &crate::race::Racer| racer.turns.iter().enumerate().map(|(k, turn)| Spent { time: turn.time, tyres: turn.lost, choice: turn.unfit, cause: turn.cause, held: racer.trace.held(k) }).collect::<Vec<_>>();
    Some(Behind::split(ahead, gap, own.conduct.penalty - first.conduct.penalty, &spent(own), &spent(first)))
}

pub fn corners(track: &Track) -> Vec<Corner> {
    let n = track.samples.len();
    let bent = |i: usize| track.samples[i % n].curvature.abs() > BENT;
    let Some(open) = (0..n).find(|i| !bent(*i)) else { return vec![Corner { number: 1, from: 0.0, to: track.length }] };
    let mut spans: Vec<(usize, usize, bool)> = Vec::new();
    for i in open..open + n {
        if !bent(i) {
            continue;
        }
        let right = track.samples[i % n].curvature > 0.0;
        match spans.last_mut() {
            Some((_, end, side)) if *side == right && (i - *end) as f32 * track.step < JOINED => *end = i,
            _ => spans.push((i, i, right)),
        }
    }
    spans.retain(|(from, to, _)| (*from..=*to).map(|i| track.samples[i % n].curvature.abs() * track.step).sum::<f32>() > LEAST_TURN);
    let mut middles: Vec<f32> = spans.iter().map(|(from, to, _)| ((from + to) as f32 * 0.5 * track.step).rem_euclid(track.length)).collect();
    middles.sort_by(f32::total_cmp);
    let count = middles.len();
    let edge = |k: usize| {
        let (a, b) = (middles[k % count], middles[(k + 1) % count]);
        (a + (b - a).rem_euclid(track.length) * 0.35).rem_euclid(track.length)
    };
    match count {
        0 | 1 => vec![Corner { number: 1, from: 0.0, to: track.length }],
        _ => (0..count).map(|k| Corner { number: k + 1, from: edge(k + count - 1), to: edge(k) }).collect(),
    }
}

#[derive(Clone, Default, Debug)]
pub struct Trace {
    current: Option<usize>,
    now: Passage,
    whole: bool,
    passages: Vec<Vec<Passage>>,
    top: f32,
    spent: [f32; 2],
    fastest: Option<Measured>,
    past: Vec<Option<Measured>>,
    stuck: Vec<f32>,
    held: f32,
    broken: bool,
    road: Vec<[f32; 2]>,
    line: Vec<[f32; 2]>,
}

impl Trace {
    pub fn record(&mut self, corners: &[Corner], length: f32, s: f32, car: &Car, bent: bool, counts: bool, behind: bool) {
        self.top = self.top.max(car.velocity.length());
        self.broken |= !counts;
        self.held += if behind { TICK } else { 0.0 };
        self.spent[bent as usize] += TICK;
        let reached = ((s.rem_euclid(length) / length * POINTS as f32) as usize + 1).min(POINTS);
        if reached > self.road.len() {
            self.road.resize(reached, [car.velocity.length(), self.spent[0] + self.spent[1]]);
        }
        let inside = |corner: &Corner| (s - corner.from).rem_euclid(length) < (corner.to - corner.from).rem_euclid(length);
        let here = self.current.filter(|k| corners.len() > 1 && inside(&corners[*k])).or_else(|| corners.iter().position(inside));
        let Some(here) = here else { return };
        if self.current != Some(here) {
            if let (Some(k), true) = (self.current, self.whole) {
                self.now.held /= self.now.time.max(TICK);
                self.passages.resize(corners.len(), Default::default());
                self.passages[k].push(self.now);
            }
            self.whole = self.current.is_some();
            self.current = Some(here);
            self.now = Passage::default();
        }
        let into = (s - corners[here].from).rem_euclid(length);
        let speed = car.velocity.length();
        self.whole &= counts;
        self.now.time += TICK;
        self.now.held += if behind { TICK } else { 0.0 };
        if speed < self.now.slowest {
            self.now.slowest = speed;
            self.now.power = None;
        }
        if car.controls.brake > 0.15 && self.now.brake.is_none() {
            self.now.brake = Some(into);
        }
        if car.controls.throttle > 0.9 && self.now.power.is_none() {
            self.now.power = Some(into);
        }
    }

    pub fn lap(&mut self, quickest: bool, standing: bool) {
        let [straights, bends] = std::mem::take(&mut self.spent);
        let done = Measured { top: std::mem::take(&mut self.top), bends, straights };
        self.stuck.push(std::mem::take(&mut self.held));
        self.past.push(Some(done).filter(|_| !std::mem::take(&mut self.broken) && !standing));
        let mut road = std::mem::take(&mut self.road);
        if let Some(end) = road.last_mut() {
            end[1] = straights + bends;
        }
        if quickest {
            self.fastest = Some(done);
            self.line = if road.len() as f32 > POINTS as f32 * WHOLE { road } else { Vec::new() };
        }
    }

    pub fn fastest(&self) -> Option<Measured> {
        self.fastest
    }

    pub fn last(&self) -> Option<Measured> {
        self.past.last().copied().flatten()
    }

    pub fn beside(&self, other: &Trace, most: usize) -> Option<[f32; 2]> {
        let common: Vec<(Measured, Measured)> = self.past.iter().zip(&other.past).rev().filter_map(|(own, other)| Some(((*own)?, (*other)?))).take(most).collect();
        let mean = |gap: fn(&(Measured, Measured)) -> f32| common.iter().map(gap).sum::<f32>() / common.len() as f32;
        (!common.is_empty()).then(|| [mean(|(own, other)| own.straights - other.straights), mean(|(own, other)| own.bends - other.bends)])
    }

    pub fn is_broken(&self, lap: usize) -> bool {
        self.past.get(lap + 1).is_none_or(Option::is_none)
    }

    pub fn held(&self, lap: usize) -> f32 {
        self.stuck.get(lap + 1).copied().unwrap_or(0.0)
    }

    pub fn laps(&self) -> u32 {
        self.past.len() as u32
    }

    pub fn line(&self) -> Option<Vec<[f32; 2]>> {
        (self.line.len() == POINTS).then(|| self.line.clone())
    }

    pub fn passage(&self, corner: usize) -> Option<Passage> {
        let mut known = self.passages.get(corner)?.clone();
        known.sort_by(|a, b| a.time.total_cmp(&b.time));
        known.get(known.len().saturating_sub(1) / 2).copied()
    }
}

pub fn tip(own: &Passage, other: &Passage) -> Tip {
    let later = own.brake.zip(other.brake).map_or(0.0, |(own, other)| own - other);
    let slower = other.slowest - own.slowest;
    if own.held > HELD {
        Tip::Traffic
    } else if later < -APART {
        Tip::BrakeLater
    } else if later > APART && slower > 0.0 {
        Tip::BrakeEarlier
    } else if slower > SLOWER {
        Tip::MoreSpeed
    } else {
        Tip::PowerEarlier
    }
}

pub fn report(race: &Race) -> Option<Report> {
    let player = race.player?;
    let order = race.order();
    let place = order.iter().position(|k| *k == player)?;
    let against = if place > 0 { Some(order[place - 1]) } else { order.get(1).copied() };
    let own = &race.racers[player];
    let worst = against.and_then(|k| {
        let other = &race.racers[k];
        race.corners
            .iter()
            .enumerate()
            .filter_map(|(k, corner)| Some((corner, own.trace.passage(k)?, other.trace.passage(k)?)))
            .max_by(|a, b| (a.1.time - a.2.time).total_cmp(&(b.1.time - b.2.time)))
            .filter(|(_, own, other)| own.time > other.time + 0.02)
            .map(|(corner, own, other)| Loss { number: corner.number, place: [corner.from, corner.to].map(|s| s / race.ladder.length), seconds: own.time - other.time, tip: tip(&own, &other), slower: other.slowest - own.slowest })
    });
    let measured = |k: usize| race.racers[k].trace.fastest();
    let line = |racer: &crate::race::Racer| {
        let mut line = racer.trace.line()?;
        line.last_mut()?[1] = racer.best?;
        Some(line)
    };
    let length = race.ladder.length;
    let bends = race.corners.iter().map(|corner| (corner.number, (corner.from + (corner.to - corner.from).rem_euclid(length) * 0.5).rem_euclid(length) / length)).collect();
    let from = race.lined_up(player);
    Some(Report { from, behind: against.filter(|_| place > 0).and_then(|ahead| behind(race, player, ahead)), place: place + 1, of: order.len(), best: own.best, against, worst, own: measured(player), other: against.and_then(measured), laps: line(own).zip(against.and_then(|k| line(&race.racers[k]))).map(|(own, other)| [own, other]), bends, turns: [own.turns.clone(), against.map_or(Vec::new(), |k| race.racers[k].turns.clone())] })
}
