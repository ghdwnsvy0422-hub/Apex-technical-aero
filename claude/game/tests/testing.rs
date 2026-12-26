use apex::course::BUNDLED;
use apex::rival::Course;
use apex::setup::{best, changes, proven, proven_at, Change, Setup, Tune, GENTLE, HARD, PARTS, TRIMS};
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
            let ways = [Change::Wing as fn(f32) -> Change, Change::Height, Change::Ratio, Change::Balance, Change::Pressure];
            for _ in 0..3 {
                let before = now;
                let parts = (0..PARTS).map(|part| (0..3).map(|choice| Change::Part(part, choice)).collect::<Vec<_>>());
                for turn in parts.chain(ways.map(|way| TRIMS.map(way).to_vec())) {
                    for tried in turn.into_iter().map(|change| change.on(own)).filter(|tried| *tried != own).collect::<Vec<_>>() {
                        let found = lap(&tried);
                        if found < now - 0.005 {
                            (own, now) = (tried, found);
                        }
                    }
                }
                if now > before - 0.015 { break; }
            }
            for _ in 0..12 {
                let next = changes(&own).into_iter().map(|change| change.on(own)).map(|setup| (setup, lap(&setup))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
                if next.1 > now - 0.015 { break; }
                (own, now) = next;
            }
            (own, now)
        };
        let starts = [first, Setup { aero: (first.aero + 1) % 3, wing: 0.0, ..first }, Setup { aero: (first.aero + 2) % 3, wing: 0.0, ..first }];
        let (from, told) = (lap(&first), starts.into_iter().take(std::env::var("ONE").map_or(3, |_| 1)).map(climb).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap());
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
                let day = Day::dry(apex::setup::tested(level, false), 5);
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

#[test]
fn corners_are_told_apart_by_how_fast_they_are_taken() {
    let shares = |name: &str| {
        let told = Course::new(&Track::named(name).unwrap()).forecast(&Setup::default().tune(), HARD);
        assert!((told.corners.iter().sum::<f32>() - told.bends).abs() < 0.01, "{name} {told:?}");
        told.corners.map(|time| time / told.bends)
    };
    let (silverstone, monaco, suzuka) = (shares("silverstone"), shares("monaco"), shares("suzuka"));
    println!("{silverstone:?} {monaco:?} {suzuka:?} {:?}", shares("monza"));
    assert!(monaco[0] > 0.6 && monaco[2] < silverstone[2] * 0.5, "{monaco:?}");
    assert!(silverstone[2] > 0.25 && silverstone[0] < 0.5, "{silverstone:?}");
    assert!(suzuka[2] > 0.15, "{suzuka:?}");
}

#[test]
fn a_low_car_wins_slow_corners_on_a_smooth_road_and_loses_fast_ones() {
    let course = |name: &str| Course::new(&Track::named(name).unwrap());
    let (smooth, silverstone) = (course("yas_marina"), course("silverstone"));
    let own = |aero, suspension, height| Setup { aero, suspension, height, ..Setup::default() }.tune();
    for (aero, suspension) in [(1, 1), (2, 0)] {
        let slow = |height| smooth.forecast(&own(aero, suspension, height), HARD).corners[0];
        println!("{aero} {suspension} {} {}", slow(-1.0), slow(0.0));
        assert!(slow(-1.0) < slow(0.0) - 0.03, "{aero} {suspension}");
    }
    assert!(silverstone.lap(&own(2, 2, -1.0)) > silverstone.lap(&own(2, 2, 0.0)) + 0.2, "a soft car with big wings sits on its floor");
    let usual = Tune { downforce: 1.0, ..Tune::default() };
    for speed in [10.0, 40.0, 70.0, 95.0] {
        assert_eq!(Setup::default().tune().press(speed), usual.press(speed), "the usual car is unchanged");
    }
}

#[test]
fn tyre_pressure_trades_a_lap_for_a_stint() {
    let ground = Ground::new(Track::named("bahrain").unwrap());
    let [soft, hard] = [-1.0, 1.0].map(|pressure| ground.test(&Setup { pressure, ..Setup::default() }, &Day::dry(HARD, 5)).unwrap());
    assert!(soft.lap < hard.lap - 0.1 && soft.tyres > hard.tyres + 0.1, "{soft:?} {hard:?}");
    assert!((soft.race() - hard.race()).abs() < 0.2, "{} {}", soft.race(), hard.race());
}

#[test]
fn pressure_warms_or_cools_the_tyres_and_the_circuit_decides_which_is_right() {
    let laps: Vec<[f32; 3]> = ["shanghai", "monza"]
        .into_iter()
        .map(|name| {
            let ground = Ground::new(Track::named(name).unwrap());
            let right = proven_at(name, HARD).unwrap();
            let told = [-1.0, 0.0, 1.0].map(|pressure| ground.test(&Setup { pressure, ..right }, &Day::dry(60.0, 5)).unwrap());
            println!("{name} {:?} {:?}", told.map(|told| told.heat), told.map(|told| told.race()));
            assert!(told[0].heat > told[1].heat + 6.0 && told[1].heat > told[2].heat + 6.0);
            told.map(|told| told.race())
        })
        .collect();
    assert!(laps[0][0] > laps[0][2] + 0.3, "a hot circuit wants the tyres cooler");
    assert!(laps[1][0] < laps[1][2], "a cool circuit wants the tyres warmer");
}

#[test]
fn a_low_car_pays_on_a_rough_road_and_in_the_rain() {
    let gain = |name: &str, water: f32| {
        let ground = Ground::new(Track::named(name).unwrap());
        let lap = |height: f32| ground.test(&Setup { height, ..Setup::default() }, &Day { water, ..Day::dry(60.0, 5) }).unwrap().race();
        lap(0.0) - lap(-1.0)
    };
    let [rough, smooth, wet] = [gain("austin", 0.0), gain("yas_marina", 0.0), gain("yas_marina", 0.6)];
    println!("{rough} {smooth} {wet}");
    assert!(smooth > rough + 0.15 && smooth > wet + 0.10 && rough < -0.05, "{rough} {smooth} {wet}");
}

#[test]
fn a_new_setup_is_told_against_the_one_before_corner_by_corner() {
    let bench = Bench::default();
    let day = Day::dry(60.0, 5);
    let before = Setup::default();
    let own = Setup { aero: 0, wing: -1.0, ..before };
    bench.want("monza", &[own, before], &day);
    while !bench.is_idle() {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let duel = bench.shift("monza", &own, &before, &day).unwrap();
    let laps = [own, before].map(|setup| bench.told("monza", &setup, &day).unwrap().lap);
    assert!((duel.gaps.last().unwrap() - (laps[0] - laps[1])).abs() < 0.002, "{:?} {laps:?}", duel.gaps.last());
    assert!(duel.gaps[0].abs() < 0.01);
    let whole: f32 = duel.corners.iter().map(|(.., gap)| gap).sum();
    assert!((whole - duel.gaps.last().unwrap()).abs() < 0.01, "{whole} {duel:?}");
    let (won, lost) = (duel.most(true).unwrap(), duel.most(false).unwrap());
    println!("{laps:?} {won:?} {lost:?}");
    assert!(won.2 < 0.0 && lost.2 > 0.0 && won.0 != lost.0);
    assert_eq!(bench.shift("monza", &own, &Setup { wing: 0.5, ..before }, &day), None);
}
