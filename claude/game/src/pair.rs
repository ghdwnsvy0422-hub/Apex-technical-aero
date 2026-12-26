use crate::opening::{Air, Look, Shot, Still};
use crate::render::{Camera, CarView, Glass};
use crate::replay::{between, Heard};
use crate::setup::Setup;
use crate::sound::Source;
use crate::spray::Wet;
use crate::testing::{watched, Day};
use crate::track::{mix, smoothstep, Track};
use glam::Vec3;

pub const HELD: f32 = 2.4;
const CALM: f32 = 0.75;
const SLOW: f32 = 0.35;
const LATER: f32 = 1.5;
const SAME_CORNER: f32 = 40.0;
const LONGEST_STEP: f32 = 0.05;
const BEHIND: f32 = 10.0;
const ABOVE: f32 = 4.8;
const SHELTERED: f32 = 3.0;
const FURTHER: f32 = 2.0;
const OPEN: f32 = 0.85;

#[derive(Clone, Copy)]
pub struct Moment {
    pub clock: f32,
    pub along: f32,
    pub car: CarView,
    pub velocity: Vec3,
    pub engine: (f32, f32, usize),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Told {
    pub speeds: [f32; 2],
    pub gap: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part {
    Before,
    Through,
    After,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place {
    pub number: usize,
    pub part: Part,
}

impl Place {
    pub fn name(&self) -> String {
        match self.part {
            Part::Before => format!("{}번 코너 앞 직선", self.number),
            Part::Through => format!("{}번 코너", self.number),
            Part::After => format!("{}번 코너 뒤 직선", self.number),
        }
    }
}

pub struct Pair {
    pub place: Place,
    seen: [Vec<Moment>; 2],
    clock: f32,
    since: f32,
    water: f32,
    bites: [Option<f32>; 2],
    range: (f32, f32),
}

fn found(seen: &[Moment], value: f32, of: impl Fn(&Moment) -> f32) -> (usize, f32) {
    let at = seen.partition_point(|moment| of(moment) <= value).clamp(1, seen.len() - 1) - 1;
    let (a, b) = (of(&seen[at]), of(&seen[at + 1]));
    (at, ((value - a) / (b - a).max(1e-6)).clamp(0.0, 1.0))
}

fn blend(seen: &[Moment], (at, share): (usize, f32), of: impl Fn(&Moment) -> f32) -> f32 {
    mix(of(&seen[at]), of(&seen[at + 1]), share)
}

const RAINING: f32 = 0.6;
const BRAKED: f32 = 4.0;

pub fn bite(seen: &[Moment]) -> Option<f32> {
    let pace = |moment: &Moment| moment.velocity.length();
    let slowest = (0..seen.len()).min_by(|a, b| pace(&seen[*a]).total_cmp(&pace(&seen[*b])))?;
    let fastest = (0..=slowest).max_by(|a, b| pace(&seen[*a]).total_cmp(&pace(&seen[*b])))?;
    (pace(&seen[fastest]) - pace(&seen[slowest]) > BRAKED).then(|| seen[fastest].along)
}

impl Pair {
    pub fn of(circuit: &str, setups: [Setup; 2], day: &Day, seat: (usize, usize)) -> Option<Pair> {
        let (place, mut seen) = watched(circuit, setups, day)?;
        for moment in seen.iter_mut().flatten() {
            (moment.car.team, moment.car.driver) = seat;
        }
        seen[1].iter_mut().for_each(|moment| moment.car.ghost = true);
        let paces = seen.iter().flatten().map(|moment| moment.velocity.length());
        let range = paces.fold((f32::MAX, 0.0), |(low, high): (f32, f32), pace| (low.min(pace), high.max(pace)));
        let bites = [bite(&seen[0]), bite(&seen[1])];
        seen.iter().all(|seen| seen.len() > 2).then_some(Pair { place, seen, clock: 0.0, since: 0.0, water: day.water, bites, range })
    }

    fn length(&self) -> f32 {
        self.seen.iter().map(|seen| seen[seen.len() - 1].clock).fold(f32::MAX, f32::min)
    }

    pub fn advance(&mut self, dt: f32) {
        let dt = dt.min(LONGEST_STEP);
        self.since += dt;
        self.clock += dt * if self.clock < self.length() { self.pace() } else { 1.0 };
    }

    pub fn pace(&self) -> f32 {
        if self.place.part != Part::Through {
            return CALM;
        }
        let speed = [0, 1].map(|which| blend(&self.seen[which], self.at(which), |moment| moment.velocity.length())).iter().sum::<f32>() * 0.5;
        mix(SLOW, CALM, ((speed - self.range.0) / (self.range.1 - self.range.0).max(1.0)).clamp(0.0, 1.0))
    }

    pub fn rewind(&mut self) {
        (self.clock, self.since) = (0.0, 0.0);
    }

    pub fn later(&self) -> Option<f32> {
        let [own, before] = self.bites;
        own.zip(before).map(|(own, before)| own - before).filter(|later| self.place.part == Part::Through && (LATER..SAME_CORNER).contains(&later.abs()))
    }

    pub fn is_over(&self) -> bool {
        self.clock > self.length() + HELD
    }

    pub fn since(&self) -> f32 {
        self.since
    }

    fn at(&self, which: usize) -> (usize, f32) {
        found(&self.seen[which], self.clock.min(self.length()), |moment| moment.clock)
    }

    pub fn places(&self) -> [f32; 2] {
        [0, 1].map(|which| blend(&self.seen[which], self.at(which), |moment| moment.along))
    }

    pub fn told(&self) -> Told {
        let [own, before] = self.places();
        let passed = [0, 1].map(|which| (which, found(&self.seen[which], own.min(before), |moment| moment.along)));
        let [first, second] = passed.map(|(which, at)| blend(&self.seen[which], at, |moment| moment.clock));
        Told { speeds: passed.map(|(which, at)| blend(&self.seen[which], at, |moment| moment.velocity.length())), gap: first - second }
    }

    fn object(&self) -> &'static str {
        if self.place.part == Part::Through { "를" } else { "을" }
    }

    pub fn verdict(&self) -> String {
        let last = self.seen.iter().map(|seen| seen[seen.len() - 1].along).fold(f32::MAX, f32::min);
        let [own, before] = [0, 1].map(|which| blend(&self.seen[which], found(&self.seen[which], last, |moment| moment.along), |moment| moment.clock));
        let gap = ((own - before) * 100.0).round() / 100.0;
        let braked = self.later().map_or(String::new(), |later| format!(" 브레이크는 {:.0}m {} 밟았습니다.", later.abs(), if later > 0.0 { "늦게" } else { "일찍" }));
        if gap == 0.0 {
            return format!("{}{} 지나는 시간이 이전 세팅과 같았습니다.{braked}", self.place.name(), self.object());
        }
        format!("{}{} 지나는 동안 이전 세팅보다 {:.2}초 {}{braked}", self.place.name(), self.object(), gap.abs(), if gap > 0.0 { "느렸습니다." } else { "빨랐습니다." })
    }

    fn cars(&self) -> [CarView; 2] {
        [0, 1].map(|which| {
            let (at, share) = self.at(which);
            let (a, b) = (&self.seen[which][at], &self.seen[which][at + 1]);
            between(&(a.car, a.velocity), &(b.car, b.velocity), share, b.clock - a.clock)
        })
    }

    pub fn still(&self, track: &Track) -> Still {
        let cars = self.cars();
        let [own, before] = self.places();
        let spots = cars.map(|car| car.body.w_axis.truncate());
        let (apart, s) = (spots[0].distance(spots[1]), (own + before) * 0.5);
        let covered = [-10.0, 0.0, 10.0].map(|by| track.in_tunnel(s + by - BEHIND, 25.0) as u8 as f32).iter().sum::<f32>() / 3.0;
        let line = |s: f32| (-4..=4).map(|k| track.at(s + k as f32 * 5.0)).map(|sample| sample.pos + sample.right * sample.line * 0.7).sum::<Vec3>() / 9.0;
        let eye = line(s - BEHIND - apart * 0.5) + Vec3::Y * mix(ABOVE, SHELTERED, smoothstep(0.0, 1.0, covered));
        let middle = (spots[0] + spots[1]) * 0.5;
        let target = middle + (line(s + FURTHER) - line(s)) - Vec3::Y * 0.4;
        let velocity = self.seen[0][self.at(0).0].velocity * if self.clock < self.length() { self.pace() } else { 0.0 };
        let glass = Glass { flare: 1.0, distance: eye.distance(middle), blur: 0.4, ..Default::default() };
        Still { shot: Shot::Grid, camera: Camera { eye, target, up: Vec3::Y, fov: OPEN }, cars: cars.to_vec(), look: Look::default(), glass, fresh: self.since == 0.0, place: None, title: 0.0, since: self.since, swing: 0.0, indoors: false, works: Default::default(), particles: Vec::new(), air: Some(Air { wet: Wet { water: self.water, rain: if self.water > 0.0 { RAINING } else { 0.0 }, motion: velocity }, lights: 0.0 }) }
    }

    pub fn heard(&self, track: &Track) -> Option<Heard> {
        if self.clock >= self.length() {
            return None;
        }
        let camera = self.still(track).camera;
        let (at, share) = self.at(0);
        let (a, b) = (&self.seen[0][at], &self.seen[0][at + 1]);
        let car = self.cars()[0];
        let (rpm, throttle, gear) = a.engine;
        let source = Source { car: Some(0), rpm: mix(rpm, b.engine.0, share), throttle, gear, limited: false, place: car.body.w_axis.truncate() - camera.eye, velocity: a.velocity, facing: -car.body.z_axis.truncate() };
        Some(Heard { eye: camera.eye, right: (camera.target - camera.eye).cross(Vec3::Y).normalize_or(Vec3::X), velocity: a.velocity, cars: vec![source], air: Air::default(), thrill: 0.2 })
    }
}
