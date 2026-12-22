use crate::sim::Car;
use crate::track::{smoothstep, Surface};

const FULL: f32 = 260.0;
const EASE: f32 = 0.012;
const IMPACT: f32 = 9.0;

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Push {
    pub turn: f32,
    pub low: f32,
    pub high: f32,
}

#[derive(Default)]
pub struct Feel {
    now: Push,
}

impl Feel {
    pub fn watch(&mut self, car: &Car, dt: f32) -> Push {
        let speed = car.velocity.length();
        let moving = smoothstep(1.5, 8.0, speed);
        let front = &car.wheels[..2];
        let torque: f32 = front.iter().map(|wheel| wheel.side * wheel.trail()).sum::<f32>() / FULL;
        let on = |surface: Surface| car.wheels.iter().filter(|wheel| wheel.grounded && wheel.surface == surface).count() as f32 * 0.5;
        let ground = on(Surface::Kerb).min(1.0) * 0.65 + (on(Surface::Grass) + on(Surface::Gravel)).min(1.0) * 0.45;
        let slide = car.wheels.iter().filter(|wheel| wheel.grounded).map(|wheel| smoothstep(1.0, 2.6, wheel.strain())).fold(0.0, f32::max);
        let wanted = Push {
            turn: -torque.tanh() * moving,
            low: (ground * smoothstep(3.0, 25.0, speed) + car.scraped + car.impact / IMPACT).min(1.0),
            high: slide * moving * 0.7,
        };
        let share = 1.0 - (-dt / EASE).exp();
        let ease = |now: f32, wanted: f32| now + (wanted - now) * share;
        self.now = Push { turn: ease(self.now.turn, wanted.turn), low: ease(self.now.low, wanted.low), high: ease(self.now.high, wanted.high) };
        self.now
    }
}
