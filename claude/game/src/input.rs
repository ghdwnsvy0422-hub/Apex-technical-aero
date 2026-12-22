use crate::sim::Controls;
use std::collections::HashSet;
use winit::keyboard::KeyCode;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    NextView,
    Reset,
    Quit,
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
            _ => None,
        }
    }

    pub fn release(&mut self, code: KeyCode) {
        self.held.remove(&code);
    }

    pub fn release_all(&mut self) {
        self.held.clear();
    }

    pub fn controls(&self) -> Controls {
        let down = |codes: [KeyCode; 2]| codes.iter().any(|code| self.held.contains(code)) as u8 as f32;
        Controls {
            throttle: down([KeyCode::KeyW, KeyCode::ArrowUp]),
            brake: down([KeyCode::KeyS, KeyCode::ArrowDown]),
            steer: down([KeyCode::KeyD, KeyCode::ArrowRight]) - down([KeyCode::KeyA, KeyCode::ArrowLeft]),
        }
    }
}
