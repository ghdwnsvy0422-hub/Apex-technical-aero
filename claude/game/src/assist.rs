use crate::driver::steer_along;
use crate::rival::Ladder;
use crate::sim::{Car, Controls};
use crate::track::{mix, Track};
use serde::{Deserialize, Serialize};

const CAUTION: f32 = 0.78;
const GUIDANCE: f32 = 0.78;
const EASING: f32 = 0.35;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Aids {
    pub brake: bool,
    pub steer: bool,
    pub grip: bool,
    pub line: bool,
}

impl Default for Aids {
    fn default() -> Aids {
        Aids { brake: false, steer: false, grip: true, line: false }
    }
}

impl Aids {
    pub fn all() -> Aids {
        Aids { brake: true, steer: true, grip: true, line: true }
    }

    pub fn none() -> Aids {
        Aids { brake: false, steer: false, grip: false, line: false }
    }
}

pub fn help(car: &Car, track: &Track, ladder: &Ladder, aids: &Aids, wanted: Controls) -> Controls {
    let mut given = wanted;
    if !aids.brake && !aids.steer {
        return given;
    }
    let place = track.locate(car.position.x, car.position.z, Some(car.track_index()));
    let speed = car.velocity.length();
    if aids.steer && speed > 3.0 {
        let line = track.at(place.s).line;
        let shift = (place.d - line).clamp(-3.0, 3.0) * 0.8;
        given.steer = mix(wanted.steer, steer_along(car, track, &place, shift).steer, GUIDANCE).clamp(-1.0, 1.0);
    }
    if aids.brake {
        let grip = car.pace() * CAUTION;
        let safe = [0.10, 0.30].map(|ahead| ladder.speed(place.s + speed * ahead, grip)).into_iter().fold(f32::MAX, f32::min);
        let over = speed - safe;
        if over > 0.0 {
            given.throttle = 0.0;
            given.brake = wanted.brake.max((over * EASING).clamp(0.0, 1.0));
        } else {
            given.throttle = wanted.throttle.min((-over * 0.5 + 0.1).clamp(0.0, 1.0));
        }
    }
    given
}
