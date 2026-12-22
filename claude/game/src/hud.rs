use crate::probe::STAGES;
use crate::radio::Message;
use crate::cockpit::{lights, Readout};
use crate::assets::{Glyph, GLYPH_SIZES};
use crate::driver::LapTimer;
use crate::pads::Prompt;
use crate::race::Sector;
use crate::rules::{Verdict, WARNINGS};
use crate::sim::{Car, BRAKE_BALANCE, MAX_RPM};
use crate::track::Track;
use crate::tyres::Compound;
use bytemuck::{Pod, Zeroable};
use glam::Vec2;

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
    tables: Vec<Vec<Glyph>>,
    size: Vec2,
    unit: f32,
}

const WHITE: [f32; 4] = [0.92, 0.93, 0.95, 1.0];
const MUTED: [f32; 4] = [0.45, 0.48, 0.52, 1.0];
const PANEL: [f32; 4] = [0.004, 0.006, 0.010, 0.72];
const SIGNAL: [f32; 4] = [0.85, 0.07, 0.02, 1.0];
const GREEN: [f32; 4] = [0.05, 0.62, 0.20, 1.0];
const AMBER: [f32; 4] = [0.85, 0.42, 0.02, 1.0];
const PURPLE: [f32; 4] = [0.55, 0.16, 0.95, 1.0];
const BLUE: [f32; 4] = [0.08, 0.20, 0.90, 1.0];

pub fn clock(seconds: f32) -> String {
    let millis = (seconds * 1000.0) as u32;
    format!("{}:{:02}.{:03}", millis / 60_000, millis / 1000 % 60, millis % 1000)
}

pub fn rubber(compound: Compound) -> [f32; 4] {
    [[1.0, 0.14, 0.10, 1.0], [0.95, 0.62, 0.02, 1.0], WHITE][compound.index()]
}

fn warmth(heat: f32) -> [f32; 4] {
    match heat {
        h if h < 70.0 => BLUE,
        h if h < 128.0 => GREEN,
        h if h < 145.0 => AMBER,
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
    pub board: Option<&'a Board>,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub code: String,
    pub colour: [f32; 3],
    pub gap: f32,
    pub place: Vec2,
    pub player: bool,
    pub nemesis: bool,
    pub finished: bool,
    pub compound: Option<Compound>,
    pub time: Option<f32>,
    pub pitting: bool,
    pub penalty: f32,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct PitCall {
    pub call: Option<Compound>,
    pub away: Option<f32>,
    pub service: Option<f32>,
    pub inside: bool,
    pub limited: bool,
}

#[derive(Clone, Debug)]
pub struct Board {
    pub rows: Vec<Row>,
    pub pit: PitCall,
    pub verdict: Option<Verdict>,
    pub qualifying: bool,
    pub waiting: Option<f32>,
    pub sector: Option<Sector>,
    pub lap: u32,
    pub laps: u32,
    pub lights: f32,
    pub over: bool,
    pub level: f32,
    pub pit_key: &'static str,
}

const MILES: f32 = 0.621_371_2;

impl Hud {
    fn speed(&self, car: &Car) -> (String, &'static str) {
        let (scale, unit) = if self.miles { (MILES, "MPH") } else { (1.0, "KM/H") };
        (format!("{:.0}", car.speed_kph() * scale), unit)
    }

    pub fn new(tables: Vec<Vec<Glyph>>) -> Hud {
        Hud { vertices: Vec::new(), panel: Vec::new(), miles: false, tables, size: Vec2::ONE, unit: 1.0 }
    }

    fn quad(&mut self, corners: [Vec2; 4], uv: [Vec2; 4], colour: [f32; 4]) {
        for i in [0, 1, 2, 0, 2, 3] {
            self.vertices.push(HudVertex { pos: corners[i].into(), uv: uv[i].into(), colour });
        }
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
        let scale = height / GLYPH_SIZES[face];
        text.bytes().map(|c| self.tables[face][(c.clamp(32, 126) - 32) as usize].advance * scale).sum()
    }

    fn text(&mut self, text: &str, x: f32, baseline: f32, face: usize, height: f32, align: f32, colour: [f32; 4]) {
        let scale = height / GLYPH_SIZES[face];
        let mut pen = Vec2::new(x - self.width(text, face, height) * align, baseline);
        for c in text.bytes() {
            let glyph = self.tables[face][(c.clamp(32, 126) - 32) as usize];
            let low = pen + glyph.offset * scale;
            let high = low + glyph.size * scale;
            let corners = [low, Vec2::new(high.x, low.y), high, Vec2::new(low.x, high.y)];
            let uv = [glyph.low, Vec2::new(glyph.high.x, glyph.low.y), glyph.high, Vec2::new(glyph.low.x, glyph.high.y)];
            self.quad(corners, uv, colour);
            pen.x += glyph.advance * scale;
        }
    }

    pub fn build(&mut self, size: Vec2, status: &Status) {
        self.vertices.clear();
        self.size = size;
        self.unit = size.y / 1080.0;
        self.timing(status);
        if !status.inside {
            self.dash(status.car);
        }
        self.map(status);
        if let Some(board) = status.board {
            self.standings(board);
            self.pit_call(&board.pit);
            self.verdict(board);
            self.tyres(status.car);
        }
        let u = self.unit;
        if let Some(fps) = status.fps {
            self.text(&format!("{fps:.0} FPS"), size.x - 24.0 * u, 34.0 * u, 0, 22.0 * u, 1.0, MUTED);
        }
        if let Some(costs) = status.costs {
            self.stages(costs);
        }
        if let Some(message) = status.radio {
            self.radio(message, status.costs.is_some());
        }
        if let Some(note) = status.note {
            let height = 40.0 * u * (size.x * 0.94 / self.width(note, 1, 40.0 * u)).min(1.0);
            self.text(note, size.x * 0.5, size.y * 0.24, 1, height, 0.5, WHITE);
        }
        if let Some(prompt) = status.prompt {
            self.setup(prompt);
        }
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
        self.text(&read.rpm, 560.0, 178.0, 2, 98.0, 0.0, WHITE);
        self.text("RPM", 560.0, 228.0, 1, 34.0, 0.0, MUTED);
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
        self.rect(x, y, w, h, [0.004, 0.006, 0.010, 0.94]);
        self.rect(x, y, w, 4.0 * u, SIGNAL);
        self.text(&format!("CONTROLLER SETUP   {} / {}", prompt.step, prompt.steps), middle, y + 48.0 * u, 0, 26.0 * u, 0.5, MUTED);
        let height = fit(self.width(prompt.text, 1, 42.0 * u), 42.0 * u);
        self.text(prompt.text, middle, y + 116.0 * u, 1, height, 0.5, WHITE);
        self.rect(x + 40.0 * u, y + 146.0 * u, w - 80.0 * u, 12.0 * u, [0.05, 0.055, 0.065, 1.0]);
        self.rect(x + 40.0 * u, y + 146.0 * u, (w - 80.0 * u) * prompt.held, 12.0 * u, GREEN);
        self.text("ESC  CANCEL     F2  START AGAIN     ENTER  SKIP A BUTTON", middle, y + 204.0 * u, 0, 22.0 * u, 0.5, MUTED);
    }

    fn timing(&mut self, status: &Status) {
        let u = self.unit;
        let (x, y) = (36.0 * u, 36.0 * u);
        self.rect(x, y, 268.0 * u, 118.0 * u, PANEL);
        self.rect(x, y, 4.0 * u, 118.0 * u, SIGNAL);
        self.text(&format!("LAP {}", status.timer.lap.max(1)), x + 20.0 * u, y + 32.0 * u, 0, 24.0 * u, 0.0, MUTED);
        let colour = if status.timer.valid || status.timer.lap == 0 { WHITE } else { AMBER };
        self.text(&clock(status.timer.current), x + 248.0 * u, y + 34.0 * u, 1, 34.0 * u, 1.0, colour);
        for (k, (label, value)) in [("LAST", status.timer.last), ("BEST", status.timer.best)].into_iter().enumerate() {
            let row = y + (70.0 + k as f32 * 30.0) * u;
            self.text(label, x + 20.0 * u, row, 0, 22.0 * u, 0.0, MUTED);
            let shown = value.map_or("-:--.---".to_string(), clock);
            self.text(&shown, x + 248.0 * u, row, 0, 26.0 * u, 1.0, WHITE);
        }
    }

    fn radio(&mut self, message: &Message, lower: bool) {
        let u = self.unit;
        let height = 27.0 * u;
        let w = self.width(&message.text, 1, height) + 48.0 * u;
        let slide = (1.0 - message.age * 6.0).max(0.0) * w;
        let (x, y) = (self.size.x - 24.0 * u - w + slide, if lower { 300.0 } else { 56.0 } * u);
        self.rect(x, y, w, 84.0 * u, PANEL);
        self.rect(x, y, 4.0 * u, 84.0 * u, AMBER);
        self.text("ENGINEER", x + 24.0 * u, y + 28.0 * u, 0, 18.0 * u, 0.0, AMBER);
        self.text(&message.text, x + 24.0 * u, y + 64.0 * u, 1, height, 0.0, WHITE);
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

    fn standings(&mut self, board: &Board) {
        let u = self.unit;
        let (x, y, w, row) = (36.0 * u, 170.0 * u, 268.0 * u, 34.0 * u);
        self.rect(x, y, w, row * (board.rows.len() as f32 + 1.2), PANEL);
        let title = if board.qualifying { "QUALIFYING".to_string() } else { format!("RACE  {} / {}", board.lap, board.laps) };
        self.text(&title, x + 20.0 * u, y + 28.0 * u, 0, 24.0 * u, 0.0, WHITE);
        self.text(&format!("AI {:.0}", board.level), x + 248.0 * u, y + 28.0 * u, 0, 22.0 * u, 1.0, MUTED);
        for (k, entry) in board.rows.iter().enumerate() {
            let top = y + row * (k as f32 + 1.1);
            let base = top + 25.0 * u;
            if entry.player {
                self.rect(x, top, w, row, [0.16, 0.17, 0.20, 0.85]);
            }
            if entry.nemesis {
                self.rect(x, top + 2.0 * u, 4.0 * u, row - 4.0 * u, AMBER);
            }
            let [r, g, b] = entry.colour;
            self.text(&format!("{}", k + 1), x + 42.0 * u, base, 0, 24.0 * u, 1.0, WHITE);
            self.rect(x + 54.0 * u, top + 6.0 * u, 5.0 * u, row - 12.0 * u, [r, g, b, 1.0]);
            self.text(&entry.code, x + 70.0 * u, base, 0, 24.0 * u, 0.0, WHITE);
            if let Some(compound) = entry.compound.filter(|_| !board.qualifying) {
                self.text(compound.letter(), x + 138.0 * u, base, 0, 22.0 * u, 0.0, rubber(compound));
            }
            if entry.penalty > 0.0 {
                self.text(&format!("+{:.0}S", entry.penalty), x + 188.0 * u, base, 0, 18.0 * u, 1.0, AMBER);
            }
            let gap = if board.qualifying { entry.time.map_or("-".to_string(), |time| if k == 0 { clock(time) } else { format!("+{:.3}", entry.gap) }) } else if entry.pitting { "PIT".to_string() } else if k == 0 { (if entry.finished { "WINNER" } else { "LEADER" }).to_string() } else { format!("+{:.1}", entry.gap) };
            self.text(&gap, x + 248.0 * u, base, 0, 22.0 * u, 1.0, if entry.finished { GREEN } else { MUTED });
        }
        if board.lights > 0.0 {
            let (size, step) = (54.0 * u, 74.0 * u);
            let left = self.size.x * 0.5 - step * 2.5;
            self.rect(left - 12.0 * u, 60.0 * u, step * 5.0 + 24.0 * u, size + 24.0 * u, [0.004, 0.005, 0.008, 0.9]);
            for k in 0..5 {
                let colour = if board.lights > k as f32 { [1.0, 0.03, 0.01, 1.0] } else { [0.03, 0.03, 0.035, 1.0] };
                self.rect(left + k as f32 * step + (step - size) * 0.5, 72.0 * u, size, size, colour);
            }
        }
        if board.over && !board.qualifying {
            let place = board.rows.iter().position(|r| r.player).map_or(0, |k| k + 1);
            self.text(&format!("FINISHED  P{place}"), self.size.x * 0.5, self.size.y * 0.34, 1, 72.0 * u, 0.5, WHITE);
            self.text("ENTER  RESULTS     N  NEW RACE", self.size.x * 0.5, self.size.y * 0.34 + 50.0 * u, 0, 30.0 * u, 0.5, MUTED);
        }
        self.session(board);
    }

    fn session(&mut self, board: &Board) {
        let u = self.unit;
        let own = board.rows.iter().position(|row| row.player);
        let (title, colour, note) = if let Some(left) = board.waiting {
            let compound = own.and_then(|k| board.rows[k].compound).unwrap_or_default();
            let name = ["SOFT", "MEDIUM", "HARD"][compound.index()];
            (format!("GRID P{}   START ON {name}", own.unwrap_or(0) + 1), rubber(compound), format!("{}  CHANGE TYRES     ENTER  START NOW     {left:.0}", board.pit_key))
        } else if board.qualifying && board.over {
            (format!("QUALIFIED P{}", own.unwrap_or(0) + 1), GREEN, "ENTER  TO THE GRID".to_string())
        } else if let Some(sector) = board.sector {
            let gap = if sector.place == 1 { "FASTEST".to_string() } else { format!("+{:.3}", sector.gap) };
            (format!("SECTOR {}   P{}", sector.number, sector.place), if sector.place == 1 { PURPLE } else { AMBER }, gap)
        } else {
            return;
        };
        let w = self.width(&title, 1, 40.0 * u).max(self.width(&note, 0, 24.0 * u)) + 56.0 * u;
        let (x, y) = (self.size.x * 0.5 - w * 0.5, 150.0 * u);
        self.rect(x, y, w, 96.0 * u, PANEL);
        self.rect(x, y, w, 5.0 * u, colour);
        self.text(&title, self.size.x * 0.5, y + 50.0 * u, 1, 40.0 * u, 0.5, WHITE);
        self.text(&note, self.size.x * 0.5, y + 82.0 * u, 0, 24.0 * u, 0.5, MUTED);
    }

    fn verdict(&mut self, board: &Board) {
        let u = self.unit;
        let text = match board.verdict {
            Some(Verdict::Warned(count)) => format!("TRACK LIMITS  {count} / {WARNINGS}"),
            Some(Verdict::Penalised(seconds)) => format!("TRACK LIMITS  +{seconds} SECONDS"),
            Some(Verdict::WrongWay) => "WRONG WAY".to_string(),
            Some(Verdict::CausedCollision) => "CAUSING A COLLISION  +5 SECONDS".to_string(),
            None => return,
        };
        let colour = if matches!(board.verdict, Some(Verdict::Warned(_))) { AMBER } else { SIGNAL };
        let w = self.width(&text, 1, 34.0 * u) + 48.0 * u;
        let (x, y) = (self.size.x * 0.5 - w * 0.5, 262.0 * u);
        self.rect(x, y, w, 58.0 * u, PANEL);
        self.rect(x, y, w, 4.0 * u, colour);
        self.text(&text, self.size.x * 0.5, y + 42.0 * u, 1, 34.0 * u, 0.5, WHITE);
    }

    fn pit_call(&mut self, pit: &PitCall) {
        if pit.call.is_none() && !pit.inside {
            return;
        }
        let u = self.unit;
        let (w, h) = (330.0 * u, 84.0 * u);
        let (x, y) = (self.size.x * 0.5 - w * 0.5, 160.0 * u);
        self.rect(x, y, w, h, PANEL);
        self.rect(x, y, 4.0 * u, h, if pit.limited { BLUE } else { AMBER });
        let title = match (pit.service, pit.limited) {
            (Some(_), _) => "STOPPED",
            (None, true) => "PIT LIMITER",
            _ if pit.call.is_none() => "PIT LANE",
            _ => "BOX THIS LAP",
        };
        self.text(title, x + 20.0 * u, y + 34.0 * u, 1, 30.0 * u, 0.0, WHITE);
        if let Some(compound) = pit.call {
            self.text(compound.letter(), x + w - 22.0 * u, y + 36.0 * u, 1, 36.0 * u, 1.0, rubber(compound));
        }
        match (pit.service, pit.away) {
            (Some(left), _) => self.text(&format!("{:.1}", left.max(0.0)), x + 20.0 * u, y + 70.0 * u, 0, 30.0 * u, 0.0, GREEN),
            (None, Some(away)) => {
                self.text(&format!("BOX {away:.0} M"), x + 20.0 * u, y + 70.0 * u, 0, 28.0 * u, 0.0, if away < 40.0 { GREEN } else { MUTED });
                self.rect(x + 150.0 * u, y + 56.0 * u, 158.0 * u, 10.0 * u, [0.05, 0.055, 0.065, 1.0]);
                self.rect(x + 150.0 * u, y + 56.0 * u, 158.0 * u * (1.0 - away / 150.0).clamp(0.0, 1.0), 10.0 * u, GREEN);
            }
            _ => {}
        }
    }

    fn tyres(&mut self, car: &Car) {
        let u = self.unit;
        let (w, h) = (196.0 * u, 172.0 * u);
        let (x, y) = (self.size.x - w - 36.0 * u, self.size.y - h - 30.0 * u);
        self.rect(x, y, w, h, PANEL);
        let tyres = &car.tyres;
        for k in 0..4 {
            let (tx, ty) = (x + if k % 2 == 0 { 16.0 } else { 152.0 } * u, y + if k < 2 { 14.0 } else { 94.0 } * u);
            let (tw, th) = (28.0 * u, 64.0 * u);
            self.rect(tx, ty, tw, th, warmth(tyres.heat[k]));
            self.rect(tx, ty, tw, th * tyres.wear(), [0.0, 0.0, 0.0, 0.55]);
        }
        self.text(tyres.compound.letter(), x + w * 0.5, y + 62.0 * u, 2, 56.0 * u, 0.5, rubber(tyres.compound));
        let life = tyres.life();
        let colour = if life > 0.5 { WHITE } else if life > 0.2 { AMBER } else { SIGNAL };
        self.text(&format!("{:.0}%", life * 100.0), x + w * 0.5, y + 108.0 * u, 1, 34.0 * u, 0.5, colour);
        let broken = [("WING", car.damage.wing), ("SUSP", car.damage.suspension)];
        for (k, (part, level)) in broken.into_iter().filter(|(_, level)| *level > 0).enumerate() {
            let top = y - (44.0 + k as f32 * 42.0) * u;
            self.rect(x, top, w, 36.0 * u, PANEL);
            self.rect(x, top, 4.0 * u, 36.0 * u, if level > 1 { SIGNAL } else { AMBER });
            self.text(part, x + 18.0 * u, top + 26.0 * u, 0, 24.0 * u, 0.0, WHITE);
            self.text(if level > 1 { "BROKEN" } else { "BENT" }, x + w - 14.0 * u, top + 26.0 * u, 0, 24.0 * u, 1.0, if level > 1 { SIGNAL } else { AMBER });
        }
        let heat = tyres.heat.iter().sum::<f32>() / 4.0;
        self.text(&format!("{heat:.0} C"), x + w * 0.5, y + 142.0 * u, 0, 24.0 * u, 0.5, MUTED);
    }

    fn dash(&mut self, car: &Car) {
        let u = self.unit;
        let (w, h) = (430.0 * u, 128.0 * u);
        let (x, y) = (self.size.x * 0.5 - w * 0.5, self.size.y - h - 30.0 * u);
        self.rect(x, y, w, h, PANEL);
        for (k, (label, share, colour)) in [("BATTERY", car.charge, BLUE), ("BOOST", car.boost, PURPLE)].into_iter().enumerate() {
            let left = x + k as f32 * w * 0.5;
            self.rect(left, y - 26.0 * u, w * 0.5 - 3.0 * u, 22.0 * u, PANEL);
            self.text(label, left + 8.0 * u, y - 9.0 * u, 0, 15.0 * u, 0.0, MUTED);
            self.rect(left + 76.0 * u, y - 19.0 * u, 126.0 * u, 8.0 * u, [0.05, 0.055, 0.065, 1.0]);
            self.rect(left + 76.0 * u, y - 19.0 * u, 126.0 * u * share.clamp(0.0, 1.0), 8.0 * u, if k == 1 && car.controls.boost { WHITE } else { colour });
        }
        let share = ((car.rpm - 6000.0) / (MAX_RPM - 6000.0)).clamp(0.0, 1.0);
        for i in 0..15 {
            let lit = share * 15.0 > i as f32 + 0.2;
            let colour = match (lit, i) {
                (false, _) => [0.05, 0.055, 0.065, 1.0],
                (true, 0..=4) => GREEN,
                (true, 5..=9) => SIGNAL,
                _ => BLUE,
            };
            self.rect(x + (14.0 + i as f32 * 27.0) * u, y + 12.0 * u, 23.0 * u, 9.0 * u, colour);
        }
        self.text(&format!("{}", car.gear + 1), x + w * 0.5, y + 108.0 * u, 2, 96.0 * u, 0.5, WHITE);
        let (speed, unit) = self.speed(car);
        self.text(&speed, x + 128.0 * u, y + 88.0 * u, 2, 58.0 * u, 1.0, WHITE);
        self.text(unit, x + 128.0 * u, y + 112.0 * u, 0, 18.0 * u, 1.0, MUTED);
        let bars = [(car.controls.throttle, GREEN), (car.controls.brake, SIGNAL)];
        for (k, (value, colour)) in bars.into_iter().enumerate() {
            let by = y + (46.0 + k as f32 * 22.0) * u;
            self.rect(x + 290.0 * u, by, 122.0 * u, 12.0 * u, [0.05, 0.055, 0.065, 1.0]);
            self.rect(x + 290.0 * u, by, 122.0 * u * value.clamp(0.0, 1.0), 12.0 * u, colour);
        }
        let by = y + 94.0 * u;
        self.rect(x + 290.0 * u, by, 122.0 * u, 12.0 * u, [0.05, 0.055, 0.065, 1.0]);
        let steer = car.controls.steer.clamp(-1.0, 1.0);
        self.rect(x + (349.0 + steer * 57.0) * u, by, 5.0 * u, 12.0 * u, WHITE);
    }

    fn map(&mut self, status: &Status) {
        let u = self.unit;
        let extent = 210.0 * u;
        let samples = &status.track.samples;
        let (mut low, mut high) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for sample in samples {
            let p = Vec2::new(sample.pos.x, sample.pos.z);
            low = low.min(p);
            high = high.max(p);
        }
        let scale = extent / (high - low).max_element();
        let corner = Vec2::new(36.0 * u, self.size.y - 30.0 * u - (high.y - low.y) * scale);
        let at = |x: f32, z: f32| corner + (Vec2::new(x, z) - low) * scale;
        for (width, colour) in [(8.0, [0.0, 0.0, 0.0, 0.55]), (3.5, WHITE)] {
            for i in (0..samples.len()).step_by(8) {
                let (a, b) = (samples[i].pos, samples[(i + 8) % samples.len()].pos);
                self.line(at(a.x, a.z), at(b.x, b.z), width * u, colour);
            }
        }
        for row in status.board.iter().flat_map(|board| &board.rows).filter(|row| !row.player) {
            let (p, [r, g, b]) = (at(row.place.x, row.place.y), row.colour);
            self.rect(p.x - 5.5 * u, p.y - 5.5 * u, 11.0 * u, 11.0 * u, [0.0, 0.0, 0.0, 0.8]);
            self.rect(p.x - 4.0 * u, p.y - 4.0 * u, 8.0 * u, 8.0 * u, [r, g, b, 1.0]);
        }
        let p = at(status.car.position.x, status.car.position.z);
        self.rect(p.x - 7.0 * u, p.y - 7.0 * u, 14.0 * u, 14.0 * u, [0.0, 0.0, 0.0, 0.8]);
        self.rect(p.x - 5.0 * u, p.y - 5.0 * u, 10.0 * u, 10.0 * u, SIGNAL);
    }
}
