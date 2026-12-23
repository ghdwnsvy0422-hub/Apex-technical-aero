use crate::course::BUNDLED;
use serde::Deserialize;
use std::collections::HashMap;
use std::f32::consts::TAU;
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
const SLOWEST: f32 = 105.0;
const QUICKEST: f32 = 178.0;
const FINE: f32 = 0.05;
const HOP: f32 = 0.01;
const LOW: f32 = 140.0;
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

pub fn rhythm(frames: &[[f32; 2]], rate: f32) -> Option<Rhythm> {
    let hop = (rate * HOP).round() as usize;
    let real = hop as f32 / rate;
    let soft = 1.0 - (-TAU * LOW / rate).exp();
    let (mut first, mut second) = (0.0f32, 0.0f32);
    let mut energy = Vec::with_capacity(frames.len() / hop + 1);
    for part in frames.chunks_exact(hop) {
        let (mut low, mut all) = (0.0, 0.0);
        for [l, r] in part {
            let mono = (l + r) * 0.5;
            first += (mono - first) * soft;
            second += (first - second) * soft;
            low += second * second;
            all += mono * mono;
        }
        energy.push([low / hop as f32, all / hop as f32]);
    }
    let loudest = energy.iter().fold(0.0f32, |most, [_, all]| most.max(*all));
    if loudest < FAINT * FAINT {
        return None;
    }
    let root = |k: usize, band: usize| energy[k][band].sqrt();
    let onsets: Vec<f32> = (0..energy.len()).map(|k| if k == 0 { 0.0 } else { (root(k, 0) - root(k - 1, 0)).max(0.0) * 1.6 + (root(k, 1) - root(k - 1, 1)).max(0.0) }).collect();
    let size = |[x, y]: [f32; 2]| x.hypot(y);
    let strength = |bpm: f32| {
        let turn = bpm / 60.0 * real;
        size(turning(&onsets, turn)) + size(turning(&onsets, turn * 2.0)) * 0.6 + size(turning(&onsets, turn * 0.5)) * 0.3 + size(turning(&onsets, turn * 0.25)) * 0.2
    };
    let steps = ((QUICKEST - SLOWEST) / FINE) as usize;
    let shares: Vec<(f32, f32)> = (0..=steps).map(|k| SLOWEST + k as f32 * FINE).map(|bpm| (bpm, strength(bpm))).collect();
    let (bpm, _) = shares.into_iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
    let beat = 60.0 / bpm;
    let count = (energy.len() as f32 * real / beat) as usize;
    if count < REEL + 1 {
        return None;
    }
    let strike = |time: f32| {
        let middle = (time / real).round() as isize;
        (-2..=2isize).filter_map(|k| Some(onsets.get((middle + k) as usize)? / (1 + k * k) as f32)).sum::<f32>()
    };
    let phases = (beat / real) as usize;
    let at = |phase: usize| phase as f32 * real;
    let late = (0..phases).map(|phase| (at(phase), (0..count).map(|k| strike(at(phase) + k as f32 * beat)).sum::<f32>())).max_by(|a, b| a.1.total_cmp(&b.1))?.0;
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
    Some(Rhythm { bpm, drop: late + drop as f32 * beat })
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
