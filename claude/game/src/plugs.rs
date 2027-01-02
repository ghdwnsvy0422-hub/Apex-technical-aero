use crate::pads::{Part, Signal};
use gilrs::ff::{BaseEffect, BaseEffectType, Effect, EffectBuilder};
use gilrs::{Axis, Button, EventType, GamepadId, Gilrs, GilrsBuilder, MappingSource};
use std::collections::BTreeSet;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::sync::mpsc::{channel, Receiver};
use crate::host::thread;

const NOTICED: f32 = 0.02;

pub struct Motor {
    effect: Effect,
    sent: f32,
}

pub enum Plugs {
    Real { pads: Box<Gilrs>, known: BTreeSet<usize>, motors: Vec<Motor> },
    Script(Receiver<Signal>),
    Missing,
}

impl Plugs {
    pub fn open(script: Option<&str>) -> Plugs {
        if let Some(path) = script {
            return Plugs::script(path.to_string());
        }
        match GilrsBuilder::new().with_default_filters(false).build() {
            Ok(pads) => Plugs::Real { pads: Box::new(pads), known: BTreeSet::new(), motors: Vec::new() },
            Err(error) => {
                eprintln!("controllers are unavailable: {error}");
                Plugs::Missing
            }
        }
    }

    fn script(path: String) -> Plugs {
        let (send, receive) = channel();
        thread::spawn(move || {
            let lines = File::open(&path).map(|file| BufReader::new(file).lines());
            for line in lines.into_iter().flatten().map_while(Result::ok) {
                match serde_json::from_str(&line) {
                    Ok(signal) => {
                        if send.send(signal).is_err() {
                            return;
                        }
                    }
                    Err(error) => eprintln!("{line}: {error}"),
                }
            }
        });
        Plugs::Script(receive)
    }

    pub fn poll(&mut self) -> Vec<Signal> {
        match self {
            Plugs::Real { pads, known, motors } => {
                let before = known.clone();
                let mut signals = arrivals(pads, known);
                while let Some(event) = pads.next_event() {
                    let device = usize::from(event.id);
                    match event.event {
                        EventType::Connected => signals.extend(arrivals(pads, known)),
                        EventType::Disconnected => {
                            known.remove(&device);
                            signals.push(Signal::Disconnected { device });
                        }
                        other => signals.extend(translate(device, other)),
                    }
                }
                if *known != before {
                    *motors = shakers(pads);
                }
                signals
            }
            Plugs::Script(receive) => receive.try_iter().collect(),
            Plugs::Missing => Vec::new(),
        }
    }
}

impl Plugs {
    pub fn shake(&mut self, low: f32, high: f32) {
        let Plugs::Real { motors, .. } = self else { return };
        for (motor, wanted) in motors.iter_mut().zip([low, high]) {
            let wanted = wanted.clamp(0.0, 1.0);
            if (motor.sent - wanted).abs() > NOTICED || (wanted == 0.0 && motor.sent != 0.0) {
                motor.sent = wanted;
                let _ = motor.effect.set_gain(wanted);
            }
        }
    }
}

fn shakers(pads: &mut Gilrs) -> Vec<Motor> {
    let able: Vec<GamepadId> = pads.gamepads().filter(|(_, pad)| pad.is_ff_supported()).map(|(id, _)| id).collect();
    if able.is_empty() {
        return Vec::new();
    }
    [BaseEffectType::Strong { magnitude: u16::MAX }, BaseEffectType::Weak { magnitude: u16::MAX }]
        .into_iter()
        .filter_map(|kind| {
            let effect = EffectBuilder::new().add_effect(BaseEffect { kind, ..Default::default() }).gain(0.0).gamepads(&able).finish(pads).ok()?;
            effect.play().ok()?;
            Some(Motor { effect, sent: 0.0 })
        })
        .collect()
}

fn arrivals(pads: &Gilrs, known: &mut BTreeSet<usize>) -> Vec<Signal> {
    let fresh: Vec<(GamepadId, _)> = pads.gamepads().filter(|(id, _)| !known.contains(&usize::from(*id))).collect();
    fresh
        .into_iter()
        .map(|(id, pad)| {
            known.insert(id.into());
            let uuid = pad.uuid();
            Signal::Connected {
                device: id.into(),
                key: uuid.iter().map(|byte| format!("{byte:02x}")).collect(),
                name: pad.os_name().to_string(),
                standard: uuid == [0; 16] || pad.mapping_source() == MappingSource::SdlMappings,
            }
        })
        .collect()
}

fn translate(device: usize, event: EventType) -> Option<Signal> {
    let button = |button: Button, code: gilrs::ev::Code, down: bool| {
        let part = match button {
            Button::North => Part::View,
            Button::West => Part::Pit,
            Button::RightThumb => Part::Behind,
            Button::RightTrigger => Part::ShiftUp,
            Button::LeftTrigger => Part::ShiftDown,
            Button::Select => Part::Reset,
            Button::South => Part::Accept,
            Button::East => Part::Back,
            Button::Start => Part::Pause,
            Button::DPadUp => Part::Up,
            Button::DPadDown => Part::Down,
            Button::DPadLeft => Part::Left,
            Button::DPadRight => Part::Right,
            _ => Part::Other,
        };
        Some(Signal::Button { device, code: code.into_u32(), down, part })
    };
    match event {
        EventType::AxisChanged(axis, value, code) => {
            let part = match axis {
                Axis::LeftStickX => Part::Steer,
                Axis::DPadX => Part::Across,
                Axis::LeftStickY | Axis::DPadY => Part::Along,
                _ => Part::Other,
            };
            Some(Signal::Axis { device, code: code.into_u32(), value, part })
        }
        EventType::ButtonChanged(button, value, code) => {
            let part = match button {
                Button::RightTrigger2 => Part::Throttle,
                Button::LeftTrigger2 => Part::Brake,
                _ => Part::Other,
            };
            Some(Signal::Axis { device, code: code.into_u32(), value, part })
        }
        EventType::ButtonPressed(which, code) => button(which, code, true),
        EventType::ButtonReleased(which, code) => button(which, code, false),
        _ => None,
    }
}
