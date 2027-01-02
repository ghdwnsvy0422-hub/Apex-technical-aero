use crate::input::Command;
use crate::menu::Press;
use crate::sim::{Controls, Device};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const CURVES: [f32; 3] = [2.2, 1.7, 1.2];
const SWAPPED: f32 = 1.0;
const HELD: f32 = 0.25;
const TRIGGER_DEADZONE: f32 = 0.05;
const PEDAL_DEADZONE: f32 = 0.03;
const PEDAL_FULL: f32 = 0.97;
const QUARTER_TURN: f32 = 0.5;
const WHEEL_TRAVEL: f32 = 0.06;
const WHEEL_TOLERANCE: f32 = 0.015;
const PEDAL_TRAVEL: f32 = 0.3;
const PEDAL_TOLERANCE: f32 = 0.04;
const HOLD_SECONDS: f32 = 0.7;
const FEWEST_VALUES: usize = 4;
const LEAN: f32 = 0.6;
const UPRIGHT: f32 = 0.35;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Part {
    Steer,
    Throttle,
    Brake,
    View,
    Behind,
    Reset,
    Other,
    Across,
    Along,
    Up,
    Down,
    Left,
    Right,
    Accept,
    Back,
    Pause,
    Pit,
    ShiftUp,
    ShiftDown,
}

impl Part {
    fn press(self) -> Option<Press> {
        match self {
            Part::Up => Some(Press::Up),
            Part::Down => Some(Press::Down),
            Part::Left => Some(Press::Left),
            Part::Right => Some(Press::Right),
            Part::Accept => Some(Press::Accept),
            Part::Back => Some(Press::Back),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Hold {
    #[default]
    Keys,
    Pad,
    Wheel,
    Touch,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Signal {
    Connected { device: usize, key: String, name: String, standard: bool },
    Disconnected { device: usize },
    Axis { device: usize, code: u32, value: f32, part: Part },
    Button { device: usize, code: u32, down: bool, part: Part },
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Source {
    pub device: String,
    pub code: u32,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Range {
    pub source: Source,
    pub rest: f32,
    pub full: f32,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Binding {
    pub left: Range,
    pub throttle: Range,
    pub brake: Range,
    pub view: Option<Source>,
    pub reset: Option<Source>,
    #[serde(default)]
    pub boost: Option<Source>,
    #[serde(default)]
    pub pit: Option<Source>,
    #[serde(default)]
    pub pause: Option<Source>,
    #[serde(default)]
    pub up: Option<Source>,
    #[serde(default)]
    pub down: Option<Source>,
    #[serde(default)]
    pub behind: Option<Source>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Prompt {
    pub step: usize,
    pub steps: usize,
    pub text: &'static str,
    pub held: f32,
}

struct Connected {
    key: String,
    name: String,
    standard: bool,
    values: BTreeMap<u32, f32>,
    parts: [f32; 3],
    leaning: BTreeMap<u32, Press>,
    boost: Option<u32>,
    behind: Option<u32>,
}

struct Seen {
    low: f32,
    high: f32,
    last: f32,
    changes: usize,
}

struct Setup {
    step: usize,
    ranges: Vec<Range>,
    buttons: Vec<Option<Source>>,
    seen: BTreeMap<(usize, u32), Seen>,
    anchor: Option<((usize, u32), f32)>,
    held: f32,
}

pub struct Devices {
    connected: BTreeMap<usize, Connected>,
    binding: Option<Binding>,
    setup: Option<Setup>,
    fresh: bool,
    pub reach: f32,
    pub dead: f32,
    pub curve: f32,
    menu: bool,
    held: Option<usize>,
    idle: f32,
    dropped: bool,
}

const STEPS: [&str; 14] = [
    "휠을 왼쪽으로 90도 돌린 채 기다리세요",
    "휠을 가운데로 되돌리세요",
    "가속 페달을 끝까지 밟은 채 기다리세요",
    "가속 페달에서 발을 떼세요",
    "브레이크 페달을 끝까지 밟은 채 기다리세요",
    "브레이크 페달에서 발을 떼세요",
    "시점을 바꿀 버튼을 누르세요",
    "차를 되돌릴 버튼을 누르세요",
    "부스트로 쓸 버튼을 누르세요",
    "피트를 부를 버튼을 누르세요",
    "메뉴를 열 버튼을 누르세요",
    "기어를 올릴 버튼을 누르세요",
    "기어를 내릴 버튼을 누르세요",
    "누르고 있는 동안 뒤를 볼 버튼을 누르세요",
];
const FIRST_BUTTON: usize = 6;

impl Range {
    fn share(&self, value: f32) -> f32 {
        (value - self.rest) / (self.full - self.rest)
    }

    fn pedal(&self, value: f32) -> f32 {
        ((self.share(value) - PEDAL_DEADZONE) / (PEDAL_FULL - PEDAL_DEADZONE)).clamp(0.0, 1.0)
    }

    fn usable(&self) -> bool {
        self.full.is_finite() && self.rest.is_finite() && (self.full - self.rest).abs() >= WHEEL_TRAVEL * 0.5
    }
}

impl Binding {
    fn drives(&self, key: &str) -> bool {
        [&self.left, &self.throttle, &self.brake].iter().any(|range| range.source.device == key)
    }

    fn uses(&self, key: &str) -> bool {
        let buttons = [&self.view, &self.reset, &self.boost, &self.pit, &self.pause, &self.up, &self.down, &self.behind];
        self.drives(key) || buttons.into_iter().flatten().any(|source| source.device == key)
    }

    fn usable(&self) -> bool {
        self.left.usable() && self.throttle.usable() && self.brake.usable()
    }
}

impl Connected {
    fn lean(&mut self, code: u32, value: f32, part: Part) -> Option<Command> {
        let (less, more) = match part {
            Part::Steer | Part::Across if self.standard => (Press::Left, Press::Right),
            Part::Along if self.standard => (Press::Down, Press::Up),
            _ => return None,
        };
        let wanted = if value > 0.0 { more } else { less };
        let held = self.leaning.get(&code).copied();
        if value.abs() < UPRIGHT || held.is_some_and(|held| held != wanted) {
            self.leaning.remove(&code);
        }
        if value.abs() < LEAN || held == Some(wanted) {
            return None;
        }
        self.leaning.insert(code, wanted);
        Some(Command::Press(wanted))
    }
}

impl Setup {
    fn new() -> Setup {
        Setup { step: 0, ranges: Vec::new(), buttons: Vec::new(), seen: BTreeMap::new(), anchor: None, held: 0.0 }
    }

    fn observe(&mut self, id: (usize, u32), value: f32) {
        let seen = self.seen.entry(id).or_insert(Seen { low: value, high: value, last: value, changes: 0 });
        seen.changes += (seen.last != value) as usize;
        seen.low = seen.low.min(value);
        seen.high = seen.high.max(value);
        seen.last = value;
    }

    fn next(&mut self) {
        self.step += 1;
        self.anchor = None;
        self.held = 0.0;
        for seen in self.seen.values_mut() {
            *seen = Seen { low: seen.last, high: seen.last, last: seen.last, changes: 0 };
        }
    }

    fn candidate(&self, source: impl Fn(usize, u32) -> Option<Source>) -> Option<(usize, u32)> {
        let travel = if self.step < 2 { WHEEL_TRAVEL } else { PEDAL_TRAVEL };
        let releasing = self.step % 2 == 1;
        let allowed = |id: &(usize, u32), seen: &Seen| {
            let Some(found) = source(id.0, id.1) else { return false };
            if releasing {
                let range = self.ranges.last().expect("a step before the release");
                return range.source == found && (seen.last - range.full).abs() >= travel * 0.7;
            }
            let moved = seen.high - seen.low;
            if moved < travel || seen.changes < FEWEST_VALUES {
                return false;
            }
            match self.ranges.iter().position(|range| range.source == found) {
                None => true,
                Some(1) => self.ranges[1].share(seen.last) <= -PEDAL_TRAVEL,
                Some(_) => false,
            }
        };
        self.seen
            .iter()
            .filter(|(id, seen)| allowed(id, seen))
            .max_by(|(_, a), (_, b)| (a.high - a.low).total_cmp(&(b.high - b.low)))
            .map(|(id, _)| *id)
    }
}

impl Devices {
    pub fn new(binding: Option<Binding>) -> Devices {
        Devices { connected: BTreeMap::new(), binding: binding.filter(Binding::usable), setup: None, fresh: false, reach: 1.0, dead: 0.15, curve: CURVES[1], menu: false, held: None, idle: 0.0, dropped: false }
    }

    pub fn in_menu(&mut self, open: bool) {
        self.menu = open;
    }

    pub fn is_whole(&self) -> bool {
        self.binding.as_ref().is_some_and(|binding| [&binding.left, &binding.throttle, &binding.brake].iter().all(|range| self.connected.values().any(|c| c.key == range.source.device)))
    }

    pub fn was_in_hand(&mut self) -> bool {
        std::mem::take(&mut self.dropped)
    }

    pub fn finished(&mut self) -> Option<Binding> {
        std::mem::take(&mut self.fresh).then(|| self.binding.clone()).flatten()
    }

    pub fn apply(&mut self, signal: Signal) -> Option<Command> {
        match signal {
            Signal::Connected { device, key, name, standard } => {
                self.connected.insert(device, Connected { key, name, standard, values: BTreeMap::new(), parts: [0.0; 3], leaning: BTreeMap::new(), boost: None, behind: None });
            }
            Signal::Disconnected { device } => {
                if self.connected.remove(&device).is_some() {
                    self.setup = None;
                    self.dropped = self.held.take_if(|held| *held == device).is_some();
                }
            }
            Signal::Axis { device, code, value, part } => {
                let found = self.connected.get_mut(&device).filter(|_| value.is_finite())?;
                found.values.insert(code, value);
                if (part as usize) < found.parts.len() {
                    found.parts[part as usize] = value;
                }
                if part != Part::Other && value.abs() > HELD {
                    self.grasp(device);
                }
                let found = self.connected.get_mut(&device)?;
                if let Some(setup) = &mut self.setup {
                    setup.observe((device, code), value);
                    return None;
                }
                return found.lean(code, value, part);
            }
            Signal::Button { device, code, down, part } => return self.button(device, code, down, part),
        }
        None
    }

    fn grasp(&mut self, device: usize) {
        if self.held.is_none_or(|held| held == device || self.idle >= SWAPPED) {
            (self.held, self.idle) = (Some(device), 0.0);
        }
    }

    fn button(&mut self, device: usize, code: u32, down: bool, part: Part) -> Option<Command> {
        if self.connected.contains_key(&device) {
            self.grasp(device);
        }
        let found = self.connected.get_mut(&device)?;
        if !down {
            found.leaning.remove(&code);
            found.boost.take_if(|held| *held == code);
            found.behind.take_if(|held| *held == code);
            return None;
        }
        let source = Source { device: found.key.clone(), code };
        if let Some(setup) = &mut self.setup {
            let taken = setup.ranges.iter().any(|range| range.source == source) || setup.buttons.contains(&Some(source.clone()));
            if setup.step >= FIRST_BUTTON && !taken {
                setup.buttons.push(Some(source));
                setup.next();
                self.finish();
            }
            return None;
        }
        if let Some(binding) = self.binding.as_ref().filter(|binding| binding.uses(&found.key) && !(self.menu && found.standard && part.press().is_some())) {
            let chosen = [
                (&binding.view, Command::NextView),
                (&binding.reset, Command::Reset),
                (&binding.pit, Command::Pit),
                (&binding.pause, Command::Pause),
                (&binding.up, Command::ShiftUp),
                (&binding.down, Command::ShiftDown),
            ];
            if let Some((_, command)) = chosen.into_iter().find(|(known, _)| known.as_ref() == Some(&source)) {
                return Some(command);
            } else if binding.boost.as_ref() == Some(&source) {
                found.boost = Some(code);
                return part.press().filter(|_| found.standard).map(Command::Press);
            } else if binding.behind.as_ref() == Some(&source) {
                found.behind = Some(code);
                return part.press().filter(|_| found.standard).map(Command::Press);
            } else if matches!(part, Part::View | Part::Reset) {
                return None;
            }
        }
        if part == Part::Accept && found.standard {
            found.boost = Some(code);
        }
        if part == Part::Behind && found.standard {
            found.behind = Some(code);
        }
        if let Some(press) = part.press().filter(|_| found.standard) {
            if !matches!(press, Press::Accept | Press::Back) {
                found.leaning.insert(code, press);
            }
            return Some(Command::Press(press));
        }
        match part {
            Part::Pause if found.standard => Some(Command::Pause),
            Part::View if found.standard => Some(Command::NextView),
            Part::Reset if found.standard => Some(Command::Reset),
            Part::Pit if found.standard => Some(Command::Pit),
            Part::ShiftUp => Some(Command::ShiftUp),
            Part::ShiftDown => Some(Command::ShiftDown),
            _ => None,
        }
    }

    pub fn advance(&mut self, dt: f32) {
        let busy = self.held.and_then(|held| self.connected.get(&held)).is_some_and(|held| held.parts.iter().any(|value| value.abs() > HELD));
        self.idle = if busy { 0.0 } else { self.idle + dt };
        let connected = &self.connected;
        let Some(setup) = self.setup.as_mut().filter(|setup| setup.step < FIRST_BUTTON) else { return };
        let source = |device: usize, code: u32| connected.get(&device).map(|c| Source { device: c.key.clone(), code });
        let Some(id) = setup.candidate(source) else {
            setup.anchor = None;
            setup.held = 0.0;
            return;
        };
        let value = setup.seen[&id].last;
        let tolerance = if setup.step < 2 { WHEEL_TOLERANCE } else { PEDAL_TOLERANCE };
        match setup.anchor {
            Some((held, at)) if held == id && (at - value).abs() <= tolerance => setup.held += dt,
            _ => {
                setup.anchor = Some((id, value));
                setup.held = 0.0;
            }
        }
        if setup.held < HOLD_SECONDS {
            return;
        }
        if setup.step % 2 == 0 {
            let source = source(id.0, id.1).expect("a connected device");
            setup.ranges.push(Range { source, rest: value, full: value });
        } else {
            setup.ranges.last_mut().expect("a range").rest = value;
        }
        setup.next();
    }

    fn finish(&mut self) {
        let Some(setup) = self.setup.take_if(|setup| setup.step >= STEPS.len()) else { return };
        let [left, throttle, brake] = <[Range; 3]>::try_from(setup.ranges).expect("three ranges");
        let mut buttons = setup.buttons.into_iter();
        let [view, reset, boost, pit, pause, up, down, behind] = std::array::from_fn(|_| buttons.next().flatten());
        let binding = Binding { left, throttle, brake, view, reset, boost, pit, pause, up, down, behind };
        self.fresh = true;
        self.binding = Some(binding);
    }

    pub fn controls(&self) -> Option<Controls> {
        if self.setup.is_some() {
            return None;
        }
        let mut result: Option<Controls> = None;
        if let Some(binding) = &self.binding {
            let find = |range: &Range| self.connected.values().find(|c| c.key == range.source.device);
            let read = |range: &Range| {
                find(range).and_then(|c| c.values.get(&range.source.code)).copied().unwrap_or(range.rest)
            };
            if self.connected.values().any(|c| binding.drives(&c.key)) {
                let wheel = find(&binding.left).is_some();
                result = Some(Controls {
                    throttle: binding.throttle.pedal(read(&binding.throttle)),
                    brake: binding.brake.pedal(read(&binding.brake)),
                    steer: (-QUARTER_TURN * self.reach * binding.left.share(read(&binding.left))).clamp(-1.0, 1.0),
                    device: if wheel { Device::Wheel } else { Device::Stick },
                    boost: self.connected.values().any(|c| binding.uses(&c.key) && c.boost.is_some()),
                    back: false,
                    held: 0.0,
                    idle: 0.0,
                    typed: false,
                });
            }
        }
        for pad in self.connected.values().filter(|c| c.standard && !self.bound(&c.key)) {
            let total = result.get_or_insert(Controls { device: Device::Stick, ..Default::default() });
            let steer = beyond(pad.parts[0], self.dead).powf(self.curve) * pad.parts[0].signum();
            if total.device == Device::Stick && steer.abs() > total.steer.abs() {
                total.steer = steer;
            }
            total.throttle = total.throttle.max(beyond(pad.parts[1].max(0.0), TRIGGER_DEADZONE));
            total.boost |= pad.boost.is_some();
            total.brake = total.brake.max(beyond(pad.parts[2].max(0.0), TRIGGER_DEADZONE));
        }
        result
    }

    pub fn has_look_back(&self) -> bool {
        self.binding.as_ref().is_some_and(|binding| binding.behind.is_some())
    }

    pub fn looks_behind(&self) -> bool {
        self.connected.values().any(|c| c.behind.is_some())
    }

    pub fn direction(&self) -> Option<Press> {
        self.connected.values().find_map(|c| c.leaning.values().next().copied())
    }

    fn bound(&self, key: &str) -> bool {
        self.binding.as_ref().is_some_and(|binding| binding.uses(key))
    }

    pub fn unknown(&self) -> Option<&str> {
        self.connected.values().find(|c| !c.standard && !self.bound(&c.key)).map(|c| c.name.as_str())
    }

    pub fn hold(&self) -> Hold {
        if self.connected.values().any(|c| c.standard) {
            Hold::Pad
        } else if self.controls().is_some() {
            Hold::Wheel
        } else {
            Hold::Keys
        }
    }

    pub fn has_pad(&self) -> bool {
        self.connected.values().any(|c| c.standard && !self.bound(&c.key))
    }

    pub fn is_empty(&self) -> bool {
        self.connected.is_empty()
    }

    pub fn binding(&self) -> Option<&Binding> {
        self.binding.as_ref()
    }

    pub fn begin_setup(&mut self) {
        self.setup = (!self.connected.is_empty()).then(|| {
            let mut setup = Setup::new();
            for (id, device) in &self.connected {
                for (code, value) in &device.values {
                    setup.observe((*id, *code), *value);
                }
            }
            setup
        });
    }

    pub fn skip(&mut self) {
        if let Some(setup) = self.setup.as_mut().filter(|setup| setup.step >= FIRST_BUTTON) {
            setup.buttons.push(None);
            setup.next();
            self.finish();
        }
    }

    pub fn cancel_setup(&mut self) {
        self.setup = None;
    }

    pub fn prompt(&self) -> Option<Prompt> {
        self.setup.as_ref().map(|setup| Prompt {
            step: setup.step + 1,
            steps: STEPS.len(),
            text: STEPS[setup.step],
            held: (setup.held / HOLD_SECONDS).min(1.0),
        })
    }
}

fn beyond(value: f32, deadzone: f32) -> f32 {
    ((value.abs() - deadzone) / (1.0 - deadzone)).clamp(0.0, 1.0)
}
