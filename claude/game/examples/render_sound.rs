use apex::game::{Game, View};
use apex::sim::Controls;
use apex::sound::{Scene, Seat, Source, Stage, Synth};
use apex::track::Track;
use glam::Vec3;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::time::Instant;

const RATE: u32 = 48_000;
const FRAMES_PER_SECOND: u32 = 60;
const BLOCK: usize = (RATE / FRAMES_PER_SECOND) as usize;
const LONGEST: u32 = 300;
const LEVEL: f32 = 70.0;
const PASS_SPEED: f32 = 80.0;
const PASS_ASIDE: f32 = 12.0;

fn write_wav(path: &str, frames: &[[f32; 2]]) -> std::io::Result<()> {
    let size = frames.len() as u32 * 4;
    let mut file = BufWriter::new(File::create(path)?);
    file.write_all(b"RIFF")?;
    file.write_all(&(size + 36).to_le_bytes())?;
    file.write_all(b"WAVEfmt ")?;
    file.write_all(&16u32.to_le_bytes())?;
    file.write_all(&1u16.to_le_bytes())?;
    file.write_all(&2u16.to_le_bytes())?;
    file.write_all(&RATE.to_le_bytes())?;
    file.write_all(&(RATE * 4).to_le_bytes())?;
    file.write_all(&4u16.to_le_bytes())?;
    file.write_all(&16u16.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&size.to_le_bytes())?;
    for sample in frames.iter().flatten() {
        file.write_all(&((sample * 32767.0).round() as i16).to_le_bytes())?;
    }
    file.flush()
}

fn record(path: &str, mut frames: impl Iterator<Item = Scene>) -> std::io::Result<()> {
    let mut synth = Synth::new(RATE as f32);
    let mut all = Vec::new();
    let started = Instant::now();
    let mut busy = 0.0;
    while let Some(scene) = frames.next() {
        let mut block = [[0.0; 2]; BLOCK];
        let before = Instant::now();
        synth.play(&scene, &mut block);
        busy += before.elapsed().as_secs_f32();
        all.extend(block);
    }
    write_wav(path, &all)?;
    let peak = all.iter().flatten().fold(0.0f32, |most, sample| most.max(sample.abs()));
    let seconds = all.len() as f32 / RATE as f32;
    println!("{path}: {seconds:.1}초, 가장 큰 값 {peak:.2}, 합성은 실시간의 {:.0}배, 전체 {:.0}초", seconds / busy, started.elapsed().as_secs_f32());
    Ok(())
}

fn pass(seconds: f32) -> impl Iterator<Item = Scene> {
    (0..(seconds * FRAMES_PER_SECOND as f32) as usize).map(move |k| {
        let t = k as f32 / FRAMES_PER_SECOND as f32 - seconds * 0.5;
        let mut scene = Scene { seat: Seat::Trackside, ..Default::default() };
        scene.sources[0] = Source {
            car: Some(0),
            rpm: 10_300.0,
            throttle: 1.0,
            gear: 7,
            place: Vec3::new(t * PASS_SPEED, -1.0, -PASS_ASIDE),
            velocity: Vec3::X * PASS_SPEED,
            facing: Vec3::X,
            ..Default::default()
        };
        scene
    })
}

fn drive(track: Track, view: View, cars: usize, seconds: u32) -> impl Iterator<Item = Scene> {
    let mut game = Game::on(track, None);
    game.autopilot = true;
    game.view = view;
    if cars > 1 {
        game.line_up(cars, LEVEL, 3, 1);
    }
    let mut stage = Stage::default();
    (0..seconds * FRAMES_PER_SECOND).map_while(move |_| {
        game.advance(Controls::default(), 1.0 / FRAMES_PER_SECOND as f32);
        game.timer.last.is_none().then(|| stage.watch(&game))
    })
}

fn main() -> Result<(), String> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let word = |k: usize, usual: &str| words.get(k).cloned().unwrap_or(usual.into());
    let path = words.first().ok_or("사용법: cargo run --example render_sound -- 저장할파일.wav [트랙|pass] [초] [chase|tcam|cockpit|tv] [차 수]")?;
    let name = word(1, "aurora_speedway");
    let number = |k: usize, usual: u32| word(k, &usual.to_string()).parse::<u32>().map_err(|_| format!("숫자로 적어야 합니다: {}", word(k, "")));
    let seconds = number(2, LONGEST)?.min(LONGEST);
    let made = if name == "pass" {
        println!("시속 {:.0} km로 {PASS_ASIDE:.0} m 옆을 지나가는 차를 녹음합니다.", PASS_SPEED * 3.6);
        record(path, pass(seconds.min(10) as f32))
    } else {
        let track = Track::named(&name)?;
        println!("{} 자동 주행을 녹음합니다.", track.name);
        record(path, drive(track, View::named(&word(3, "chase")), number(4, 1)? as usize, seconds))
    };
    made.map_err(|error| format!("{path}: {error}"))
}
