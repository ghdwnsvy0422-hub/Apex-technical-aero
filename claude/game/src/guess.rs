use crate::rival::Forecast;
use crate::setup::{Setup, PARTS};

const CLICK: f32 = 0.05;
const MOST_KEPT: usize = 24;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Guess {
    pub told: Forecast,
    pub driven: bool,
    pub apart: (f32, f32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Symptom {
    Slow,
    Middle,
    Fast,
    Exit,
    Top,
    Tyres,
    Fine,
}

pub fn keep(driven: &mut Vec<Setup>, setup: Setup) {
    driven.retain(|known| *known != setup);
    driven.push(setup);
    let extra = driven.len().saturating_sub(MOST_KEPT);
    driven.drain(..extra);
}

pub fn guess(circuit: &str, setup: &Setup, driven: &[Setup], told: Forecast, now: Forecast) -> Guess {
    let gap = told.race() - now.race();
    if driven.contains(setup) {
        return Guess { told, driven: true, apart: (gap, gap) };
    }
    let alike = driven.iter().map(|known| likeness(known, setup)).fold(0.0, f32::max);
    let wide = (0.14 + 0.5 * gap.abs()) * (1.0 - 0.65 * alike);
    let low = gap - wide * (0.15 + 0.7 * lean(circuit, setup));
    Guess { told, driven: false, apart: ((low / CLICK).floor() * CLICK, ((low + wide) / CLICK).ceil() * CLICK) }
}

fn likeness(a: &Setup, b: &Setup) -> f32 {
    let parts = (0..PARTS).filter(|part| a.get(*part) != b.get(*part)).count() as f32;
    let trims = (a.wing - b.wing).abs() + (a.ratio - b.ratio).abs() + (a.balance - b.balance).abs() + (a.height - b.height).abs() + (a.pressure - b.pressure).abs();
    (1.0 - parts * 0.4 - trims * 0.4).max(0.0)
}

fn lean(circuit: &str, setup: &Setup) -> f32 {
    let trims = [setup.wing, setup.ratio, setup.balance, setup.height, setup.pressure].map(|trim| ((trim + 1.0) * 100.0).round() as u32);
    let parts = (0..PARTS).map(|part| setup.get(part) as u32);
    let mixed = circuit.bytes().map(u32::from).chain(parts).chain(trims).fold(2166136261u32, |sum, value| (sum ^ value).wrapping_mul(16777619));
    (mixed >> 12 & 1023) as f32 / 1023.0
}

pub fn symptom(own: &Forecast, right: &Forecast) -> Symptom {
    let lost: [f32; 3] = std::array::from_fn(|kind| own.corners[kind] - right.corners[kind]);
    let straight = if right.top > own.top + 0.8 { Symptom::Top } else { Symptom::Exit };
    let all = [(Symptom::Slow, lost[0]), (Symptom::Middle, lost[1]), (Symptom::Fast, lost[2]), (straight, own.straights - right.straights), (Symptom::Tyres, own.tyres - right.tyres)];
    all.into_iter().filter(|(_, lost)| *lost > 0.04).max_by(|a, b| a.1.total_cmp(&b.1)).map_or(Symptom::Fine, |(symptom, _)| symptom)
}

pub fn rough(gain: f32) -> (f32, f32) {
    let low = (gain * 7.0).floor() / 10.0;
    (low.max(0.0), ((gain * 13.0).ceil() / 10.0).max(low + 0.1))
}
