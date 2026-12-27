use apex::course::BUNDLED;
use apex::menu::{Page, Settings};
use apex::race::Phase;
use apex::sound::{score, Chime, Mix, Player, Shared, Tune};
use std::sync::Arc;

const RATE: usize = 44_100;

fn level(frames: &[[f32; 2]]) -> f32 {
    (frames.iter().map(|[l, r]| (l * l + r * r) * 0.5).sum::<f32>() / frames.len().max(1) as f32).sqrt()
}

fn listen(player: &mut Player, seconds: f32) -> Vec<[f32; 2]> {
    let mut all = vec![[0.0; 2]; (seconds * RATE as f32) as usize];
    all.chunks_mut(512).for_each(|block| player.fill(block));
    all
}

fn playing(tune: Tune) -> (Player, Arc<Shared>) {
    tune.load().unwrap();
    let shared = Arc::new(Shared::default());
    let player = Player::new(RATE as f32, shared.clone());
    shared.score(Some(tune));
    (player, shared)
}

#[test]
fn every_tune_plays_in_stereo_and_goes_round_without_a_gap() {
    for tune in Tune::ALL {
        let (mut player, _shared) = playing(tune);
        let seconds = tune.load().unwrap();
        let heard = listen(&mut player, seconds + 8.0);
        assert!(heard.iter().any(|[l, r]| (l - r).abs() > 0.01), "{tune:?}");
        assert!(heard.iter().flatten().all(|sample| sample.abs() < 0.99), "{tune:?}");
        let quiet = heard[RATE * 2..].chunks(RATE).map(level).fold(f32::MAX, f32::min);
        assert!(quiet > 0.01, "{tune:?} {quiet}");
        let seam = (seconds * RATE as f32) as usize;
        let jump = |frames: &[[f32; 2]]| frames.windows(2).map(|pair| (pair[1][0] - pair[0][0]).abs()).fold(0.0, f32::max);
        let (joint, usual) = (jump(&heard[seam - 400..seam + 400]), jump(&heard[RATE * 2..seam - 400]));
        assert!(joint <= usual, "{tune:?} {joint} {usual}");
    }
}

#[test]
fn the_music_fades_in_and_out_and_changes_without_a_jump() {
    let (mut player, shared) = playing(Tune::Theme);
    assert!(level(&listen(&mut player, 0.01)) < 0.02);
    assert!(level(&listen(&mut player, 4.0)) > 0.02);
    Tune::Finish.load().unwrap();
    shared.score(Some(Tune::Finish));
    assert!(level(&listen(&mut player, 4.0)[RATE * 3..]) > 0.02);
    shared.score(None);
    listen(&mut player, 2.5);
    assert_eq!(level(&listen(&mut player, 0.5)), 0.0);
}

#[test]
fn mute_volume_and_leaving_the_window_silence_the_music() {
    let (mut player, shared) = playing(Tune::Theme);
    let loud = level(&listen(&mut player, 4.0)[RATE * 2..]);
    shared.set_mix(&Mix { music: 0.5, ..shared.mix() });
    let half = level(&listen(&mut player, 4.0)[RATE * 2..]);
    assert!((half / loud - 0.5).abs() < 0.2, "{half} {loud}");
    for quiet in [|shared: &Shared| shared.set_muted(true), |shared: &Shared| shared.set_focused(false), |shared: &Shared| shared.set_mix(&Mix { music: 0.0, ..shared.mix() })] {
        let (mut player, shared) = playing(Tune::Theme);
        listen(&mut player, 1.0);
        quiet(&shared);
        listen(&mut player, 1.5);
        assert_eq!(level(&listen(&mut player, 0.5)), 0.0);
    }
}

#[test]
fn music_belongs_to_the_menu_and_the_grid_not_to_the_driving() {
    assert_eq!(score(Some(Page::Main), None, None), Some(Tune::Theme));
    assert_eq!(score(Some(Page::Prepare), Some(Phase::Grid), None), Some(Tune::Theme));
    assert_eq!(score(Some(Page::Result), Some(Phase::Over), None), Some(Tune::Finish));
    assert_eq!(score(None, Some(Phase::Grid), None), Some(Tune::Theme));
    assert_eq!(score(None, Some(Phase::Green), None), None);
    assert_eq!(score(Some(Page::Pause), Some(Phase::Green), None), None);
    assert_eq!(score(None, None, None), None);
}

#[test]
fn the_start_of_a_race_is_announced_by_a_car_going_past() {
    let shared = Arc::new(Shared::default());
    let mut player = Player::new(RATE as f32, shared.clone());
    shared.ring(Chime::Start);
    let heard = listen(&mut player, 4.0);
    assert!(level(&heard[..RATE]) > 0.02);
    assert_eq!(level(&heard[RATE * 3..]), 0.0);
    assert!(heard.iter().flatten().all(|sample| sample.abs() < 0.8));
}

#[test]
fn chimes_overlap_instead_of_cutting_each_other_off() {
    let shared = Arc::new(Shared::default());
    let mut player = Player::new(RATE as f32, shared.clone());
    shared.ring(Chime::Start);
    let before = level(&listen(&mut player, 0.5)[RATE / 4..]);
    shared.ring(Chime::Move);
    let after = level(&listen(&mut player, 0.5)[RATE / 4..]);
    assert!(after > before * 0.3, "{before} {after}");
}

#[test]
fn the_music_has_its_own_volume() {
    let mut chosen = Settings::default();
    assert!(chosen.music > 0 && chosen.music <= 100);
    chosen.music = 900;
    assert_eq!(chosen.sane().music, 100);
}

#[test]
fn every_circuit_opens_with_its_own_song() {
    let mut heads: Vec<Vec<u32>> = Vec::new();
    for (id, _) in BUNDLED {
        let tune = Tune::opening(id).unwrap_or_else(|| panic!("{id} has no song"));
        let seconds = tune.load().unwrap();
        assert!((14.0..26.0).contains(&seconds), "{id} {seconds}");
        let (mut player, _shared) = playing(tune);
        let heard = listen(&mut player, 10.0);
        assert!(level(&heard[RATE * 5..]) > 0.05, "{id}");
        assert!(heard.iter().flatten().all(|sample| sample.abs() < 0.8), "{id}");
        let head: Vec<u32> = heard[RATE..RATE + 64].iter().map(|[l, _]| l.to_bits()).collect();
        assert!(!heads.contains(&head), "{id} sounds like another circuit");
        heads.push(head);
    }
    assert_eq!(Tune::opening("nowhere"), None);
}

#[test]
fn an_opening_song_ends_instead_of_going_round() {
    let tune = Tune::opening("monaco").unwrap();
    let (mut player, shared) = playing(tune);
    let seconds = tune.load().unwrap();
    listen(&mut player, seconds + 0.1);
    assert_eq!(level(&listen(&mut player, 3.0)), 0.0);
    Tune::Theme.load().unwrap();
    shared.score(Some(Tune::Theme));
    assert!(level(&listen(&mut player, 4.0)[RATE * 2..]) > 0.02);
}

#[test]
fn the_grid_after_an_opening_keeps_its_song_instead_of_the_theme() {
    let song = Tune::opening("spa");
    assert_eq!(opening_score(song, Some(Phase::Grid)), song);
    assert_eq!(opening_score(None, Some(Phase::Grid)), Some(Tune::Theme));
    assert_eq!(opening_score(song, Some(Phase::Green)), None);
}

fn opening_score(song: Option<Tune>, phase: Option<Phase>) -> Option<Tune> {
    score(None, phase, song)
}

#[test]
fn two_chimes_asked_for_at_once_are_both_heard() {
    let heard = |chimes: &[Chime]| {
        let shared = Arc::new(Shared::default());
        let mut player = Player::new(48_000.0, shared.clone());
        chimes.iter().for_each(|chime| shared.ring(*chime));
        let mut frames = vec![[0.0; 2]; 4800];
        player.fill(&mut frames);
        frames
    };
    let (radio, brake, both) = (heard(&[Chime::Radio]), heard(&[Chime::Brake]), heard(&[Chime::Radio, Chime::Brake]));
    assert!(both != radio && both != brake);
}
