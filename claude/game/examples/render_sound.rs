use apex::game::Game;
use apex::sim::Controls;
use apex::sound::{State, Synth};
use apex::track::Track;
use std::fs::File;
use std::io::{BufWriter, Write};

const RATE: u32 = 48_000;
const FRAMES_PER_SECOND: u32 = 60;
const BLOCK: usize = (RATE / FRAMES_PER_SECOND) as usize;
const LONGEST: u32 = 300;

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

fn main() -> Result<(), String> {
    let mut words = std::env::args().skip(1);
    let path = words.next().ok_or("사용법: cargo run --example render_sound -- 저장할파일.wav [트랙] [초]")?;
    let track = Track::named(&words.next().unwrap_or("aurora_speedway".into()))?;
    let seconds = match words.next() {
        Some(word) => word.parse().map_err(|_| format!("초는 숫자로 적어야 합니다: {word}"))?,
        None => LONGEST,
    };
    println!("{} 자동 주행을 녹음합니다.", track.name);
    let mut game = Game::on(track, None);
    game.autopilot = true;
    let mut synth = Synth::new(RATE as f32);
    let mut frames = Vec::new();
    let mut pedal = 0.0;
    for _ in 0..seconds.min(LONGEST) * FRAMES_PER_SECOND {
        game.advance(Controls::default(), 1.0 / FRAMES_PER_SECOND as f32);
        let mut block = [[0.0; 2]; BLOCK];
        let state = State::of(&game.car);
        pedal += (state.throttle - pedal) * 0.12;
        synth.fill(&State { throttle: pedal, ..state }, &mut block);
        frames.extend(block);
        if game.timer.last.is_some() {
            break;
        }
    }
    write_wav(&path, &frames).map_err(|error| format!("{path}: {error}"))?;
    let peak = frames.iter().flatten().fold(0.0f32, |most, sample| most.max(sample.abs()));
    println!("{path}: {:.1}초, 가장 큰 값 {peak:.2}", frames.len() as f32 / RATE as f32);
    Ok(())
}
