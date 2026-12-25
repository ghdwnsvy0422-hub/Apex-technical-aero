use apex::assist::Aids;
use apex::game::Game;
use apex::race::{Kind, Phase, Racer};
use apex::sim::Controls;
use apex::track::Track;

const FRAME: f32 = 1.0 / 60.0;

fn called(circuit: &str) -> Game {
    let mut game = Game::on(Track::named(circuit).unwrap(), None);
    game.begin(6, 60.0, 3, 5, true);
    game
}

fn own(game: &Game) -> &Racer {
    let race = game.race.as_ref().unwrap();
    &race.racers[race.player.unwrap()]
}

fn wait(game: &mut Game, seconds: f32) {
    (0..(seconds / FRAME) as usize).for_each(|_| game.advance(Controls::default(), FRAME));
}

fn to_the_line(game: &mut Game) -> Vec<f32> {
    let mut told = Vec::new();
    game.proceed();
    while own(game).distance < 0.0 {
        told.extend(game.board().unwrap().handover);
        game.advance(Controls::default(), FRAME);
        assert!(told.len() < 1200);
    }
    told
}

#[test]
fn qualifying_waits_until_the_driver_is_ready() {
    let mut game = called("monza");
    let place = game.car.position;
    wait(&mut game, 5.0);
    let board = game.board().unwrap();
    assert!(board.qualifying && board.waiting.is_some_and(|left| left > 5.0) && board.handover.is_none() && board.lights == 0.0);
    assert!(game.car.position.distance(place) < 0.01, "{}", game.car.position.distance(place));
    game.proceed();
    wait(&mut game, 1.0);
    assert!(game.board().unwrap().waiting.is_none() && game.car.position.distance(place) > 15.0);
}

#[test]
fn a_driver_who_went_away_does_not_hold_the_session_up_for_ever() {
    let mut game = called("spielberg");
    wait(&mut game, 60.0);
    assert!(own(&game).distance > 0.0);
}

#[test]
fn the_car_drives_itself_to_the_line_and_counts_down() {
    for circuit in ["monza", "monaco", "spielberg", "singapore"] {
        let mut game = called(circuit);
        let told = to_the_line(&mut game);
        let seconds = told.len() as f32 * FRAME;
        assert!((5.0..12.0).contains(&seconds), "{circuit} {seconds}");
        for left in [3.0, 2.0, 1.0] {
            let at = told.iter().position(|told| *told <= left).unwrap();
            let truly = (told.len() - at) as f32 * FRAME;
            assert!((truly - left).abs() < 0.5, "{circuit}: said {left}, was {truly}");
        }
        let racer = own(&game);
        let rival = game.race.as_ref().unwrap().ladder.pace(60.0).at(0.0);
        assert!(racer.conduct.penalty == 0.0 && racer.car.velocity.length() > rival * 0.88, "{circuit} {} of {rival}", racer.car.velocity.length());
    }
}

#[test]
fn the_first_touch_after_the_line_hands_the_car_over() {
    let mut game = called("monza");
    to_the_line(&mut game);
    let before = game.car.velocity.length();
    (0..45).for_each(|_| game.advance(Controls { brake: 1.0, ..Controls::default() }, FRAME));
    assert!(game.car.velocity.length() < before - 15.0);

    let mut game = called("monza");
    to_the_line(&mut game);
    let before = game.car.velocity.length();
    wait(&mut game, 1.0);
    assert!(game.car.velocity.length() > before - 1.0);
    wait(&mut game, 5.0);
    assert!(game.car.controls.throttle == 0.0);
}

#[test]
fn gears_are_the_drivers_again_after_the_line() {
    let mut game = Game::on(Track::named("monza").unwrap(), None);
    game.set_aids(Aids { gears: false, ..Aids::default() });
    game.begin(4, 60.0, 3, 5, true);
    to_the_line(&mut game);
    assert!(game.car.gear > 5 && own(&game).car.manual);
}

#[test]
fn qualifying_can_be_left_out() {
    let mut game = called("monza");
    game.call_pit();
    let race = game.race.as_ref().unwrap();
    assert!(race.kind == Kind::Race && race.phase() == Phase::Grid && race.laps == 3 && race.waiting().is_some());
    assert!(game.car.velocity.length() < 0.1);
    game.restart();
    assert_eq!(game.race.as_ref().unwrap().kind, Kind::Qualifying);
    game.proceed();
    wait(&mut game, 1.0);
    game.call_pit();
    assert_eq!(game.race.as_ref().unwrap().kind, Kind::Qualifying);
}

#[test]
fn the_timed_lap_starts_with_everything_full() {
    let mut game = called("monza");
    to_the_line(&mut game);
    assert!(game.car.charge > 0.97 && game.car.boost > 0.45, "{} {}", game.car.charge, game.car.boost);
    let race = game.race.as_ref().unwrap();
    assert!(own(&game).car.tyres.used.iter().all(|used| *used < 0.3), "{:?}", race.racers[race.player.unwrap()].car.tyres.used);
}
