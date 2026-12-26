use apex::assist::Aids;
use apex::game::Game;
use apex::race::{Kind, Phase};
use apex::setup::{proven, Setup};
use apex::sim::Controls;
use apex::track::Track;
use apex::tyres::Compound;

fn driven(track: &str, setup: Setup, cars: usize, laps: u32) -> Game {
    seeded(track, setup, cars, laps, 5)
}

fn seeded(track: &str, setup: Setup, cars: usize, laps: u32, seed: u32) -> Game {
    let mut game = Game::on(Track::named(track).unwrap(), None);
    game.level = 70.0;
    game.set_setup(setup);
    game.set_aids(Aids { auto: true, ..Aids::default() });
    game.begin(cars, 70.0, laps, seed, false);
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
    let setups = [Setup::default(), proven("monza").unwrap()];
    let [usual, fitting] = std::thread::scope(|scope| {
        let runs = setups.map(|setup| {
            scope.spawn(move || {
                let places = (1..=8).map(|seed| {
                    let mut game = seeded("monza", setup, 10, 4, seed);
                    run(&mut game, 10.0);
                    let race = game.race.as_ref().unwrap();
                    let own = &race.racers[race.player.unwrap()];
                    assert!(own.finish.is_some());
                    assert_eq!((own.rescues, own.conduct.penalty), (0, 0.0), "{seed}");
                    race.order().iter().position(|k| Some(*k) == race.player).unwrap() + 1
                });
                places.collect::<Vec<_>>()
            })
        });
        runs.map(|run| run.join().unwrap())
    });
    println!("usual {usual:?} fitting {fitting:?}");
    assert!(fitting.iter().sum::<usize>() < 6 * 8 && fitting.iter().sum::<usize>() + 8 < usual.iter().sum::<usize>(), "{usual:?} {fitting:?}");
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

#[test]
fn a_lap_it_drove_is_never_the_players_even_when_handed_back_before_the_line() {
    let mut game = Game::on(Track::named("spielberg").unwrap(), None);
    game.level = 70.0;
    game.set_aids(Aids { auto: true, ..Aids::default() });
    let step = |game: &mut Game| game.advance(Controls::default(), 1.0 / 60.0);
    while game.timer.lap < 2 {
        step(&mut game);
    }
    while game.track.locate(game.car.position.x, game.car.position.z, None).s < game.track.length * 0.97 {
        step(&mut game);
    }
    game.set_aids(Aids { auto: false, ..Aids::default() });
    assert_eq!(game.fresh_best(), None);
    let lap = game.timer.lap;
    for _ in 0..60 * 20 {
        step(&mut game);
        assert_eq!(game.fresh_best(), None);
        assert!(game.fresh_reference().is_none());
    }
    assert!(game.timer.lap > lap, "it rolled over the line");
}

#[test]
fn it_plans_again_when_the_tyre_is_changed_on_the_grid() {
    for turns in 1..4 {
        let mut game = driven("spielberg", Setup::default(), 6, 5);
        game.proceed();
        assert_eq!(game.race.as_ref().unwrap().phase(), Phase::Grid);
        for _ in 0..turns {
            game.call_pit();
        }
        let race = game.race.as_ref().unwrap();
        let own = &race.racers[race.player.unwrap()];
        assert!(own.plan.iter().any(|(_, next)| *next != own.car.tyres.compound), "{:?} then {:?}", own.car.tyres.compound, own.plan);
    }
}

fn until(game: &mut Game, seconds: f32, done: impl Fn(&apex::race::Racer) -> bool) -> bool {
    for _ in 0..(seconds * 120.0) as usize {
        game.advance(Controls::default(), 1.0 / 120.0);
        let race = game.race.as_ref().unwrap();
        if done(&race.racers[race.player.unwrap()]) {
            return true;
        }
    }
    false
}

fn off_and_on(game: &mut Game) {
    game.set_aids(Aids::default());
    game.set_aids(Aids { auto: true, ..Aids::default() });
}

#[test]
fn switching_it_on_at_the_box_leaves_the_pits_without_a_scratch() {
    for track in ["spielberg", "melbourne", "monza"] {
        let mut game = driven(track, Setup::default(), 2, 6);
        assert!(until(&mut game, 60.0, |own| own.distance > 300.0));
        game.race.as_mut().unwrap().call(Some(Compound::Medium));
        assert!(until(&mut game, 200.0, |own| own.service.is_some_and(|left| left < 0.6)), "{track}");
        off_and_on(&mut game);
        assert!(until(&mut game, 60.0, |own| own.stops == 1 && own.service.is_none() && !own.served), "{track}");
        until(&mut game, 6.0, |_| false);
        let damage = game.car.damage;
        assert!(damage.wing == 0 && damage.suspension == 0, "{track} {damage:?}");
    }
}

#[test]
fn switched_on_after_a_stop_for_the_same_tyre_it_still_keeps_the_rule() {
    for (track, laps) in [("spielberg", 6), ("melbourne", 5)] {
        let mut game = driven(track, Setup::default(), 2, laps);
        let first = game.car.tyres.compound;
        assert!(until(&mut game, 60.0, |own| own.distance > 300.0));
        game.race.as_mut().unwrap().call(Some(first));
        assert!(until(&mut game, 240.0, |own| own.stops == 1 && own.service.is_none() && !own.served), "{track}");
        off_and_on(&mut game);
        run(&mut game, 12.0);
        let race = game.race.as_ref().unwrap();
        let own = &race.racers[race.player.unwrap()];
        assert!(own.finish.is_some() && own.used.iter().any(|used| *used != first), "{track} {:?}", own.used);
        assert_eq!(own.conduct.penalty, 0.0, "{track}");
    }
}

#[test]
fn a_setup_changed_on_the_way_is_driven_like_one_chosen_from_the_start() {
    let slow = Setup { aero: 2, wing: 1.0, gearbox: 0, ..Setup::default() };
    let fast = proven("monza").unwrap();
    let lap = |first: Setup, then: Setup| {
        let mut game = Game::on(Track::named("monza").unwrap(), None);
        game.level = 70.0;
        game.set_setup(first);
        game.set_aids(Aids { auto: true, ..Aids::default() });
        for _ in 0..200 {
            game.advance(Controls::default(), 0.02);
        }
        game.set_setup(then);
        while game.timer.lap < 3 && game.time < 400.0 {
            game.advance(Controls::default(), 0.02);
        }
        game.timer.last.unwrap()
    };
    for (first, then) in [(slow, fast), (fast, slow)] {
        let (whole, changed) = (lap(then, then), lap(first, then));
        assert!((whole - changed).abs() < 0.3, "{whole} {changed}");
    }
}

#[test]
fn a_car_that_wears_its_tyres_faster_is_planned_to_change_them_earlier() {
    let track = Track::named("spielberg").unwrap();
    let (law, stop, _) = apex::race::Race::rules(&track, 60.0, 12);
    let first = |wear: f32| apex::race::scheme(&law, 12, stop, wear, Compound::Soft)[0].0;
    assert!(first(1.3) < first(0.8), "{} {}", first(1.3), first(0.8));
    let planned = |setup: apex::setup::Setup| {
        let mut game = Game::on(Track::named("spielberg").unwrap(), None);
        game.tyre = 0;
        game.set_setup(setup);
        game.set_aids(Aids { auto: true, ..Aids::default() });
        game.begin(6, 60.0, 12, 3, false);
        game.proceed();
        game.advance(Controls::default(), 1.0 / 60.0);
        let race = game.race.as_ref().unwrap();
        race.racers[race.player.unwrap()].plan.clone()
    };
    let setup = apex::setup::Setup { suspension: 0, pressure: -1.0, ..Default::default() };
    let hungry = planned(setup);
    assert_eq!(hungry, apex::race::scheme(&law, 12, stop, setup.tune().wear, Compound::Soft));
}

#[test]
fn a_slow_lap_home_after_the_flag_is_not_timed() {
    let mut game = Game::on(Track::named("spielberg").unwrap(), None);
    game.begin(2, 60.0, 1, 3, false);
    game.proceed();
    let player = game.race.as_ref().unwrap().player.unwrap();
    for _ in 0..240 {
        game.advance(Controls::default(), 1.0 / 60.0);
    }
    game.race.as_mut().unwrap().racers[player].finish = Some(60.0);
    let (lap, current) = (game.timer.lap, game.timer.current);
    for _ in 0..120 {
        game.advance(Controls { throttle: 1.0, ..Controls::default() }, 1.0 / 60.0);
    }
    assert_eq!((game.timer.lap, game.timer.current), (lap, current));
}
