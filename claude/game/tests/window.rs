use apex::driver::autopilot;
use apex::game::{Game, View};
use apex::input::{Action, Bound, Command, Confirm, Keyboard, Keys};
use apex::sim::{Controls, TICK};
use glam::Vec3;
use winit::keyboard::KeyCode;

const WANTED: [(KeyCode, [f32; 3]); 8] = [
    (KeyCode::KeyW, [1.0, 0.0, 0.0]),
    (KeyCode::ArrowUp, [1.0, 0.0, 0.0]),
    (KeyCode::KeyS, [0.0, 1.0, 0.0]),
    (KeyCode::ArrowDown, [0.0, 1.0, 0.0]),
    (KeyCode::KeyA, [0.0, 0.0, -1.0]),
    (KeyCode::ArrowLeft, [0.0, 0.0, -1.0]),
    (KeyCode::KeyD, [0.0, 0.0, 1.0]),
    (KeyCode::ArrowRight, [0.0, 0.0, 1.0]),
];

fn values(controls: Controls) -> [f32; 3] {
    [controls.throttle, controls.brake, controls.steer]
}

#[test]
fn each_driving_key_moves_its_own_control() {
    for (code, wanted) in WANTED {
        let mut keyboard = Keyboard::default();
        keyboard.press(code);
        assert_eq!(values(keyboard.controls()), wanted, "{code:?}");
        keyboard.release(code);
        assert_eq!(values(keyboard.controls()), [0.0; 3], "{code:?}");
    }
}

#[test]
fn releasing_one_of_two_keys_for_the_same_control_keeps_it_held() {
    let mut keyboard = Keyboard::default();
    keyboard.press(KeyCode::KeyW);
    keyboard.press(KeyCode::ArrowUp);
    keyboard.release(KeyCode::KeyW);
    assert_eq!(keyboard.controls().throttle, 1.0);
}

#[test]
fn opposite_steering_keys_cancel() {
    let mut keyboard = Keyboard::default();
    keyboard.press(KeyCode::KeyA);
    keyboard.press(KeyCode::KeyD);
    assert_eq!(keyboard.controls().steer, 0.0);
}

#[test]
fn losing_the_window_releases_every_key() {
    let mut keyboard = Keyboard::default();
    for (code, _) in WANTED {
        keyboard.press(code);
    }
    keyboard.release_all();
    assert_eq!(values(keyboard.controls()), [0.0; 3]);
}

#[test]
fn command_keys_fire_once_until_released() {
    let mut keyboard = Keyboard::default();
    for (code, command) in [
        (KeyCode::KeyC, Command::NextView),
        (KeyCode::KeyR, Command::Reset),
        (KeyCode::Escape, Command::Quit),
    ] {
        assert_eq!(keyboard.press(code), Some(command));
        assert_eq!(keyboard.press(code), None);
        keyboard.release(code);
        assert_eq!(keyboard.press(code), Some(command));
    }
    assert_eq!(keyboard.press(KeyCode::KeyW), None);
}

#[test]
fn keys_alone_can_drive_a_clean_lap() {
    let mut game = Game::new(None);
    let mut keyboard = Keyboard::default();
    for _ in 0..60 * 180 {
        let wanted = autopilot(&game.car, &game.track);
        let held = game.car.controls;
        for (code, down) in [
            (KeyCode::KeyW, wanted.throttle > held.throttle + 0.05),
            (KeyCode::KeyS, wanted.brake > held.brake + 0.05),
            (KeyCode::KeyA, wanted.steer < held.steer - 0.05),
            (KeyCode::KeyD, wanted.steer > held.steer + 0.05),
        ] {
            if down {
                keyboard.press(code);
            } else {
                keyboard.release(code);
            }
        }
        game.advance(keyboard.controls(), 1.0 / 60.0);
        if game.timer.last.is_some() {
            break;
        }
    }
    let lap = game.timer.last.expect("no clean lap");
    println!("keyboard lap {lap:.3}");
    assert!((57.0..80.0).contains(&lap), "{lap}");
}

#[test]
fn frame_rate_does_not_change_where_the_car_goes() {
    let drive = |rate: usize| {
        let mut game = Game::new(None);
        for _ in 0..rate * 6 {
            game.advance(Controls { throttle: 0.7, brake: 0.0, steer: 0.02, ..Default::default() }, 1.0 / rate as f32);
        }
        game.car.position
    };
    let reference = drive(60);
    for rate in [15, 30, 144] {
        let apart = drive(rate).distance(reference);
        assert!(apart < 0.4, "{rate} fps ends {apart} m away");
    }
}

#[test]
fn the_shown_car_moves_evenly_between_physics_ticks() {
    let mut game = Game::new(Some(200.0));
    let full = Controls { throttle: 1.0, ..Default::default() };
    for _ in 0..300 {
        game.advance(full, 1.0 / 60.0);
    }
    let frame = TICK * 1.6;
    let mut before = game.car_view().body.transform_point3(Vec3::ZERO);
    let mut steps = Vec::new();
    for _ in 0..40 {
        game.advance(full, frame);
        let now = game.car_view().body.transform_point3(Vec3::ZERO);
        steps.push(now.distance(before));
        before = now;
    }
    for pair in steps.windows(2) {
        let ratio = pair[1] / pair[0];
        assert!(pair[0] > 0.1 && (0.97..1.03).contains(&ratio), "{steps:?}");
    }
}

#[test]
fn a_broken_car_state_is_recovered_on_the_track() {
    let mut game = Game::new(Some(900.0));
    game.advance(Controls::default(), 0.1);
    game.car.velocity = Vec3::splat(f32::NAN);
    for _ in 0..30 {
        game.advance(Controls::default(), 1.0 / 60.0);
    }
    assert!(game.car.position.is_finite());
    let found = game.track.locate(game.car.position.x, game.car.position.z, None);
    assert!((found.s - 900.0).abs() < 30.0, "{found:?}");
    let camera = game.camera();
    assert!(camera.eye.is_finite() && camera.target.is_finite());
    assert!(game.timer.current.is_finite());
}

#[test]
fn resetting_puts_a_lost_car_back_on_the_road_at_rest() {
    let mut game = Game::new(Some(900.0));
    game.car.position += game.track.at(900.0).right * 25.0;
    game.car.velocity = Vec3::X * 20.0;
    game.reset();
    let found = game.track.locate(game.car.position.x, game.car.position.z, None);
    assert!(found.d.abs() < 6.0 && game.car.speed_kph() == 0.0, "{found:?}");
    let shown = game.car_view().body.transform_point3(Vec3::ZERO);
    assert!(shown.distance(game.car.position) < 1.0);
}

#[test]
fn a_long_stall_only_costs_a_tenth_of_a_second() {
    let mut game = Game::new(Some(200.0));
    game.advance(Controls { throttle: 1.0, ..Default::default() }, 30.0);
    assert!(game.time <= 0.1 && game.timer.current <= 0.1, "{} {}", game.time, game.timer.current);
}

#[test]
fn a_changed_key_takes_over_and_the_arrows_always_drive() {
    let mut keyboard = Keyboard::default();
    assert_eq!(keyboard.keys.bind(Action::Throttle, KeyCode::KeyI), Bound::Set);
    assert_eq!(keyboard.keys.bind(Action::Pit, KeyCode::KeyO), Bound::Set);
    keyboard.press(KeyCode::KeyW);
    assert_eq!(keyboard.controls().throttle, 0.0);
    keyboard.press(KeyCode::KeyI);
    assert_eq!(keyboard.controls().throttle, 1.0);
    keyboard.release(KeyCode::KeyI);
    keyboard.press(KeyCode::ArrowUp);
    assert_eq!(keyboard.controls().throttle, 1.0);
    assert_eq!(keyboard.press(KeyCode::KeyO), Some(Command::Pit));
    assert_eq!(keyboard.press(KeyCode::KeyP), None);
}

#[test]
fn a_key_in_use_changes_places_and_a_reserved_key_is_refused() {
    let mut keys = Keys::default();
    assert_eq!(keys.bind(Action::Boost, KeyCode::KeyW), Bound::Swapped(Action::Throttle));
    assert_eq!((keys.name(Action::Boost), keys.name(Action::Throttle)), ("W", "SPACE"));
    let before = keys.clone();
    for code in [KeyCode::Escape, KeyCode::Enter, KeyCode::ArrowUp, KeyCode::F2, KeyCode::KeyN, KeyCode::Minus] {
        assert_eq!(keys.bind(Action::Boost, code), Bound::Refused, "{code:?}");
    }
    assert_eq!(keys, before);
    assert_eq!(keys.bind(Action::Boost, KeyCode::KeyW), Bound::Set);
    assert_eq!(keys, before);
}

#[test]
fn keys_survive_saving_and_broken_ones_return_to_the_usual() {
    let mut keys = Keys::default();
    keys.bind(Action::Reset, KeyCode::ShiftLeft);
    let kept: Keys = serde_json::from_str(&serde_json::to_string(&keys).unwrap()).unwrap();
    assert_eq!(kept, keys);
    for broken in [r#"{"boost":"NOTHING"}"#, r#"{"boost":"W"}"#] {
        let read: Keys = serde_json::from_str(broken).unwrap();
        assert_eq!(read, Keys::default(), "{broken}");
    }
}

#[test]
fn the_camera_holds_still_when_shaking_is_off() {
    let mut game = Game::new(None);
    game.autopilot = true;
    (0..1200).for_each(|_| game.advance(Controls::default(), 1.0 / 60.0));
    for view in [View::Chase, View::Overhead, View::Cockpit] {
        game.view = view;
        let mut wander = |shake: bool| {
            game.shake = shake;
            let eyes: Vec<Vec3> = (0..8).map(|k| { game.time = 30.0 + k as f32 * 0.013; game.camera().eye }).collect();
            eyes.iter().map(|eye| eye.distance(eyes[0])).fold(0.0, f32::max)
        };
        assert!(wander(true) > 1e-5, "{view:?}");
        assert_eq!(wander(false), 0.0, "{view:?}");
    }
}

#[test]
fn a_running_race_is_only_thrown_away_after_a_second_press() {
    let mut confirm = Confirm::default();
    assert!(!confirm.agrees(Command::NewRace, 10.0));
    assert!(confirm.agrees(Command::NewRace, 12.0));
    assert!(!confirm.agrees(Command::NewRace, 12.5));
    assert!(!confirm.agrees(Command::NextTrack, 13.0));
    assert!(!confirm.agrees(Command::NextTrack, 17.0));
    assert!(confirm.agrees(Command::NextTrack, 18.0));
}

#[test]
fn a_wider_field_shows_more_from_every_driving_view() {
    let mut game = Game::new(Some(100.0));
    for view in [View::Chase, View::Overhead, View::Cockpit] {
        game.view = view;
        game.field = 74.0;
        let usual = game.camera().fov;
        game.field = 94.0;
        assert!((game.camera().fov / usual - 94.0 / 74.0).abs() < 0.01, "{view:?}");
    }
}

#[test]
fn keys_kept_before_a_new_control_was_added_stay_as_they_were() {
    let mut kept = serde_json::to_value(Keys::default()).unwrap();
    let kept = kept.as_object_mut().unwrap();
    let name = |action: Action| serde_json::to_value(action).unwrap().as_str().unwrap().to_string();
    kept.remove(&name(Action::Behind)).unwrap();
    kept.insert(name(Action::Boost), "V".into());
    let read: Keys = serde_json::from_value(kept.clone().into()).unwrap();
    assert_eq!(read.code(Action::Boost), KeyCode::KeyV);
    assert!(Action::ALL.iter().filter(|action| **action != Action::Behind).all(|action| read.code(*action) != read.code(Action::Behind)));
}
