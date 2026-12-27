use crate::assist::Said;
use crate::probe::STAGES;
use crate::radio::Message;
use crate::canvas::{Area, Canvas, Face};
use crate::cockpit::{lights, Readout};
use crate::flow::ease;
use crate::assets::{Glyph, GLYPH_SIZES};
use crate::driver::LapTimer;
use crate::pads::Prompt;
use crate::haste::Speed;
use crate::race::{Flag, Order, Stop, Sector};
use crate::rules::{Verdict, WARNINGS};
use crate::sim::{Car, BRAKE_BALANCE, MAX_RPM};
use crate::track::Track;
use crate::tyres::Compound;
use bytemuck::{Pod, Zeroable};
use glam::Vec2;
use std::collections::HashMap;
use std::f32::consts::TAU;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct HudVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub colour: [f32; 4],
}

pub const PANEL_SIZE: Vec2 = Vec2::new(832.0, 480.0);

pub struct Hud {
    pub vertices: Vec<HudVertex>,
    pub panel: Vec<HudVertex>,
    pub miles: bool,
    pub tint: [f32; 3],
    pub code: String,
    pub written: Vec<(Area, String)>,
    pub captions: Vec<Caption>,
    tables: Vec<Vec<Glyph>>,
    size: Vec2,
    unit: f32,
    seen: f32,
    lean: f32,
    time: Option<f32>,
    step: f32,
    dark: f32,
    rows: HashMap<String, Runner>,
    notes: HashMap<&'static str, (f32, bool)>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Caption {
    pub text: String,
    pub at: Vec2,
    pub height: f32,
    pub align: f32,
    pub title: bool,
    pub colour: [f32; 4],
}

#[derive(Clone, Copy)]
struct Runner {
    y: f32,
    place: usize,
    gained: f32,
    since: f32,
}

const LEAN: f32 = 0.21;
const FEATHER: f32 = 1.0;
const ROW_RATE: f32 = 9.0;
const NOTE_SECONDS: f32 = 0.28;
const COUNTED: f32 = 3.0;
const SHADE: [f32; 4] = [0.0, 0.0, 0.0, 0.45];
const DARK_SECONDS: f32 = 1.4;
const LAMP_REACH: f32 = 2.2;
const LAMPS: [&str; 5] = ["lamp 1", "lamp 2", "lamp 3", "lamp 4", "lamp 5"];
const HOUSING: [f32; 4] = [0.0065, 0.007, 0.008, 1.0];
const METAL: [f32; 4] = [0.045, 0.048, 0.054, 1.0];
const EDGE: [f32; 4] = [0.13, 0.14, 0.15, 1.0];
const GAIN_SECONDS: f32 = 2.2;
const DARK: [f32; 4] = [0.003, 0.004, 0.006, 1.0];
const FULL_GAP: f32 = 0.6;
const TRACK: [f32; 4] = [0.05, 0.055, 0.065, 1.0];

fn light([r, g, b]: [f32; 3]) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn fade([r, g, b, a]: [f32; 4], share: f32) -> [f32; 4] {
    [r, g, b, a * share]
}

fn lifted(colour: [f32; 3]) -> [f32; 4] {
    let short = (0.12 - light(colour)).max(0.0) / 0.7;
    let [r, g, b] = colour.map(|c| c + (1.0 - c) * short);
    [r, g, b, 1.0]
}

const WHITE: [f32; 4] = [0.92, 0.93, 0.95, 1.0];
const MUTED: [f32; 4] = [0.50, 0.53, 0.57, 1.0];
const PANEL: [f32; 4] = [0.0016, 0.0016, 0.0016, 0.97];
const BRAKED: [f32; 4] = [0.10, 0.36, 0.72, 1.0];
const CALL_HEIGHT: f32 = 0.31;
const SIGNAL: [f32; 4] = [0.85, 0.07, 0.02, 1.0];
const GREEN: [f32; 4] = [0.05, 0.62, 0.20, 1.0];
const AMBER: [f32; 4] = [0.85, 0.42, 0.02, 1.0];
const PURPLE: [f32; 4] = [0.55, 0.16, 0.95, 1.0];
const YELLOW: [f32; 4] = [0.95, 0.75, 0.02, 1.0];
const SLOWER: f32 = 1.5;
const BLUE: [f32; 4] = [0.08, 0.20, 0.90, 1.0];

fn breadth(letter: char) -> f32 {
    match letter {
        ' ' => 0.235,
        '.' | ',' | ':' | '/' | 'I' => 0.32,
        c if c.is_ascii() => 0.65,
        _ => 0.864,
    }
}

fn signs(car: &Car) -> [(&'static str, bool); 2] {
    [("WING", car.wing > 0.5), ("OVERTAKE", car.chasing && car.boost > 0.0)]
}

pub fn clock(seconds: f32) -> String {
    let millis = (seconds * 1000.0) as u32;
    format!("{}:{:02}.{:03}", millis / 60_000, millis / 1000 % 60, millis % 1000)
}

pub fn rubber(compound: Compound) -> [f32; 4] {
    [[1.0, 0.14, 0.10, 1.0], [0.95, 0.62, 0.02, 1.0], WHITE, [0.10, 0.72, 0.22, 1.0], [0.10, 0.42, 1.0, 1.0]][compound.index()]
}

fn warmth(compound: Compound, heat: f32) -> [f32; 4] {
    let [low, high] = compound.comfort();
    match heat {
        h if h < low - 8.0 => BLUE,
        h if h < high + 6.0 => GREEN,
        h if h < high + 20.0 => AMBER,
        _ => SIGNAL,
    }
}

pub struct Status<'a> {
    pub car: &'a Car,
    pub track: &'a Track,
    pub timer: &'a LapTimer,
    pub fps: Option<f32>,
    pub costs: Option<&'a [f32; STAGES.len()]>,
    pub note: Option<&'a str>,
    pub radio: Option<&'a Message>,
    pub prompt: Option<&'a Prompt>,
    pub inside: bool,
    pub televised: bool,
    pub board: Option<&'a Board>,
    pub slowing: f32,
    pub helping: bool,
    pub said: Said,
    pub brake_key: &'a str,
    pub seconds: f32,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub code: String,
    pub team: usize,
    pub colour: [f32; 3],
    pub gap: f32,
    pub lapped: u32,
    pub place: Vec2,
    pub player: bool,
    pub nemesis: bool,
    pub finished: bool,
    pub compound: Option<Compound>,
    pub time: Option<f32>,
    pub pitting: bool,
    pub penalty: f32,
    pub out: bool,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct PitCall {
    pub call: Option<Compound>,
    pub away: Option<f32>,
    pub service: Option<f32>,
    pub beside: Option<crate::race::Aside>,
    pub inside: bool,
    pub limited: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Briefing {
    pub first: f32,
    pub middle: f32,
    pub own: Option<f32>,
    pub optional: bool,
}

#[derive(Clone, Debug)]
pub struct Board {
    pub rows: Vec<Row>,
    pub pit: PitCall,
    pub verdict: Option<Verdict>,
    pub qualifying: bool,
    pub waiting: Option<f32>,
    pub briefing: Option<Briefing>,
    pub handover: Option<f32>,
    pub driven: bool,
    pub order: Option<Order>,
    pub stop: Option<Stop>,
    pub speed: Option<Speed>,
    pub sector: Option<Sector>,
    pub lap: u32,
    pub laps: u32,
    pub lights: f32,
    pub grid: bool,
    pub over: bool,
    pub done: bool,
    pub free: bool,
    pub flag: Option<Flag>,
    pub allowed: Option<f32>,
    pub level: f32,
    pub pit_key: &'static str,
    pub go_key: &'static str,
    pub order_keys: [&'static str; 2],
    pub sign: Option<Sign>,
    pub duel: Option<Beside>,
}

#[derive(Clone, Default, Debug)]
pub struct Beside {
    pub code: String,
    pub ahead: bool,
    pub gaps: [f32; 2],
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Sign {
    pub rain: f32,
    pub water: f32,
    pub turn: Option<f32>,
}

impl Sign {
    fn sky(&self) -> String {
        let word = if self.rain > 0.6 { "강함" } else if self.rain > 0.05 { "약함" } else { "없음" };
        match self.turn {
            Some(seconds) if self.rain > 0.05 => format!("{:.0}분 뒤 그침", (seconds / 60.0).ceil()),
            Some(seconds) => format!("{:.0}분 뒤", (seconds / 60.0).ceil()),
            None => word.into(),
        }
    }

    fn ground(&self) -> &'static str {
        if self.water > 0.55 { "흠뻑 젖음" } else if self.water > 0.12 { "젖음" } else if self.water > 0.02 { "축축함" } else { "마름" }
    }
}

const AROUND: usize = 5;
const MILES: f32 = 0.621_371_2;

impl Hud {
    fn speed(&self, car: &Car) -> (String, &'static str) {
        let (scale, unit) = if self.miles { (MILES, "MPH") } else { (1.0, "KM/H") };
        (format!("{:.0}", car.speed_kph() * scale), unit)
    }

    pub fn new(tables: Vec<Vec<Glyph>>) -> Hud {
        Hud {
            vertices: Vec::new(),
            panel: Vec::new(),
            miles: false,
            tint: [0.85, 0.07, 0.02],
            code: String::new(),
            written: Vec::new(),
            captions: Vec::new(),
            tables,
            size: Vec2::ONE,
            unit: 1.0,
            seen: 1.0,
            lean: 0.0,
            time: None,
            step: 0.0,
            dark: DARK_SECONDS,
            rows: HashMap::new(),
            notes: HashMap::new(),
        }
    }

    fn quad(&mut self, corners: [Vec2; 4], uv: [Vec2; 4], colour: [f32; 4]) {
        for i in [0, 1, 2, 0, 2, 3] {
            self.vertices.push(HudVertex { pos: corners[i].into(), uv: uv[i].into(), colour: fade(colour, self.seen) });
        }
    }

    fn blend(&mut self, corners: [Vec2; 4], colours: [[f32; 4]; 4]) {
        for i in [0, 1, 2, 0, 2, 3] {
            self.vertices.push(HudVertex { pos: corners[i].into(), uv: [-1.0; 2], colour: fade(colours[i], self.seen) });
        }
    }

    fn poly(&mut self, points: &[Vec2], colour: [f32; 4]) {
        let n = points.len();
        let turn: f32 = (0..n).map(|k| points[k].perp_dot(points[(k + 1) % n])).sum();
        let out = |k: usize| {
            let edge = |k: usize| (points[(k + 1) % n] - points[k % n]).normalize_or_zero().perp() * -turn.signum();
            let (before, after) = (edge(k + n - 1), edge(k));
            let middle = (before + after).normalize_or(after);
            points[k] + middle * FEATHER / middle.dot(after).max(0.5)
        };
        let clear = fade(colour, 0.0);
        for k in 1..n - 1 {
            for p in [points[0], points[k], points[k + 1]] {
                self.vertices.push(HudVertex { pos: p.into(), uv: [-1.0; 2], colour: fade(colour, self.seen) });
            }
        }
        for k in 0..n {
            let next = (k + 1) % n;
            self.blend([points[k], points[next], out(next), out(k)], [colour, colour, clear, clear]);
        }
    }

    fn slant(&mut self, x: f32, y: f32, w: f32, h: f32, colour: [f32; 4]) {
        let over = h * LEAN;
        self.poly(&[Vec2::new(x + over, y), Vec2::new(x + w + over, y), Vec2::new(x + w, y + h), Vec2::new(x, y + h)], colour);
    }

    fn disc(&mut self, middle: Vec2, radius: f32, colour: [f32; 4]) {
        let points: Vec<Vec2> = (0..24).map(|k| middle + Vec2::from_angle(k as f32 / 24.0 * TAU) * radius).collect();
        self.poly(&points, colour);
    }

    fn arc(&mut self, middle: Vec2, radius: f32, width: f32, from: f32, to: f32, colour: [f32; 4]) {
        let steps = ((to - from).abs() * radius.sqrt() * 1.6).ceil().max(1.0) as usize;
        let clear = fade(colour, 0.0);
        let half = width * 0.5;
        for k in 0..steps {
            let [a, b] = [k, k + 1].map(|k| Vec2::from_angle(from + (to - from) * k as f32 / steps as f32));
            for (low, high, tones) in [(-half, half, [colour, colour]), (half, half + FEATHER, [colour, clear]), (-half - FEATHER, -half, [clear, colour])] {
                let at = |way: Vec2, out: f32| middle + way * (radius + out);
                self.blend([at(a, low), at(b, low), at(b, high), at(a, high)], [tones[0], tones[0], tones[1], tones[1]]);
            }
        }
    }

    fn arrive(&mut self, key: &'static str) -> f32 {
        let fresh = self.time.is_none();
        let step = self.step;
        let (age, kept) = self.notes.entry(key).or_insert((if fresh { NOTE_SECONDS } else { 0.0 }, true));
        *kept = true;
        *age += step;
        ease(*age / NOTE_SECONDS)
    }

    fn own(&self) -> [f32; 4] {
        lifted(self.tint)
    }

    fn ink(&self) -> [f32; 4] {
        if light(self.tint) > 0.20 { DARK } else { WHITE }
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, colour: [f32; 4]) {
        let corners = [Vec2::new(x, y), Vec2::new(x + w, y), Vec2::new(x + w, y + h), Vec2::new(x, y + h)];
        self.quad(corners, [Vec2::splat(-1.0); 4], colour);
    }

    fn line(&mut self, a: Vec2, b: Vec2, width: f32, colour: [f32; 4]) {
        let side = (b - a).normalize_or(Vec2::X).perp() * width * 0.5;
        self.quad([a + side, b + side, b - side, a - side], [Vec2::splat(-1.0); 4], colour);
    }

    fn width(&self, text: &str, face: usize, height: f32) -> f32 {
        if !text.is_ascii() {
            return text.chars().map(|c| breadth(c) * height).sum();
        }
        let scale = height / GLYPH_SIZES[face];
        text.bytes().map(|c| self.tables[face][(c.clamp(32, 126) - 32) as usize].advance * scale).sum()
    }

    fn text(&mut self, text: &str, x: f32, baseline: f32, face: usize, height: f32, align: f32, colour: [f32; 4]) {
        let scale = height / GLYPH_SIZES[face];
        let wide = self.width(text, face, height);
        let mut pen = Vec2::new(x - wide * align, baseline);
        let tall = height * 0.72;
        self.written.push((Area::new(pen.x, baseline - tall, wide, tall), text.into()));
        if !text.is_ascii() {
            self.captions.push(Caption { text: text.into(), at: Vec2::new(x, baseline), height, align, title: face > 0, colour: fade(colour, self.seen) });
            return;
        }
        for c in text.bytes() {
            let glyph = self.tables[face][(c.clamp(32, 126) - 32) as usize];
            let low = pen + glyph.offset * scale;
            let high = low + glyph.size * scale;
            let (above, below) = ((baseline - low.y) * self.lean, (baseline - high.y) * self.lean);
            let corners = [Vec2::new(low.x + above, low.y), Vec2::new(high.x + above, low.y), Vec2::new(high.x + below, high.y), Vec2::new(low.x + below, high.y)];
            let uv = [glyph.low, Vec2::new(glyph.high.x, glyph.low.y), glyph.high, Vec2::new(glyph.low.x, glyph.high.y)];
            self.quad(corners, uv, colour);
            pen.x += glyph.advance * scale;
        }
    }

    pub fn clear(&mut self) {
        self.vertices.clear();
        self.written.clear();
        self.captions.clear();
    }

    pub fn caption(&self, canvas: &mut Canvas) {
        for caption in &self.captions {
            let face = if caption.title { Face::Title } else { Face::Text };
            canvas.text(&caption.text, caption.at, face, caption.height, caption.align, caption.colour);
        }
    }

    pub fn build(&mut self, size: Vec2, status: &Status) {
        self.clear();
        self.size = size;
        self.unit = (size / Vec2::new(1500.0, 1080.0)).min_element();
        let gone = self.time.map_or(0.0, |time| status.seconds - time);
        if !(0.0..1.0).contains(&gone) {
            self.time = None;
            self.rows.clear();
            self.notes.clear();
            self.dark = DARK_SECONDS;
        }
        self.step = gone.clamp(0.0, 0.1);
        self.timing(status);
        if !status.televised && status.board.is_none_or(|board| board.lights <= 0.0 && self.dark >= DARK_SECONDS && !board.over && !board.done) {
            self.delta(status.timer);
        }
        if status.televised {
            self.plate(status);
        } else {
            if !status.inside && status.board.is_none_or(|board| board.pit.service.is_none()) {
                self.dash(status.car);
            }
            self.brake(status.slowing, status.helping, status.said, status.brake_key);
        }
        self.map(status);
        if let Some(board) = status.board {
            match &board.briefing {
                Some(briefing) => self.briefing(board, briefing),
                None => self.standings(board, status.inside),
            }
            self.start(board);
            let below = self.session(board);
            let below = self.pit_call(&board.pit, below);
            let below = self.flag(board.flag, board.allowed, below);
            self.verdict(board, below);
            if let Some(order) = board.order.filter(|_| board.pit.service.is_none() && board.briefing.is_none()) {
                self.order(order, board.order_keys, if status.televised { 215.0 } else { 306.0 }, board.stop, board.speed.is_some());
            } else if let Some(stop) = board.stop.filter(|_| board.pit.service.is_none() && board.pit.call.is_none() && board.briefing.is_none()) {
                let y = self.foot(if status.televised { 215.0 } else { 306.0 }, 70.0);
                self.stop(stop, y);
            }
            if let Some(speed) = board.speed.filter(|_| board.pit.service.is_none() && board.briefing.is_none()) {
                self.haste(speed, board.go_key, if status.televised { 215.0 } else { 306.0 });
            }
            if !status.televised {
                let top = self.tyres(status.car, board.sign.as_ref());
                if let Some(duel) = board.duel.as_ref().filter(|_| board.pit.service.is_none()) {
                    self.duel(duel, top);
                }
            }
        }
        let u = self.unit;
        if let Some(fps) = status.fps {
            self.text(&format!("{fps:.0} FPS"), size.x - 24.0 * u, 34.0 * u, 0, 20.0 * u, 1.0, MUTED);
        }
        if let Some(costs) = status.costs {
            self.stages(costs);
        }
        if let Some(message) = status.radio {
            self.radio(message, status.costs.is_some());
        }
        if let Some(note) = status.note {
            let height = 34.0 * u * (size.x * 0.90 / self.width(note, 1, 34.0 * u)).min(1.0);
            let wide = self.width(note, 1, height) + 48.0 * u;
            let y = size.y * 0.30;
            self.slant(size.x * 0.5 - wide * 0.5, y - height * 1.2, wide, height * 1.8, PANEL);
            self.text(note, size.x * 0.5, y, 1, height, 0.5, WHITE);
        }
        if let Some(prompt) = status.prompt {
            self.setup(prompt);
        }
        self.time = Some(status.seconds);
        self.notes.retain(|_, (_, kept)| std::mem::take(kept));
    }

    pub fn display(&mut self, car: &Car, timer: &LapTimer) {
        let kept = std::mem::take(&mut self.vertices);
        let read = Readout::new(car, timer);
        let (w, h) = PANEL_SIZE.into();
        let line = [0.10, 0.11, 0.13, 1.0];
        let shift = lights(car.rpm) >= 1.0;
        self.rect(0.0, 0.0, w, h, [0.002, 0.002, 0.003, 1.0]);
        self.rect(0.0, 0.0, w, 74.0, [0.012, 0.014, 0.018, 1.0]);
        self.text(&read.lap, 20.0, 55.0, 2, 50.0, 0.0, WHITE);
        let colour = if timer.valid || timer.lap == 0 { WHITE } else { AMBER };
        self.text(&read.current, w - 20.0, 56.0, 2, 54.0, 1.0, colour);
        self.rect(0.0, 74.0, w, 3.0, line);
        self.rect(296.0, 77.0, 240.0, 266.0, if shift { SIGNAL } else { [0.030, 0.033, 0.040, 1.0] });
        self.text(&read.gear, w * 0.5, 306.0, 2, 290.0, 0.5, WHITE);
        let (speed, unit) = self.speed(car);
        self.text(&speed, 272.0, 184.0, 2, 118.0, 1.0, WHITE);
        self.text(unit, 272.0, 228.0, 1, 34.0, 1.0, MUTED);
        for (k, (label, share, colour)) in [("BAT", car.charge, BLUE), ("BST", car.boost / car.tune.surge, PURPLE)].into_iter().enumerate() {
            let (y, share) = (92.0 + k as f32 * 82.0, share.clamp(0.0, 1.0));
            let hot = k == 1 && car.controls.boost && share > 0.0;
            self.text(label, 560.0, y + 34.0, 1, 34.0, 0.0, if hot { WHITE } else { MUTED });
            self.text(&format!("{:.0}%", share * 100.0), 808.0, y + 34.0, 2, 46.0, 1.0, WHITE);
            self.rect(560.0, y + 44.0, 248.0, 20.0, line);
            self.rect(560.0, y + 44.0, 248.0 * share, 20.0, if hot { WHITE } else { colour });
        }
        for (k, (label, lit)) in signs(car).into_iter().enumerate() {
            let x = 262.0 + k as f32 * 116.0;
            self.rect(x, 18.0, if k == 0 { 104.0 } else { 178.0 }, 40.0, if lit { GREEN } else { line });
            self.text(label, x + if k == 0 { 52.0 } else { 89.0 }, 47.0, 1, 30.0, 0.5, if lit { WHITE } else { MUTED });
        }
        for (k, (value, colour)) in [(car.controls.throttle, GREEN), (car.controls.brake, SIGNAL)].into_iter().enumerate() {
            let x = 24.0 + k as f32 * 536.0;
            self.rect(x, 262.0, 248.0, 34.0, line);
            self.rect(x, 262.0, 248.0 * value.clamp(0.0, 1.0), 34.0, colour);
            self.text(["THR", "BRK"][k], x, 334.0, 1, 30.0, 0.0, MUTED);
        }
        self.text(&format!("BB {:.1}", (BRAKE_BALANCE + car.tune.balance) * 100.0), 808.0, 334.0, 1, 34.0, 1.0, AMBER);
        self.rect(0.0, 343.0, w, 3.0, line);
        for (k, (label, value, colour)) in [("LAST", &read.last, WHITE), ("BEST", &read.best, PURPLE)].into_iter().enumerate() {
            let x = k as f32 * w * 0.5;
            self.text(label, x + 24.0, 388.0, 1, 34.0, 0.0, MUTED);
            self.text(value, x + 392.0, 450.0, 2, 74.0, 1.0, colour);
        }
        self.rect(w * 0.5 - 1.0, 346.0, 3.0, h - 346.0, line);
        self.panel = std::mem::replace(&mut self.vertices, kept);
    }

    fn setup(&mut self, prompt: &Prompt) {
        let u = self.unit;
        let (w, h) = ((1060.0 * u).min(self.size.x * 0.96), 230.0 * u);
        let (x, y) = ((self.size.x - w) * 0.5, self.size.y * 0.34);
        let middle = self.size.x * 0.5;
        let fit = |text: f32, height: f32| height * (w * 0.92 / text).min(1.0);
        self.rect(0.0, 0.0, self.size.x, self.size.y, [0.0, 0.0, 0.0, 0.45]);
        self.rect(x, y, w, h, [0.004, 0.006, 0.010, 0.985]);
        self.rect(x, y, w, 4.0 * u, SIGNAL);
        self.text(&format!("조작 장치 설정   {} / {}", prompt.step, prompt.steps), middle, y + 48.0 * u, 0, 26.0 * u, 0.5, MUTED);
        let height = fit(self.width(prompt.text, 1, 42.0 * u), 42.0 * u);
        self.text(prompt.text, middle, y + 116.0 * u, 1, height, 0.5, WHITE);
        self.rect(x + 40.0 * u, y + 146.0 * u, w - 80.0 * u, 12.0 * u, [0.05, 0.055, 0.065, 1.0]);
        self.rect(x + 40.0 * u, y + 146.0 * u, (w - 80.0 * u) * prompt.held, 12.0 * u, GREEN);
        self.text("Esc 취소     F2 처음부터     Enter 이 버튼 건너뛰기", middle, y + 204.0 * u, 0, 22.0 * u, 0.5, MUTED);
    }

    fn timing(&mut self, status: &Status) {
        let u = self.unit;
        let (x, y, w) = (36.0 * u, 34.0 * u, 300.0 * u);
        let (own, ink) = (self.own(), self.ink());
        let head = 46.0 * u;
        let over = head * LEAN;
        let title = match status.board {
            Some(board) if board.qualifying => "QUALIFYING".to_string(),
            Some(board) => format!("LAP {}/{}", board.lap.max(1), board.laps),
            None => format!("LAP {}", status.timer.lap.max(1)),
        };
        self.lean = LEAN;
        let wide = self.width(&title, 1, 30.0 * u) + 30.0 * u;
        self.lean = 0.0;
        self.poly(&[Vec2::new(x, y), Vec2::new(x + w, y), Vec2::new(x + w, y + 104.0 * u), Vec2::new(x, y + 104.0 * u)], PANEL);
        self.poly(&[Vec2::new(x, y), Vec2::new(x + wide + over, y), Vec2::new(x + wide, y + head), Vec2::new(x, y + head)], own);
        self.lean = LEAN;
        self.text(&title, x + 14.0 * u, y + 34.0 * u, 1, 30.0 * u, 0.0, ink);
        self.lean = 0.0;
        let colour = if status.timer.valid || status.timer.lap == 0 { WHITE } else { AMBER };
        let room = w - wide - over - 26.0 * u;
        let shown = clock(status.timer.current);
        let height = (31.0 * u).min(31.0 * u * room / self.width(&shown, 1, 31.0 * u));
        self.text(&shown, x + w - 14.0 * u, y + 34.0 * u, 1, height, 1.0, colour);
        for (k, (label, value, colour)) in [("LAST", status.timer.last, WHITE), ("BEST", status.timer.best, PURPLE)].into_iter().enumerate() {
            let left = x + (14.0 + k as f32 * 146.0) * u;
            self.text(label, left, y + 66.0 * u, 0, 16.0 * u, 0.0, MUTED);
            let shown = value.map_or("-:--.---".to_string(), clock);
            self.text(&shown, left, y + 92.0 * u, 1, 25.0 * u, 0.0, if value.is_some() { colour } else { MUTED });
        }
    }

    fn radio(&mut self, message: &Message, lower: bool) {
        let u = self.unit;
        let height = 27.0 * u;
        let w = self.width(&message.text, 1, height) + 100.0 * u;
        let (own, ink) = (self.own(), self.ink());
        let share = ease(message.age * 3.5);
        let slide = (1.0 - share) * w;
        let (x, y) = (self.size.x - 30.0 * u - w + slide, if lower { 300.0 } else { 56.0 } * u);
        self.slant(x, y, w, 76.0 * u, PANEL);
        self.slant(x - 8.0 * u, y, 56.0 * u, 76.0 * u, own);
        for k in 0..5 {
            let tall = (10.0 + 26.0 * (message.age * (7.0 + k as f32 * 1.7) + k as f32 * 1.9).sin().abs() * (1.0 - message.age * 0.22).max(0.12)) * u;
            self.slant(x + (13.0 + k as f32 * 7.0) * u, y + 38.0 * u - tall * 0.5, 4.0 * u, tall, ink);
        }
        self.text("엔지니어", x + 72.0 * u, y + 27.0 * u, 0, 17.0 * u, 0.0, MUTED);
        self.text(&message.text, x + 68.0 * u, y + 59.0 * u, 1, height, 0.0, WHITE);
    }

    fn stages(&mut self, costs: &[f32; STAGES.len()]) {
        let u = self.unit;
        let (w, row) = (250.0 * u, 26.0 * u);
        let (x, y) = (self.size.x - 24.0 * u - w, 52.0 * u);
        self.rect(x, y, w, row * (STAGES.len() as f32 + 1.6), PANEL);
        let rows = STAGES.iter().copied().zip(costs.iter().copied()).chain([("GPU", costs.iter().sum())]);
        for (k, (name, cost)) in rows.enumerate() {
            let base = y + row * (k as f32 + 1.0);
            self.text(name, x + 14.0 * u, base, 0, 18.0 * u, 0.0, MUTED);
            self.text(&format!("{cost:.2} MS"), x + w - 14.0 * u, base, 0, 18.0 * u, 1.0, WHITE);
        }
    }

    fn standings(&mut self, board: &Board, inside: bool) {
        let u = self.unit;
        let (x, y, w, row) = (36.0 * u, 146.0 * u, 300.0 * u, 30.0 * u);
        let own = board.rows.iter().position(|row| row.player).unwrap_or(0);
        let count = if inside { AROUND.min(board.rows.len()) } else { board.rows.len() };
        let first = if inside { own.saturating_sub(AROUND / 2).min(board.rows.len() - count) } else { 0 };
        let codes: Vec<&String> = board.rows[first..first + count].iter().map(|row| &row.code).collect();
        self.rows.retain(|code, _| codes.contains(&code));
        self.rect(x, y, w, row * count as f32, PANEL);
        let step = self.step;
        let mut order: Vec<usize> = (first..first + count).collect();
        order.sort_by_key(|k| board.rows[*k].player);
        for k in order {
            let entry = &board.rows[k];
            let goal = (k - first) as f32 * 30.0;
            let runner = self.rows.entry(entry.code.clone()).or_insert(Runner { y: goal, place: k, gained: 0.0, since: GAIN_SECONDS });
            if runner.place != k {
                (runner.gained, runner.since) = (runner.place as f32 - k as f32, 0.0);
                runner.place = k;
            }
            runner.since += step;
            runner.y += (goal - runner.y) * (1.0 - (-step * ROW_RATE).exp());
            let Runner { y: at, gained, since, .. } = *runner;
            let top = y + at * u;
            let base = top + 22.0 * u;
            let news = if board.qualifying { 0.0 } else { (1.0 - since / GAIN_SECONDS).max(0.0) };
            let change = if gained > 0.0 { GREEN } else { SIGNAL };
            let (mut main, mut soft) = (WHITE, MUTED);
            if entry.player {
                let own = self.own();
                self.poly(&[Vec2::new(x, top), Vec2::new(x + w + 14.0 * u, top), Vec2::new(x + w + (14.0 - 30.0 * LEAN) * u, top + row), Vec2::new(x, top + row)], own);
                (main, soft) = (self.ink(), self.ink());
            } else if news > 0.0 {
                self.rect(x, top, w, row, fade(change, news * 0.42));
            }
            if news > 0.0 {
                let (middle, way) = (Vec2::new(x + w + 30.0 * u, top + row * 0.5), if gained > 0.0 { -1.0 } else { 1.0 });
                self.poly(&[middle + Vec2::new(-8.0, -way * 6.0) * u, middle + Vec2::new(8.0, -way * 6.0) * u, middle + Vec2::new(0.0, way * 7.0) * u], fade(change, (news * 3.0).min(1.0)));
            }
            self.text(&format!("{}", k + 1), x + 38.0 * u, base, 1, 21.0 * u, 1.0, main);
            self.slant(x + 47.0 * u, top + 6.0 * u, 5.0 * u, row - 12.0 * u, if entry.player { main } else { lifted(entry.colour) });
            self.text(&entry.code, x + 64.0 * u, base, 1, 21.0 * u, 0.0, main);
            if entry.nemesis {
                self.poly(&[Vec2::new(x - 9.0 * u, top + 8.0 * u), Vec2::new(x, top + row * 0.5), Vec2::new(x - 9.0 * u, top + row - 8.0 * u)], AMBER);
            }
            if let Some(compound) = entry.compound.filter(|_| !board.qualifying) {
                let middle = Vec2::new(x + 132.0 * u, top + row * 0.5);
                self.disc(middle, 13.0 * u, DARK);
                self.arc(middle, 11.5 * u, 2.4 * u, 0.0, TAU, rubber(compound));
                self.text(compound.letter(), middle.x, middle.y + 6.2 * u, 1, 18.0 * u, 0.5, WHITE);
            }
            if entry.penalty > 0.0 {
                self.text(&format!("+{:.0}S", entry.penalty), x + 194.0 * u, base, 0, 17.0 * u, 1.0, if entry.player { soft } else { AMBER });
            }
            let gap = if board.qualifying { entry.time.map_or("-".to_string(), |time| if k == 0 { clock(time) } else { format!("+{:.3}", entry.gap) }) } else if board.grid { String::new() } else if entry.out { "OUT".to_string() } else if entry.pitting { "PIT".to_string() } else if k == 0 { (if entry.finished { "WINNER" } else { "LEADER" }).to_string() } else if entry.lapped > 0 { format!("+{} LAP", entry.lapped) } else { format!("+{:.1}", entry.gap) };
            self.text(&gap, x + 286.0 * u, base, 0, 20.0 * u, 1.0, if entry.player { main } else if entry.finished { GREEN } else { soft });
        }
    }

    fn signal(&mut self, lit: f32) {
        self.dark = if lit > 0.0 { 0.0 } else { self.dark + self.step };
        if self.dark >= DARK_SECONDS {
            return;
        }
        let u = self.unit;
        let middle = self.size.x * 0.5;
        let away = ease(((self.dark - DARK_SECONDS + 0.4) / 0.4).clamp(0.0, 1.0));
        let lift = (1.0 - self.arrive("lights")).max(away) * 160.0 * u;
        let (step, half, top, low) = (74.0 * u, 29.0 * u, 34.0 * u - lift, 142.0 * u - lift);
        for x in [-2.0, 2.0] {
            self.rect(middle + x * step - 3.0 * u, -lift, 6.0 * u, 34.0 * u, METAL);
        }
        self.rect(middle - step * 2.5, 20.0 * u - lift, step * 5.0, 9.0 * u, METAL);
        self.rect(middle - step * 2.5, 20.0 * u - lift, step * 5.0, 1.5 * u, EDGE);
        for k in 0..5 {
            let x = middle + (k as f32 - 2.0) * step;
            let level = if lit > k as f32 { (self.arrive(LAMPS[k]) * 2.5).min(1.0) } else { 0.0 };
            let box_at = |grow: f32, cut: f32| {
                let (w, a, b) = (half + grow, top - grow, low + grow);
                [(cut - w, a), (w - cut, a), (w, a + cut), (w, b - cut), (w - cut, b), (cut - w, b), (-w, b - cut), (-w, a + cut)].map(|(dx, y)| Vec2::new(x + dx, y))
            };
            self.rect(x - 4.0 * u, 27.0 * u - lift, 8.0 * u, 8.0 * u, METAL);
            self.poly(&box_at(2.0 * u, 9.0 * u), EDGE);
            self.poly(&box_at(0.0, 8.0 * u), HOUSING);
            for row in [0.27, 0.73] {
                let at = Vec2::new(x, top + (low - top) * row);
                let reach = 21.0 * u * LAMP_REACH;
                let corner = |x: f32, y: f32| (at + Vec2::new(x, y) * reach, Vec2::new(x * LAMP_REACH - 10.0, y * LAMP_REACH));
                let all = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
                self.quad(all.map(|c| c.0), all.map(|c| c.1), [level, 0.0, 0.0, 1.0]);
            }
        }
    }

    fn start(&mut self, board: &Board) {
        let u = self.unit;
        let middle = self.size.x * 0.5;
        self.signal(board.lights);
        if (board.over || board.done) && !board.qualifying {
            let place = board.rows.iter().position(|r| r.player).map_or(0, |k| k + 1);
            let share = self.arrive("over");
            let (own, ink) = (self.own(), self.ink());
            let (w, y) = (760.0 * u, self.size.y * 0.30);
            let x = middle - w * 0.5 - (1.0 - share) * self.size.x * 0.4;
            self.seen = share;
            self.slant(x, y, w, 128.0 * u, PANEL);
            self.slant(x, y, 236.0 * u, 128.0 * u, own);
            self.lean = LEAN;
            self.text(&format!("P{place}"), x + 122.0 * u, y + 101.0 * u, 2, 104.0 * u, 0.5, ink);
            let finished = board.rows.get(place.wrapping_sub(1)).is_none_or(|row| row.finished);
            self.text(if finished { "완주" } else { "경기 종료" }, x + 280.0 * u, y + 72.0 * u, 1, 60.0 * u, 0.0, WHITE);
            self.lean = 0.0;
            let next = match (board.over, board.free) {
                (false, _) => "결과로 건너뛰기",
                (true, true) if board.go_key == "Enter" => "결과 보기     N 새 레이스",
                (true, _) => "결과 보기",
            };
            self.text(&format!("{} {next}", board.go_key), x + 272.0 * u, y + 108.0 * u, 0, 24.0 * u, 0.0, MUTED);
            self.seen = 1.0;
        }
    }

    fn banner(&mut self, key: &'static str, top: f32, colour: [f32; 4], title: &str, note: Option<&str>) -> f32 {
        let u = self.unit;
        let share = self.arrive(key);
        let tall = if note.is_some() { 92.0 } else { 58.0 } * u;
        let w = self.width(title, 1, 38.0 * u).max(note.map_or(0.0, |note| self.width(note, 0, 23.0 * u))) + 84.0 * u;
        let (middle, y) = (self.size.x * 0.5, top - (1.0 - share) * 46.0 * u);
        self.seen = share;
        self.slant(middle - w * 0.5, y, w, tall, PANEL);
        self.slant(middle - w * 0.5 - 10.0 * u, y, 14.0 * u, tall, colour);
        self.slant(middle + w * 0.5 - 4.0 * u, y, 14.0 * u, tall, colour);
        self.text(title, middle, y + 43.0 * u, 1, 38.0 * u, 0.5, WHITE);
        if let Some(note) = note {
            self.text(note, middle, y + 77.0 * u, 0, 23.0 * u, 0.5, MUTED);
        }
        self.seen = 1.0;
        top + tall + 10.0 * u
    }

    fn briefing(&mut self, board: &Board, briefing: &Briefing) {
        let u = self.unit;
        let (w, h) = (980.0 * u, 420.0 * u);
        let (x, y) = ((self.size.x - w) * 0.5, self.size.y * 0.5 - h * 0.5);
        let own = self.own();
        self.seen = self.arrive("briefing");
        self.rect(0.0, 0.0, self.size.x, self.size.y, SHADE);
        self.rect(x, y, w, h, PANEL);
        self.rect(x, y, 10.0 * u, h, own);
        let left = x + 56.0 * u;
        self.text("예선", left, y + 88.0 * u, 2, 74.0 * u, 0.0, WHITE);
        self.text("출발선부터 한 바퀴를 재서, 빠른 순서대로 결승 자리를 정합니다.", left, y + 138.0 * u, 0, 27.0 * u, 0.0, WHITE);
        let who = if board.driven { "자동 운전이 켜져 있어 차가 끝까지 스스로 달립니다." } else { "출발선까지는 차가 스스로 달리고, 3초를 센 뒤 운전을 넘겨줍니다." };
        self.text(who, left, y + 176.0 * u, 0, 27.0 * u, 0.0, WHITE);
        let figures = [("예상 1위", Some(briefing.first)), ("예상 중간", Some(briefing.middle)), ("내 최고 기록", briefing.own)];
        for (k, (name, time)) in figures.into_iter().enumerate() {
            let at = left + k as f32 * 292.0 * u;
            self.text(name, at, y + 236.0 * u, 0, 23.0 * u, 0.0, MUTED);
            let told = time.filter(|time| *time > 0.0).map_or("--".into(), clock);
            self.text(&told, at, y + 288.0 * u, 1, 46.0 * u, 0.0, if k == 0 { PURPLE } else { WHITE });
        }
        self.rect(left, y + 322.0 * u, w - 112.0 * u, 2.0 * u, EDGE);
        let skip = if briefing.optional { format!("     {} 예선 건너뛰기", board.pit_key) } else { String::new() };
        self.text(&format!("{} 시작{skip}", board.go_key), left, y + 374.0 * u, 1, 32.0 * u, 0.0, WHITE);
        let wait = board.waiting.unwrap_or(0.0).ceil();
        self.text(&format!("{wait:.0}초 뒤 자동으로 시작"), x + w - 56.0 * u, y + 374.0 * u, 0, 23.0 * u, 1.0, MUTED);
        self.seen = 1.0;
    }

    fn hand_over(&mut self, left: f32, driven: bool, top: f32) -> f32 {
        let dark = 1.0 - self.arrive("rolling");
        if dark > 0.0 {
            self.rect(0.0, 0.0, self.size.x, self.size.y, [0.0, 0.0, 0.0, dark]);
        }
        let (title, note) = match (left > 0.0, driven) {
            (true, false) => ("곧 운전을 넘겨드립니다", "차가 출발선까지 스스로 달립니다"),
            (true, true) => ("출발선으로 가는 중", "자동 운전으로 달립니다"),
            (false, false) => ("직접 운전하세요", "기록을 재고 있습니다"),
            (false, true) => ("기록을 재고 있습니다", "자동 운전으로 달립니다"),
        };
        if left > 0.0 && left <= COUNTED {
            let count = left.ceil();
            let size = (150.0 + 60.0 * (left - count + 1.0)) * self.unit;
            self.text(&format!("{count:.0}"), self.size.x * 0.5, self.size.y * 0.42, 2, size, 0.5, WHITE);
        }
        self.banner(if left > 0.0 { "coming" } else { "yours" }, top, if left > 0.0 { AMBER } else { GREEN }, title, Some(note))
    }

    fn session(&mut self, board: &Board) -> f32 {
        let top = 156.0 * self.unit;
        let own = board.rows.iter().position(|row| row.player);
        if let Some(left) = board.handover {
            return self.hand_over(left, board.driven, top);
        }
        let (title, colour, note) = if let Some(left) = board.waiting.filter(|_| !board.qualifying) {
            let compound = own.and_then(|k| board.rows[k].compound).unwrap_or_default();
            let name = compound.name();
            (format!("그리드 P{}   {name} 타이어", own.unwrap_or(0) + 1), rubber(compound), format!("{} 타이어 바꾸기     {} 바로 출발     {left:.0}초", board.pit_key, board.go_key))
        } else if board.qualifying && board.over {
            (format!("예선 P{}", own.unwrap_or(0) + 1), GREEN, format!("{} 그리드로", board.go_key))
        } else if let Some(sector) = board.sector {
            let gap = if sector.place == 1 { "가장 빠름".to_string() } else { format!("+{:.3}", sector.gap) };
            (format!("{}구간   P{}", sector.number, sector.place), if sector.place == 1 { PURPLE } else { AMBER }, gap)
        } else {
            return top;
        };
        self.banner("session", top, colour, &title, Some(&note))
    }

    fn flag(&mut self, flag: Option<Flag>, allowed: Option<f32>, top: f32) -> f32 {
        match flag {
            Some(Flag::Virtual) => {
                let (scale, unit) = if self.miles { (MILES, "MPH") } else { (1.0, "KM/H") };
                let note = allowed.map(|limit| format!("{:.0} {unit} 아래로 달리세요. 추월 금지", limit * 3.6 * scale));
                self.banner("virtual", top, YELLOW, "가상 세이프티카", note.as_deref())
            }
            Some(Flag::Yellow) => self.banner("yellow", top, YELLOW, "황색기", Some("앞에 느린 차가 있습니다. 추월 금지")),
            Some(Flag::Blue) => self.banner("blue", top, BLUE, "청색기", Some("한 바퀴 앞선 차에 길을 내주세요")),
            None => top,
        }
    }

    fn delta(&mut self, timer: &LapTimer) {
        let u = self.unit;
        let (w, tall) = (330.0 * u, 34.0 * u);
        let middle = self.size.x * 0.5;
        let y = 34.0 * u;
        if let Some(delta) = timer.delta() {
            let share = self.arrive("delta");
            self.seen = share;
            self.slant(middle - w * 0.5, y, w, tall, PANEL);
            let (colour, reach) = (if delta > 0.0 { SIGNAL } else { GREEN }, (delta.abs() / SLOWER).min(1.0) * w * 0.5);
            self.slant(if delta > 0.0 { middle } else { middle - reach }, y, reach, tall, colour);
            self.text(&format!("{delta:+.2}"), middle, y + 26.0 * u, 1, 28.0 * u, 0.5, WHITE);
            self.seen = 1.0;
        }
        if timer.sectors.iter().any(Option::is_some) {
            let part = w / timer.sectors.len() as f32;
            for (k, split) in timer.sectors.into_iter().enumerate() {
                let x = middle - w * 0.5 + part * k as f32;
                let top = y + tall + 5.0 * u;
                self.slant(x, top, part - 5.0 * u, 26.0 * u, PANEL);
                let Some(split) = split else { continue };
                self.slant(x, top + 23.0 * u, part - 5.0 * u, 4.0 * u, if split.quickest { PURPLE } else { AMBER });
                self.text(&format!("S{}", k + 1), x + 12.0 * u, top + 18.0 * u, 0, 16.0 * u, 0.0, MUTED);
                self.text(&format!("{:.2}", split.seconds), x + part - 14.0 * u, top + 18.0 * u, 0, 18.0 * u, 1.0, WHITE);
            }
        }
    }

    fn order(&mut self, order: Order, keys: [&'static str; 2], beside: f32, stop: Option<Stop>, raised: bool) {
        let u = self.unit;
        let (w, h) = (372.0 * u, 40.0 * u);
        let x = 262.0 * u;
        let y = self.foot(beside, 74.0);
        let colour = [BLUE, WHITE, SIGNAL][order as usize];
        self.slant(x, y, w, h, PANEL);
        self.text("페이스", x + 20.0 * u, y + 27.0 * u, 0, 18.0 * u, 0.0, MUTED);
        self.text(order.name(), x + 162.0 * u, y + 28.0 * u, 1, 25.0 * u, 0.5, colour);
        for k in 0..3 {
            self.slant(x + (92.0 + k as f32 * 50.0) * u, y + h - 5.0 * u, 46.0 * u, 4.0 * u, if k <= order as usize { colour } else { TRACK });
        }
        for (key, at) in [(format!("{} -", keys[0]), 250.0), (format!("{} +", keys[1]), 306.0)] {
            self.slant(x + at * u, y + 7.0 * u, 50.0 * u, 26.0 * u, TRACK);
            self.text(&key, x + (at + 24.0) * u, y + 27.0 * u, 1, 20.0 * u, 0.5, WHITE);
        }
        if let Some(stop) = stop {
            self.stop(stop, y - if raised { 88.0 } else { 42.0 } * u);
        }
    }

    fn foot(&self, beside: f32, above: f32) -> f32 {
        let u = self.unit;
        let fits = (262.0 + 372.0 + 16.0) * u < self.size.x * 0.5 - beside * u;
        self.size.y - if fits { above } else { above + 140.0 } * u
    }

    fn stop(&mut self, stop: Stop, y: f32) {
        let u = self.unit;
        let (x, w) = (262.0 * u, 372.0 * u);
        {
            self.slant(x, y, w, 36.0 * u, PANEL);
            self.text("다음 피트", x + 20.0 * u, y + 25.0 * u, 0, 18.0 * u, 0.0, MUTED);
            self.text(&format!("{}바퀴째", stop.lap), x + 162.0 * u, y + 26.0 * u, 1, 25.0 * u, 0.5, if stop.was.is_some() { AMBER } else { WHITE });
            if let Some(was) = stop.was {
                self.text(&format!("원래 {was}"), x + 262.0 * u, y + 25.0 * u, 1, 18.0 * u, 0.5, MUTED);
            }
            let middle = Vec2::new(x + 340.0 * u, y + 18.0 * u);
            self.arc(middle, 11.5 * u, 2.4 * u, 0.0, TAU, rubber(stop.compound));
            self.text(stop.compound.letter(), middle.x, middle.y + 6.2 * u, 1, 18.0 * u, 0.5, WHITE);
        }
    }

    fn haste(&mut self, speed: Speed, go: &str, beside: f32) {
        let u = self.unit;
        let (w, h) = (372.0 * u, 40.0 * u);
        let x = 262.0 * u;
        let y = self.foot(beside, 120.0);
        let hurried = speed.seeking || speed.pace > 1;
        self.slant(x, y, w, h, PANEL);
        self.text("배속", x + 20.0 * u, y + 27.0 * u, 0, 18.0 * u, 0.0, MUTED);
        self.text(&if speed.seeking { "건너뛰는 중".to_string() } else { format!("x{}", speed.pace) }, x + 118.0 * u, y + 28.0 * u, 1, if speed.seeking { 18.0 } else { 25.0 } * u, 0.5, if hurried { SIGNAL } else { WHITE });
        for (key, word, at) in [("←→", "", 176.0), (go.to_uppercase().as_str(), if speed.seeking { "멈추기" } else { "건너뛰기" }, 230.0)] {
            let wide = if word.is_empty() { 48.0 } else { 62.0 };
            self.slant(x + at * u, y + 7.0 * u, wide * u, 26.0 * u, TRACK);
            self.text(key, x + (at + wide * 0.5 - 1.0) * u, y + 26.0 * u, 1, 17.0 * u, 0.5, WHITE);
            self.text(word, x + (at + wide + 6.0) * u, y + 26.0 * u, 0, 16.0 * u, 0.0, MUTED);
        }
    }

    fn verdict(&mut self, board: &Board, top: f32) {
        let text = match board.verdict {
            Some(Verdict::Warned(count)) => format!("트랙 이탈 경고 {count} / {WARNINGS}"),
            Some(Verdict::Pardoned) => "트랙 이탈  이득이 없어 벌칙 없음".to_string(),
            Some(Verdict::Penalised(seconds)) => format!("트랙 이탈  +{seconds}초"),
            Some(Verdict::WrongWay) => "역주행".to_string(),
            Some(Verdict::JumpStart) => "부정 출발  +5초".to_string(),
            Some(Verdict::Gained(seconds)) => format!("코스를 가로질러 이득  +{seconds}초"),
            Some(Verdict::CausedCollision(seconds)) => format!("충돌 유발  +{seconds}초"),
            Some(Verdict::PassedUnderYellow) => "황색기 추월  +5초".to_string(),
            Some(Verdict::TooFast(seconds)) => format!("가상 세이프티카 속도 위반  +{seconds}초"),
            Some(Verdict::OneCompound) => "타이어 한 종류만 사용  +30초".to_string(),
            None => return,
        };
        let colour = if matches!(board.verdict, Some(Verdict::Warned(_) | Verdict::Pardoned)) { AMBER } else { SIGNAL };
        self.banner("verdict", top, colour, &text, None);
    }

    fn pit_call(&mut self, pit: &PitCall, top: f32) -> f32 {
        if pit.call.is_none() && !pit.inside {
            return top;
        }
        let u = self.unit;
        let share = self.arrive("pit");
        let (w, h) = (350.0 * u, 88.0 * u);
        let (x, y) = (self.size.x * 0.5 - w * 0.5, top - (1.0 - share) * 46.0 * u);
        self.seen = share;
        self.slant(x, y, w, h, PANEL);
        self.slant(x - 10.0 * u, y, 14.0 * u, h, if pit.limited { BLUE } else { AMBER });
        let title = match (pit.service, pit.limited) {
            (Some(_), _) => "정지",
            (None, true) => "피트 속도 제한",
            _ if pit.call.is_none() => "피트 길",
            _ => "이번 바퀴에 피트",
        };
        self.text(title, x + 30.0 * u, y + 37.0 * u, 1, 31.0 * u, 0.0, WHITE);
        if let Some(compound) = pit.call {
            let middle = Vec2::new(x + w - 28.0 * u, y + 27.0 * u);
            self.disc(middle, 19.0 * u, DARK);
            self.arc(middle, 16.0 * u, 4.5 * u, 0.0, TAU, rubber(compound));
            self.text(compound.letter(), middle.x, middle.y + 8.0 * u, 1, 23.0 * u, 0.5, WHITE);
        }
        if let (None, Some(side)) = (pit.service, pit.beside) {
            let words = match side {
                crate::race::Aside::Right => "오른쪽 상자로 더 붙이세요",
                crate::race::Aside::Left => "왼쪽 상자로 더 붙이세요",
                crate::race::Aside::Ahead => "상자까지 조금 더 앞으로",
                crate::race::Aside::Behind => "지나쳤습니다. 브레이크로 후진",
            };
            self.text(words, x + 24.0 * u, y + 71.0 * u, 1, 25.0 * u, 0.0, AMBER);
            self.seen = 1.0;
            return top + h + 10.0 * u;
        }
        match (pit.service, pit.away) {
            (Some(left), _) => self.text(&format!("{:.1}", left.max(0.0)), x + 24.0 * u, y + 73.0 * u, 1, 32.0 * u, 0.0, GREEN),
            (None, Some(away)) => {
                self.text(&format!("{away:.0} M"), x + 24.0 * u, y + 71.0 * u, 0, 26.0 * u, 0.0, if away < 40.0 { GREEN } else { MUTED });
                self.slant(x + 158.0 * u, y + 58.0 * u, 160.0 * u, 12.0 * u, TRACK);
                self.slant(x + 158.0 * u, y + 58.0 * u, 160.0 * u * (1.0 - away / 150.0).clamp(0.0, 1.0), 12.0 * u, GREEN);
            }
            _ => {}
        }
        self.seen = 1.0;
        top + h + 10.0 * u
    }

    fn duel(&mut self, duel: &Beside, below: f32) {
        let u = self.unit;
        let (w, h) = (212.0 * u, 104.0 * u);
        let (x, y) = (self.size.x - w - 36.0 * u, below - h - 8.0 * u);
        self.rect(x, y, w, h, PANEL);
        self.text(&format!("{} {}보다", if duel.ahead { "앞차" } else { "뒤차" }, duel.code), x + 14.0 * u, y + 25.0 * u, 0, 19.0 * u, 0.0, MUTED);
        for (k, (word, gap)) in ["직선", "코너"].into_iter().zip(duel.gaps).enumerate() {
            let base = y + (56.0 + k as f32 * 32.0) * u;
            let colour = if gap.abs() < 0.05 { WHITE } else if gap < 0.0 { GREEN } else { SIGNAL };
            self.text(word, x + 14.0 * u, base, 0, 22.0 * u, 0.0, WHITE);
            let (middle, half) = (x + 98.0 * u, 34.0 * u);
            self.rect(middle - half, base - 12.0 * u, half * 2.0, 8.0 * u, TRACK);
            let long = (gap / FULL_GAP).clamp(-1.0, 1.0) * half;
            self.rect(middle - long.max(0.0), base - 12.0 * u, long.abs(), 8.0 * u, colour);
            self.rect(middle - u, base - 16.0 * u, 2.0 * u, 16.0 * u, WHITE);
            self.text(&format!("{gap:+.2}"), x + w - 12.0 * u, base, 1, 24.0 * u, 1.0, colour);
        }
    }

    fn tyres(&mut self, car: &Car, sign: Option<&Sign>) -> f32 {
        let u = self.unit;
        let (w, h) = (212.0 * u, 172.0 * u);
        let (x, y) = (self.size.x - w - 36.0 * u, self.size.y - h - 30.0 * u);
        let cut = 20.0 * u;
        self.poly(&[Vec2::new(x + cut * LEAN * 4.0, y), Vec2::new(x + w, y), Vec2::new(x + w, y + h), Vec2::new(x, y + h), Vec2::new(x, y + cut)], PANEL);
        let tyres = &car.tyres;
        for k in 0..4 {
            let (tx, ty) = (x + if k % 2 == 0 { 18.0 } else { 162.0 } * u, y + if k < 2 { 16.0 } else { 92.0 } * u);
            let (tw, th, r) = (32.0 * u, 64.0 * u, 7.0 * u);
            let shape = |low: f32, high: f32| {
                let ease = |y: f32| r - y.min(th - y).min(r);
                let (a, b) = (ease(low), ease(high));
                [Vec2::new(tx + a, ty + low), Vec2::new(tx + tw - a, ty + low), Vec2::new(tx + tw - b, ty + high), Vec2::new(tx + b, ty + high)]
            };
            self.poly(&[shape(0.0, r)[0], shape(0.0, r)[1], shape(r, th - r)[1], shape(r, th - r)[2], shape(th - r, th)[2], shape(th - r, th)[3], shape(r, th - r)[3], shape(r, th - r)[0]], warmth(tyres.compound, tyres.heat[k]));
            let used = (th * tyres.wear()).clamp(0.0, th);
            for (low, high) in [(0.0, r), (r, th - r), (th - r, th)] {
                if used > low {
                    let corners = shape(low, high.min(used));
                    self.quad(corners, [Vec2::splat(-1.0); 4], [0.0, 0.0, 0.0, 0.62]);
                }
            }
        }
        let middle = Vec2::new(x + w * 0.5, y + 50.0 * u);
        self.arc(middle, 26.0 * u, 7.0 * u, 0.0, TAU, fade(rubber(tyres.compound), 0.25));
        self.arc(middle, 26.0 * u, 7.0 * u, -TAU * 0.25, TAU * (tyres.life().clamp(0.02, 1.0) - 0.25), rubber(tyres.compound));
        self.text(tyres.compound.letter(), middle.x, middle.y + 11.0 * u, 1, 32.0 * u, 0.5, WHITE);
        let life = tyres.life();
        let colour = if life > 0.5 { WHITE } else if life > 0.2 { AMBER } else { SIGNAL };
        self.text(&format!("{:.0}%", life * 100.0), middle.x, y + 118.0 * u, 1, 34.0 * u, 0.5, colour);
        let heat = tyres.heat.iter().sum::<f32>() / 4.0;
        self.text(&format!("{heat:.0} C"), middle.x, y + 148.0 * u, 0, 22.0 * u, 0.5, MUTED);
        if let Some(sign) = sign {
            let wet = if sign.water > 0.02 || sign.rain > 0.05 { rubber(Compound::Wet) } else { MUTED };
            for (k, (part, word)) in [("비", sign.sky()), ("노면", sign.ground().into())].into_iter().enumerate() {
                let top = y - (46.0 + k as f32 * 42.0) * u;
                self.slant(x, top, w - 8.0 * u, 36.0 * u, PANEL);
                self.slant(x - 6.0 * u, top, 9.0 * u, 36.0 * u, wet);
                self.text(part, x + 20.0 * u, top + 26.0 * u, 0, 24.0 * u, 0.0, MUTED);
                self.text(&word, x + w - 14.0 * u, top + 26.0 * u, 0, 24.0 * u, 1.0, WHITE);
            }
        }
        let above = if sign.is_some() { 84.0 } else { 0.0 };
        let broken = [("앞날개", car.damage.wing), ("서스펜션", car.damage.suspension)];
        let count = broken.iter().filter(|(_, level)| *level > 0).count();
        for (k, (part, level)) in broken.into_iter().filter(|(_, level)| *level > 0).enumerate() {
            let top = y - (46.0 + above + k as f32 * 42.0) * u;
            let colour = if level > 1 { SIGNAL } else { AMBER };
            self.slant(x, top, w - 8.0 * u, 36.0 * u, PANEL);
            self.slant(x - 6.0 * u, top, 9.0 * u, 36.0 * u, colour);
            self.text(part, x + 20.0 * u, top + 26.0 * u, 0, 24.0 * u, 0.0, WHITE);
            self.text(if level > 1 { "부서짐" } else { "휨" }, x + w - 14.0 * u, top + 26.0 * u, 0, 24.0 * u, 1.0, colour);
        }
        y - (above + count as f32 * 42.0) * u
    }

    fn plate(&mut self, status: &Status) {
        let (u, car) = (self.unit, status.car);
        let (w, h) = (430.0 * u, 64.0 * u);
        let (x, y) = ((self.size.x - w) * 0.5, self.size.y - h - 44.0 * u);
        let own = self.own();
        self.slant(x, y, w, h, PANEL);
        self.slant(x, y, 14.0 * u, h, own);
        let base = y + 45.0 * u;
        if let Some(row) = status.board.and_then(|board| board.rows.iter().find(|row| row.player)) {
            self.text(&row.code, x + 34.0 * u, base, 1, 42.0 * u, 0.0, WHITE);
        } else {
            self.text(&self.code.clone(), x + 34.0 * u, base, 1, 42.0 * u, 0.0, WHITE);
        }
        let tyre = Vec2::new(x + 172.0 * u, y + h * 0.5);
        self.arc(tyre, 20.0 * u, 5.0 * u, 0.0, TAU, rubber(car.tyres.compound));
        self.text(car.tyres.compound.letter(), tyre.x, tyre.y + 8.5 * u, 1, 24.0 * u, 0.5, WHITE);
        self.text(&car.gear_name(), x + 232.0 * u, base, 2, 42.0 * u, 0.5, MUTED);
        let (speed, unit) = self.speed(car);
        self.text(&speed, x + w - 82.0 * u, base, 1, 46.0 * u, 1.0, WHITE);
        self.text(unit, x + w - 18.0 * u, base, 0, 20.0 * u, 1.0, MUTED);
    }

    fn dash(&mut self, car: &Car) {
        let u = self.unit;
        let middle = Vec2::new(self.size.x * 0.5, self.size.y - 124.0 * u);
        let radius = 100.0 * u;
        let (wing, tall) = (236.0 * u, 92.0 * u);
        let top = middle.y - 34.0 * u;
        let over = tall * LEAN;
        self.poly(&[Vec2::new(middle.x - radius * 0.7 - wing + over, top), Vec2::new(middle.x, top), Vec2::new(middle.x, top + tall), Vec2::new(middle.x - radius * 0.7 - wing, top + tall)], PANEL);
        self.poly(&[Vec2::new(middle.x, top), Vec2::new(middle.x + radius * 0.7 + wing, top), Vec2::new(middle.x + radius * 0.7 + wing - over, top + tall), Vec2::new(middle.x, top + tall)], PANEL);
        self.disc(middle, radius + 12.0 * u, [0.004, 0.006, 0.010, 0.985]);
        let (from, sweep, count) = (TAU * 0.375, TAU * 0.75, 27);
        let share = ((car.rpm - 4000.0) / (MAX_RPM - 4000.0)).clamp(0.0, 1.0);
        let flash = lights(car.rpm) >= 1.0;
        for k in 0..count {
            let at = |k: f32| from + sweep * k / count as f32;
            let lit = share * count as f32 > k as f32 + 0.3;
            let colour = match k {
                _ if !lit => TRACK,
                _ if flash => WHITE,
                0..=12 => GREEN,
                13..=20 => SIGNAL,
                _ => BLUE,
            };
            self.arc(middle, radius, 11.0 * u, at(k as f32 + 0.10), at(k as f32 + 0.90), colour);
        }
        self.text(&car.gear_name(), middle.x, middle.y + 10.0 * u, 2, 92.0 * u, 0.5, if flash { BLUE } else { WHITE });
        let (speed, unit) = self.speed(car);
        self.text(&speed, middle.x, middle.y + 58.0 * u, 1, 44.0 * u, 0.5, WHITE);
        self.text(unit, middle.x, middle.y + 82.0 * u, 0, 16.0 * u, 0.5, MUTED);
        let bar = 146.0 * u;
        let left = middle.x - radius - 24.0 * u;
        for (k, (label, value, colour)) in [("가속", car.controls.throttle, GREEN), ("제동", car.controls.brake, SIGNAL)].into_iter().enumerate() {
            let y = top + (17.0 + k as f32 * 25.0) * u;
            let lean = (tall - (y - top)) * LEAN - over;
            let start = left - bar + 40.0 * u + lean;
            self.slant(start, y, bar - 40.0 * u, 13.0 * u, TRACK);
            let filled = (bar - 40.0 * u) * value.clamp(0.0, 1.0);
            self.slant(start + bar - 40.0 * u - filled, y, filled, 13.0 * u, colour);
            self.text(label, start - 6.0 * u, y + 12.5 * u, 0, 16.0 * u, 1.0, MUTED);
        }
        let steer = car.controls.steer.clamp(-1.0, 1.0);
        let (y, half) = (top + 70.0 * u, (bar - 40.0 * u) * 0.5);
        let centre = left - half - 14.0 * u;
        self.slant(centre - half, y, half * 2.0, 6.0 * u, TRACK);
        self.slant(centre + steer * (half - 5.0 * u) - 4.0 * u, y - 4.0 * u, 8.0 * u, 14.0 * u, WHITE);
        let right = middle.x + radius + 24.0 * u;
        self.signs(car, right, top - 32.0 * u);
        for (k, (label, share, colour)) in [("배터리", car.charge, BLUE), ("부스트", car.boost / car.tune.surge, PURPLE)].into_iter().enumerate() {
            let y = top + (26.0 + k as f32 * 38.0) * u;
            let hot = k == 1 && car.controls.boost && car.boost > 0.0;
            self.text(label, right, y - 4.0 * u, 0, 16.0 * u, 0.0, if hot { WHITE } else { MUTED });
            self.text(&format!("{:.0}%", share.clamp(0.0, 1.0) * 100.0), right + bar - 4.0 * u, y - 4.0 * u, 0, 16.0 * u, 1.0, WHITE);
            for cell in 0..10 {
                let lit = share * 10.0 > cell as f32 + 0.05;
                let colour = if !lit { TRACK } else if hot { WHITE } else { colour };
                self.slant(right + cell as f32 * bar * 0.0975, y, bar * 0.080, 13.0 * u, colour);
            }
        }
    }

    fn brake(&mut self, due: f32, helping: bool, said: Said, key: &str) {
        if said == Said::Quiet && !helping {
            return;
        }
        let u = self.unit;
        let share = self.arrive("brake");
        let words = match said {
            _ if helping => "자동 제동 중".to_string(),
            Said::Ready => "브레이크 준비".to_string(),
            Said::Soon => "곧 자동 제동".to_string(),
            Said::Hold => "브레이크 유지".to_string(),
            Said::Release => "브레이크 놓기".to_string(),
            _ => format!("브레이크  {key}").trim_end().to_string(),
        };
        let (w, h) = ((self.width(&words, 1, 32.0 * u) + 70.0 * u).max(270.0 * u), 52.0 * u);
        let (x, y) = (self.size.x * 0.5 - w * 0.5, self.size.y * CALL_HEIGHT);
        let (share_lit, colour) = match said {
            _ if helping => (1.0, BRAKED),
            Said::Release => (1.0, GREEN),
            Said::Ready => (0.3 + 0.7 * due, AMBER),
            Said::Soon => (0.3 + 0.7 * due, BRAKED),
            _ => (1.0, SIGNAL),
        };
        self.seen = share;
        self.slant(x, y, w, h, PANEL);
        self.slant(x, y, w * share_lit, h, colour);
        self.text(&words, self.size.x * 0.5, y + 37.0 * u, 1, 32.0 * u, 0.5, WHITE);
        self.seen = 1.0;
    }

    fn signs(&mut self, car: &Car, x: f32, top: f32) {
        let u = self.unit;
        let mut x = x;
        for (label, (_, lit)) in ["직선 모드", "추월 모드"].into_iter().zip(signs(car)) {
            let w = self.width(label, 0, 18.0 * u) + 30.0 * u;
            self.slant(x, top, w, 26.0 * u, if lit { GREEN } else { PANEL });
            self.text(label, x + w * 0.5, top + 19.0 * u, 0, 18.0 * u, 0.5, if lit { WHITE } else { MUTED });
            x += w + 6.0 * u;
        }
    }

    fn map(&mut self, status: &Status) {
        let u = self.unit;
        let extent = 196.0 * u;
        let samples = &status.track.samples;
        let (mut low, mut high) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for sample in samples {
            let p = Vec2::new(sample.pos.x, sample.pos.z);
            low = low.min(p);
            high = high.max(p);
        }
        let scale = extent / (high - low).max_element();
        let corner = Vec2::new(44.0 * u, self.size.y - 34.0 * u - (high.y - low.y) * scale);
        let at = |x: f32, z: f32| corner + (Vec2::new(x, z) - low) * scale;
        let points: Vec<Vec2> = samples.iter().step_by(8).map(|sample| at(sample.pos.x, sample.pos.z)).collect();
        let n = points.len();
        let sides: Vec<Vec2> = (0..n)
            .map(|k| {
                let before = (points[k] - points[(k + n - 1) % n]).normalize_or_zero();
                let after = (points[(k + 1) % n] - points[k]).normalize_or_zero();
                let side = (before + after).normalize_or(after).perp();
                side / side.dot(after.perp()).max(0.5)
            })
            .collect();
        for (width, colour) in [(9.0, [0.0, 0.0, 0.0, 0.6]), (4.0, WHITE)] {
            let (half, clear) = (width * 0.5 * u, fade(colour, 0.0));
            for k in 0..n {
                let next = (k + 1) % n;
                let place = |k: usize, out: f32| points[k] + sides[k] * out;
                for (low, high, a, b) in [(-half, half, colour, colour), (half, half + FEATHER, colour, clear), (-half - FEATHER, -half, clear, colour)] {
                    self.blend([place(k, low), place(next, low), place(next, high), place(k, high)], [a, a, b, b]);
                }
            }
        }
        let across = sides[0].normalize_or(Vec2::X) * 9.0 * u;
        self.line(points[0] - across, points[0] + across, 4.0 * u, SIGNAL);
        for row in status.board.iter().flat_map(|board| &board.rows).filter(|row| !row.player && !row.out) {
            let p = at(row.place.x, row.place.y);
            self.disc(p, 6.5 * u, DARK);
            self.disc(p, 4.8 * u, lifted(row.colour));
        }
        let p = at(status.car.position.x, status.car.position.z);
        let own = self.own();
        self.disc(p, 10.5 * u, WHITE);
        self.disc(p, 7.5 * u, own);
    }
}
