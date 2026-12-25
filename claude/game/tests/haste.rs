use apex::assist::Aids;
use apex::game::Game;
use apex::haste::{Haste, PACES};
use apex::race::Phase;
use apex::radio::Radio;
use apex::setup::Setup;
use apex::sim::Controls;
use apex::track::Track;
use std::time::{Duration, Instant};

const FRAME: f32 = 1.0 / 60.0;
const UNHURRIED: Duration = Duration::from_secs(5);

fn driven(laps: u32, auto: bool) -> Game {
    let mut game = Game::on(Track::named("spielberg").unwrap(), None);
    game.level = 70.0;
    game.set_setup(Setup::default());
    game.set_aids(Aids { auto, ..Aids::default() });
    game.begin(8, 70.0, laps, 5, false);
    game.proceed();
    game
}

fn until_green(game: &mut Game, haste: &mut Haste, radio: &mut Radio) {
    for _ in 0..60 * 60 {
        haste.run(game, radio, Controls::default(), FRAME, UNHURRIED);
        if game.race.as_ref().unwrap().phase() == Phase::Green {
            return;
        }
    }
    panic!("never green");
}

fn clock(game: &Game) -> f32 {
    game.race.as_ref().unwrap().clock
}

#[test]
fn a_race_that_drives_itself_can_be_watched_faster() {
    let (mut game, mut haste, mut radio) = (driven(4, true), Haste::default(), Radio::default());
    haste.turn(1);
    until_green(&mut game, &mut haste, &mut radio);
    for (k, pace) in PACES.into_iter().enumerate().skip(1) {
        assert_eq!(haste.shown(&game).unwrap().pace, pace);
        let before = clock(&game);
        for _ in 0..60 {
            haste.run(&mut game, &mut radio, Controls::default(), FRAME, UNHURRIED);
        }
        let passed = clock(&game) - before;
        println!("{k} {pace} {passed}");
        assert!((passed - pace as f32).abs() < 0.05, "{pace} {passed}");
        haste.turn(1);
    }
    assert_eq!(haste.shown(&game).unwrap().pace, *PACES.last().unwrap());
    PACES.iter().for_each(|_| haste.turn(-1));
    assert_eq!(haste.shown(&game).unwrap().pace, 1);
}

#[test]
fn a_driver_at_the_wheel_gets_no_faster_clock() {
    let (mut game, mut haste, mut radio) = (driven(4, false), Haste::default(), Radio::default());
    haste.turn(3);
    haste.seek(&game);
    until_green(&mut game, &mut haste, &mut radio);
    assert!(haste.shown(&game).is_none());
    let before = clock(&game);
    for _ in 0..60 {
        haste.run(&mut game, &mut radio, Controls { brake: 1.0, ..Default::default() }, FRAME, UNHURRIED);
    }
    assert!((clock(&game) - before - 1.0).abs() < 0.05);
}

#[test]
fn skipping_stops_where_something_happens_and_changes_nothing() {
    let finish = |hurried: bool| {
        let (mut game, mut haste, mut radio) = (driven(6, true), Haste::default(), Radio::default());
        until_green(&mut game, &mut haste, &mut radio);
        let (mut stops, mut last) = (Vec::new(), clock(&game));
        for _ in 0..60 * 60 * 20 {
            if game.race.as_ref().unwrap().is_done() {
                break;
            }
            if hurried && !haste.is_seeking() {
                stops.push(clock(&game) - last);
                last = clock(&game);
                haste.seek(&game);
            }
            haste.run(&mut game, &mut radio, Controls::default(), FRAME, UNHURRIED);
        }
        let race = game.race.as_ref().unwrap();
        (race.racers.iter().map(|racer| racer.finish).collect::<Vec<_>>(), race.order(), stops, race.racers[race.player.unwrap()].finish)
    };
    let (watched, hurried) = (finish(false), finish(true));
    println!("{:?}", hurried.2);
    assert!(watched.3.is_some());
    assert_eq!((watched.3, &watched.1), (hurried.3, &hurried.1));
    assert!(hurried.2.len() > 4 && hurried.2.len() < 40, "{}", hurried.2.len());
}

#[test]
fn a_slow_computer_keeps_drawing_while_it_skips() {
    let (mut game, mut haste, mut radio) = (driven(6, true), Haste::default(), Radio::default());
    until_green(&mut game, &mut haste, &mut radio);
    haste.seek(&game);
    let started = Instant::now();
    let before = clock(&game);
    haste.run(&mut game, &mut radio, Controls::default(), FRAME, Duration::ZERO);
    println!("{:?}", started.elapsed());
    assert!((clock(&game) - before - FRAME).abs() < 0.01);
}
