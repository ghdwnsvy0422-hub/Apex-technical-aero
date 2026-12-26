use crate::course::BUNDLED;
use crate::growth::{Growth, Project, FIELD};
use crate::rival::HARDEST;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;

pub const POINTS: [u32; 10] = [25, 18, 15, 12, 10, 8, 6, 4, 2, 1];
pub const LENGTHS: [u32; 4] = [5, 8, 12, 24];
pub const SHARES: [u32; 4] = [10, 25, 50, 100];
const PRIZES: [f32; 3] = [120.0, 80.0, 50.0];
const FULL_FIELD: f32 = 20.0;
const SHORTEST: u32 = 3;
const INVENTED: usize = 1;
const RETRIES: u32 = 2;
pub const TESTS: u32 = 6;

#[derive(Clone, PartialEq, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Round {
    pub order: Vec<usize>,
    pub finished: usize,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Terms {
    pub level: f32,
    pub share: u32,
}

impl Terms {
    pub fn laps(&self, whole: u32) -> u32 {
        ((whole * self.share + 50) / 100).max(SHORTEST).min(whole)
    }
}

impl Default for Terms {
    fn default() -> Terms {
        Terms { level: 60.0, share: SHARES[0] }
    }
}

#[derive(Clone, PartialEq, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Championship {
    pub team: usize,
    pub driver: usize,
    pub cars: usize,
    pub terms: Terms,
    pub circuits: Vec<String>,
    pub rounds: Vec<Round>,
    pub growth: Growth,
    field: u32,
    tried: u32,
    tested: u32,
    luck: u32,
    omen: u32,
    underway: Vec<usize>,
    paid: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Left {
    Tries(u32),
    Last,
}

fn earned(place: usize, round: &Round) -> u32 {
    POINTS.get(place).copied().filter(|_| place < round.finished).unwrap_or(0)
}

impl Championship {
    pub fn new(team: usize, driver: usize, cars: usize, length: u32, terms: Terms) -> Championship {
        let real = BUNDLED.len() - INVENTED;
        let length = (length as usize).clamp(2, real);
        let circuits = (0..length).map(|k| BUNDLED[INVENTED + (k * (real - 1) + (length - 1) / 2) / (length - 1)].0.to_string()).collect();
        Championship { team, driver, cars, terms, circuits, rounds: Vec::new(), growth: Growth::default(), field: 0, tried: 0, tested: 0, luck: (team * 2 + driver) as u32 + 7, omen: 0, underway: Vec::new(), paid: false }
    }

    pub fn is_sound(&self, teams: usize) -> bool {
        let known = |circuit: &String| BUNDLED.iter().any(|(id, _)| id == circuit);
        let seats = teams * 2;
        self.team < teams
            && self.driver < 2
            && (2..=seats).contains(&self.cars)
            && self.terms.level.is_finite()
            && self.growth.is_sound()
            && !self.circuits.is_empty()
            && self.circuits.iter().all(known)
            && self.rounds.len() <= self.circuits.len()
            && self.rounds.iter().flat_map(|round| &round.order).chain(&self.underway).all(|seat| *seat < seats)
    }

    pub fn own(&self) -> usize {
        self.team * 2 + self.driver
    }

    pub fn sit(&mut self, team: usize, driver: usize) {
        let before = self.own();
        (self.team, self.driver) = (team, driver);
        let now = self.own();
        for seat in self.rounds.iter_mut().flat_map(|round| &mut round.order) {
            *seat = if *seat == before { now } else if *seat == now { before } else { *seat };
        }
    }

    pub fn field(&self) -> Option<Vec<usize>> {
        let mut field = self.rounds.last()?.order.clone();
        field.sort();
        Some(field).filter(|field| field.len() == self.cars && field.contains(&self.own()))
    }

    pub fn omen(&mut self, fresh: u32) -> u32 {
        if self.omen == 0 {
            self.omen = fresh.max(1);
        }
        self.omen
    }

    pub fn done(&self) -> usize {
        self.rounds.len()
    }

    pub fn next(&self) -> Option<&str> {
        self.circuits.get(self.rounds.len()).map(String::as_str)
    }

    pub fn is_at(&self, circuit: &str) -> bool {
        self.next() == Some(circuit)
    }

    pub fn is_over(&self) -> bool {
        self.next().is_none()
    }

    pub fn score(&mut self, circuit: &str, order: &[usize], finished: usize) -> bool {
        let counts = self.next() == Some(circuit);
        if counts {
            let place = order.iter().position(|seat| *seat == self.own()).unwrap_or(order.len());
            self.growth.wait(self.luck);
            self.luck = self.luck.wrapping_mul(1664525).wrapping_add(1013904223 + place as u32);
            self.growth.points += Growth::earned(place, finished);
            self.field += FIELD;
            self.rounds.push(Round { order: order.to_vec(), finished });
            (self.tried, self.tested) = (0, 0);
            self.omen = 0;
            self.underway.clear();
        }
        counts
    }

    pub fn tests_left(&self) -> u32 {
        TESTS.saturating_sub(self.tested)
    }

    pub fn test(&mut self) {
        self.tested += 1;
    }

    pub fn ahead(&self) -> &[String] {
        &self.circuits[self.done().min(self.circuits.len())..]
    }

    pub fn arrives(&self, bold: bool) -> bool {
        self.done() + (Project::new(bold, 0).left as usize) < self.circuits.len()
    }

    pub fn rivals(&self) -> Growth {
        Growth::spread(self.field)
    }

    pub fn retries(&self) -> u32 {
        RETRIES.saturating_sub(self.tried)
    }

    pub fn retry(&mut self) -> bool {
        let allowed = self.retries() > 0;
        self.tried += allowed as u32;
        allowed
    }

    pub fn enter(&mut self, field: &[usize]) {
        self.underway = field.to_vec();
    }

    pub fn leave(&mut self) {
        self.underway.clear();
    }

    pub fn resume(&mut self) -> Option<Left> {
        let field = std::mem::take(&mut self.underway);
        if field.is_empty() || self.is_over() {
            return None;
        }
        if self.retry() {
            return Some(Left::Tries(self.retries()));
        }
        self.forfeit(&field);
        Some(Left::Last)
    }

    pub fn forfeit(&mut self, order: &[usize]) {
        let Some(circuit) = self.next().map(String::from) else { return };
        let own = self.own();
        let others = order.iter().copied().filter(|seat| *seat != own);
        let order: Vec<usize> = others.chain([own]).collect();
        self.score(&circuit, &order, order.len() - 1);
    }

    pub fn place(&self, round: usize) -> Option<usize> {
        self.rounds.get(round)?.order.iter().position(|seat| *seat == self.own()).map(|at| at + 1)
    }

    pub fn drivers(&self) -> Vec<(usize, u32)> {
        let mut seats: Vec<usize> = self.rounds.iter().flat_map(|round| &round.order).copied().chain([self.own()]).collect();
        seats.sort();
        seats.dedup();
        let mut table: Vec<(usize, u32, Vec<Reverse<usize>>)> = seats
            .into_iter()
            .map(|seat| {
                let places: Vec<(usize, &Round)> = self.rounds.iter().filter_map(|round| Some((round.order.iter().position(|at| *at == seat)?, round))).collect();
                let points = places.iter().map(|(place, round)| earned(*place, round)).sum();
                let count = (0..seats_at_most(self)).map(|place| Reverse(places.iter().filter(|(at, _)| *at == place).count())).collect();
                (seat, points, count)
            })
            .collect();
        table.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.2.cmp(&b.2)));
        table.into_iter().map(|(seat, points, _)| (seat, points)).collect()
    }

    pub fn teams(&self) -> Vec<(usize, u32)> {
        let mut table: Vec<(usize, u32)> = Vec::new();
        for (seat, points) in self.drivers() {
            match table.iter_mut().find(|(team, _)| *team == seat / 2) {
                Some((_, total)) => *total += points,
                None => table.push((seat / 2, points)),
            }
        }
        table.sort_by_key(|(_, points)| Reverse(*points));
        table
    }

    pub fn standing(&self) -> usize {
        self.drivers().iter().position(|(seat, _)| *seat == self.own()).map_or(1, |at| at + 1)
    }

    pub fn laps(&self, whole: u32) -> u32 {
        self.terms.laps(whole)
    }

    pub fn champion(&self) -> Option<usize> {
        self.drivers().first().map(|(seat, _)| *seat).filter(|_| self.is_over())
    }

    pub fn prize(&self) -> u32 {
        let Some(prize) = PRIZES.get(self.standing() - 1).filter(|_| self.is_over()) else { return 0 };
        let finished = (0..self.rounds.len()).filter(|k| self.place(*k).is_some_and(|place| place <= self.rounds[*k].finished)).count() as f32;
        let field = ((self.cars as f32 - 1.0) / (FULL_FIELD - 1.0)).clamp(0.0, 1.0);
        let level = 0.6 + 0.8 * (self.terms.level / HARDEST).clamp(0.0, 1.0);
        (prize * finished * field * level).round() as u32
    }

    pub fn claim(&mut self) -> u32 {
        if !self.is_over() || std::mem::replace(&mut self.paid, true) {
            return 0;
        }
        self.prize()
    }
}

fn seats_at_most(season: &Championship) -> usize {
    season.rounds.iter().map(|round| round.order.len()).max().unwrap_or(0)
}
