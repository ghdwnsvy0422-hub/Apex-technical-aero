use apex::assist::Aids;
use apex::game::Game;
use apex::input::{Command, Keyboard};
use apex::sim::{Car, Controls, MAX_RPM, TICK};
use apex::track::Track;
use winit::keyboard::KeyCode;

fn drive(car: &mut Car, track: &Track, throttle: f32, seconds: f32) -> usize {
    let mut highest = 0;
    for _ in 0..(seconds / TICK) as usize {
        car.controls = Controls { throttle, ..Default::default() };
        car.step(track);
        highest = highest.max(car.gear);
    }
    highest
}

fn car(track: &Track) -> Car {
    let mut car = Car::on_grid(track, track.length - 400.0, 0.0);
    car.manual = true;
    car
}

#[test]
fn a_manual_gearbox_stays_in_gear_until_told() {
    let track = Track::named("monza").unwrap();
    let mut car = car(&track);
    assert_eq!(drive(&mut car, &track, 1.0, 5.0), 0);
    let held = car.velocity.length();
    car.shift(1);
    assert_eq!(drive(&mut car, &track, 1.0, 0.5), 1);
    car.shift(1);
    drive(&mut car, &track, 1.0, 2.0);
    assert!(car.gear == 2 && car.velocity.length() > held + 5.0, "{} {held}", car.velocity.length());
}

#[test]
fn a_shift_down_that_would_break_the_engine_is_refused() {
    let track = Track::named("monza").unwrap();
    let mut car = car(&track);
    car.roll(80.0);
    let gear = car.gear;
    assert!(gear >= 6);
    (0..4).for_each(|_| {
        car.shift(-1);
        drive(&mut car, &track, 0.0, 0.12);
    });
    assert!(car.gear + 4 > gear && car.rpm < MAX_RPM * 1.03, "{gear} {} {}", car.gear, car.rpm);
}

#[test]
fn a_stopped_car_goes_back_to_first() {
    let track = Track::named("monza").unwrap();
    let mut car = car(&track);
    (0..3).for_each(|_| {
        car.shift(1);
        drive(&mut car, &track, 0.0, 0.5);
    });
    assert_eq!(car.gear, 0);
}

#[test]
fn keys_change_gear_only_when_the_gearbox_is_manual() {
    assert_eq!(Keyboard::default().press(KeyCode::KeyE), Some(Command::ShiftUp));
    assert_eq!(Keyboard::default().press(KeyCode::KeyQ), Some(Command::ShiftDown));
    let mut game = Game::on(Track::named("monza").unwrap(), None);
    game.set_aids(Aids { gears: false, ..Aids::default() });
    game.line_up(2, 60.0, 3, 1);
    let go = Controls { throttle: 1.0, ..Default::default() };
    (0..11 * 60).for_each(|_| game.advance(go, 1.0 / 60.0));
    assert_eq!(game.car.gear, 0);
    game.shift(1);
    (0..30).for_each(|_| game.advance(go, 1.0 / 60.0));
    assert_eq!(game.car.gear, 1);
    game.set_aids(Aids::default());
    (0..120).for_each(|_| game.advance(go, 1.0 / 60.0));
    assert!(game.car.gear > 1);
}
