use crate::canvas::{hex, Area, Canvas, Face};
use crate::input::Command;
use crate::sim::{Controls, Device};
use glam::Vec2;

const WHEEL_SIDE: f32 = 0.45;
const LOCK: f32 = 0.18;
const WHITE: u32 = 0xffffff;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pad {
    Throttle,
    Brake,
    Boost,
    Pit,
    View,
    Pause,
    Reset,
}

impl Pad {
    pub const ALL: [Pad; 7] = [Pad::Throttle, Pad::Brake, Pad::Boost, Pad::Pit, Pad::View, Pad::Pause, Pad::Reset];

    pub fn area(self, size: Vec2) -> Area {
        let (left, top, side) = match self {
            Pad::Throttle => (0.40, 0.43, 0.36),
            Pad::Brake => (0.80, 0.43, 0.36),
            Pad::Boost => (0.29, 0.285, 0.14),
            Pad::Pit => (0.46, 0.15, 0.125),
            Pad::View => (0.31, 0.15, 0.125),
            Pad::Pause => (0.16, 0.15, 0.125),
            Pad::Reset => (0.61, 0.15, 0.125),
        };
        Area::new(size.x - left * size.y, top * size.y, side * size.y, side * size.y)
    }

    fn word(self) -> &'static str {
        match self {
            Pad::Throttle => "가속",
            Pad::Brake => "제동",
            Pad::Boost => "부스트",
            Pad::Pit => "피트",
            Pad::View => "시점",
            Pad::Pause => "멈춤",
            Pad::Reset => "복귀",
        }
    }

    pub fn command(self) -> Option<Command> {
        match self {
            Pad::Pit => Some(Command::Pit),
            Pad::View => Some(Command::NextView),
            Pad::Pause => Some(Command::Pause),
            Pad::Reset => Some(Command::Reset),
            _ => None,
        }
    }
}

struct Finger {
    id: u64,
    at: Vec2,
    wheel: Option<f32>,
}

#[derive(Default)]
pub struct Touch {
    fingers: Vec<Finger>,
    size: Vec2,
}

impl Touch {
    pub fn press(&mut self, id: u64, at: Vec2, size: Vec2) -> Option<Command> {
        self.lift(id);
        self.size = size;
        let wheel = (at.x < size.x * WHEEL_SIDE && self.fingers.iter().all(|finger| finger.wheel.is_none())).then_some(0.0);
        self.fingers.push(Finger { id, at, wheel });
        Pad::ALL.into_iter().filter(|_| wheel.is_none()).find(|pad| pad.area(size).holds(at))?.command()
    }

    pub fn slide(&mut self, id: u64, at: Vec2) {
        let lock = self.size.y * LOCK;
        let Some(finger) = self.fingers.iter_mut().find(|finger| finger.id == id) else { return };
        finger.wheel = finger.wheel.map(|turned| (turned + at.x - finger.at.x).clamp(-lock, lock));
        finger.at = at;
    }

    pub fn lift(&mut self, id: u64) {
        self.fingers.retain(|finger| finger.id != id);
    }

    pub fn release_all(&mut self) {
        self.fingers.clear();
    }

    fn holds(&self, pad: Pad, size: Vec2) -> bool {
        self.fingers.iter().any(|finger| finger.wheel.is_none() && pad.area(size).holds(finger.at))
    }

    pub fn controls(&self, size: Vec2) -> Controls {
        let steer = self.fingers.iter().find_map(|finger| finger.wheel).unwrap_or(0.0) / (size.y * LOCK);
        let held = |pad| self.holds(pad, size);
        Controls {
            throttle: held(Pad::Throttle) as u8 as f32,
            brake: held(Pad::Brake) as u8 as f32,
            steer: steer.clamp(-1.0, 1.0),
            device: Device::Stick,
            boost: held(Pad::Boost),
            ..Default::default()
        }
    }

    pub fn draw(&self, canvas: &mut Canvas, size: Vec2) {
        let u = size.y;
        for pad in Pad::ALL {
            let (area, held) = (pad.area(size), self.holds(pad, size));
            let (middle, radius) = (area.middle(), area.w * 0.46);
            let tone = match pad {
                Pad::Throttle => 0x2fd27a,
                Pad::Brake => 0xff4a2f,
                Pad::Boost => 0xb06bff,
                _ => WHITE,
            };
            let round: Vec<Vec2> = (0..40).map(|k| middle + Vec2::from_angle(k as f32 / 40.0 * std::f32::consts::TAU) * radius).collect();
            canvas.poly(&round, &[if held { hex(tone, 0.55) } else { hex(0x000000, 0.34) }]);
            canvas.disc(middle, radius, u * 0.005, hex(tone, if held { 1.0 } else { 0.7 }));
            let text = if area.w > u * 0.2 { u * 0.05 } else { u * 0.032 };
            canvas.text(pad.word(), middle + Vec2::Y * text * 0.36, Face::Text, text, 0.5, hex(WHITE, 0.95));
        }
        if let Some((finger, middle)) = self.fingers.iter().find_map(|finger| Some((finger, finger.at.x - finger.wheel?))) {
            let level = finger.at.y;
            canvas.trail(&[Vec2::new(middle - u * LOCK, level), Vec2::new(middle + u * LOCK, level)], u * 0.008, &|_| hex(WHITE, 0.4));
            canvas.disc(Vec2::new(middle, level), u * 0.012, u * 0.006, hex(WHITE, 0.6));
            canvas.disc(finger.at, u * 0.07, u * 0.01, hex(WHITE, 0.9));
        }
    }
}
