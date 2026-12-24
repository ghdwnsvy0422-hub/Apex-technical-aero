use super::recording::decoded;
use std::sync::LazyLock;

const RECORDED: f32 = 44_100.0;
const VOICES: usize = 4;
const BEEP: f32 = 0.055;
const PITCH: f32 = 1320.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Chime {
    Move,
    Change,
    Accept,
    Back,
    Radio,
    Start,
    Brake,
}

impl Chime {
    pub const ALL: [Chime; 7] = [Chime::Move, Chime::Change, Chime::Accept, Chime::Back, Chime::Radio, Chime::Start, Chime::Brake];
}

static SAMPLES: LazyLock<[Vec<f32>; 7]> = LazyLock::new(|| {
    [
        decoded(include_bytes!("../../data/sound/menu_move.pcm")),
        decoded(include_bytes!("../../data/sound/menu_change.pcm")),
        decoded(include_bytes!("../../data/sound/menu_accept.pcm")),
        decoded(include_bytes!("../../data/sound/menu_back.pcm")),
        decoded(include_bytes!("../../data/sound/menu_radio.pcm")),
        decoded(include_bytes!("../../data/sound/menu_start.pcm")),
        beeps(),
    ]
});

fn beeps() -> Vec<f32> {
    let one = |t: f32| if (0.0..BEEP).contains(&t) { (t * PITCH * std::f32::consts::TAU).sin() * (t / BEEP * std::f32::consts::PI).sin().powf(0.4) } else { 0.0 };
    (0..(BEEP * 2.6 * RECORDED) as usize).map(|k| k as f32 / RECORDED).map(|t| (one(t) + one(t - BEEP * 1.5)) * 0.10).collect()
}

pub struct Bell {
    step: f32,
    samples: &'static [Vec<f32>; 7],
    voices: [Option<(Chime, f32)>; VOICES],
    turn: usize,
}

impl Bell {
    pub fn new(rate: f32) -> Bell {
        Bell { step: RECORDED / rate, samples: &SAMPLES, voices: [None; VOICES], turn: 0 }
    }

    pub fn ring(&mut self, chime: Chime) {
        self.turn = (self.turn + 1) % VOICES;
        self.voices[self.turn] = Some((chime, 0.0));
    }

    pub fn is_quiet(&self) -> bool {
        self.voices.iter().all(Option::is_none)
    }

    pub fn next(&mut self) -> f32 {
        let mut sound = 0.0;
        for voice in &mut self.voices {
            let Some((chime, place)) = voice else { continue };
            let samples = &self.samples[*chime as usize];
            let (from, share) = (*place as usize, place.fract());
            let Some(pair) = samples.get(from..from + 2) else {
                *voice = None;
                continue;
            };
            sound += pair[0] + (pair[1] - pair[0]) * share;
            *place += self.step;
        }
        sound
    }
}
