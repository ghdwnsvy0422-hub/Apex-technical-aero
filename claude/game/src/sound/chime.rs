use super::tone::{Decay, Hiss, Wave};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Chime {
    Move,
    Change,
    Accept,
    Back,
    Radio,
}

impl Chime {
    pub const ALL: [Chime; 5] = [Chime::Move, Chime::Change, Chime::Accept, Chime::Back, Chime::Radio];
}

struct Note {
    start: f32,
    hertz: f32,
    strength: f32,
    seconds: f32,
}

const fn note(start: f32, hertz: f32, strength: f32, seconds: f32) -> Note {
    Note { start, hertz, strength, seconds }
}

const MOVE: [Note; 1] = [note(0.0, 620.0, 0.05, 0.014)];
const CHANGE: [Note; 1] = [note(0.0, 820.0, 0.05, 0.012)];
const ACCEPT: [Note; 3] = [note(0.0, 130.0, 0.12, 0.016), note(0.018, 980.0, 0.08, 0.012), note(0.040, 1470.0, 0.07, 0.050)];
const BACK: [Note; 2] = [note(0.0, 740.0, 0.06, 0.014), note(0.030, 370.0, 0.07, 0.035)];
const RADIO: [Note; 2] = [note(0.0, 1180.0, 0.05, 0.050), note(0.090, 1180.0, 0.05, 0.050)];

fn notes(chime: Chime) -> &'static [Note] {
    match chime {
        Chime::Move => &MOVE,
        Chime::Change => &CHANGE,
        Chime::Accept => &ACCEPT,
        Chime::Back => &BACK,
        Chime::Radio => &RADIO,
    }
}

pub struct Bell {
    rate: f32,
    playing: Option<(Chime, f32)>,
    struck: usize,
    wave: [Wave; 2],
    level: Decay,
    tap: Decay,
    hiss: Hiss,
}

impl Bell {
    pub fn new(rate: f32) -> Bell {
        Bell { rate, playing: None, struck: 0, wave: [Wave::new(0.0), Wave::new(0.0)], level: Decay::new(rate, 0.0012, 0.03), tap: Decay::new(rate, 0.0004, 0.004), hiss: Hiss::new(rate, 41, 2400.0, 0.8) }
    }

    pub fn ring(&mut self, chime: Chime) {
        (self.playing, self.struck) = (Some((chime, 0.0)), 0);
    }

    pub fn is_quiet(&self) -> bool {
        self.playing.is_none()
    }

    pub fn next(&mut self) -> f32 {
        let Some((chime, time)) = &mut self.playing else { return 0.0 };
        let notes = notes(*chime);
        if let Some(note) = notes.get(self.struck).filter(|note| *time >= note.start) {
            self.level = Decay::new(self.rate, 0.0012, note.seconds);
            self.level.strike(note.strength);
            self.tap.strike(note.strength * 0.5);
            self.struck += 1;
        }
        let note = &notes[self.struck.max(1) - 1];
        *time += 1.0 / self.rate;
        let ended = *time > note.start + note.seconds * 9.0 && self.struck == notes.len();
        let body = self.wave[0].sine(note.hertz / self.rate) + 0.18 * self.wave[1].sine(note.hertz * 2.76 / self.rate);
        let sound = body * self.level.next() + self.hiss.next() * self.tap.next();
        if ended {
            self.playing = None;
        }
        sound
    }
}
