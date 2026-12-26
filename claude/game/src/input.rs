use crate::menu::Press;
use crate::sim::Controls;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use winit::keyboard::KeyCode;

pub const CONFIRMING: f32 = 3.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    NextView,
    Reset,
    Quit,
    Setup,
    Full,
    Skip,
    NextTime,
    NextTrack,
    NewRace,
    Easier,
    Harder,
    Mute,
    Pit,
    ShiftUp,
    ShiftDown,
    Pause,
    Press(Press),
}

pub fn menu_key(code: KeyCode) -> Option<Press> {
    match code {
        KeyCode::ArrowUp | KeyCode::KeyW => Some(Press::Up),
        KeyCode::ArrowDown | KeyCode::KeyS => Some(Press::Down),
        KeyCode::ArrowLeft | KeyCode::KeyA => Some(Press::Left),
        KeyCode::ArrowRight | KeyCode::KeyD => Some(Press::Right),
        KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => Some(Press::Accept),
        KeyCode::Escape | KeyCode::Backspace => Some(Press::Back),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Throttle,
    Brake,
    Left,
    Right,
    Boost,
    GearUp,
    GearDown,
    Pit,
    View,
    Behind,
    Reset,
}

impl Action {
    pub const ALL: [Action; 11] =
        [Action::Throttle, Action::Brake, Action::Left, Action::Right, Action::Boost, Action::GearUp, Action::GearDown, Action::Pit, Action::View, Action::Behind, Action::Reset];

    fn usual(self) -> KeyCode {
        match self {
            Action::Throttle => KeyCode::KeyW,
            Action::Brake => KeyCode::KeyS,
            Action::Left => KeyCode::KeyA,
            Action::Right => KeyCode::KeyD,
            Action::Boost => KeyCode::Space,
            Action::GearUp => KeyCode::KeyE,
            Action::GearDown => KeyCode::KeyQ,
            Action::Pit => KeyCode::KeyP,
            Action::View => KeyCode::KeyC,
            Action::Behind => KeyCode::KeyV,
            Action::Reset => KeyCode::KeyR,
        }
    }

    fn command(self) -> Option<Command> {
        match self {
            Action::GearUp => Some(Command::ShiftUp),
            Action::GearDown => Some(Command::ShiftDown),
            Action::Pit => Some(Command::Pit),
            Action::View => Some(Command::NextView),
            Action::Reset => Some(Command::Reset),
            _ => None,
        }
    }
}

const SPOKEN_FOR: [KeyCode; 3] = [KeyCode::KeyW, KeyCode::KeyS, KeyCode::Space];
const NAMES: [(KeyCode, &str); 65] = [
    (KeyCode::KeyA, "A"), (KeyCode::KeyB, "B"), (KeyCode::KeyC, "C"), (KeyCode::KeyD, "D"), (KeyCode::KeyE, "E"), (KeyCode::KeyF, "F"),
    (KeyCode::KeyG, "G"), (KeyCode::KeyH, "H"), (KeyCode::KeyI, "I"), (KeyCode::KeyJ, "J"), (KeyCode::KeyL, "L"), (KeyCode::KeyO, "O"),
    (KeyCode::KeyP, "P"), (KeyCode::KeyQ, "Q"), (KeyCode::KeyR, "R"), (KeyCode::KeyS, "S"), (KeyCode::KeyU, "U"), (KeyCode::KeyV, "V"),
    (KeyCode::KeyW, "W"), (KeyCode::KeyX, "X"), (KeyCode::KeyY, "Y"), (KeyCode::KeyZ, "Z"),
    (KeyCode::Digit0, "0"), (KeyCode::Digit1, "1"), (KeyCode::Digit2, "2"), (KeyCode::Digit3, "3"), (KeyCode::Digit4, "4"),
    (KeyCode::Digit5, "5"), (KeyCode::Digit6, "6"), (KeyCode::Digit7, "7"), (KeyCode::Digit8, "8"), (KeyCode::Digit9, "9"),
    (KeyCode::Numpad0, "NUM 0"), (KeyCode::Numpad1, "NUM 1"), (KeyCode::Numpad2, "NUM 2"), (KeyCode::Numpad3, "NUM 3"), (KeyCode::Numpad4, "NUM 4"),
    (KeyCode::Numpad5, "NUM 5"), (KeyCode::Numpad6, "NUM 6"), (KeyCode::Numpad7, "NUM 7"), (KeyCode::Numpad8, "NUM 8"), (KeyCode::Numpad9, "NUM 9"),
    (KeyCode::Space, "SPACE"), (KeyCode::Tab, "TAB"), (KeyCode::CapsLock, "CAPS LOCK"), (KeyCode::ShiftLeft, "LEFT SHIFT"), (KeyCode::ShiftRight, "RIGHT SHIFT"),
    (KeyCode::ControlLeft, "LEFT CTRL"), (KeyCode::ControlRight, "RIGHT CTRL"), (KeyCode::AltLeft, "LEFT ALT"), (KeyCode::AltRight, "RIGHT ALT"),
    (KeyCode::Comma, "COMMA"), (KeyCode::Period, "PERIOD"), (KeyCode::Slash, "SLASH"), (KeyCode::Semicolon, "SEMICOLON"), (KeyCode::Quote, "QUOTE"),
    (KeyCode::BracketLeft, "LEFT BRACKET"), (KeyCode::BracketRight, "RIGHT BRACKET"), (KeyCode::Backslash, "BACKSLASH"), (KeyCode::Backquote, "BACKQUOTE"),
    (KeyCode::Insert, "INSERT"), (KeyCode::Delete, "DELETE"), (KeyCode::Home, "HOME"), (KeyCode::End, "END"), (KeyCode::PageUp, "PAGE UP"),
];

pub fn key_name(code: KeyCode) -> Option<&'static str> {
    NAMES.iter().find(|(known, _)| *known == code).map(|(_, name)| *name)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bound {
    Set,
    Swapped(Action),
    Refused,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(from = "BTreeMap<Action, String>", into = "BTreeMap<Action, String>")]
pub struct Keys([KeyCode; Action::ALL.len()]);

impl Default for Keys {
    fn default() -> Keys {
        Keys(Action::ALL.map(Action::usual))
    }
}

impl From<BTreeMap<Action, String>> for Keys {
    fn from(kept: BTreeMap<Action, String>) -> Keys {
        let mut keys = Keys::default();
        for (action, name) in &kept {
            let Some((code, _)) = NAMES.iter().find(|(_, known)| known == name) else { return Keys::default() };
            keys.0[*action as usize] = *code;
        }
        for action in [Action::Behind].into_iter().filter(|action| !kept.contains_key(action)) {
            let taken = |keys: &Keys, code: KeyCode| Action::ALL.iter().any(|other| *other != action && keys.code(*other) == code);
            if taken(&keys, keys.code(action)) {
                keys.0[action as usize] = NAMES.iter().map(|(code, _)| *code).find(|code| !taken(&keys, *code) && !SPOKEN_FOR.contains(code)).unwrap_or(action.usual());
            }
        }
        let repeated = keys.0.iter().enumerate().any(|(k, code)| keys.0[..k].contains(code));
        if repeated { Keys::default() } else { keys }
    }
}

impl From<Keys> for BTreeMap<Action, String> {
    fn from(keys: Keys) -> BTreeMap<Action, String> {
        Action::ALL.iter().map(|action| (*action, keys.name(*action).to_string())).collect()
    }
}

impl Keys {
    pub fn code(&self, action: Action) -> KeyCode {
        self.0[action as usize]
    }

    pub fn name(&self, action: Action) -> &'static str {
        key_name(self.code(action)).unwrap_or("")
    }

    fn action(&self, code: KeyCode) -> Option<Action> {
        Action::ALL.into_iter().find(|action| self.code(*action) == code)
    }

    pub fn bind(&mut self, action: Action, code: KeyCode) -> Bound {
        if key_name(code).is_none() {
            return Bound::Refused;
        }
        let other = self.action(code).filter(|other| *other != action);
        if let Some(other) = other {
            self.0[other as usize] = self.code(action);
        }
        self.0[action as usize] = code;
        other.map_or(Bound::Set, Bound::Swapped)
    }
}

#[derive(Default)]
pub struct Confirm {
    asked: Option<(Command, f32)>,
}

impl Confirm {
    pub fn agrees(&mut self, command: Command, now: f32) -> bool {
        let agreed = self.asked.is_some_and(|(before, since)| before == command && (0.0..CONFIRMING).contains(&(now - since)));
        self.asked = (!agreed).then_some((command, now));
        agreed
    }
}

#[derive(Default)]
pub struct Keyboard {
    pub keys: Keys,
    held: HashSet<KeyCode>,
}

impl Keyboard {
    pub fn press(&mut self, code: KeyCode) -> Option<Command> {
        if !self.held.insert(code) {
            return None;
        }
        match code {
            KeyCode::Escape => Some(Command::Quit),
            KeyCode::F11 => Some(Command::Full),
            KeyCode::F2 => Some(Command::Setup),
            KeyCode::KeyM => Some(Command::NextTrack),
            KeyCode::KeyT => Some(Command::NextTime),
            KeyCode::KeyN => Some(Command::NewRace),
            KeyCode::Minus => Some(Command::Easier),
            KeyCode::Equal => Some(Command::Harder),
            KeyCode::KeyK => Some(Command::Mute),
            KeyCode::Enter => Some(Command::Skip),
            _ => self.keys.action(code).and_then(Action::command),
        }
    }

    pub fn release(&mut self, code: KeyCode) {
        self.held.remove(&code);
    }

    pub fn release_all(&mut self) {
        self.held.clear();
    }

    pub fn looks_behind(&self) -> bool {
        self.held.contains(&self.keys.code(Action::Behind))
    }

    pub fn direction(&self) -> Option<Press> {
        let wanted = |press: &Press| self.held.iter().any(|code| menu_key(*code) == Some(*press));
        [Press::Up, Press::Down, Press::Left, Press::Right].into_iter().find(wanted)
    }

    pub fn controls(&self) -> Controls {
        let held = |action: Action| self.held.contains(&self.keys.code(action));
        let down = |action: Action, arrow: KeyCode| (held(action) || self.held.contains(&arrow)) as u8 as f32;
        Controls {
            throttle: down(Action::Throttle, KeyCode::ArrowUp),
            brake: down(Action::Brake, KeyCode::ArrowDown),
            steer: down(Action::Right, KeyCode::ArrowRight) - down(Action::Left, KeyCode::ArrowLeft),
            boost: held(Action::Boost),
            ..Default::default()
        }
    }
}

const RESTING: f32 = 0.05;

pub fn choose(keys: Controls, controller: Option<Controls>, typing: &mut bool) -> Controls {
    let Some(found) = controller else {
        *typing = true;
        return keys;
    };
    let active = |controls: &Controls| controls.steer.abs().max(controls.throttle).max(controls.brake) > RESTING;
    *typing = keys.steer != 0.0 || !active(&found) && (*typing || active(&keys));
    let (steer, device) = if *typing { (keys.steer, keys.device) } else { (found.steer, found.device) };
    Controls { throttle: found.throttle.max(keys.throttle), brake: found.brake.max(keys.brake), steer, device, boost: found.boost || keys.boost, ..found }
}
