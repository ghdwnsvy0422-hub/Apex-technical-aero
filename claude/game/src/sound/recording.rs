use super::tone::{smooth, Noise};

const RECORDED: f32 = 44_100.0;
const BLEND_SECONDS: f32 = 0.09;
const SHORTEST: f32 = 0.16;
const LONGEST: f32 = 0.55;
const MARGIN: usize = 4;

static AWAY: &[u8] = include_bytes!("../../data/sound/engine_away.pcm");
static TOWARD: &[u8] = include_bytes!("../../data/sound/engine_toward.pcm");

struct Reader {
    place: f64,
    left: f32,
}

struct Loop {
    samples: Vec<f32>,
    firing: f32,
    readers: [Reader; 2],
    blend: f32,
    noise: Noise,
}

impl Loop {
    fn new(bytes: &[u8], firing: f32, seed: u32) -> Loop {
        let samples = bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
        let mut noise = Noise::new(seed);
        noise.next();
        Loop { samples, firing, readers: [Reader { place: MARGIN as f64, left: 0.3 }, Reader { place: MARGIN as f64, left: 0.0 }], blend: 1.0, noise }
    }

    fn read(&self, place: f64) -> f32 {
        let i = place as usize;
        let t = (place - i as f64) as f32;
        let [a, b, c, d] = [0, 1, 2, 3].map(|k| self.samples[i + k - 1]);
        b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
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
        let now = self.read(self.readers[0].place.min(last));
        let share = smooth(0.0, 1.0, self.blend);
        let sound = if self.blend < 1.0 { now * share + self.read(self.readers[1].place.min(last)) * (1.0 - share) } else { now };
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
        Recording { rate, away: Loop::new(AWAY, 441.0, 21), toward: Loop::new(TOWARD, 686.8, 22) }
    }

    pub fn next(&mut self, firing: f32) -> f32 {
        let (away, toward) = (self.away.next(firing, self.rate), self.toward.next(firing, self.rate));
        let share = smooth(500.0, 720.0, firing) * 0.4;
        away * (1.0 - share) + toward * share
    }
}
