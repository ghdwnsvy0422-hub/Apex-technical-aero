use crate::race::Race;
use crate::sim::{Car, TICK};
use crate::track::Track;

const BENT: f32 = 0.0045;
const JOINED: f32 = 45.0;
const LEAST_TURN: f32 = 0.28;
const APART: f32 = 8.0;
const SLOWER: f32 = 1.5;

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
}

impl Default for Passage {
    fn default() -> Passage {
        Passage { time: 0.0, slowest: f32::MAX, brake: None, power: None }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tip {
    BrakeLater,
    BrakeEarlier,
    MoreSpeed,
    PowerEarlier,
}

impl Tip {
    pub fn text(self) -> &'static str {
        match self {
            Tip::BrakeLater => "BRAKE LATER",
            Tip::BrakeEarlier => "BRAKE EARLIER AND GET BACK ON THE POWER",
            Tip::MoreSpeed => "CARRY MORE SPEED THROUGH THE MIDDLE",
            Tip::PowerEarlier => "GET ON THE POWER EARLIER",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Loss {
    pub turn: usize,
    pub seconds: f32,
    pub tip: Tip,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Report {
    pub place: usize,
    pub of: usize,
    pub best: Option<f32>,
    pub against: Option<usize>,
    pub worst: Option<Loss>,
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
    passages: Vec<(f32, Passage)>,
}

impl Trace {
    pub fn record(&mut self, corners: &[Corner], length: f32, s: f32, car: &Car, counts: bool) {
        let inside = |corner: &Corner| (s - corner.from).rem_euclid(length) < (corner.to - corner.from).rem_euclid(length);
        let here = self.current.filter(|k| corners.len() > 1 && inside(&corners[*k])).or_else(|| corners.iter().position(inside));
        let Some(here) = here else { return };
        if self.current != Some(here) {
            if let (Some(k), true) = (self.current, self.whole) {
                self.passages.resize(corners.len(), Default::default());
                let (weight, mean) = &mut self.passages[k];
                *weight += 1.0;
                let blend = |old: f32, new: f32| old + (new - old) / *weight;
                let place = |old: Option<f32>, new: Option<f32>| match (old, new) {
                    (Some(old), Some(new)) => Some(blend(old, new)),
                    (old, new) => new.or(old),
                };
                *mean = if *weight == 1.0 {
                    self.now
                } else {
                    Passage {
                        time: blend(mean.time, self.now.time),
                        slowest: blend(mean.slowest, self.now.slowest),
                        brake: place(mean.brake, self.now.brake),
                        power: place(mean.power, self.now.power),
                    }
                };
            }
            self.whole = self.current.is_some();
            self.current = Some(here);
            self.now = Passage::default();
        }
        let into = (s - corners[here].from).rem_euclid(length);
        let speed = car.velocity.length();
        self.whole &= counts;
        self.now.time += TICK;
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

    fn passage(&self, corner: usize) -> Option<Passage> {
        self.passages.get(corner).filter(|(weight, _)| *weight > 0.0).map(|(_, passage)| *passage)
    }
}

pub fn tip(own: &Passage, other: &Passage) -> Tip {
    let later = own.brake.zip(other.brake).map_or(0.0, |(own, other)| own - other);
    let slower = other.slowest - own.slowest;
    if later < -APART {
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
            .map(|(corner, own, other)| Loss { turn: corner.number, seconds: own.time - other.time, tip: tip(&own, &other) })
    });
    Some(Report { place: place + 1, of: order.len(), best: own.best, against, worst })
}
