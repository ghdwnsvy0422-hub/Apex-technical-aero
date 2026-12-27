use apex::driver::autopilot;
use apex::game::Game;
use apex::input::{choose, Command, Keyboard};
use apex::menu::Press;
use apex::pads::{Binding, Devices, Part, Signal};
use apex::sim::{Car, Controls, Device};
use apex::store::Store;
use winit::keyboard::KeyCode;

const PAD: usize = 0;
const WHEEL: usize = 1;
const PEDALS: usize = 2;

fn connect(devices: &mut Devices, device: usize, key: &str, standard: bool) {
    devices.apply(Signal::Connected { device, key: key.into(), name: key.into(), standard });
}

fn axis(devices: &mut Devices, device: usize, code: u32, value: f32, part: Part) {
    devices.apply(Signal::Axis { device, code, value, part });
}

fn button(devices: &mut Devices, device: usize, code: u32, down: bool, part: Part) -> Option<Command> {
    devices.apply(Signal::Button { device, code, down, part })
}

fn pad() -> Devices {
    let mut devices = Devices::new(None);
    connect(&mut devices, PAD, "pad", true);
    devices
}

fn sweep(devices: &mut Devices, device: usize, code: u32, from: f32, to: f32) {
    for k in 0..=20 {
        axis(devices, device, code, from + (to - from) * k as f32 / 20.0, Part::Other);
        devices.advance(0.01);
    }
    for _ in 0..100 {
        devices.advance(0.01);
    }
}

fn set_up(pedals: usize) -> Devices {
    let mut devices = Devices::new(None);
    connect(&mut devices, WHEEL, "wheel", false);
    if pedals == PEDALS {
        connect(&mut devices, PEDALS, "pedals", false);
    }
    devices.begin_setup();
    sweep(&mut devices, WHEEL, 0, 0.02, -0.20);
    sweep(&mut devices, WHEEL, 0, -0.20, 0.0);
    sweep(&mut devices, pedals, 5, 1.0, -1.0);
    sweep(&mut devices, pedals, 5, -1.0, 1.0);
    sweep(&mut devices, pedals, 6, 1.0, -0.8);
    sweep(&mut devices, pedals, 6, -0.8, 1.0);
    for code in 40..48 {
        button(&mut devices, WHEEL, code, true, Part::Other);
        button(&mut devices, WHEEL, code, false, Part::Other);
    }
    devices
}

#[test]
fn nothing_connected_leaves_the_keyboard_in_charge() {
    let devices = Devices::new(None);
    assert!(devices.controls().is_none());
    let mut keyboard = Keyboard::default();
    keyboard.press(KeyCode::KeyW);
    assert_eq!(choose(keyboard.controls(), devices.controls(), &mut false).throttle, 1.0);
}

#[test]
fn a_gamepad_works_as_soon_as_it_is_plugged_in() {
    let mut devices = pad();
    axis(&mut devices, PAD, 0, 1.0, Part::Steer);
    axis(&mut devices, PAD, 1, 0.5, Part::Throttle);
    axis(&mut devices, PAD, 2, 1.0, Part::Brake);
    let controls = devices.controls().unwrap();
    assert_eq!((controls.steer, controls.brake), (1.0, 1.0));
    assert!((0.4..0.6).contains(&controls.throttle), "{controls:?}");
    assert_eq!(controls.device, Device::Stick);
}

#[test]
fn a_drifting_stick_and_trigger_do_nothing() {
    let mut devices = pad();
    axis(&mut devices, PAD, 0, -0.12, Part::Steer);
    axis(&mut devices, PAD, 1, 0.03, Part::Throttle);
    let controls = devices.controls().unwrap();
    assert_eq!((controls.steer, controls.throttle, controls.brake), (0.0, 0.0, 0.0));
}

#[test]
fn a_small_stick_movement_steers_gently() {
    let mut devices = pad();
    axis(&mut devices, PAD, 0, 0.4, Part::Steer);
    let gentle = devices.controls().unwrap().steer;
    axis(&mut devices, PAD, 0, -0.4, Part::Steer);
    assert_eq!(devices.controls().unwrap().steer, -gentle);
    assert!(gentle > 0.05 && gentle < 0.3, "{gentle}");
}

#[test]
fn gamepad_buttons_change_the_view_and_reset() {
    let mut devices = pad();
    assert_eq!(button(&mut devices, PAD, 9, true, Part::View), Some(Command::NextView));
    assert_eq!(button(&mut devices, PAD, 9, false, Part::View), None);
    assert_eq!(button(&mut devices, PAD, 8, true, Part::Reset), Some(Command::Reset));
    assert_eq!(button(&mut devices, PAD, 7, true, Part::Other), None);
}

#[test]
fn gamepad_buttons_boost_shift_and_call_the_pits() {
    let mut devices = pad();
    assert_eq!(button(&mut devices, PAD, 5, true, Part::Pit), Some(Command::Pit));
    assert_eq!(button(&mut devices, PAD, 6, true, Part::ShiftUp), Some(Command::ShiftUp));
    assert_eq!(button(&mut devices, PAD, 7, true, Part::ShiftDown), Some(Command::ShiftDown));
    assert!(!devices.controls().unwrap().boost);
    button(&mut devices, PAD, 0, true, Part::Accept);
    assert!(devices.controls().unwrap().boost);
    button(&mut devices, PAD, 0, false, Part::Accept);
    assert!(!devices.controls().unwrap().boost);
}

#[test]
fn unplugging_while_accelerating_lets_go_and_the_keyboard_carries_on() {
    let mut devices = pad();
    axis(&mut devices, PAD, 1, 1.0, Part::Throttle);
    axis(&mut devices, PAD, 0, 1.0, Part::Steer);
    devices.apply(Signal::Disconnected { device: PAD });
    assert!(devices.controls().is_none());
    connect(&mut devices, PAD, "pad", true);
    let back = devices.controls().unwrap();
    assert_eq!((back.throttle, back.steer), (0.0, 0.0));
}

#[test]
fn a_key_takes_over_only_what_it_does_itself() {
    let mut keyboard = Keyboard::default();
    keyboard.press(KeyCode::KeyA);
    let stick = Controls { steer: 0.3, throttle: 0.2, device: Device::Stick, ..Default::default() };
    let chosen = choose(keyboard.controls(), Some(stick), &mut false);
    assert_eq!((chosen.steer, chosen.device, chosen.throttle), (-1.0, Device::Keys, 0.2));
    keyboard.release_all();
    assert_eq!(choose(keyboard.controls(), Some(stick), &mut false).steer, 0.3);
    keyboard.press(KeyCode::KeyS);
    let chosen = choose(keyboard.controls(), Some(stick), &mut false);
    assert_eq!((chosen.steer, chosen.device, chosen.brake), (0.3, Device::Stick, 1.0), "braking on the keys must not let go of the stick");
}

#[test]
fn the_dead_middle_and_the_answer_of_the_stick_can_be_chosen() {
    let mut devices = pad();
    let steer = |devices: &mut Devices, value: f32, dead: f32, curve: usize| {
        (devices.dead, devices.curve) = (dead, apex::pads::CURVES[curve]);
        axis(devices, PAD, 0, value, Part::Steer);
        devices.controls().unwrap().steer
    };
    assert_eq!(steer(&mut devices, 0.2, 0.25, 1), 0.0);
    assert!(steer(&mut devices, 0.2, 0.05, 1) > 0.0);
    assert!(steer(&mut devices, 0.5, 0.15, 0) < steer(&mut devices, 0.5, 0.15, 1) && steer(&mut devices, 0.5, 0.15, 1) < steer(&mut devices, 0.5, 0.15, 2));
    assert!((0..3).all(|curve| steer(&mut devices, -1.0, 0.4, curve) == -1.0), "the full lock is always there");
}

#[test]
fn the_view_behind_lasts_as_long_as_its_button_is_held() {
    let mut devices = pad();
    assert!(!devices.looks_behind());
    button(&mut devices, PAD, 12, true, Part::Behind);
    assert!(devices.looks_behind());
    button(&mut devices, PAD, 12, false, Part::Behind);
    assert!(!devices.looks_behind());
    let mut keyboard = Keyboard::default();
    assert_eq!(keyboard.press(KeyCode::KeyV), None);
    assert!(keyboard.looks_behind());
    keyboard.release(KeyCode::KeyV);
    assert!(!keyboard.looks_behind());
}

#[test]
fn an_unknown_controller_stays_silent_until_it_is_set_up() {
    let mut devices = Devices::new(None);
    connect(&mut devices, WHEEL, "wheel", false);
    axis(&mut devices, WHEEL, 0, 1.0, Part::Steer);
    axis(&mut devices, WHEEL, 1, 1.0, Part::Throttle);
    assert!(devices.controls().is_none());
    assert_eq!(devices.unknown(), Some("wheel"));
}

#[test]
fn setting_up_a_wheel_learns_axes_directions_and_ranges() {
    let mut devices = set_up(WHEEL);
    assert!(devices.prompt().is_none(), "{:?}", devices.prompt());
    assert!(devices.unknown().is_none());
    let rest = devices.controls().unwrap();
    assert_eq!((rest.throttle, rest.brake), (0.0, 0.0));
    assert!(rest.steer.abs() < 0.001 && rest.device == Device::Wheel);
    axis(&mut devices, WHEEL, 0, 0.20, Part::Other);
    axis(&mut devices, WHEEL, 5, -1.0, Part::Other);
    let turned = devices.controls().unwrap();
    assert!((turned.steer - 0.5).abs() < 0.01, "a quarter turn right gives {}", turned.steer);
    assert_eq!(turned.throttle, 1.0);
    axis(&mut devices, WHEEL, 6, 0.1, Part::Other);
    let half = devices.controls().unwrap().brake;
    assert!((0.45..0.55).contains(&half), "{half}");
    assert_eq!(button(&mut devices, WHEEL, 40, true, Part::Other), Some(Command::NextView));
    assert_eq!(button(&mut devices, WHEEL, 41, true, Part::Other), Some(Command::Reset));
}

#[test]
fn pedals_on_their_own_plug_work_and_can_be_lost_alone() {
    let mut devices = set_up(PEDALS);
    axis(&mut devices, PEDALS, 5, -1.0, Part::Other);
    axis(&mut devices, WHEEL, 0, -0.10, Part::Other);
    let both = devices.controls().unwrap();
    assert!(both.throttle == 1.0 && (both.steer + 0.25).abs() < 0.01, "{both:?}");
    devices.apply(Signal::Disconnected { device: PEDALS });
    let left = devices.controls().unwrap();
    assert!(left.throttle == 0.0 && left.brake == 0.0 && left.steer < -0.2, "{left:?}");
}

#[test]
fn pedals_sharing_one_axis_are_told_apart() {
    let mut devices = Devices::new(None);
    connect(&mut devices, WHEEL, "old wheel", false);
    devices.begin_setup();
    sweep(&mut devices, WHEEL, 0, 0.0, 0.3);
    sweep(&mut devices, WHEEL, 0, 0.3, 0.0);
    sweep(&mut devices, WHEEL, 1, 0.0, -1.0);
    sweep(&mut devices, WHEEL, 1, -1.0, 0.0);
    sweep(&mut devices, WHEEL, 1, 0.0, -1.0);
    sweep(&mut devices, WHEEL, 1, -1.0, 0.0);
    sweep(&mut devices, WHEEL, 1, 0.0, 1.0);
    sweep(&mut devices, WHEEL, 1, 1.0, 0.0);
    (0..8).for_each(|_| devices.skip());
    axis(&mut devices, WHEEL, 1, -1.0, Part::Other);
    let controls = devices.controls().expect("set up");
    assert_eq!((controls.throttle, controls.brake), (1.0, 0.0));
    axis(&mut devices, WHEEL, 1, 1.0, Part::Other);
    let controls = devices.controls().unwrap();
    assert_eq!((controls.throttle, controls.brake), (0.0, 1.0));
    axis(&mut devices, WHEEL, 0, 0.15, Part::Other);
    assert!(devices.controls().unwrap().steer < -0.2);
}

#[test]
fn a_button_is_not_mistaken_for_a_pedal() {
    let mut devices = Devices::new(None);
    connect(&mut devices, WHEEL, "wheel", false);
    devices.begin_setup();
    sweep(&mut devices, WHEEL, 0, 0.0, -0.2);
    sweep(&mut devices, WHEEL, 0, -0.2, 0.0);
    let asked = devices.prompt().unwrap().text;
    axis(&mut devices, WHEEL, 30, 0.0, Part::Other);
    axis(&mut devices, WHEEL, 30, 1.0, Part::Other);
    for _ in 0..200 {
        devices.advance(0.01);
    }
    assert_eq!(devices.prompt().unwrap().text, asked);
}

#[test]
fn cancelling_setup_keeps_the_previous_binding() {
    let mut devices = set_up(WHEEL);
    let before = devices.binding().cloned();
    devices.begin_setup();
    assert!(devices.prompt().is_some() && devices.controls().is_none());
    sweep(&mut devices, WHEEL, 3, 0.0, -0.5);
    devices.cancel_setup();
    assert!(before.is_some() && devices.binding().cloned() == before);
}

#[test]
fn losing_the_wheel_during_setup_cancels_it() {
    let mut devices = Devices::new(None);
    connect(&mut devices, WHEEL, "wheel", false);
    devices.begin_setup();
    sweep(&mut devices, WHEEL, 0, 0.0, -0.2);
    devices.apply(Signal::Disconnected { device: WHEEL });
    assert!(devices.prompt().is_none());
}

#[test]
fn a_saved_binding_survives_a_restart_and_a_broken_file_does_not_stop_the_game() {
    let folder = std::env::temp_dir().join(format!("apex-store-{}", std::process::id()));
    let store = Store::at(folder.clone());
    assert_eq!(store.load::<Binding>("wheel.json"), Ok(None));
    let binding = set_up(WHEEL).binding().cloned().unwrap();
    store.save("wheel.json", &binding).unwrap();
    let mut devices = Devices::new(store.load::<Binding>("wheel.json").unwrap());
    connect(&mut devices, 7, "wheel", false);
    axis(&mut devices, 7, 5, -1.0, Part::Other);
    assert_eq!(devices.controls().unwrap().throttle, 1.0);
    std::fs::write(folder.join("wheel.json"), "{\"steer\": 3").unwrap();
    assert!(store.load::<Binding>("wheel.json").is_err());
    assert_eq!(store.load::<Binding>("wheel.json"), Ok(None));
    assert!(folder.join("wheel.json.broken").exists());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn wheel_steering_is_not_reduced_at_speed() {
    let game = Game::new(Some(200.0));
    let angle = |device: Device| {
        let mut car = game.car.clone();
        car.velocity = car.forward() * 70.0;
        car.controls = Controls { steer: 0.2, device, ..Default::default() };
        car.step(&game.track);
        car.wheels[0].steer
    };
    assert!(angle(Device::Wheel) > angle(Device::Stick) * 2.0);
    assert_eq!(angle(Device::Stick), angle(Device::Keys));
}

#[test]
fn a_controller_reaches_the_car_faster_than_a_key() {
    let after = |device: Device| {
        let mut game = Game::new(Some(200.0));
        game.advance(Controls { steer: 1.0, throttle: 1.0, device, ..Default::default() }, 1.0 / 60.0);
        game.car.controls.steer
    };
    assert!(after(Device::Keys) < 0.1);
    assert!(after(Device::Stick) > after(Device::Keys) * 2.0);
    assert_eq!(after(Device::Wheel), 1.0);
}

fn lap(mut feed: impl FnMut(&Car, Controls) -> Controls) -> f32 {
    let mut game = Game::new(None);
    for _ in 0..60 * 180 {
        let wanted = autopilot(&game.car, &game.track);
        let controls = feed(&game.car, wanted);
        game.advance(controls, 1.0 / 60.0);
        if let Some(last) = game.timer.last {
            return last;
        }
    }
    panic!("no clean lap");
}

#[test]
fn a_wheel_can_drive_a_clean_lap() {
    let mut devices = set_up(WHEEL);
    let time = lap(|car, wanted| {
        let lock = 1.0 + (0.22 - 1.0) * (car.velocity.length() / 75.0).min(1.0);
        axis(&mut devices, WHEEL, 0, wanted.steer * lock * 0.4, Part::Other);
        axis(&mut devices, WHEEL, 5, 1.0 - 2.0 * wanted.throttle, Part::Other);
        axis(&mut devices, WHEEL, 6, 1.0 - 1.8 * wanted.brake, Part::Other);
        devices.controls().unwrap()
    });
    println!("wheel lap {time:.3}");
    assert!((50.0..66.0).contains(&time), "{time}");
}

#[test]
fn a_pedal_is_not_mistaken_for_a_button() {
    let mut devices = Devices::new(None);
    connect(&mut devices, WHEEL, "wheel", false);
    devices.begin_setup();
    for (code, far) in [(0, -0.2), (5, 1.0), (6, 1.0)] {
        sweep(&mut devices, WHEEL, code, 0.0, far);
        sweep(&mut devices, WHEEL, code, far, 0.0);
    }
    let asked = devices.prompt().unwrap();
    assert_eq!(asked.step, 7);
    button(&mut devices, WHEEL, 5, true, Part::Throttle);
    assert_eq!(devices.prompt().unwrap().step, 7);
}

#[test]
fn setup_keys_are_commands() {
    let mut keyboard = Keyboard::default();
    assert_eq!(keyboard.press(KeyCode::F2), Some(Command::Setup));
    assert_eq!(keyboard.press(KeyCode::Enter), Some(Command::Skip));
}

#[test]
fn a_wheel_has_a_button_for_everything_a_race_needs() {
    let mut devices = set_up(WHEEL);
    let mut pressed = |code: u32| button(&mut devices, WHEEL, code, true, Part::Other);
    let commands = [40, 41, 43, 44, 45, 46].map(&mut pressed);
    assert_eq!(commands, [Command::NextView, Command::Reset, Command::Pit, Command::Pause, Command::ShiftUp, Command::ShiftDown].map(Some));
    assert!(!devices.controls().unwrap().boost);
    button(&mut devices, WHEEL, 42, true, Part::Other);
    assert!(devices.controls().unwrap().boost);
    button(&mut devices, WHEEL, 42, false, Part::Other);
    assert!(!devices.controls().unwrap().boost);
    assert!(!devices.looks_behind() && button(&mut devices, WHEEL, 47, true, Part::Other).is_none());
    assert!(devices.looks_behind(), "held down, the driver looks back");
    button(&mut devices, WHEEL, 47, false, Part::Other);
    assert!(!devices.looks_behind());
}

#[test]
fn the_wheel_can_be_made_quicker() {
    let mut devices = set_up(WHEEL);
    axis(&mut devices, WHEEL, 0, -0.05, Part::Other);
    let usual = devices.controls().unwrap().steer;
    devices.reach = 2.0;
    assert!((devices.controls().unwrap().steer - usual * 2.0).abs() < 1e-4 && usual.abs() > 0.05);
}

#[test]
fn a_binding_saved_before_the_new_buttons_still_loads() {
    let old = set_up(WHEEL).binding().cloned().unwrap();
    let mut value = serde_json::to_value(&old).unwrap();
    for name in ["boost", "pit", "pause", "up", "down", "behind"] {
        value.as_object_mut().unwrap().remove(name);
    }
    let read: Binding = serde_json::from_value(value).unwrap();
    assert_eq!(read, Binding { boost: None, pit: None, pause: None, up: None, down: None, behind: None, ..old.clone() });
    let mut devices = Devices::new(Some(read));
    connect(&mut devices, WHEEL, "wheel", false);
    assert!(!devices.has_look_back(), "the help line must not promise a button nobody chose");
    assert!(Devices::new(Some(old)).has_look_back());
}

#[test]
fn a_separate_button_box_does_what_it_was_set_up_for() {
    for (standard, part) in [(false, Part::Other), (true, Part::Pit)] {
        let mut devices = Devices::new(None);
        connect(&mut devices, WHEEL, "wheel", false);
        connect(&mut devices, PEDALS, "box", standard);
        devices.begin_setup();
        for (code, far, rest) in [(0, -0.20, 0.0), (5, -1.0, 1.0), (6, -0.8, 1.0)] {
            sweep(&mut devices, WHEEL, code, if code == 0 { 0.02 } else { 1.0 }, far);
            sweep(&mut devices, WHEEL, code, far, rest);
        }
        for code in 40..45 {
            button(&mut devices, WHEEL, code, true, Part::Other);
        }
        for code in [7, 8, 9] {
            button(&mut devices, PEDALS, code, true, part);
        }
        assert!(devices.binding().is_some());
        assert_eq!(button(&mut devices, PEDALS, 7, true, part), Some(Command::ShiftUp));
        assert_eq!(button(&mut devices, PEDALS, 8, true, part), Some(Command::ShiftDown));
        button(&mut devices, PEDALS, 9, true, part);
        assert!(devices.looks_behind());
        assert!(devices.unknown().is_none());
        devices.apply(Signal::Disconnected { device: WHEEL });
        assert!(devices.controls().is_none(), "a box on its own can not drive the car");
    }
}

#[test]
fn a_gamepad_set_up_by_hand_still_works_in_the_menu() {
    let mut devices = pad();
    devices.begin_setup();
    for (code, far) in [(0, -1.0), (5, 1.0), (6, 1.0)] {
        sweep(&mut devices, PAD, code, 0.0, far);
        sweep(&mut devices, PAD, code, far, 0.0);
    }
    for (code, part) in [(103, Part::View), (108, Part::Reset), (100, Part::Accept), (102, Part::Pit), (109, Part::Pause), (101, Part::Back), (104, Part::ShiftDown), (110, Part::Behind)] {
        button(&mut devices, PAD, code, true, part);
        button(&mut devices, PAD, code, false, part);
    }
    assert!(devices.binding().is_some());
    assert_eq!(button(&mut devices, PAD, 100, true, Part::Accept), Some(Command::Press(Press::Accept)));
    assert!(devices.controls().unwrap().boost);
    assert_eq!(button(&mut devices, PAD, 101, true, Part::Back), Some(Command::ShiftUp));
    devices.in_menu(true);
    assert_eq!(button(&mut devices, PAD, 101, true, Part::Back), Some(Command::Press(Press::Back)));
    assert_eq!(button(&mut devices, PAD, 109, true, Part::Pause), Some(Command::Pause));
}

#[test]
fn losing_only_the_wheel_is_noticed_while_the_pedals_stay() {
    let mut devices = set_up(PEDALS);
    assert!(devices.is_whole());
    devices.apply(Signal::Disconnected { device: WHEEL });
    assert!(!devices.is_whole());
}

#[test]
fn a_pad_that_lies_untouched_leaves_the_driving_to_the_keys() {
    let devices = pad();
    let (mut keyboard, mut typing) = (Keyboard::default(), false);
    keyboard.press(KeyCode::KeyW);
    assert_eq!(choose(keyboard.controls(), devices.controls(), &mut typing).device, Device::Keys);
    keyboard.release_all();
    assert_eq!(choose(keyboard.controls(), devices.controls(), &mut typing).device, Device::Keys, "rolling between two presses");
    let stick = Controls { steer: 0.4, device: Device::Stick, ..Default::default() };
    assert_eq!(choose(keyboard.controls(), Some(stick), &mut typing).device, Device::Stick);
    assert_eq!(choose(keyboard.controls(), devices.controls(), &mut typing).device, Device::Stick, "the stick in the middle still steers");
}

#[test]
fn losing_the_pad_in_hand_is_noticed_although_another_one_is_left() {
    let mut devices = pad();
    connect(&mut devices, 7, "second", true);
    axis(&mut devices, 7, 3, 0.9, Part::Throttle);
    devices.apply(Signal::Disconnected { device: PAD });
    assert!(!devices.was_in_hand(), "the pad on the table does not matter");
    connect(&mut devices, PAD, "pad", true);
    axis(&mut devices, PAD, 0, 0.02, Part::Steer);
    devices.apply(Signal::Disconnected { device: 7 });
    assert!(devices.was_in_hand() && !devices.was_in_hand());
}

#[test]
fn a_knock_on_another_pad_does_not_hide_the_loss_of_the_one_in_hand() {
    let mut devices = pad();
    connect(&mut devices, 7, "second", true);
    axis(&mut devices, PAD, 3, 0.9, Part::Throttle);
    devices.advance(3.0);
    axis(&mut devices, 7, 0, 0.5, Part::Steer);
    axis(&mut devices, 7, 0, 0.0, Part::Steer);
    devices.apply(Signal::Disconnected { device: PAD });
    assert!(devices.was_in_hand());
    connect(&mut devices, PAD, "pad", true);
    axis(&mut devices, PAD, 3, 0.9, Part::Throttle);
    axis(&mut devices, PAD, 3, 0.0, Part::Throttle);
    devices.advance(2.0);
    axis(&mut devices, 7, 3, 0.9, Part::Throttle);
    devices.apply(Signal::Disconnected { device: PAD });
    assert!(!devices.was_in_hand(), "the first one was laid down before");
}
