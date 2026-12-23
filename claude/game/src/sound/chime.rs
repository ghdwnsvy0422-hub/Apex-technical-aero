use super::recording::decoded;
use std::sync::LazyLock;

const RECORDED: f32 = 44_100.0;
const VOICES: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Chime {
    Move,
    Change,
    Accept,
    Back,
    Radio,
    Start,
}

impl Chime {
    pub const ALL: [Chime; 6] = [Chime::Move, Chime::Change, Chime::Accept, Chime::Back, Chime::Radio, Chime::Start];
}

static SAMPLES: LazyLock<[Vec<f32>; 6]> = LazyLock::new(|| {
    [
        decoded(include_bytes!("../../data/sound/menu_move.pcm")),
        decoded(include_bytes!("../../data/sound/menu_change.pcm")),
        decoded(include_bytes!("../../data/sound/menu_accept.pcm")),
        decoded(include_bytes!("../../data/sound/menu_back.pcm")),
        decoded(include_bytes!("../../data/sound/menu_radio.pcm")),
        decoded(include_bytes!("../../data/sound/menu_start.pcm")),
    ]
});

pub struct Bell {
    step: f32,
    samples: &'static [Vec<f32>; 6],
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
