use crate::course::BUNDLED;
use serde::Deserialize;
use std::collections::HashMap;
use std::f32::consts::{FRAC_1_SQRT_2, TAU};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, OnceLock};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::errors::Error;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

const FOLDER: &str = "music";
const KINDS: [&str; 8] = ["mp3", "m4a", "mp4", "aac", "flac", "ogg", "wav", "oga"];
const LONGEST: f32 = 720.0;
const SLOWEST: f32 = 89.0;
const QUICKEST: f32 = 178.0;
const COARSE: f32 = 0.05;
const FINE: f32 = 0.01;
const HOP: f32 = 0.005;
const BANDS: [(f32, f32); 4] = [(25.0, 140.0), (250.0, 900.0), (900.0, 4000.0), (4000.0, 16_000.0)];
const HEAVY: [f32; 4] = [1.0, 1.3, 1.3, 0.3];
const PULSES: [f32; 3] = [1.0, 2.0, 4.0];
const BEATS: [(f32, f32); 4] = [(0.0, 1.0), (0.25, 0.25), (0.5, 0.5), (0.75, 0.25)];
const NEAR: f32 = 0.03;
const LEAD: usize = 8;
const REEL: usize = 40;
const AFTER: usize = 16;
const TAIL: f32 = 1.0;
const FAINT: f32 = 1e-3;
const LEVEL: f32 = 0.16;
const PEAK: f32 = 0.78;

#[derive(Deserialize, Debug)]
pub struct Wanted {
    pub title: String,
    pub artist: String,
    pub bundled: Bundled,
}

#[derive(Deserialize, Debug)]
pub struct Bundled {
    pub title: String,
    pub artist: String,
    pub page: String,
    pub terms: String,
}

#[derive(Deserialize)]
struct Wishes {
    circuits: HashMap<String, Wanted>,
}

static WISHES: LazyLock<Wishes> = LazyLock::new(|| serde_json::from_str(include_str!("../data/anthems.json")).expect("bundled songs are valid"));
static FOLDERS: OnceLock<Vec<PathBuf>> = OnceLock::new();

pub struct Rhythm {
    pub bpm: f32,
    pub drop: f32,
}

pub struct Cut {
    pub rate: f32,
    pub bpm: f32,
    pub frames: Vec<[i16; 2]>,
}

pub fn wanted(circuit: &str) -> Option<&'static Wanted> {
    WISHES.circuits.get(circuit)
}

pub fn open(folders: Vec<PathBuf>) {
    let _ = FOLDERS.set(folders);
}

pub fn usual(home: &Path) -> Vec<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join(FOLDER)));
    beside.into_iter().chain([home.join(FOLDER)]).collect()
}

pub fn find(circuit: &str) -> Option<PathBuf> {
    let mut files: Vec<PathBuf> = FOLDERS.get()?.iter().filter_map(|folder| folder.read_dir().ok()).flatten().filter_map(|entry| Some(entry.ok()?.path())).collect();
    files.sort();
    pick(&files, circuit)
}

fn plain(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn owner(file: &Path) -> Option<&'static str> {
    let name = plain(&file.file_stem()?.to_string_lossy());
    let ids = BUNDLED.iter().map(|(id, _)| *id);
    let titled = |id: &&str| wanted(id).map(|song| plain(&song.title)).filter(|title| name.contains(title.as_str())).map_or(0, |title| title.len());
    ids.clone().find(|id| plain(id) == name).or_else(|| ids.filter(|id| titled(id) > 0).max_by_key(titled))
}

pub fn pick(files: &[PathBuf], circuit: &str) -> Option<PathBuf> {
    let known = |file: &&PathBuf| file.extension().is_some_and(|kind| KINDS.contains(&kind.to_string_lossy().to_lowercase().as_str()));
    let songs: Vec<(&PathBuf, Option<&str>)> = files.iter().filter(known).map(|file| (file, owner(file))).collect();
    if let Some((file, _)) = songs.iter().find(|(_, owner)| *owner == Some(circuit)) {
        return Some(file.to_path_buf());
    }
    let free: Vec<&PathBuf> = songs.iter().filter(|(_, owner)| owner.is_none()).map(|(file, _)| *file).collect();
    let bare = BUNDLED.iter().map(|(id, _)| *id).filter(|id| songs.iter().all(|(_, owner)| *owner != Some(*id)));
    let place = bare.into_iter().position(|id| id == circuit)?;
    (!free.is_empty()).then(|| free[place % free.len()].clone())
}

fn decode(path: &Path) -> Result<(f32, Vec<[f32; 2]>), String> {
    let told = |error: Error| format!("음악을 읽을 수 없습니다: {error}");
    let file = File::open(path).map_err(|error| error.to_string())?;
    let mut hint = Hint::new();
    path.extension().map(|kind| hint.with_extension(&kind.to_string_lossy()));
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let options = FormatOptions { enable_gapless: true, ..Default::default() };
    let mut format = symphonia::default::get_probe().format(&hint, stream, &options, &MetadataOptions::default()).map_err(told)?.format;
    let track = format.tracks().iter().find(|track| track.codec_params.sample_rate.is_some()).ok_or("소리가 없는 파일입니다")?;
    let number = track.id;
    let mut decoder = symphonia::default::get_codecs().make(&track.codec_params, &Default::default()).map_err(told)?;
    let (mut rate, mut frames) = (0.0, Vec::new());
    while let Ok(packet) = format.next_packet() {
        if packet.track_id() != number {
            continue;
        }
        let sound = match decoder.decode(&packet) {
            Ok(sound) => sound,
            Err(Error::DecodeError(_)) => continue,
            Err(error) => return Err(told(error)),
        };
        let spec = *sound.spec();
        rate = spec.rate as f32;
        let mut buffer = SampleBuffer::<f32>::new(sound.capacity() as u64, spec);
        buffer.copy_interleaved_ref(sound);
        let wide = spec.channels.count().max(1);
        frames.extend(buffer.samples().chunks_exact(wide).map(|all| [all[0], all[1.min(wide - 1)]]));
        if frames.len() as f32 > rate * LONGEST {
            break;
        }
    }
    if frames.is_empty() { Err("음악이 비어 있습니다".into()) } else { Ok((rate, frames)) }
}

fn turning(onsets: &[f32], per_hop: f32) -> [f32; 2] {
    let (sin, cos) = (TAU * per_hop).sin_cos();
    let mut hand = [1.0f32, 0.0];
    let mut sum = [0.0f32; 2];
    for (k, onset) in onsets.iter().enumerate() {
        if k % 1024 == 0 {
            let (y, x) = (TAU * (per_hop as f64 * k as f64).fract() as f32).sin_cos();
            hand = [x, y];
        }
        sum = [sum[0] + onset * hand[0], sum[1] + onset * hand[1]];
        hand = [hand[0] * cos - hand[1] * sin, hand[0] * sin + hand[1] * cos];
    }
    sum
}

#[derive(Clone, Copy)]
struct Filter {
    feed: [f32; 3],
    back: [f32; 2],
    held: [f32; 2],
}

impl Filter {
    fn new(edge: f32, rate: f32, above: bool) -> Filter {
        let (sin, cos) = (TAU * edge / rate).sin_cos();
        let wide = sin * FRAC_1_SQRT_2;
        let side = if above { 1.0 + cos } else { 1.0 - cos };
        let whole = 1.0 + wide;
        let middle = if above { -side } else { side };
        Filter { feed: [side * 0.5 / whole, middle / whole, side * 0.5 / whole], back: [-2.0 * cos / whole, (1.0 - wide) / whole], held: [0.0; 2] }
    }

    fn pass(&mut self, sound: f32) -> f32 {
        let out = sound * self.feed[0] + self.held[0];
        self.held = [sound * self.feed[1] - out * self.back[0] + self.held[1], sound * self.feed[2] - out * self.back[1]];
        out
    }
}

fn split(frames: &[[f32; 2]], rate: f32, hop: usize) -> (Vec<[f32; 2]>, [Vec<f32>; BANDS.len()]) {
    let mut filters = BANDS.map(|(from, to)| [Filter::new(from, rate, true), Filter::new(to, rate, false)]);
    let mut energy = Vec::with_capacity(frames.len() / hop + 1);
    let mut bands: [Vec<f32>; BANDS.len()] = Default::default();
    for part in frames.chunks_exact(hop) {
        let (mut sums, mut all) = ([0.0f32; BANDS.len()], 0.0);
        for [l, r] in part {
            let mono = (l + r) * 0.5;
            all += mono * mono;
            for (sum, [above, below]) in sums.iter_mut().zip(&mut filters) {
                *sum += below.pass(above.pass(mono)).powi(2);
            }
        }
        energy.push([sums[0] / hop as f32, all / hop as f32]);
        for (band, sum) in bands.iter_mut().zip(sums) {
            band.push((sum / hop as f32).sqrt());
        }
    }
    (energy, bands)
}

fn onsets(levels: &[f32]) -> Vec<f32> {
    let usual = levels.iter().sum::<f32>() / levels.len().max(1) as f32;
    if usual < FAINT * 0.1 {
        return vec![0.0; levels.len()];
    }
    let heard: Vec<f32> = levels.iter().map(|level| (level / usual).ln_1p()).collect();
    let rises: Vec<f32> = (0..heard.len()).map(|k| if k < 2 || k + 1 >= heard.len() { 0.0 } else { (heard[k + 1] - heard[k - 2]).max(0.0) }).collect();
    let whole = rises.iter().sum::<f32>().max(1e-6);
    rises.into_iter().map(|rise| rise / whole).collect()
}

fn tempo(onsets: &[f32], real: f32) -> Option<f32> {
    let strength = |bpm: f32| PULSES.iter().map(|pulse| turning(onsets, bpm / 60.0 * real * pulse)).map(|[x, y]| x.hypot(y)).sum::<f32>();
    let best = |from: f32, to: f32, step: f32| (0..=((to - from) / step) as usize).map(|k| from + k as f32 * step).map(|bpm| (bpm, strength(bpm))).max_by(|a, b| a.1.total_cmp(&b.1)).map(|(bpm, _)| bpm);
    let near = best(SLOWEST, QUICKEST, COARSE)?;
    best(near - COARSE, near + COARSE, FINE)
}

pub fn rhythm(frames: &[[f32; 2]], rate: f32) -> Option<Rhythm> {
    let hop = (rate * HOP).round() as usize;
    let real = hop as f32 / rate;
    let (energy, bands) = split(frames, rate, hop);
    if energy.iter().fold(0.0f32, |most, [_, all]| most.max(*all)) < FAINT * FAINT {
        return None;
    }
    let rises = bands.map(|levels| onsets(&levels));
    let blend = |weights: [f32; BANDS.len()]| -> Vec<f32> { (0..energy.len()).map(|k| rises.iter().zip(weights).map(|(rise, weight)| rise[k] * weight).sum()).collect() };
    let every: Vec<f32> = blend([1.0; BANDS.len()]).chunks_exact(2).map(|pair| pair[0] + pair[1]).collect();
    let bpm = tempo(&every, real * 2.0)?;
    let beat = 60.0 / bpm;
    let count = (energy.len() as f32 * real / beat) as usize;
    if count < REEL + 1 {
        return None;
    }
    let heavy = blend(HEAVY);
    let strike = |time: f32| {
        let middle = (time / real).round() as isize;
        (-2..=2isize).filter_map(|k| Some(heavy.get((middle + k) as usize)? / (1 + k * k) as f32)).sum::<f32>()
    };
    let grid = |phase: f32, beats: usize| (0..beats).map(|k| phase + k as f32 * beat).map(|time| BEATS.iter().map(|(place, weight)| strike(time + place * beat) * weight).sum::<f32>()).sum::<f32>();
    let firmest = |from: f32, steps: usize, beats: usize| (0..steps).map(|k| from + k as f32 * real).map(|phase| (phase, grid(phase, beats))).max_by(|a, b| a.1.total_cmp(&b.1)).map(|(phase, _)| phase);
    let late = firmest(0.0, (beat / real) as usize, count)?;
    let mut sums = vec![[0.0f64; 2]];
    for [low, all] in &energy {
        let last = sums[sums.len() - 1];
        sums.push([last[0] + low.sqrt() as f64, last[1] + all.sqrt() as f64]);
    }
    let mean = |from: f32, to: f32, band: usize| {
        let place = |time: f32| ((time / real).round().max(0.0) as usize).min(energy.len());
        let (a, b) = (place(from), place(to));
        ((sums[b][band] - sums[a][band]) / (b - a).max(1) as f64) as f32
    };
    let whole = [0, 1].map(|band| mean(0.0, energy.len() as f32 * real, band).max(1e-6));
    let rise = |k: usize| {
        let time = late + k as f32 * beat;
        let bands = [0, 1].map(|band| {
            let (after, before) = (mean(time, time + beat * AFTER as f32, band), mean(time - beat * LEAD as f32, time, band));
            let close = mean(time, time + beat, band) - mean(time - beat, time, band);
            (after * 1.4 - before + close * 0.4) / whole[band]
        });
        bands[0] + bands[1]
    };
    let last = count - (REEL - LEAD);
    let drop = (LEAD..=last).map(|k| (k, rise(k))).max_by(|a, b| a.1.total_cmp(&b.1))?.0;
    let drop = late + drop as f32 * beat;
    Some(Rhythm { bpm, drop: firmest((drop - NEAR).max(0.0), (NEAR * 2.0 / real) as usize + 1, REEL - LEAD)? })
}

pub fn read(path: &Path) -> Result<Cut, String> {
    let (rate, frames) = decode(path)?;
    let Rhythm { bpm, drop } = rhythm(&frames, rate).ok_or("박자를 찾을 수 없거나 너무 짧은 음악입니다")?;
    let beat = 60.0 / bpm;
    let from = ((drop - LEAD as f32 * beat).max(0.0) * rate) as usize;
    let long = REEL as f32 * beat;
    let to = (from + ((long + TAIL) * rate) as usize).min(frames.len());
    let part = &frames[from..to];
    let level = (part.iter().flatten().map(|v| v * v).sum::<f32>() / (part.len() * 2) as f32).sqrt();
    let peak = part.iter().flatten().fold(0.0f32, |most, v| most.max(v.abs()));
    let gain = (LEVEL / level.max(1e-4)).min(PEAK / peak.max(1e-4));
    let end = part.len() - 1;
    let fade = |k: usize| ((end - k) as f32 / rate / TAIL).min(1.0) * (k as f32 / rate / 0.02).min(1.0);
    let frames = part.iter().enumerate().map(|(k, frame)| frame.map(|v| (v * gain * fade(k) * 32_767.0) as i16)).collect();
    Ok(Cut { rate, bpm, frames })
}
