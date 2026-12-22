use crate::menu::Press;
use crate::sim::Controls;
use std::collections::HashSet;
use winit::keyboard::KeyCode;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    NextView,
    Reset,
    Quit,
    Setup,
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

#[derive(Default)]
pub struct Keyboard {
    held: HashSet<KeyCode>,
}

impl Keyboard {
    pub fn press(&mut self, code: KeyCode) -> Option<Command> {
        if !self.held.insert(code) {
            return None;
        }
        match code {
            KeyCode::KeyC => Some(Command::NextView),
            KeyCode::KeyR => Some(Command::Reset),
            KeyCode::Escape => Some(Command::Quit),
            KeyCode::F2 => Some(Command::Setup),
            KeyCode::KeyM => Some(Command::NextTrack),
            KeyCode::KeyT => Some(Command::NextTime),
            KeyCode::KeyN => Some(Command::NewRace),
            KeyCode::Minus => Some(Command::Easier),
            KeyCode::Equal => Some(Command::Harder),
            KeyCode::KeyK => Some(Command::Mute),
            KeyCode::KeyP => Some(Command::Pit),
            KeyCode::KeyE => Some(Command::ShiftUp),
            KeyCode::KeyQ => Some(Command::ShiftDown),
            KeyCode::Enter => Some(Command::Skip),
            _ => None,
        }
    }

    pub fn release(&mut self, code: KeyCode) {
        self.held.remove(&code);
    }

    pub fn release_all(&mut self) {
        self.held.clear();
    }

    pub fn direction(&self) -> Option<Press> {
        let wanted = |press: &Press| self.held.iter().any(|code| menu_key(*code) == Some(*press));
        [Press::Up, Press::Down, Press::Left, Press::Right].into_iter().find(wanted)
    }

    pub fn controls(&self) -> Controls {
        let down = |codes: [KeyCode; 2]| codes.iter().any(|code| self.held.contains(code)) as u8 as f32;
        Controls {
            throttle: down([KeyCode::KeyW, KeyCode::ArrowUp]),
            brake: down([KeyCode::KeyS, KeyCode::ArrowDown]),
            steer: down([KeyCode::KeyD, KeyCode::ArrowRight]) - down([KeyCode::KeyA, KeyCode::ArrowLeft]),
            boost: self.held.contains(&KeyCode::Space),
            ..Default::default()
        }
    }
}

pub fn choose(keys: Controls, controller: Option<Controls>) -> Controls {
    let pressed = keys.throttle != 0.0 || keys.brake != 0.0 || keys.steer != 0.0;
    let controller = controller.map(|found| Controls { boost: found.boost || keys.boost, ..found });
    controller.filter(|_| !pressed).unwrap_or(keys)
}
