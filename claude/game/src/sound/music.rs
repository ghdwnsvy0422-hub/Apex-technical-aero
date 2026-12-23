use super::tone::Ease;
use crate::menu::Page;
use crate::race::Phase;
use lewton::inside_ogg::OggStreamReader;
use std::io::Cursor;
use std::sync::OnceLock;

const FADE: f32 = 0.25;
const SILENT: f32 = 1e-4;
const FIRST: usize = 44_100 * 240;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tune {
    Theme,
    Finish,
}

struct Song {
    rate: f32,
    frames: Vec<[i16; 2]>,
}

static SONGS: [OnceLock<Result<Song, String>>; 2] = [OnceLock::new(), OnceLock::new()];

fn read(bytes: &[u8]) -> Result<Song, String> {
    let told = |error: lewton::VorbisError| format!("음악을 읽을 수 없습니다: {error}");
    let mut reader = OggStreamReader::new(Cursor::new(bytes)).map_err(told)?;
    if reader.ident_hdr.audio_channels != 2 {
        return Err("음악이 두 채널이 아닙니다".into());
    }
    let mut frames = Vec::with_capacity(FIRST);
    while let Some(packet) = reader.read_dec_packet_itl().map_err(told)? {
        frames.extend(packet.chunks_exact(2).map(|pair| [pair[0], pair[1]]));
    }
    frames.truncate(reader.get_last_absgp().map_or(usize::MAX, |last| last as usize));
    if frames.len() < 2 {
        return Err("음악이 비어 있습니다".into());
    }
    Ok(Song { rate: reader.ident_hdr.audio_sample_rate as f32, frames })
}

impl Tune {
    pub const ALL: [Tune; 2] = [Tune::Theme, Tune::Finish];

    pub fn load(self) -> Result<f32, String> {
        let bytes: &[u8] = match self {
            Tune::Theme => include_bytes!("../../data/sound/theme.ogg"),
            Tune::Finish => include_bytes!("../../data/sound/finish.ogg"),
        };
        SONGS[self as usize].get_or_init(|| read(bytes)).as_ref().map(|song| song.frames.len() as f32 / song.rate).map_err(String::clone)
    }

    fn song(self) -> Option<&'static Song> {
        SONGS[self as usize].get()?.as_ref().ok()
    }
}

pub fn score(page: Option<Page>, phase: Option<Phase>) -> Option<Tune> {
    match (page, phase) {
        (Some(Page::Result), _) => Some(Tune::Finish),
        (Some(Page::Pause), _) => None,
        (Some(_), _) | (None, Some(Phase::Grid)) => Some(Tune::Theme),
        _ => None,
    }
}

pub struct Band {
    rate: f32,
    playing: Option<Tune>,
    place: f64,
    gain: Ease,
}

impl Band {
    pub fn new(rate: f32) -> Band {
        Band { rate, playing: None, place: 0.0, gain: Ease::new(rate, FADE) }
    }

    pub fn add(&mut self, wanted: Option<Tune>, loud: f32, frames: &mut [[f32; 2]]) {
        for frame in frames {
            let quiet = self.gain.value() < SILENT;
            if quiet && self.playing != wanted {
                (self.playing, self.place) = (wanted, 0.0);
            }
            let Some(song) = self.playing.and_then(Tune::song) else { return };
            let target = if self.playing == wanted { loud } else { 0.0 };
            if quiet && target == 0.0 {
                self.gain.set(0.0);
                return;
            }
            let gain = self.gain.to(target);
            let (from, share) = (self.place as usize, self.place.fract() as f32);
            let (here, next) = (song.frames[from], song.frames[(from + 1) % song.frames.len()]);
            *frame = std::array::from_fn(|k| {
                let sound = here[k] as f32 + (next[k] as f32 - here[k] as f32) * share;
                super::over(frame[k], sound / 32_768.0 * gain)
            });
            self.place += (song.rate / self.rate) as f64;
            if self.place >= song.frames.len() as f64 {
                self.place -= song.frames.len() as f64;
            }
        }
    }
}
