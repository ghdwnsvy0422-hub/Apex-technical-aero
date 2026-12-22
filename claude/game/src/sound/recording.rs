use super::tone::{smooth, Noise};
use std::sync::LazyLock;

const RECORDED: f32 = 44_100.0;
const BLEND_SECONDS: f32 = 0.09;
const SHORTEST: f32 = 0.16;
const LONGEST: f32 = 0.55;
const MARGIN: usize = 4;
const AWAY_FIRING: f32 = 441.0;
const TOWARD_FIRING: f32 = 686.8;
const IN_STEP: f64 = 0.544;
const SCATTER: f64 = 700.0;
const GOLDEN: f64 = 0.618_033_988_75;

static AWAY: LazyLock<Vec<f32>> = LazyLock::new(|| decoded(include_bytes!("../../data/sound/engine_away.pcm")));
static TOWARD: LazyLock<Vec<f32>> = LazyLock::new(|| decoded(include_bytes!("../../data/sound/engine_toward.pcm")));

pub fn decoded(bytes: &[u8]) -> Vec<f32> {
    bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect()
}

pub fn between(samples: &[f32], place: f64) -> f32 {
    let i = place as usize;
    let t = (place - i as f64) as f32;
    let [a, b, c, d] = [0, 1, 2, 3].map(|k| samples[i + k - 1]);
    b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
}

struct Reader {
    place: f64,
    left: f32,
}

struct Loop {
    samples: &'static [f32],
    firing: f32,
    readers: [Reader; 2],
    blend: f32,
    noise: Noise,
}

impl Loop {
    fn new(samples: &'static [f32], firing: f32, seed: u32) -> Loop {
        let mut noise = Noise::new(seed);
        noise.next();
        Loop { samples, firing, readers: [Reader { place: MARGIN as f64, left: 0.3 }, Reader { place: MARGIN as f64, left: 0.0 }], blend: 1.0, noise }
    }

    fn skip(&mut self, turns: f64) {
        self.readers.iter_mut().for_each(|reader| reader.place += turns * (RECORDED / self.firing) as f64);
    }

    fn jump(&mut self, reach: f64) {
        let period = (RECORDED / self.firing) as f64;
        let phase = self.readers[0].place / period;
        let room = self.samples.len() as f64 - 2.0 * MARGIN as f64 - reach;
        let share = (self.noise.next() * 0.5 + 0.5) as f64;
        let turn = (MARGIN as f64 / period + share * (room / period - 2.0)).ceil() + phase.fract();
        let left = SHORTEST + (LONGEST - SHORTEST) * (self.noise.next() * 0.5 + 0.5);
        self.readers.swap(0, 1);
        self.readers[0] = Reader { place: turn * period, left };
        self.blend = 0.0;
    }

    fn next(&mut self, firing: f32, rate: f32) -> f32 {
        let step = firing / self.firing * RECORDED / rate;
        let seconds = 1.0 / rate;
        self.readers[0].left -= seconds;
        if self.readers[0].left <= 0.0 {
            self.jump(((LONGEST + BLEND_SECONDS) * rate * step.max(0.01)).min(self.samples.len() as f32 * 0.6) as f64);
        }
        let last = (self.samples.len() - MARGIN) as f64;
        self.blend = (self.blend + seconds / BLEND_SECONDS).min(1.0);
        let now = between(self.samples, self.readers[0].place.min(last));
        let share = smooth(0.0, 1.0, self.blend);
        let sound = if self.blend < 1.0 { now * share + between(self.samples, self.readers[1].place.min(last)) * (1.0 - share) } else { now };
        self.readers.iter_mut().for_each(|reader| reader.place += step as f64);
        sound
    }
}

pub struct Recording {
    rate: f32,
    away: Loop,
    toward: Loop,
}

impl Recording {
    pub fn new(rate: f32) -> Recording {
        Recording { rate, away: Loop::new(&AWAY, AWAY_FIRING, 21), toward: Loop::new(&TOWARD, TOWARD_FIRING, 22) }
    }

    pub fn passing(rate: f32, seed: u32) -> Recording {
        let mut recording = Recording { rate, away: Loop::new(&AWAY, AWAY_FIRING, seed), toward: Loop::new(&TOWARD, TOWARD_FIRING, seed + 1) };
        let turns = (seed as f64 * GOLDEN).fract() * SCATTER;
        let step = MARGIN as f64 * (AWAY_FIRING - TOWARD_FIRING) as f64 / RECORDED as f64 + IN_STEP;
        recording.away.skip(turns);
        recording.toward.skip(turns + 1.0 + step);
        recording
    }

    pub fn next(&mut self, firing: f32) -> f32 {
        let share = smooth(500.0, 720.0, firing) * 0.4;
        self.blend(firing, share)
    }

    pub fn blend(&mut self, firing: f32, share: f32) -> f32 {
        let (away, toward) = (self.away.next(firing, self.rate), self.toward.next(firing, self.rate));
        away * (1.0 - share) + toward * share
    }
}
