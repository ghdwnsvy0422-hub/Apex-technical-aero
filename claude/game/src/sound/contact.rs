use super::tone::{smooth, Decay, Ease, Filter, Glide, Hiss, Noise, Wander, Wave};
use super::State;
use crate::track::{Surface, KERB_PITCH};
use std::f32::consts::TAU;

const FRONT_NOTE: f32 = 1020.0;
const REAR_NOTE: f32 = 790.0;
const DETUNE: [f32; 4] = [0.97, 1.03, 0.98, 1.025];
const HOWL: f32 = 0.20;
const SCRUB: f32 = 0.060;
const CROWDING: f32 = 0.6;
const KERB: f32 = 0.30;
const RINGING: [(f32, f32, f32); 5] = [(64.0, 1.6, 2.6), (118.0, 1.8, 2.0), (215.0, 2.0, 1.15), (460.0, 1.8, 0.60), (1150.0, 1.4, 0.34)];
const RATTLES: f32 = 0.30;
const NEAR: f32 = 0.85;
const FAR: f32 = 0.45;

fn place(side: usize, sound: f32) -> [f32; 2] {
    if side == 0 { [sound * NEAR, sound * FAR] } else { [sound * FAR, sound * NEAR] }
}

fn add(total: &mut [f32; 2], more: [f32; 2]) {
    total[0] += more[0];
    total[1] += more[1];
}

struct Ridges {
    way: Wave,
    last: f32,
    at: f32,
    push: Decay,
    grit: Noise,
    chance: Noise,
    modes: [Filter; 5],
    shares: [f32; 5],
    bounce: Wander,
    shake: Decay,
    floor: Hiss,
}

impl Ridges {
    fn new(rate: f32, seed: u32, index: usize) -> Ridges {
        Ridges {
            way: Wave::new(index as f32 * 0.37),
            last: 0.0,
            at: 0.25,
            push: Decay::new(rate, 0.0008, 0.0034),
            grit: Noise::new(seed),
            chance: Noise::new(seed + 1),
            modes: RINGING.map(|(hertz, sharpness, _)| Filter::new(rate, hertz * (1.0 + 0.05 * index as f32), sharpness)),
            shares: [1.0; 5],
            bounce: Wander::new(rate, seed + 2, 9.0),
            shake: Decay::new(rate, 0.003, 0.045),
            floor: Hiss::new(rate, seed + 3, 720.0, 1.2),
        }
    }

    fn next(&mut self, rate: f32, speed: f32, on: f32) -> f32 {
        let way = self.way.turn(speed / KERB_PITCH / rate);
        if on > 0.0 && self.last < self.at && way >= self.at {
            let hit = 0.75 + 0.45 * self.chance.next();
            self.push.strike(hit);
            self.shares = std::array::from_fn(|_| 1.0 + 0.7 * self.chance.next());
            if self.chance.next() > 0.45 {
                self.shake.strike(hit);
            }
        }
        if way < self.last {
            self.at = 0.30 + 0.24 * self.chance.next();
        }
        self.last = way;
        let bounce = (1.0 + 0.55 * self.bounce.next()).clamp(0.25, 1.9);
        let push = self.push.next() * on * bounce * (0.75 + 0.55 * self.grit.next());
        let ringing: f32 = self.modes.iter_mut().zip(RINGING).zip(self.shares).map(|((mode, (_, _, loud)), share)| mode.run(push * share).band * loud).sum();
        ringing + RATTLES * self.shake.next() * on * bounce * self.floor.next()
    }
}

struct Rubber {
    howl: [Glide; 2],
    scrub: Glide,
    over: Glide,
    kerb: Ease,
    drift: Wander,
    chatter: Wander,
    tone: Wave,
    rasp: Hiss,
    rub: Hiss,
    ridges: Ridges,
    note: f32,
}

impl Rubber {
    fn new(rate: f32, index: usize) -> Rubber {
        let seed = 40 + index as u32 * 7;
        let note = if index < 2 { FRONT_NOTE } else { REAR_NOTE } * DETUNE[index];
        Rubber {
            howl: [Glide::new(rate, 0.008), Glide::new(rate, 0.030)],
            scrub: Glide::new(rate, 0.030),
            over: Glide::new(rate, 0.030),
            kerb: Ease::new(rate, 0.010),
            drift: Wander::new(rate, seed, 6.0),
            chatter: Wander::new(rate, seed + 1, 38.0),
            tone: Wave::new(index as f32 * 0.23),
            rasp: Hiss::new(rate, seed + 2, note, 3.0),
            rub: Hiss::new(rate, seed + 3, 480.0, 0.8),
            ridges: Ridges::new(rate, seed + 4, index),
            note,
        }
    }

    fn tune(&mut self) {
        self.rasp.tune(self.note * (1.08 - 0.22 * self.over.value), 3.0);
    }

    fn next(&mut self, rate: f32, state: &State, index: usize, speed: f32) -> (f32, f32) {
        let tyre = &state.tyres[index];
        let hard = matches!(tyre.surface, Surface::Road | Surface::Kerb | Surface::Asphalt);
        let touching = (tyre.grounded && hard) as u8 as f32;
        let rubbing = (tyre.sliding / 9.0).min(1.0).sqrt() * touching;
        let lost = smooth(0.80, 1.20, tyre.slip) * rubbing;
        let rising = self.howl[0].to(lost);
        let howl = self.howl[1].to(lost.max(rising)).max(rising);
        let scrub = self.scrub.to(smooth(0.35, 1.0, tyre.slip) * rubbing);
        let over = self.over.to(((tyre.slip - 1.0) / 3.0).clamp(0.0, 1.0));
        let kerb = self.kerb.to((tyre.grounded && tyre.surface == Surface::Kerb) as u8 as f32) * (speed / 12.0).min(1.0);

        let note = self.note * (1.08 - 0.22 * over) * (1.0 + 0.022 * self.drift.next());
        let (sine, cosine) = (self.tone.turn(note / rate) * TAU).sin_cos();
        let voice = sine + 0.42 * 2.0 * sine * cosine + 0.20 * sine * (3.0 - 4.0 * sine * sine);
        let chatter = (1.0 + 0.45 * self.chatter.next()).clamp(0.0, 2.2);
        let cry = howl * HOWL * chatter * (0.45 * voice + 0.95 * self.rasp.next());
        let rest = scrub * SCRUB * self.rub.next()
            + KERB * self.ridges.next(rate, speed, kerb);
        (cry, rest)
    }
}

struct Ground {
    roar: Hiss,
    hum: Hiss,
    turf: Hiss,
    grit: Hiss,
    stone: Hiss,
    click: Decay,
    chance: Noise,
    parts: [Glide; 3],
    clumps: Wander,
}

impl Ground {
    fn new(rate: f32, side: usize) -> Ground {
        let seed = 90 + side as u32 * 11;
        Ground {
            roar: Hiss::new(rate, seed, 520.0, 0.6),
            hum: Hiss::new(rate, seed + 1, 130.0, 0.8),
            turf: Hiss::new(rate, seed + 2, 260.0, 0.6),
            grit: Hiss::new(rate, seed + 3, 1700.0, 0.5),
            stone: Hiss::new(rate, seed + 4, 3400.0, 1.5),
            click: Decay::new(rate, 0.0008, 0.005),
            chance: Noise::new(seed + 5),
            parts: [Glide::new(rate, 0.020); 3],
            clumps: Wander::new(rate, seed + 6, 14.0),
        }
    }

    fn next(&mut self, rate: f32, state: &State, side: usize, speed: f32) -> f32 {
        let mut shares = [0.0; 3];
        for tyre in [&state.tyres[side], &state.tyres[side + 2]] {
            if tyre.grounded {
                let kind = match tyre.surface {
                    Surface::Grass => 1,
                    Surface::Gravel => 2,
                    _ => 0,
                };
                shares[kind] += 0.5;
            }
        }
        let [road, grass, gravel] = std::array::from_fn(|k| self.parts[k].to(shares[k]));
        let quick = speed / 90.0;
        let rolling = (speed / 25.0).min(1.0);
        let lumps = (1.0 + 0.4 * self.clumps.next()).clamp(0.1, 2.2);
        if self.chance.next().abs() * rate < gravel * speed * 5.0 {
            let strength = 0.3 + 0.7 * self.chance.next().abs();
            self.click.strike(strength);
        }
        quick * quick.sqrt() * (road + 0.5 * (grass + gravel)) * (0.030 * self.roar.next() + 0.022 * self.hum.next())
            + rolling * (0.4 + 0.6 * quick) * lumps * (grass * 0.095 * self.turf.next() + gravel * (0.085 * self.grit.next() + 0.07 * self.turf.next()))
            + self.click.next() * rolling * 0.16 * self.stone.next()
    }
}

pub struct Contact {
    rate: f32,
    speed: Ease,
    rubber: [Rubber; 4],
    ground: [Ground; 2],
}

impl Contact {
    pub fn new(rate: f32) -> Contact {
        Contact {
            rate,
            speed: Ease::new(rate, 0.030),
            rubber: std::array::from_fn(|k| Rubber::new(rate, k)),
            ground: std::array::from_fn(|side| Ground::new(rate, side)),
        }
    }

    pub fn tune(&mut self) {
        self.rubber.iter_mut().for_each(Rubber::tune);
    }

    pub fn next(&mut self, state: &State) -> [f32; 2] {
        let speed = self.speed.to(state.speed);
        let howling: f32 = self.rubber.iter().map(|rubber| rubber.howl[1].value.powi(2)).sum();
        let share = 1.0 / (1.0 + CROWDING * howling).sqrt();
        let mut total = [0.0; 2];
        for (k, rubber) in self.rubber.iter_mut().enumerate() {
            let (howl, rest) = rubber.next(self.rate, state, k, speed);
            add(&mut total, place(k % 2, howl * share + rest));
        }
        for (side, ground) in self.ground.iter_mut().enumerate() {
            add(&mut total, place(side, ground.next(self.rate, state, side, speed)));
        }
        total
    }
}

pub struct Wind {
    speed: Ease,
    rush: [Hiss; 2],
    edge: [Hiss; 2],
    gust: [Wander; 2],
}

impl Wind {
    pub fn new(rate: f32) -> Wind {
        Wind {
            speed: Ease::new(rate, 0.060),
            rush: [Hiss::new(rate, 131, 300.0, 0.5), Hiss::new(rate, 132, 300.0, 0.5)],
            edge: [Hiss::new(rate, 133, 1400.0, 0.7), Hiss::new(rate, 134, 1400.0, 0.7)],
            gust: [Wander::new(rate, 135, 2.5), Wander::new(rate, 136, 2.5)],
        }
    }

    pub fn tune(&mut self) {
        let speed = self.speed.value();
        self.rush.iter_mut().for_each(|rush| rush.tune(140.0 + speed * 5.0, 0.5));
        self.edge.iter_mut().for_each(|edge| edge.tune(700.0 + speed * 16.0, 0.7));
    }

    pub fn next(&mut self, state: &State) -> [f32; 2] {
        let quick = self.speed.to(state.speed) / 90.0;
        std::array::from_fn(|k| {
            let gust = (1.0 + 0.18 * self.gust[k].next()).clamp(0.4, 1.8);
            quick * quick * gust * (0.050 * self.rush[k].next() + 0.022 * quick * self.edge[k].next())
        })
    }
}

pub struct Shower {
    fall: Ease,
    wake: Ease,
    patter: [Hiss; 2],
    sheet: [Hiss; 2],
    swish: [Hiss; 2],
    gust: Wander,
}

impl Shower {
    pub fn new(rate: f32) -> Shower {
        Shower {
            fall: Ease::new(rate, 0.200),
            wake: Ease::new(rate, 0.080),
            patter: [Hiss::new(rate, 171, 3800.0, 0.6), Hiss::new(rate, 172, 3800.0, 0.6)],
            sheet: [Hiss::new(rate, 173, 900.0, 0.5), Hiss::new(rate, 174, 900.0, 0.5)],
            swish: [Hiss::new(rate, 175, 2300.0, 0.6), Hiss::new(rate, 176, 2300.0, 0.6)],
            gust: Wander::new(rate, 177, 0.8),
        }
    }

    pub fn next(&mut self, rain: f32, water: f32, speed: f32) -> [f32; 2] {
        let fall = self.fall.to(rain) * (1.0 + 0.2 * self.gust.next()).clamp(0.5, 1.5);
        let wake = self.wake.to((water * 2.5).min(1.0) * (speed / 60.0).min(1.3));
        std::array::from_fn(|k| fall * (0.018 * self.patter[k].next() + 0.022 * self.sheet[k].next()) + wake * 0.040 * self.swish[k].next())
    }
}

const PANELS: [(f32, f32); 4] = [(47.0, 0.26), (188.0, 0.09), (431.0, 0.06), (967.0, 0.035)];
const HARDEST: f32 = 18.0;
const FRESH: f32 = 0.5;

pub struct Crash {
    rate: f32,
    last: f32,
    body: Decay,
    shell: Decay,
    debris: Decay,
    panels: [Wave; 4],
    boom: Hiss,
    crunch: Hiss,
    grain: Wander,
    scrape: Ease,
    speed: Ease,
    metal: Hiss,
}

impl Crash {
    pub fn new(rate: f32) -> Crash {
        Crash {
            rate,
            last: 0.0,
            body: Decay::new(rate, 0.0015, 0.095),
            shell: Decay::new(rate, 0.0008, 0.050),
            debris: Decay::new(rate, 0.004, 0.170),
            panels: PANELS.map(|_| Wave::new(0.0)),
            boom: Hiss::new(rate, 171, 240.0, 0.6),
            crunch: Hiss::new(rate, 172, 2100.0, 0.7),
            grain: Wander::new(rate, 173, 55.0),
            scrape: Ease::new(rate, 0.030),
            speed: Ease::new(rate, 0.040),
            metal: Hiss::new(rate, 174, 1250.0, 1.2),
        }
    }

    pub fn strike(&mut self, impact: f32) {
        if impact > self.last + FRESH {
            let strength = (impact / HARDEST).min(1.0).powf(0.7);
            self.body.strike(strength);
            self.shell.strike(strength);
            self.debris.strike(strength);
        }
        self.last = impact;
    }

    pub fn next(&mut self, state: &State) -> f32 {
        let (body, shell, debris) = (self.body.next(), self.shell.next(), self.debris.next());
        let scrape = self.scrape.to((state.impact / 6.0).min(1.0)) * (self.speed.to(state.speed) / 40.0).min(1.0);
        let mut ring = 0.0;
        for (k, (panel, (hertz, gain))) in self.panels.iter_mut().zip(PANELS).enumerate() {
            ring += panel.sine(hertz / self.rate) * gain * if k == 0 { body } else { shell };
        }
        let grain = (0.8 + 0.7 * self.grain.next()).clamp(0.0, 2.5);
        ring + body * 0.17 * self.boom.next() + debris * grain * 0.10 * self.crunch.next() + scrape * grain * 0.06 * self.metal.next()
    }
}
