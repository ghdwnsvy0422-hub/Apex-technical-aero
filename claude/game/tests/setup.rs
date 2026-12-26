use apex::rival::{Ladder, Rival};
use apex::setup::{advise, best, proven, Kit, Setup, Tune, PARTS};
use apex::sim::{cornering, pull, Car, TICK};
use apex::track::Track;
use std::sync::Arc;

fn every() -> Vec<Setup> {
    (0..81).map(|k| Setup { aero: k % 3, gearbox: k / 3 % 3, suspension: k / 9 % 3, energy: k / 27, ..Setup::default() }).collect()
}

fn per_seventy(loss: f32, lap: f32) -> f32 {
    loss * 70.0 / lap
}

#[test]
fn the_default_setup_leaves_the_car_as_it_was() {
    assert_eq!(Setup::default().tune(), Tune::default());
}

#[test]
fn every_part_trades_one_strength_for_another() {
    let plain = Setup::default().stats();
    for part in 0..PARTS {
        for choice in [0, 2] {
            let mut setup = Setup::default();
            setup.set(part, choice);
            let stats = setup.stats();
            let better = stats.iter().zip(plain).filter(|(a, b)| **a > b + 0.01).count();
            let worse = stats.iter().zip(plain).filter(|(a, b)| **a < b - 0.01).count();
            println!("{part} {choice} {stats:?}");
            assert!(better >= 1 && worse >= 1, "{part} {choice} {stats:?}");
        }
    }
    assert!(every().iter().flat_map(|setup| setup.stats()).all(|stat| (0.0..=1.0).contains(&stat)));
}

#[test]
fn the_wing_trades_corners_for_straights() {
    let low = Setup { aero: 0, ..Setup::default() }.tune();
    let high = Setup { aero: 2, ..Setup::default() }.tune();
    assert!(cornering(60.0, &high) > cornering(60.0, &low) * 1.04);
    assert!(pull(85.0, &low) > pull(85.0, &high) + 0.2);
}

#[test]
fn no_setup_is_the_fastest_everywhere() {
    let results: Vec<(Vec<f32>, f32)> = std::thread::scope(|scope| {
        let jobs: Vec<_> = ["monza", "monaco", "budapest", "spa"]
            .into_iter()
            .map(|name| {
                scope.spawn(move || {
                    let track = Track::named(name).unwrap();
                    let course = apex::rival::Course::new(&track);
                    let laps: Vec<f32> = every().iter().take(27).map(|setup| course.lap(&setup.tune())).collect();
                    let (found, lap) = best(&course);
                    let fastest = laps.iter().copied().fold(f32::MAX, f32::min);
                    let slowest = laps.iter().copied().fold(0.0, f32::max);
                    println!("{name} best {found:?} {lap} of {fastest}..{slowest} default {}", course.lap(&Tune::default()));
                    let spread = per_seventy(slowest - fastest, fastest);
                    assert!((0.6..2.2).contains(&spread), "{name} {spread}");
                    assert!(lap <= fastest);
                    (laps, fastest)
                })
            })
            .collect();
        jobs.into_iter().map(|job| job.join().unwrap()).collect()
    });
    for k in 0..27 {
        assert!(results.iter().any(|(laps, fastest)| laps[k] > fastest + 0.05), "{:?}", every()[k]);
    }
}

#[test]
fn the_engineer_is_close_to_the_best_setup() {
    for (name, _) in apex::course::BUNDLED {
        let track = Track::named(name).unwrap();
        let course = apex::rival::Course::new(&track);
        let advice = advise(&course, &Kit::default());
        let (_, fastest) = best(&course);
        let loss = per_seventy(course.lap(&advice.setup.tune()) - fastest, fastest);
        println!("{name} {advice:?} {loss}");
        assert!(loss < 0.3);
        assert!((100.0..360.0).contains(&advice.mean));
        assert!(advice.pick < 3);
    }
}

#[test]
fn the_plan_and_the_road_agree_about_the_wing() {
    let laps: Vec<[f32; 2]> = std::thread::scope(|scope| {
        let jobs: Vec<_> = [("monza", 0), ("monza", 2), ("budapest", 0), ("budapest", 2)]
            .into_iter()
            .map(|(name, aero)| {
                scope.spawn(move || {
                    let track = Track::named(name).unwrap();
                    let tune = Setup { aero, ..Setup::default() }.tune();
                    let ladder = Arc::new(Ladder::tuned(&track, &tune));
                    let mut rival = Rival::new(Arc::new(ladder.pace(96.0)), 0);
                    let start = track.length - 12.0;
                    let mut car = Car::on_grid(&track, start, 0.0);
                    car.tune = tune;
                    let mut timer = apex::driver::LapTimer::new(start);
                    while timer.lap < 3 {
                        car.controls = rival.alone(&car, &track);
                        car.step(&track);
                        timer.advance(track.locate(car.position.x, car.position.z, Some(car.track_index())).s, track.length, TICK);
                        assert!(car.impact < 0.5, "{name} {aero}");
                    }
                    [timer.last.unwrap(), ladder.lap(1.0)]
                })
            })
            .collect();
        jobs.into_iter().map(|job| job.join().unwrap()).collect()
    });
    println!("{laps:?}");
    assert!(laps[0][0] < laps[1][0] && laps[3][0] < laps[2][0]);
}

#[test]
fn an_agile_suspension_dislikes_kerbs_and_a_stable_one_saves_tyres() {
    let agile = Setup { suspension: 0, ..Setup::default() }.tune();
    let stable = Setup { suspension: 2, ..Setup::default() }.tune();
    assert!(agile.kerbs < 1.0 && stable.kerbs > 1.0 && stable.wear < 1.0 && agile.wear > 1.0);
    assert!(cornering(20.0, &agile) > cornering(20.0, &stable));
    assert!(cornering(80.0, &agile) < cornering(80.0, &stable));
}

#[test]
fn rivals_bring_the_right_setup_and_the_player_brings_their_own() {
    let track = Track::named("monza").unwrap();
    let mut game = apex::game::Game::on(Track::named("monza").unwrap(), None);
    let own = Setup { aero: 2, gearbox: 0, ..Setup::default() };
    game.set_setup(own);
    assert_eq!(game.car.tune, own.tune());
    game.line_up(4, 80.0, 3, 1);
    let right = proven(&track.id).unwrap();
    let check = |game: &apex::game::Game| {
        let race = game.race.as_ref().unwrap();
        for (k, racer) in race.racers.iter().enumerate() {
            let wanted = if Some(k) == race.player { own } else { race.style(k).on(right) }.tune();
            let tune = racer.car.tune;
            assert_eq!((tune.downforce, tune.gearing, tune.springs), (wanted.downforce, wanted.gearing, wanted.springs));
        }
        assert_eq!(game.car.tune, own.tune());
    };
    check(&game);
    game.restart();
    check(&game);
    game.reset();
    check(&game);
}

#[test]
fn every_choice_is_right_somewhere_and_none_is_right_on_most_circuits() {
    let right: Vec<Setup> = apex::course::BUNDLED.iter().map(|(id, _)| proven(id).unwrap()).collect();
    let count = |fits: &dyn Fn(&Setup) -> bool| right.iter().filter(|setup| fits(setup)).count();
    for part in 0..PARTS {
        let wins = [0, 1, 2].map(|choice| count(&|setup| setup.get(part) == choice));
        println!("{part} {wins:?}");
        assert!(wins.iter().all(|wins| (3..=13).contains(wins)), "{part} {wins:?}");
    }
    for (name, trim) in [("wing", (|setup| setup.wing) as fn(&Setup) -> f32), ("ratio", |setup| setup.ratio)] {
        let inside = count(&|setup| trim(setup).abs() < 0.9);
        assert!(inside >= 10, "{name} {inside}");
    }
    let kinds: std::collections::BTreeSet<[usize; PARTS]> = right.iter().map(|setup| [0, 1, 2, 3].map(|part| setup.get(part))).collect();
    assert!(kinds.len() >= 15, "{}", kinds.len());
}

#[test]
fn the_brake_balance_wants_the_front_on_some_circuits_and_the_rear_on_others() {
    let right: Vec<f32> = apex::course::BUNDLED.iter().map(|(id, _)| proven(id).unwrap().balance).collect();
    let (front, rear) = (right.iter().filter(|own| **own > 0.0).count(), right.iter().filter(|own| **own < 0.0).count());
    assert!(front >= 5 && rear >= 5, "{front} {rear}");
}
