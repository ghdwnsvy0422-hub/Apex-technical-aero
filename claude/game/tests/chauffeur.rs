use apex::assist::Aids;
use apex::game::Game;
use apex::race::{Kind, Phase};
use apex::setup::Setup;
use apex::sim::Controls;
use apex::track::Track;

fn driven(track: &str, setup: Setup, cars: usize, laps: u32) -> Game {
    let mut game = Game::on(Track::named(track).unwrap(), None);
    game.level = 70.0;
    game.set_setup(setup);
    game.set_aids(Aids { auto: true, ..Aids::default() });
    game.line_up(cars, 70.0, laps, 5);
    game
}

fn run(game: &mut Game, minutes: f32) {
    for _ in 0..(minutes * 60.0 * 30.0) as usize {
        game.advance(Controls::default(), 1.0 / 30.0);
        if game.race.as_ref().is_some_and(|race| race.phase() == Phase::Over) {
            break;
        }
    }
}

#[test]
fn the_car_races_by_itself_from_the_grid_to_the_flag() {
    let mut game = driven("spielberg", Setup::default(), 10, 2);
    run(&mut game, 6.0);
    let race = game.race.as_ref().unwrap();
    let own = &race.racers[race.player.unwrap()];
    assert!(own.finish.is_some());
    assert_eq!((own.rescues, own.conduct.penalty), (0, 0.0));
    let place = race.order().iter().position(|k| Some(*k) == race.player).unwrap() + 1;
    println!("place {place} best {:?}", own.best);
    assert!(place < 10);
}

#[test]
fn the_setup_decides_how_fast_it_goes() {
    let lap = |track: &str, setup: Setup| {
        let mut game = driven(track, setup, 1, 2);
        run(&mut game, 6.0);
        let race = game.race.as_ref().unwrap();
        race.racers[0].best.unwrap()
    };
    let low = Setup { aero: 0, wing: -1.0, gearbox: 2, ..Setup::default() };
    let high = Setup { aero: 2, wing: 1.0, gearbox: 0, ..Setup::default() };
    let [monza_low, monza_high, monaco_low, monaco_high] = std::thread::scope(|scope| {
        let jobs = [("monza", low), ("monza", high), ("monaco", low), ("monaco", high)].map(|(track, setup)| scope.spawn(move || lap(track, setup)));
        jobs.map(|job| job.join().unwrap())
    });
    println!("monza {monza_low} {monza_high} monaco {monaco_low} {monaco_high}");
    assert!(monza_low < monza_high - 0.3, "monza {monza_low} {monza_high}");
    assert!(monaco_high < monaco_low - 0.3, "monaco {monaco_low} {monaco_high}");
}

#[test]
fn it_can_be_taken_over_and_handed_back_on_the_way() {
    let mut game = driven("spielberg", Setup::default(), 4, 3);
    run(&mut game, 0.6);
    let away = game.car.velocity.length();
    assert!(away > 20.0, "{away}");
    game.set_aids(Aids::default());
    run(&mut game, 0.2);
    assert!(game.car.velocity.length() < away * 0.7);
    game.set_aids(Aids { auto: true, ..Aids::default() });
    run(&mut game, 0.3);
    assert!(game.car.velocity.length() > 20.0);
}

#[test]
fn it_also_drives_alone_and_through_qualifying() {
    let mut game = Game::on(Track::named("spielberg").unwrap(), None);
    game.set_aids(Aids { auto: true, ..Aids::default() });
    run(&mut game, 2.6);
    assert!(game.timer.last.is_some());
    assert!(game.fresh_best().is_none());

    let mut game = Game::on(Track::named("spielberg").unwrap(), None);
    game.set_aids(Aids { auto: true, ..Aids::default() });
    game.begin(6, 70.0, 2, 3, true);
    run(&mut game, 3.0);
    assert!(game.race.as_ref().unwrap().racers[game.race.as_ref().unwrap().player.unwrap()].finish.is_some());
    game.proceed();
    game.proceed();
    assert!(game.race.as_ref().is_some_and(|race| race.kind == Kind::Race));
    run(&mut game, 5.0);
    let outcome = game.outcome().unwrap();
    assert!(outcome.pace.is_none() && outcome.best.is_none());
}

#[test]
fn it_stops_for_tyres_in_a_long_race() {
    let mut game = driven("spielberg", Setup::default(), 6, 8);
    run(&mut game, 14.0);
    let race = game.race.as_ref().unwrap();
    let own = &race.racers[race.player.unwrap()];
    assert!(own.finish.is_some() && own.stops >= 1, "{} stops", own.stops);
    assert_eq!(own.conduct.penalty, 0.0);
}

#[test]
fn switching_it_on_in_a_race_is_too_quick_to_notice() {
    let mut game = Game::on(Track::named("spa").unwrap(), None);
    game.line_up(10, 70.0, 3, 5);
    let quickest = (0..5)
        .map(|_| {
            game.set_aids(Aids::default());
            let clock = std::time::Instant::now();
            game.set_aids(Aids { auto: true, ..Aids::default() });
            clock.elapsed().as_secs_f32()
        })
        .fold(f32::MAX, f32::min);
    assert!(game.is_driven());
    assert!(quickest < 0.05, "{quickest} s");
}
