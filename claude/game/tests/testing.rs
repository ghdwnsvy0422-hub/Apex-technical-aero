use apex::course::BUNDLED;
use apex::rival::Course;
use apex::setup::{best, changes, proven, proven_at, Setup, GENTLE, HARD};
use apex::testing::{Bench, Day, Ground};
use apex::track::Track;
use std::sync::Mutex;

#[test]
#[ignore]
fn prove() {
    let names: Vec<&str> = std::env::var("T").ok().map(|names| BUNDLED.iter().map(|(id, _)| *id).filter(|id| names.split(',').any(|name| name == *id)).collect()).unwrap_or_else(|| BUNDLED.iter().map(|(id, _)| *id).collect());
    let level = std::env::var("L").map_or(HARD, |level| level.parse().unwrap());
    let jobs = Mutex::new(names);
    std::thread::scope(|scope| for _ in 0..3 { scope.spawn(|| loop {
        let Some(name) = jobs.lock().unwrap().pop() else { return };
        let track = Track::named(name).unwrap();
        let first = proven_at(name, level).unwrap_or_else(|| best(&Course::new(&track)).0);
        let ground = Ground::new(track);
        let lap = |setup: &Setup| ground.test(setup, &Day::dry(level, 5)).map_or(f32::MAX, |told| told.race());
        let climb = |start: Setup| {
            let (mut own, mut now) = (start, lap(&start));
            for _ in 0..12 {
                let next = changes(&own).into_iter().map(|change| change.on(own)).map(|setup| (setup, lap(&setup))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
                if next.1 > now - 0.015 { break; }
                (own, now) = next;
            }
            (own, now)
        };
        let starts = [first, Setup { aero: 0, wing: 0.0, ..first }, Setup { aero: 1, wing: 0.0, ..first }, Setup { aero: 2, wing: 0.0, ..first }];
        let (from, told) = (lap(&first), starts.map(climb).into_iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap());
        let (setup, found) = told;
        println!("PROVED {name} {} was {from:.2} now {found:.2}", serde_json::to_string(&setup).unwrap());
    }); });
}

#[test]
fn a_test_drive_gives_the_same_answer_twice() {
    let ground = Ground::new(Track::aurora());
    let told = ground.drive(&Setup::default(), 60.0, 0.0).unwrap();
    assert_eq!(ground.drive(&Setup::default(), 60.0, 0.0), Some(told));
    assert!((told.bends + told.straights - told.lap).abs() < 0.02 && told.top > 60.0, "{told:?}");
    assert!(ground.drive(&Setup::default(), 90.0, 0.0).unwrap().lap < told.lap);
}

#[test]
fn no_single_change_beats_a_proven_setup() {
    for (id, _) in BUNDLED {
        assert!([GENTLE, HARD].iter().all(|level| proven_at(id, *level).is_some_and(|setup| setup.sane() == setup)), "{id}");
    }
    for (name, level) in [("budapest", HARD), ("monza", HARD), ("monza", GENTLE), ("las_vegas", GENTLE)] {
        let (ground, right) = (Ground::new(Track::named(name).unwrap()), proven_at(name, level).unwrap());
        let lap = |setup: &Setup| ground.test(setup, &Day::dry(level, 5)).unwrap().race();
        let told = lap(&right);
        for change in changes(&right) {
            let other = lap(&change.on(right));
            assert!(other > told - 0.03, "{name} {level} {change:?} {:.3}", other - told);
        }
    }
}

#[test]
fn a_softer_car_saves_its_tyres_and_that_counts_over_the_race() {
    let ground = Ground::new(Track::named("bahrain").unwrap());
    let told = |suspension: usize, laps: u32| ground.test(&Setup { suspension, ..Setup::default() }, &Day::dry(60.0, laps)).unwrap();
    for laps in [5, 57] {
        let (stiff, soft) = (told(0, laps), told(2, laps));
        println!("{laps} {stiff:?} {soft:?}");
        assert!(soft.used < stiff.used * 0.92 && soft.tyres < stiff.tyres - 0.05, "{laps}");
        assert!((stiff.race() - stiff.lap - stiff.tyres).abs() < 1e-4);
    }
}

#[test]
fn the_energy_part_has_a_different_answer_on_different_circuits() {
    let won = std::thread::scope(|scope| {
        let runs = ["monza", "monaco"].map(|name| scope.spawn(move || {
            let ground = Ground::new(Track::named(name).unwrap());
            let lap = |energy: usize| ground.test(&Setup { energy, ..proven(name).unwrap() }, &Day::dry(60.0, 5)).unwrap().race();
            lap(2) - lap(0)
        }));
        runs.map(|run| run.join().unwrap())
    });
    println!("{won:?}");
    assert!(won[0] > 0.02 && won[1] < -0.02, "{won:?}");
}

#[test]
fn rain_makes_the_lap_slower_and_grip_worth_more() {
    let more: Vec<f32> = ["silverstone", "suzuka", "spa"].iter().map(|name| {
        let ground = Ground::new(Track::named(name).unwrap());
        let lap = |aero: usize, water: f32| ground.test(&Setup { aero, ..Setup::default() }, &Day { water, ..Day::dry(60.0, 5) }).unwrap().race();
        let (dry, wet) = ([lap(0, 0.0), lap(2, 0.0)], [lap(0, 0.6), lap(2, 0.6)]);
        println!("{name} {dry:?} {wet:?}");
        assert!(wet[0] > dry[0] + 5.0);
        (wet[0] - wet[1]) - (dry[0] - dry[1])
    }).collect();
    assert!(more.iter().all(|more| *more > 0.0) && more.iter().sum::<f32>() / 3.0 > 0.5, "{more:?}");
}

#[test]
fn a_whole_race_is_slower_per_lap_than_one_lap_on_fresh_tyres() {
    for name in ["monza", "aurora_speedway"] {
        let ground = Ground::new(Track::named(name).unwrap());
        for laps in [3, 5, 20] {
            let told = ground.test(&Setup::default(), &Day::dry(60.0, laps)).unwrap();
            println!("{name} {laps} lap {:.2} race {:.2}", told.lap, told.race());
            assert!((0.02..4.0).contains(&(told.race() - told.lap)), "{name} {laps} {told:?}");
        }
    }
}

#[test]
fn the_grid_is_set_by_the_same_test_drive_the_engineer_tells_of() {
    use apex::game::Game;
    use apex::race::SPREAD;
    std::thread::scope(|scope| {
        for (id, level) in [("monza", 20.0), ("monza", 95.0), ("monaco", 20.0), ("monaco", 95.0)] {
            scope.spawn(move || {
                let setup = Setup { aero: if id == "monza" { 2 } else { 0 }, wing: if id == "monza" { 1.0 } else { -1.0 }, ..proven_at(id, level).unwrap() };
                let bench = Bench::default();
                let day = Day::dry(level, 5);
                bench.want(id, &[setup, proven_at(id, level).unwrap()], &day);
                while !bench.is_idle() {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                let told = bench.told(id, &setup, &day).unwrap().lap - bench.told(id, &proven_at(id, level).unwrap(), &day).unwrap().lap;
                let mut game = Game::on(Track::named(id).unwrap(), None);
                game.set_setup(setup);
                let since = std::time::Instant::now();
                game.begin(20, level, 5, 3, false);
                let race = game.race.as_ref().unwrap();
                let own = race.ladder.pace(level - SPREAD * 9.5).lap + told;
                let quicker = race.racers.iter().filter_map(|racer| racer.rival.as_ref()).filter(|rival| race.ladder.pace(rival.pace.difficulty).lap < own).count();
                let place = race.order().iter().position(|k| Some(*k) == race.player).unwrap();
                println!("{id} at {level}: told {told:.2}, place {place}, {:.2?}", since.elapsed());
                assert_eq!(place, quicker);
            });
        }
    });
}

#[test]
fn a_loss_worked_out_once_is_remembered() {
    let odd = Setup { aero: 2, gearbox: 0, ..Setup::default() };
    let first = apex::testing::lost("spielberg", &odd, 71.0);
    let clock = std::time::Instant::now();
    assert_eq!(apex::testing::lost("spielberg", &odd, 71.0), first);
    assert!(clock.elapsed().as_secs_f32() < 0.01, "{:?}", clock.elapsed());
    assert!(apex::testing::lost("spielberg", &odd, 40.0) != first);
}
