use super::tone::Ease;
use crate::assets;
use crate::course::BUNDLED;
use crate::menu::Page;
use crate::race::Phase;
use crate::shelf;
use lewton::inside_ogg::OggStreamReader;
use std::io::Cursor;
use std::path::Path;
use std::sync::OnceLock;

const FADE: f32 = 0.25;
const SILENT: f32 = 1e-4;
const FIRST: usize = 44_100 * 240;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tune {
    Theme,
    Finish,
    Opening(usize),
}

const OPENINGS: [&str; BUNDLED.len()] = [
    "aurora_speedway", "melbourne", "shanghai", "suzuka", "bahrain", "jeddah", "miami", "montreal", "monaco", "barcelona", "spielberg", "silverstone", "spa",
    "budapest", "zandvoort", "monza", "madrid", "baku", "singapore", "austin", "mexico", "interlagos", "las_vegas", "lusail", "yas_marina",
];

struct Song {
    rate: f32,
    frames: Vec<[i16; 2]>,
    bpm: Option<f32>,
}

static SONGS: [OnceLock<Result<Song, String>>; 2 + OPENINGS.len()] = [const { OnceLock::new() }; 2 + OPENINGS.len()];

fn own(circuit: &str) -> Option<Song> {
    let path = shelf::find(circuit)?;
    let cut = shelf::read(&path).inspect_err(|error| eprintln!("{}: {error}", path.display())).ok()?;
    println!("{circuit} {} {:.1} bpm", path.display(), cut.bpm);
    Some(Song { rate: cut.rate, frames: cut.frames, bpm: Some(cut.bpm) })
}

fn bundled(name: &str) -> Result<Vec<u8>, String> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/sound");
    let mut places = vec![assets::folder().join("songs")];
    if !cfg!(windows) {
        places.extend([source.join("anthems"), source]);
    }
    let path = places.iter().map(|place| place.join(format!("{name}.ogg"))).find(|path| crate::host::fs::exists(path).unwrap_or(false)).ok_or(format!("{name} 음악을 찾지 못했습니다"))?;
    crate::host::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))
}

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
    Ok(Song { rate: reader.ident_hdr.audio_sample_rate as f32, frames, bpm: None })
}

impl Tune {
    pub const ALL: [Tune; 2] = [Tune::Theme, Tune::Finish];

    pub fn opening(circuit: &str) -> Option<Tune> {
        OPENINGS.iter().position(|id| *id == circuit).map(Tune::Opening)
    }

    pub fn number(self) -> usize {
        match self {
            Tune::Theme => 0,
            Tune::Finish => 1,
            Tune::Opening(k) => 2 + k,
        }
    }

    pub fn at(number: usize) -> Option<Tune> {
        match number {
            0 => Some(Tune::Theme),
            1 => Some(Tune::Finish),
            _ => Some(number - 2).filter(|k| *k < OPENINGS.len()).map(Tune::Opening),
        }
    }

    pub fn is_ready(self) -> bool {
        SONGS[self.number()].get().is_some()
    }

    pub fn load(self) -> Result<f32, String> {
        let mine = || if let Tune::Opening(k) = self { own(OPENINGS[k]) } else { None };
        let name = match self {
            Tune::Theme => "theme",
            Tune::Finish => "finish",
            Tune::Opening(k) => OPENINGS[k],
        };
        SONGS[self.number()].get_or_init(|| mine().map_or_else(|| bundled(name).and_then(|bytes| read(&bytes)), Ok)).as_ref().map(|song| song.frames.len() as f32 / song.rate).map_err(String::clone)
    }

    pub fn bpm(self) -> Option<f32> {
        self.song()?.bpm
    }

    fn song(self) -> Option<&'static Song> {
        SONGS[self.number()].get()?.as_ref().ok()
    }
}

pub fn score(page: Option<Page>, phase: Option<Phase>, opening: Option<Tune>) -> Option<Tune> {
    match (page, phase) {
        (Some(Page::Result), _) => Some(Tune::Finish),
        (Some(Page::Pause), _) => None,
        (None, Some(Phase::Grid)) => opening.or(Some(Tune::Theme)),
        (Some(_), _) => Some(Tune::Theme),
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
            if self.place >= song.frames.len() as f64 {
                self.gain.set(0.0);
                return;
            }
            let (from, share) = (self.place as usize, self.place.fract() as f32);
            let (here, next) = (song.frames[from], song.frames[(from + 1) % song.frames.len()]);
            *frame = std::array::from_fn(|k| {
                let sound = here[k] as f32 + (next[k] as f32 - here[k] as f32) * share;
                super::over(frame[k], sound / 32_768.0 * gain)
            });
            self.place += (song.rate / self.rate) as f64;
            if self.place >= song.frames.len() as f64 && !matches!(self.playing, Some(Tune::Opening(_))) {
                self.place -= song.frames.len() as f64;
            }
        }
    }
}
