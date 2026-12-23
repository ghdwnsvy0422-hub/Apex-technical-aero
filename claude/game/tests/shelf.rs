use apex::course::BUNDLED;
use apex::shelf::{self, wanted};
use std::path::PathBuf;

const RATE: u32 = 44_100;

fn song(bpm: f32, quiet: usize, beats: usize, late: f32) -> Vec<[f32; 2]> {
    let beat = 60.0 / bpm * RATE as f32;
    let mut frames = vec![[0.0; 2]; ((beats as f32 * beat) as usize) + (late * RATE as f32) as usize];
    let mut noise = 1u32;
    for k in 0..beats * 2 {
        let from = (late * RATE as f32 + k as f32 * beat * 0.5) as usize;
        let loud = k / 2 >= quiet;
        for t in 0..(beat * 0.45) as usize {
            let Some(frame) = frames.get_mut(from + t) else { break };
            let time = t as f32 / RATE as f32;
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let hat = ((noise >> 8) as f32 / (1u32 << 24) as f32 - 0.5) * 0.2 * (-time * 60.0).exp();
            let kick = if loud && k % 2 == 0 { (time * std::f32::consts::TAU * 52.0).sin() * 0.7 * (-time * 9.0).exp() } else { 0.0 };
            *frame = [hat + kick; 2];
        }
    }
    frames
}

fn wave(frames: &[[f32; 2]]) -> Vec<u8> {
    let size = (frames.len() * 4) as u32;
    let mut out = Vec::new();
    out.extend(b"RIFF");
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1u16, 2].iter().flat_map(|v| v.to_le_bytes()));
    out.extend([RATE, RATE * 4].iter().flat_map(|v| v.to_le_bytes()));
    out.extend([4u16, 16].iter().flat_map(|v| v.to_le_bytes()));
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    out.extend(frames.iter().flatten().flat_map(|v| ((v * 32_000.0) as i16).to_le_bytes()));
    out
}

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("apex_shelf_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn the_beat_and_the_drop_of_a_song_are_found() {
    for (bpm, quiet, late) in [(132.0f32, 32usize, 0.31f32), (150.0, 48, 0.0), (118.5, 24, 1.2), (161.3, 16, 0.77)] {
        let frames = song(bpm, quiet, 150, late);
        let rhythm = shelf::rhythm(&frames, RATE as f32).unwrap();
        assert!((rhythm.bpm - bpm).abs() < 0.15, "{bpm} {}", rhythm.bpm);
        let drop = late + quiet as f32 * 60.0 / bpm;
        assert!((rhythm.drop - drop).abs() < 0.04, "{bpm} dropped at {drop} but found {}", rhythm.drop);
    }
}

#[test]
fn silence_and_short_sounds_are_refused() {
    assert!(shelf::rhythm(&vec![[0.0; 2]; RATE as usize * 60], RATE as f32).is_none());
    assert!(shelf::rhythm(&song(140.0, 4, 20, 0.0), RATE as f32).is_none());
}

#[test]
fn a_song_file_is_cut_so_that_the_drop_comes_after_two_bars() {
    let folder = folder("cut");
    let path = folder.join("song.wav");
    std::fs::write(&path, wave(&song(140.0, 40, 160, 0.5))).unwrap();
    let cut = shelf::read(&path).unwrap();
    let beat = 60.0 / 140.0;
    assert!((cut.bpm - 140.0).abs() < 0.15);
    let seconds = cut.frames.len() as f32 / cut.rate;
    assert!((beat * 40.0..beat * 40.0 + 1.5).contains(&seconds), "{seconds}");
    let level = |from: f32, to: f32| {
        let part = &cut.frames[(from * beat * cut.rate) as usize..(to * beat * cut.rate) as usize];
        (part.iter().map(|f| (f[0] as f32).powi(2)).sum::<f32>() / part.len() as f32).sqrt()
    };
    assert!(level(8.0, 8.4) > level(7.0, 7.9) * 4.0, "{} {}", level(8.0, 8.4), level(7.0, 7.9));
    assert_eq!(cut.frames.last().unwrap()[0], 0);
    std::fs::write(folder.join("broken.mp3"), b"not a song").unwrap();
    assert!(shelf::read(&folder.join("broken.mp3")).is_err());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn files_find_their_circuit_by_song_name_or_circuit_name() {
    let files: Vec<PathBuf> = ["03 - Dxrk - RAVE (Official Audio).mp3", "INTERWORLD_Metamorphosis.m4a", "spa.ogg", "unknown one.flac", "notes.txt", "DVRST Close Eyes.wav"].map(PathBuf::from).to_vec();
    let found = |id: &str| shelf::pick(&files, id).map(|path| path.to_string_lossy().into_owned());
    assert_eq!(found("monaco").as_deref(), Some("03 - Dxrk - RAVE (Official Audio).mp3"));
    assert_eq!(found("melbourne").as_deref(), Some("INTERWORLD_Metamorphosis.m4a"));
    assert_eq!(found("spa").as_deref(), Some("spa.ogg"));
    assert_eq!(found("miami").as_deref(), Some("DVRST Close Eyes.wav"));
    let free: Vec<&str> = BUNDLED.iter().map(|(id, _)| *id).filter(|id| found(id).as_deref() == Some("unknown one.flac")).collect();
    assert_eq!(free.len(), BUNDLED.len() - 4);
    assert_eq!(shelf::pick(&[PathBuf::from("notes.txt")], "monaco"), None);
}

#[test]
fn every_circuit_has_its_own_released_song() {
    let mut seen = Vec::new();
    for (id, _) in BUNDLED {
        let song = wanted(id).unwrap_or_else(|| panic!("{id} has no song"));
        assert!(!song.title.is_empty() && !song.artist.is_empty());
        assert!(!seen.contains(&song.title), "{id} {}", song.title);
        seen.push(song.title.clone());
    }
}

#[test]
fn a_song_on_the_shelf_replaces_the_bundled_one_and_sets_the_tempo_of_the_reel() {
    let folder = folder("own");
    std::fs::write(folder.join("Dxrk - RAVE.wav"), wave(&song(126.0, 32, 160, 0.2))).unwrap();
    std::fs::write(folder.join("spa.mp3"), b"broken").unwrap();
    shelf::open(vec![folder.join("missing"), folder.clone()]);
    let lined = |id: &str| {
        let mut game = apex::game::Game::on(apex::track::Track::named(id).unwrap(), None);
        game.line_up(8, 60.0, 5, 1);
        game
    };
    let monaco = apex::sound::Tune::opening("monaco").unwrap();
    monaco.load().unwrap();
    assert!((monaco.bpm().unwrap() - 126.0).abs() < 0.15);
    let opening = apex::opening::Opening::new(&lined("monaco")).unwrap();
    assert!((opening.seconds() - 40.0 * 60.0 / 126.0).abs() < 0.05, "{}", opening.seconds());
    let spa = apex::sound::Tune::opening("spa").unwrap();
    spa.load().unwrap();
    assert_eq!(spa.bpm(), None);
    std::fs::remove_dir_all(folder).unwrap();
}
