use apex::game::{Game, View};
use apex::race::Race;
use apex::sim::{Car, Controls};
use apex::sound::{Crowd, Cues, Ear, Mix, Player, Scene, Seat, Shared, Source, Stage, State, Synth, Walls, MOST_OTHERS, OWN};
use apex::track::Track;
use glam::Vec3;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::f32::consts::TAU;
use std::sync::Arc;
use std::time::Instant;

const RATE: usize = 48_000;
const FRAME: usize = RATE / 60;
const SOUND: f32 = 343.0;

type Frames = Vec<[f32; 2]>;

struct Counting;

thread_local! {
    static CALLS: Cell<usize> = const { Cell::new(0) };
}

fn note() {
    let _ = CALLS.try_with(|calls| calls.set(calls.get() + 1));
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note();
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        note();
        System.dealloc(pointer, layout)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn car(name: usize, place: Vec3, velocity: Vec3) -> Source {
    Source {
        car: Some(name),
        rpm: 11_000.0,
        throttle: 1.0,
        gear: 6,
        limited: false,
        place,
        velocity,
        facing: velocity.normalize_or(Vec3::NEG_Z),
    }
}

fn with(cars: &[Source]) -> Scene {
    let mut scene = Scene { seat: Seat::Trackside, ..Default::default() };
    scene.sources[..cars.len()].copy_from_slice(cars);
    scene
}

fn play(synth: &mut Synth, seconds: f32, mut scene: impl FnMut(f32) -> Scene) -> Frames {
    let mut all = Vec::new();
    for k in 0..(seconds * 60.0).round() as usize {
        let mut block = vec![[0.0; 2]; FRAME];
        synth.play(&scene(k as f32 / 60.0), &mut block);
        all.extend(block);
    }
    all
}

fn pass(seconds: f32, speed: f32, aside: f32) -> Frames {
    let mut synth = Synth::new(RATE as f32);
    play(&mut synth, seconds, |t| with(&[car(3, Vec3::new((t - seconds * 0.5) * speed, 0.0, -aside), Vec3::X * speed)]))
}

fn level(frames: &[[f32; 2]]) -> f32 {
    (frames.iter().map(|[l, r]| (l * l + r * r) * 0.5).sum::<f32>() / frames.len() as f32).sqrt()
}

fn side(frames: &[[f32; 2]], k: usize) -> f32 {
    (frames.iter().map(|frame| frame[k] * frame[k]).sum::<f32>() / frames.len() as f32).sqrt()
}

fn mono(frames: &[[f32; 2]]) -> Vec<f32> {
    frames.iter().map(|[l, r]| (l + r) * 0.5).collect()
}

fn power(samples: &[f32], frequency: f32) -> f32 {
    let (mut a, mut b) = (0.0f64, 0.0f64);
    for (k, sample) in samples.iter().enumerate() {
        let window = 0.5 - 0.5 * (TAU * k as f32 / samples.len() as f32).cos();
        let (sin, cos) = (TAU as f64 * (frequency as f64 * k as f64 / RATE as f64).fract()).sin_cos();
        a += (sample * window) as f64 * cos;
        b += (sample * window) as f64 * sin;
    }
    ((a * a + b * b) / (samples.len() as f64).powi(2)) as f32
}

fn dominant(frames: &[[f32; 2]], low: f32, high: f32) -> f32 {
    let samples = mono(frames);
    let best = |low: f32, high: f32, step: f32| {
        (0..((high - low) / step) as usize).map(|k| low + k as f32 * step).max_by(|a, b| power(&samples, *a).total_cmp(&power(&samples, *b))).unwrap()
    };
    let rough = best(low, high, 1.5);
    best(rough - 2.0, rough + 2.0, 0.25)
}

fn band(frames: &[[f32; 2]], low: f32, high: f32) -> f32 {
    let samples = mono(frames);
    let step = RATE as f32 / 2048.0;
    let bins = ((high - low) / step) as usize;
    let parts = samples.chunks_exact(2048);
    let count = parts.len() as f32;
    (parts.map(|part| (0..bins).map(|k| power(part, low + k as f32 * step)).sum::<f32>()).sum::<f32>() / count).sqrt()
}

fn snap(frames: &[[f32; 2]]) -> f32 {
    let bend = |k: usize| frames.windows(4).map(move |w| (w[3][k] - 3.0 * w[2][k] + 3.0 * w[1][k] - w[0][k]).abs());
    bend(0).chain(bend(1)).fold(0.0f32, f32::max)
}

#[test]
fn doppler_follows_both_velocities_along_the_line_of_sight() {
    let firing = 11_000.0 / 20.0;
    let ahead = Vec3::NEG_Z;
    let cases = [
        ("approaching", 200.0, -80.0 * ahead, Vec3::ZERO),
        ("receding", 40.0, 80.0 * ahead, Vec3::ZERO),
        ("crossing", 600.0, Vec3::X * 80.0, Vec3::ZERO),
        ("following", 60.0, 80.0 * ahead, 80.0 * ahead),
        ("closing in", 200.0, Vec3::ZERO, 60.0 * ahead),
        ("oblique", 600.0, Vec3::new(48.0, 0.0, 64.0), Vec3::ZERO),
        ("oncoming", 200.0, -40.0 * ahead, 40.0 * ahead),
    ];
    for (name, distance, velocity, ear) in cases {
        let place = |t: f32| ahead * distance + (velocity - ear) * t;
        let mut synth = Synth::new(RATE as f32);
        let heard = play(&mut synth, 0.8, |t| Scene { ear: Ear { velocity: ear, right: Vec3::X }, ..with(&[car(1, place(t), velocity)]) });
        let away = place(0.55).normalize();
        let wanted = firing * (SOUND + ear.dot(away)) / (SOUND + velocity.dot(away));
        let found = dominant(&heard[RATE * 3 / 10..], wanted * 0.85, wanted * 1.15);
        println!("{name}: {found} Hz for {wanted:.1} Hz");
        assert!((found / wanted - 1.0).abs() < 0.01, "{name}: {found} Hz instead of {wanted}");
    }
}

#[test]
fn level_falls_with_distance_and_the_air_takes_the_highs_first() {
    let still = |distance: f32| {
        let mut synth = Synth::new(RATE as f32);
        play(&mut synth, 0.4, |_| with(&[car(1, Vec3::NEG_Z * distance, Vec3::ZERO)]));
        play(&mut synth, 1.5, |_| with(&[car(1, Vec3::NEG_Z * distance, Vec3::ZERO)]))
    };
    let heard = [15.0, 30.0, 60.0, 120.0, 240.0].map(still);
    for pair in heard.windows(2) {
        let low = band(&pair[1], 400.0, 700.0) / band(&pair[0], 400.0, 700.0);
        assert!((low / 0.5 - 1.0).abs() < 0.22, "twice as far is {low} as loud");
        let bright = |frames: &Frames| band(frames, 4000.0, 9000.0) / band(frames, 400.0, 700.0);
        assert!(bright(&pair[1]) < bright(&pair[0]) * 0.92, "{} then {}", bright(&pair[0]), bright(&pair[1]));
    }
}

#[test]
fn a_car_is_heard_on_its_own_side_whichever_way_the_ear_faces() {
    let heard = |place: Vec3, right: Vec3| {
        let mut synth = Synth::new(RATE as f32);
        let frames = play(&mut synth, 0.8, |_| Scene { ear: Ear { velocity: Vec3::ZERO, right }, ..with(&[car(1, place, Vec3::ZERO)]) });
        side(&frames[RATE / 4..], 1) / side(&frames[RATE / 4..], 0)
    };
    assert!(heard(Vec3::X * 20.0, Vec3::X) > 3.0);
    assert!(heard(Vec3::X * -20.0, Vec3::X) < 1.0 / 3.0);
    assert!(heard(Vec3::X * 20.0, Vec3::NEG_X) < 1.0 / 3.0);
    assert!((heard(Vec3::NEG_Z * 20.0, Vec3::X) - 1.0).abs() < 0.02);
}

#[test]
fn a_fast_pass_sounds_like_one() {
    let heard = pass(4.0, 80.0, 12.0);
    let at = |second: f32, long: f32| &heard[(second * RATE as f32) as usize..((second + long) * RATE as f32) as usize];
    let firing = 550.0;
    let (before, after) = (dominant(at(0.6, 0.5), 400.0, 900.0), dominant(at(2.9, 0.5), 400.0, 900.0));
    println!("{before} Hz falls to {after} Hz");
    assert!(before / firing > 1.25 && after / firing < 0.84, "{before} then {after}");
    let loud: Vec<f32> = heard.chunks_exact(RATE / 20).map(level).collect();
    let peak = (0..loud.len()).max_by(|a, b| loud[*a].total_cmp(&loud[*b])).unwrap() as f32 / 20.0;
    assert!((peak - 2.0).abs() < 0.2, "loudest at {peak}");
    assert!(loud[40] > loud[15] * 4.0 && loud[40] > loud[65] * 3.0, "{} {} {}", loud[15], loud[40], loud[65]);
    let hiss = |second: f32| band(at(second, 0.2), 5000.0, 9000.0);
    assert!(hiss(1.9) > hiss(0.8) * 6.0, "{} against {}", hiss(1.9), hiss(0.8));
    assert!(side(at(1.0, 0.4), 0) > side(at(1.0, 0.4), 1) * 2.0);
    assert!(side(at(2.6, 0.4), 1) > side(at(2.6, 0.4), 0) * 2.0);
}

#[test]
fn changing_the_set_of_cars_never_clicks() {
    let place = |k: usize| Vec3::new((k as f32 - 10.0) * 4.0, 0.0, -14.0);
    let ring = |from: usize| -> Vec<Source> { (from..from + MOST_OTHERS).map(|k| car(k, place(k), Vec3::X * 60.0)).collect() };
    let mut synth = Synth::new(RATE as f32);
    let steady = play(&mut synth, 1.5, |_| Scene { ear: Ear { velocity: Vec3::X * 60.0, right: Vec3::X }, ..with(&ring(6)) });
    let mut synth = Synth::new(RATE as f32);
    let restless = play(&mut synth, 3.0, |t| {
        let step = (t * 10.0) as usize;
        let cars = if step % 7 == 6 { Vec::new() } else { ring(step % 12) };
        Scene { ear: Ear { velocity: Vec3::X * 60.0, right: Vec3::X }, ..with(&cars) }
    });
    assert!(level(&restless) > 0.03, "{}", level(&restless));
    let usual = snap(&steady[RATE / 2..]);
    println!("bend {:.3} against {usual:.3}", snap(&restless));
    assert!(snap(&restless) < usual * 1.6, "{} against {usual}", snap(&restless));
}

#[test]
fn a_camera_cut_or_a_new_view_never_clicks() {
    let speed = Vec3::X * 85.0;
    let mut synth = Synth::new(RATE as f32);
    let heard = play(&mut synth, 3.0, |t| {
        let step = (t * 2.0) as usize;
        let from = Vec3::new(((t * 85.0) % 170.0) - 85.0, 0.0, -10.0);
        let seat = [Seat::Trackside, Seat::Cockpit, Seat::Chase, Seat::Overhead][step % 4];
        let mut scene = with(&[car(2, from, speed), car(5, from * 1.4, speed)]);
        scene.sources[MOST_OTHERS] = if seat == Seat::Trackside { car(OWN, from, speed) } else { Source::default() };
        Scene { seat, own: State { rpm: 11_000.0, throttle: 1.0, gear: 5, speed: 85.0, ..Default::default() }, ..scene }
    });
    let mut plain = Synth::new(RATE as f32);
    let own = play(&mut plain, 1.0, |_| Scene::alone(&State { rpm: 11_000.0, throttle: 1.0, gear: 5, speed: 85.0, ..Default::default() }));
    let near = pass(1.0, 85.0, 10.0);
    assert!(snap(&heard) < (snap(&own) + snap(&near)) * 1.6, "{} against {} and {}", snap(&heard), snap(&own), snap(&near));
}

#[test]
fn the_own_car_dominates_on_board_and_the_cockpit_is_closed() {
    let own = State { rpm: 11_000.0, throttle: 1.0, gear: 5, speed: 75.0, ..Default::default() };
    let ahead = Vec3::NEG_Z * 75.0;
    let render = |seat, own: State, cars: &[Source]| {
        let mut synth = Synth::new(RATE as f32);
        let scene = Scene { seat, own, ear: Ear { velocity: ahead, right: Vec3::X }, ..with(cars) };
        play(&mut synth, 0.5, |_| scene);
        play(&mut synth, 1.0, |_| scene)
    };
    let pack: Vec<Source> = (0..MOST_OTHERS).map(|k| car(k, Vec3::new((k % 2) as f32 * 5.0 - 2.5, 0.0, 10.0 - 9.0 * k as f32 + if k > 0 { -9.0 } else { 0.0 }), ahead)).collect();
    let silent = State::default();
    for seat in [Seat::Cockpit, Seat::Overhead, Seat::Chase] {
        let (mine, theirs) = (level(&render(seat, own, &[])), level(&render(seat, silent, &pack)));
        println!("{seat:?} own {mine:.3} others {theirs:.3}");
        assert!(mine > theirs * 1.5 && theirs > mine * 0.08, "{seat:?}: {mine} against {theirs}");
    }
    let bright = |seat| {
        let heard = render(seat, silent, &pack);
        band(&heard, 2500.0, 8000.0) / band(&heard, 300.0, 1000.0)
    };
    assert!(bright(Seat::Cockpit) < bright(Seat::Overhead) * 0.5);
    let shaking = |seat| {
        let heard = render(seat, State { speed: 0.0, ..own }, &[]);
        band(&heard, 100.0, 300.0) / band(&heard, 1500.0, 6000.0)
    };
    assert!(shaking(Seat::Cockpit) > shaking(Seat::Overhead) * 1.5);
    assert!(level(&render(Seat::Trackside, own, &[])) < 1e-3);
}

#[test]
fn every_group_follows_its_own_volume_without_a_click() {
    let own = State { rpm: 11_000.0, throttle: 1.0, gear: 5, speed: 70.0, ..Default::default() };
    let crowd = Crowd { level: 0.9, side: 0.0, thrill: 1.0 };
    let none = Mix { master: 1.0, engine: 0.0, others: 0.0, effects: 0.0, crowd: 0.0, music: 0.0 };
    let shared = Arc::new(Shared::default());
    let mut player = Player::new(RATE as f32, shared.clone());
    let mut listen = |scene: Scene, mix: Mix| {
        shared.set_mix(&mix);
        assert_eq!(shared.mix(), mix);
        let mut all = Vec::new();
        for _ in 0..60 {
            shared.show(&scene);
            let mut block = vec![[0.0; 2]; FRAME];
            player.fill(&mut block);
            all.extend(block);
        }
        all
    };
    let bare = Scene { ear: Ear { velocity: Vec3::ZERO, right: Vec3::X }, ..Default::default() };
    let mut near = bare;
    near.sources[0] = car(1, Vec3::NEG_Z * 10.0, Vec3::ZERO);
    let cases = [
        ("engine", Scene { own: State { speed: 0.0, ..own }, ..bare }, Mix { engine: 1.0, ..none }),
        ("others", near, Mix { others: 1.0, ..none }),
        ("effects", Scene { own: State { rpm: 0.0, ..own }, ..bare }, Mix { effects: 1.0, ..none }),
        ("crowd", Scene { crowd, ..bare }, Mix { crowd: 1.0, ..none }),
    ];
    let mut all = Vec::new();
    for (name, scene, only) in cases {
        let (on, off) = (listen(scene, only), listen(scene, none));
        let half = listen(scene, Mix { master: 0.5, ..only });
        let end = |frames: &Frames| level(&frames[RATE / 2..]);
        assert!(end(&on) > 0.01 && end(&off) < 1e-4, "{name}: {} then {}", end(&on), end(&off));
        assert!((end(&half) / end(&on) - 0.5).abs() < 0.1, "{name}: {} of {}", end(&half), end(&on));
        all.extend([on, off, half].concat());
    }
    assert!(snap(&all) < 0.8, "{}", snap(&all));
    shared.set_mix(&Mix { master: 7.0, engine: f32::NAN, others: -1.0, effects: 0.25, crowd: 1.0, music: 3.0 });
    assert_eq!(shared.mix(), Mix { master: 1.0, engine: 0.0, others: 0.0, effects: 0.25, crowd: 1.0, music: 1.0 });
}

#[test]
fn nothing_is_heard_while_the_game_state_is_not_published() {
    let shared = Arc::new(Shared::default());
    let mut scene = with(&[car(1, Vec3::NEG_Z * 10.0, Vec3::ZERO)]);
    scene.crowd = Crowd { level: 1.0, side: 0.0, thrill: 1.0 };
    shared.show(&scene);
    let mut player = Player::new(RATE as f32, shared.clone());
    let mut listen = |publish: bool| {
        let mut all = Vec::new();
        for _ in 0..60 {
            if publish {
                shared.show(&scene);
            }
            let mut block = vec![[0.0; 2]; FRAME];
            player.fill(&mut block);
            all.extend(block);
        }
        all
    };
    assert_eq!(level(&listen(false)), 0.0);
    assert!(level(&listen(true)) > 0.05);
    assert!(level(&listen(false)[RATE * 3 / 4..]) < 1e-5);
}

#[test]
fn a_signal_missed_while_muted_is_not_played_later() {
    let shared = Arc::new(Shared::default());
    let mut player = Player::new(RATE as f32, shared.clone());
    let mut listen = |light: u32, muted: bool| {
        shared.set_muted(muted);
        let mut all = Vec::new();
        for _ in 0..30 {
            shared.show(&Scene { cues: Cues { light, gun: light, jack: light, go: light }, ..Default::default() });
            let mut block = vec![[0.0; 2]; FRAME];
            player.fill(&mut block);
            all.extend(block);
        }
        level(&all)
    };
    assert!(listen(1, false) < 1e-5);
    listen(2, true);
    assert_eq!(listen(3, true), 0.0);
    assert!(listen(3, false) < 1e-5);
    assert!(listen(4, false) > 0.02);
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees() {
    let shared = Arc::new(Shared::default());
    let mut player = Player::new(RATE as f32, shared.clone());
    let mut block = vec![[0.0; 2]; 256];
    let mut calls = 0;
    for k in 0..400usize {
        let cars: Vec<Source> = (0..MOST_OTHERS).map(|j| car(j + k / 9, Vec3::new(j as f32 * 9.0 - 30.0, 0.0, -8.0), Vec3::X * 50.0)).collect();
        let cues = Cues { light: k as u32 / 20, go: k as u32 / 50, jack: k as u32 / 30, gun: k as u32 / 40 };
        let own = State { rpm: 9000.0, throttle: 0.8, gear: k / 30, speed: 60.0, impact: (k % 60) as f32, ..Default::default() };
        let scene = Scene { own, limited: k % 100 > 50, seat: Seat::Chase, cues, walls: Walls { away: [6.0, 9.0], hard: 1.0 }, crowd: Crowd { level: 0.5, side: 0.3, thrill: 0.5 }, ..with(&cars) };
        shared.show(&scene);
        shared.set_mix(&Mix { others: (k % 10) as f32 * 0.1, ..Mix::default() });
        let before = CALLS.with(Cell::get);
        player.fill(&mut block);
        calls += CALLS.with(Cell::get) - before;
    }
    assert!(level(&block) > 0.01);
    assert_eq!(calls, 0);
}

#[test]
fn the_same_race_always_sounds_the_same() {
    let render = || {
        let mut game = Game::on(Track::aurora(), None);
        game.view = View::Overhead;
        game.autopilot = true;
        game.line_up(12, 60.0, 2, 5);
        let (mut stage, mut synth) = (Stage::default(), Synth::new(RATE as f32));
        let mut all = Vec::new();
        for _ in 0..60 * 9 {
            game.advance(Controls::default(), 1.0 / 60.0);
            let mut block = vec![[0.0; 2]; FRAME];
            synth.play(&stage.watch(&game), &mut block);
            all.extend(block);
        }
        all
    };
    let first = render();
    assert!(level(&first) > 0.02 && first == render());
}

#[test]
fn the_stage_follows_the_nearest_cars_the_lights_and_the_crowd() {
    let mut game = Game::on(Track::aurora(), None);
    game.autopilot = true;
    game.line_up(22, 60.0, 2, 5);
    let mut stage = Stage::default();
    let first = stage.watch(&game);
    let eye = game.camera().eye;
    let race = game.race.as_ref().unwrap();
    let mut near: Vec<(f32, usize)> = race.racers.iter().enumerate().filter(|(k, _)| Some(*k) != race.player).map(|(k, racer)| (racer.car.position.distance(eye), k)).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut wanted: Vec<usize> = near[..MOST_OTHERS].iter().map(|(_, k)| *k).collect();
    let mut heard: Vec<usize> = first.sources.iter().filter_map(|source| source.car).collect();
    wanted.sort();
    heard.sort();
    assert_eq!(heard, wanted);
    assert!(first.crowd.level > 0.2 && first.crowd.side < -0.3, "{:?}", first.crowd);
    let (mut lights, mut thrill) = (first.cues.light, 0.0f32);
    for _ in 0..60 * 8 {
        game.advance(Controls::default(), 1.0 / 60.0);
        let scene = stage.watch(&game);
        if scene.cues.go == 0 {
            lights = scene.cues.light;
        }
        thrill = thrill.max(scene.crowd.thrill);
    }
    let last = stage.watch(&game);
    assert_eq!((lights, last.cues.light, last.cues.go), (5, 5, 1));
    assert!(thrill > 0.95);
    for _ in 0..60 * 12 {
        game.advance(Controls::default(), 1.0 / 60.0);
        stage.watch(&game);
    }
    let settled = stage.watch(&game).crowd.thrill;
    game.race.as_mut().unwrap().racers[0].finish = Some(90.0);
    let finished = stage.watch(&game).crowd.thrill;
    assert!(settled < 0.3 && finished > 0.95, "{settled} then {finished}");
    game.view = View::Trackside;
    let distant = stage.watch(&game);
    assert_eq!(distant.sources[MOST_OTHERS].car, Some(OWN));
    assert!((distant.sources[MOST_OTHERS].place - (game.car.position - game.camera().eye)).length() < 0.5);
    assert_eq!(distant.ear.velocity, Vec3::ZERO);
}

#[test]
fn a_waiting_grid_idles_and_a_flying_lap_has_no_start_signal() {
    let mut game = Game::on(Track::aurora(), None);
    game.line_up(6, 60.0, 2, 5);
    game.race.as_mut().unwrap().prepare(20.0);
    let mut stage = Stage::default();
    for _ in 0..60 * 15 {
        game.advance(Controls::default(), 1.0 / 60.0);
        let scene = stage.watch(&game);
        assert!(scene.cues.light == 0 && scene.sources[0].rpm < 4000.0);
    }
    let mut most = 0.0f32;
    for _ in 0..60 * 10 {
        game.advance(Controls::default(), 1.0 / 60.0);
        let scene = stage.watch(&game);
        if scene.cues.go == 0 {
            most = most.max(scene.sources[0].rpm);
        }
    }
    assert!(most > 9500.0, "{most}");
    let track = Track::aurora();
    game.line_up(6, 60.0, 2, 5);
    let before = stage.watch(&game).cues;
    game.race = Some(Race::qualifying(&track, 6, Some(0), 60.0, 3));
    assert_eq!(stage.watch(&game).cues, before);
}

#[test]
fn signals_play_once_for_every_cue() {
    let mut synth = Synth::new(RATE as f32);
    let scene = |cues: Cues| Scene { cues, ..Default::default() };
    let quiet = Cues { light: 3, ..Default::default() };
    assert!(level(&play(&mut synth, 0.5, |_| scene(quiet))) < 1e-5);
    let light = Cues { light: 4, ..quiet };
    let lit = play(&mut synth, 0.5, |_| scene(light));
    assert!((dominant(&lit[..RATE / 8], 500.0, 1700.0) - 740.0).abs() < 8.0);
    assert!(level(&lit[..RATE / 8]) > 0.03 && level(&lit[RATE / 3..]) < 1e-4);
    let go = Cues { go: 1, ..light };
    let gone = play(&mut synth, 1.0, |_| scene(go));
    assert!((dominant(&gone[..RATE / 3], 500.0, 1700.0) - 1480.0).abs() < 8.0);
    assert!(level(&gone[RATE * 9 / 10..]) < 1e-4);
    let gun = Cues { gun: 1, ..go };
    let wheels = play(&mut synth, 1.2, |_| scene(gun));
    assert!(level(&wheels[..RATE / 2]) > 0.03 && level(&wheels[RATE..]) < 1e-3, "{} {}", level(&wheels[..RATE / 2]), level(&wheels[RATE..]));
}

#[test]
fn the_limiter_stutters_and_a_stop_is_heard() {
    let own = State { rpm: 8000.0, throttle: 0.6, gear: 1, speed: 0.0, ..Default::default() };
    let render = |limited| {
        let mut synth = Synth::new(RATE as f32);
        play(&mut synth, 0.5, |_| Scene { limited, ..Scene::alone(&own) });
        play(&mut synth, 1.0, |_| Scene { limited, ..Scene::alone(&own) })
    };
    let beat = |frames: &Frames| {
        let loud: Vec<f32> = frames.iter().map(|[l, r]| l * l + r * r).collect();
        let mean = loud.iter().sum::<f32>() / loud.len() as f32;
        power(&loud.iter().map(|x| x / mean - 1.0).collect::<Vec<_>>(), 22.0).sqrt()
    };
    let (free, held) = (beat(&render(false)), beat(&render(true)));
    println!("beat {free:.3} then {held:.3}");
    assert!(held > free * 3.0, "{held} against {free}");

    let mut game = Game::on(Track::aurora(), None);
    game.line_up(2, 60.0, 5, 3);
    let mut stage = Stage::default();
    let before = stage.watch(&game).cues;
    let mut left = 2.3;
    while left > 0.0 {
        let race = game.race.as_mut().unwrap();
        let player = race.player.unwrap();
        race.racers[player].service = Some(left);
        stage.watch(&game);
        left -= 1.0 / 60.0;
    }
    let race = game.race.as_mut().unwrap();
    let player = race.player.unwrap();
    race.racers[player].service = None;
    let after = stage.watch(&game).cues;
    let lane = game.track.lane.unwrap();
    let mut held = |along: f32, speed: f32| {
        let (s, d) = (lane.at(along), lane.sign() * (lane.wall + 8.0));
        let mut car = Car::on_grid(&game.track, s, d);
        car.velocity = car.forward() * speed;
        game.car = car.clone();
        let racer = &mut game.race.as_mut().unwrap().racers[player];
        (racer.car, racer.s, racer.d) = (car, s, d);
        stage.watch(&game).limited
    };
    let middle = (lane.limited.0 + lane.limited.1) * 0.5;
    assert!(held(middle, lane.limit - 0.3));
    assert!(!held(middle, 0.0) && !held(middle, lane.limit + 20.0) && !held(-60.0, lane.limit - 0.3));
    assert_eq!((after.jack - before.jack, after.gun - before.gun), (2, 2));
}

fn processor_seconds() -> Option<f64> {
    let text = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    Some(text.split_whitespace().next()?.parse::<f64>().ok()? * 1e-9)
}

#[test]
fn a_full_field_is_many_times_faster_than_real_time() {
    let cars: Vec<Source> = (0..MOST_OTHERS).map(|k| car(k, Vec3::new(k as f32 * 9.0 - 30.0, 0.0, -8.0), Vec3::X * 70.0)).collect();
    let own = State { rpm: 12_000.0, throttle: 1.0, gear: 5, speed: 70.0, ..Default::default() };
    for seat in [Seat::Overhead, Seat::Trackside] {
        let mut scene = Scene { own, seat, ear: Ear { velocity: Vec3::X * 70.0, right: Vec3::X }, crowd: Crowd { level: 0.6, side: 0.0, thrill: 0.8 }, walls: Walls { away: [7.0; 2], hard: 1.0 }, ..with(&cars) };
        if seat == Seat::Trackside {
            scene.sources[MOST_OTHERS] = car(OWN, Vec3::Z * 9.0, Vec3::X * 70.0);
        }
        let mut synth = Synth::new(RATE as f32);
        let mut block = vec![[0.0; 2]; 480];
        let best = (0..25)
            .map(|_| {
                let (clock, worked) = (Instant::now(), processor_seconds());
                (0..20).for_each(|_| synth.play(&scene, &mut block));
                0.2 / processor_seconds().zip(worked).map_or(clock.elapsed().as_secs_f64(), |(now, then)| now - then) as f32
            })
            .fold(0.0f32, f32::max);
        println!("{seat:?} {best:.1} times real time");
        assert!(best > 8.0, "{best}");
    }
}
