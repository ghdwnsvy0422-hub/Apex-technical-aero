use apex::driver::steer_along;
use apex::game::Game;
use apex::race::{Race, Phase};
use apex::sim::{collide, overlap, Car, Controls, TICK};
use apex::track::Track;
use glam::{Quat, Vec3};

fn pair(track: &Track, s: f32, ahead: f32, d: f32, speeds: [f32; 2]) -> [Car; 2] {
    let mut cars = [Car::on_grid(track, s, 0.0), Car::on_grid(track, s + ahead, d)];
    for (car, speed) in cars.iter_mut().zip(speeds) {
        car.velocity = car.forward() * speed;
        for wheel in &mut car.wheels {
            wheel.spin = speed / apex::sim::WHEEL_RADIUS;
        }
    }
    cars
}

fn settle(track: &Track, cars: &mut [Car; 2], seconds: f32) -> f32 {
    let mut highest = 0.0f32;
    for _ in 0..(seconds / TICK) as usize {
        for car in cars.iter_mut() {
            car.controls = Controls::default();
            car.step(track);
            let place = track.locate(car.position.x, car.position.z, Some(car.track_index()));
            let (floor, ..) = track.ground(car.position.x, car.position.z, Some(place.index));
            highest = highest.max(car.position.y - floor);
        }
        let [a, b] = cars;
        collide(a, b);
    }
    highest
}

#[test]
fn cars_never_end_up_inside_each_other() {
    let track = Track::aurora();
    for (ahead, d, speeds) in [(9.0, 0.0, [83.0, 0.0]), (9.0, 1.2, [83.0, 40.0]), (5.6, 0.3, [30.0, 20.0]), (0.5, 2.4, [60.0, 60.0])] {
        let mut cars = pair(&track, 40.0, ahead, d, speeds);
        if ahead < 1.0 {
            cars[0].velocity += cars[0].rotation * Vec3::X * 8.0;
        }
        let before: f32 = cars.iter().map(|c| c.velocity.length_squared()).sum();
        let highest = settle(&track, &mut cars, 3.0);
        let after: f32 = cars.iter().map(|c| c.velocity.length_squared()).sum();
        let deep = overlap(&cars[0], &cars[1]).map_or(0.0, |hit| hit.depth);
        println!("{ahead} {d} {speeds:?} deep {deep:.3} highest {highest:.2} speeds {:.1} {:.1}", cars[0].velocity.length(), cars[1].velocity.length());
        assert!(deep < 0.03, "{deep}");
        assert!(after <= before, "{after} {before}");
        assert!(highest < 1.2, "{highest}");
        assert!(cars.iter().all(|c| !c.needs_rescue()));
    }
}

#[test]
fn a_shunt_pushes_the_car_in_front_and_slows_the_one_behind() {
    let track = Track::aurora();
    let mut cars = pair(&track, 40.0, 6.0, 0.0, [50.0, 30.0]);
    settle(&track, &mut cars, 0.15);
    assert!(cars[1].velocity.length() > 33.0 && cars[0].velocity.length() < 46.0, "{} {}", cars[0].velocity.length(), cars[1].velocity.length());
    assert!(cars[0].impact > 3.0 && cars[1].impact > 3.0);
}

#[test]
fn cars_on_different_levels_do_not_touch() {
    let track = Track::aurora();
    let [a, mut b] = pair(&track, 40.0, 1.0, 0.5, [0.0, 0.0]);
    assert!(overlap(&a, &b).is_some());
    b.position.y += 5.0;
    assert!(overlap(&a, &b).is_none());
    b.position.y -= 5.0;
    b.position += b.rotation * Vec3::X * 2.2;
    assert!(overlap(&a, &b).is_none());
    b.rotation = Quat::from_rotation_y(1.4) * b.rotation;
    assert!(overlap(&a, &b).is_some());
}

struct Outcome {
    finished: usize,
    places: Vec<usize>,
    passes: usize,
    hardest: f32,
    rescues: usize,
    leader: f32,
}

fn hold(track: &Track, difficulty: f32, cars: usize, laps: u32, seed: u32) -> Outcome {
    let mut race = Race::new(track, cars, None, difficulty, laps, seed);
    let mut order = race.order();
    let mut outcome = Outcome { finished: 0, places: vec![], passes: 0, hardest: 0.0, rescues: 0, leader: 0.0 };
    for tick in 0..(1500.0 / TICK) as usize {
        race.step(track, Controls::default());
        if tick % 240 == 0 {
            let now = race.order();
            outcome.passes += now.iter().zip(&order).filter(|(a, b)| a != b).count() / 2;
            order = now;
        }
        outcome.hardest = outcome.hardest.max(race.bump);
        if race.phase() == Phase::Over {
            break;
        }
    }
    outcome.finished = race.racers.iter().filter(|r| r.finish.is_some()).count();
    outcome.places = race.order();
    outcome.rescues = race.racers.iter().map(|r| r.rescues).sum();
    outcome.leader = race.racers[outcome.places[0]].finish.unwrap_or(f32::MAX);
    outcome
}

#[test]
fn nobody_moves_before_the_lights_go_out() {
    let track = Track::aurora();
    let mut race = Race::new(&track, 8, Some(7), 50.0, 3, 1);
    let places: Vec<Vec3> = race.racers.iter().map(|r| r.car.position).collect();
    while race.phase() == Phase::Grid {
        race.step(&track, Controls { throttle: 1.0, ..Default::default() });
        for (racer, place) in race.racers.iter().zip(&places) {
            assert!(racer.car.position.distance(*place) < 0.1);
        }
        assert!(race.clock < 12.0);
    }
    assert!(race.clock > 4.0, "{}", race.clock);
    for _ in 0..(3.0 / TICK) as usize {
        race.step(&track, Controls { throttle: 1.0, ..Default::default() });
    }
    assert!(race.racers.iter().all(|r| r.car.velocity.length() > 12.0));
    assert_eq!(race.order().len(), 8);
}

#[test]
fn eight_cars_race_cleanly_and_change_places() {
    let races: Vec<(&str, f32, u32)> = [("aurora_speedway", 80.0), ("monaco", 60.0), ("monza", 40.0)].into_iter().flat_map(|(id, level)| (1..5).map(move |seed| (id, level, seed))).collect();
    let results: Vec<(&str, u32, Outcome)> = std::thread::scope(|scope| {
        let jobs: Vec<_> = (0..4)
            .map(|part| {
                let races = &races;
                scope.spawn(move || races.iter().skip(part).step_by(4).map(|(id, level, seed)| (*id, *seed, hold(&Track::named(id).unwrap(), *level, 8, 3, *seed))).collect::<Vec<_>>())
            })
            .collect();
        jobs.into_iter().flat_map(|job| job.join().unwrap()).collect()
    });
    assert_eq!(results.len(), 12);
    for (id, seed, o) in &results {
        println!("{id} {seed} finished {} order {:?} passes {} hardest {:.1} rescues {} leader {:.1}", o.finished, o.places, o.passes, o.hardest, o.rescues, o.leader);
        assert!(o.finished == 8, "{id} {seed} {}", o.finished);
        assert!(o.rescues == 0, "{id} {seed} {}", o.rescues);
        assert!(o.hardest < 12.5, "{id} {seed} {}", o.hardest);
    }
    for id in ["aurora_speedway", "monza"] {
        let passes: usize = results.iter().filter(|(name, ..)| *name == id).map(|(_, _, o)| o.passes).sum();
        assert!(passes >= 3 * 4, "{id} {passes}");
    }
}

#[test]
fn following_closely_gives_a_tow_on_the_straight() {
    let track = Track::named("baku").unwrap();
    let reach = |followed: bool| {
        let mut race = Race::new(&track, 2, Some(1), 60.0, 3, 1);
        while race.phase() == Phase::Grid {
            race.step(&track, Controls::default());
        }
        for (racer, s) in race.racers.iter_mut().zip([4830.0, 4800.0]) {
            let line = track.at(s).line;
            racer.car = Car::on_grid(&track, s, line);
            racer.car.velocity = racer.car.forward() * 80.0;
            for wheel in &mut racer.car.wheels {
                wheel.spin = 80.0 / apex::sim::WHEEL_RADIUS;
            }
            racer.s = s;
            racer.d = line;
        }
        if !followed {
            race.racers[0].car = Car::on_grid(&track, 1000.0, 0.0);
            race.racers[0].s = 1000.0;
        }
        for _ in 0..(1.5 / TICK) as usize {
            let car = &race.racers[1].car;
            let place = track.locate(car.position.x, car.position.z, Some(car.track_index()));
            let controls = Controls { throttle: 1.0, brake: 0.0, ..steer_along(car, &track, &place, 0.0) };
            race.step(&track, controls);
        }
        (race.racers[1].car.speed_kph(), race.racers[1].car.tow)
    };
    let ((alone, none), (towed, tow)) = (reach(false), reach(true));
    println!("alone {alone:.1} towed {towed:.1} {tow:.2}");
    assert!(none == 0.0 && tow > 0.2);
    assert!(towed > alone + 2.0, "{alone} {towed}");
}

#[test]
fn rivals_drive_around_a_parked_player() {
    let track = Track::aurora();
    std::thread::scope(|scope| {
        for seed in 0..12 {
            let track = &track;
            scope.spawn(move || {
                let mut race = Race::new(track, 8, Some(0), 70.0, 1, seed);
                let mut hardest = 0.0f32;
                for _ in 0..(40.0 / TICK) as usize {
                    race.step(track, Controls::default());
                    hardest = hardest.max(race.bump);
                }
                println!("{seed} hardest {hardest:.1}");
                assert_eq!(race.order()[7], 0);
                assert!(hardest < 1.0, "{seed} {hardest}");
                assert!(race.racers.iter().skip(1).all(|r| r.distance > 600.0));
            });
        }
    });
}

#[test]
fn the_pace_can_be_shared_and_swapped_during_a_race() {
    let track = Track::aurora();
    let mut race = Race::new(&track, 4, Some(3), 20.0, 3, 1);
    race.set_difficulty(90.0);
    let course = apex::rival::Course::new(&track);
    let expected = std::sync::Arc::new(course.ladder(&apex::setup::proven(&track.id).unwrap().tune())).pace(90.0).lap;
    let fastest = race.racers.iter().filter_map(|r| r.rival.as_ref()).map(|r| r.pace.lap).fold(f32::MAX, f32::min);
    assert!((fastest / expected - 1.0).abs() < 0.01, "{fastest} {expected}");
    assert!(race.racers[3].rival.is_none());
}

fn racing(count: usize) -> Game {
    let mut game = Game::on(Track::aurora(), None);
    game.team = 3;
    game.driver = 1;
    game.line_up(count, 60.0, 3, 2);
    game
}

#[test]
fn a_game_with_rivals_shows_every_car_with_its_own_driver() {
    let mut game = racing(8);
    let seats: std::collections::HashSet<(usize, usize)> = game.views().iter().map(|v| (v.team, v.driver)).collect();
    assert_eq!(seats.len(), 8);
    assert!(seats.contains(&(3, 1)));
    let full = Controls { throttle: 0.8, ..Default::default() };
    let start: Vec<Vec3> = game.views().iter().map(|v| v.body.transform_point3(Vec3::ZERO)).collect();
    for _ in 0..60 * 12 {
        game.advance(full, 1.0 / 60.0);
    }
    for (view, place) in game.views().iter().zip(&start) {
        assert!(view.body.transform_point3(Vec3::ZERO).distance(*place) > 50.0);
    }
    let race = game.race.as_ref().unwrap();
    assert!(game.car.position.distance(race.racers[race.player.unwrap()].car.position) < 1e-3);
}

#[test]
fn putting_the_player_back_on_the_road_keeps_the_race_going() {
    let mut game = racing(4);
    for _ in 0..60 * 14 {
        game.advance(Controls { throttle: 1.0, steer: 0.4, ..Default::default() }, 1.0 / 60.0);
    }
    game.reset();
    let place = game.car.position;
    game.advance(Controls { brake: 1.0, ..Default::default() }, 1.0 / 60.0);
    assert!(game.car.position.distance(place) < 0.2);
    assert!(game.car.velocity.length() < 1.0);
}

#[test]
fn the_board_lists_everyone_from_first_to_last() {
    let mut game = racing(8);
    for _ in 0..60 * 30 {
        game.advance(Controls { throttle: 0.3, ..Default::default() }, 1.0 / 60.0);
    }
    let board = game.board().unwrap();
    assert_eq!(board.rows.len(), 8);
    assert_eq!(board.rows.iter().filter(|r| r.player).count(), 1);
    assert_eq!(board.rows[0].gap, 0.0);
    assert!(board.rows.windows(2).all(|w| w[1].gap >= w[0].gap), "{:?}", board.rows);
    assert_eq!(board.laps, 3);
    assert_eq!(board.lap, 1);
    assert!(board.rows.iter().any(|r| r.code == "HAM" && r.player));
}

#[test]
fn the_lap_clock_waits_for_the_lights() {
    let mut game = racing(4);
    while game.race.as_ref().unwrap().phase() == Phase::Grid {
        assert_eq!(game.timer.current, 0.0);
        game.advance(Controls::default(), 1.0 / 60.0);
    }
    for _ in 0..60 {
        game.advance(Controls::default(), 1.0 / 60.0);
    }
    assert!((0.9..1.2).contains(&game.timer.current), "{}", game.timer.current);
}

#[test]
fn the_board_knows_where_everyone_is() {
    let game = racing(8);
    let board = game.board().unwrap();
    for row in &board.rows {
        let found = game.track.locate(row.place.x, row.place.y, None);
        assert!(found.d.abs() < 5.0 && found.s > game.track.length - 90.0, "{found:?}");
    }
}

#[test]
fn a_finished_race_can_be_started_again() {
    let mut game = racing(4);
    for _ in 0..60 * 15 {
        game.advance(Controls::default(), 1.0 / 60.0);
    }
    game.restart();
    let race = game.race.as_ref().unwrap();
    assert_eq!(race.phase(), Phase::Grid);
    assert_eq!(race.racers.len(), 4);
    assert!(game.car.velocity.length() < 0.1 && game.timer.lap == 0);
}

#[test]
fn a_blocked_road_clears_itself() {
    let track = Track::named("monaco").unwrap();
    let mut race = Race::new(&track, 8, None, 70.0, 2, 4);
    while race.phase() == Phase::Grid {
        race.step(&track, Controls::default());
    }
    for (k, racer) in race.racers.iter_mut().enumerate() {
        racer.put(&track, 700.0 + k as f32 * 2.6, 2.4 * if k % 2 == 0 { 1.0 } else { -1.0 });
        racer.car.rotation = Quat::from_rotation_y(if k % 3 == 0 { 1.5 } else { -1.2 }) * racer.car.rotation;
    }
    for _ in 0..(45.0 / TICK) as usize {
        race.step(&track, Controls::default());
    }
    let places: Vec<f32> = race.racers.iter().map(|r| r.s).collect();
    let deepest = (0..8).flat_map(|a| (0..a).map(move |b| (a, b))).filter_map(|(a, b)| overlap(&race.racers[a].car, &race.racers[b].car)).map(|hit| hit.depth).fold(0.0, f32::max);
    println!("{places:?} rescues {:?} deepest {deepest}", race.racers.iter().map(|r| r.rescues).collect::<Vec<_>>());
    assert!(race.racers.iter().all(|r| r.car.velocity.length() > 5.0 && r.rescues <= 2));
}

#[test]
fn a_car_that_touches_another_backs_off_instead_of_turning_it_round() {
    std::thread::scope(|scope| {
        for (id, difficulty, seed) in [("monza", 40.0, 2), ("monaco", 60.0, 9), ("silverstone", 60.0, 7)] {
            scope.spawn(move || {
                let o = hold(&Track::named(id).unwrap(), difficulty, 8, 3, seed);
                assert_eq!((o.finished, o.rescues), (8, 0), "{id}");
            });
        }
    });
}

#[test]
fn places_change_hands_after_the_first_lap() {
    let circuits = ["monza", "spa", "shanghai", "bahrain", "silverstone", "lusail"];
    let seeds = [2, 5, 8, 13];
    let passes: usize = std::thread::scope(|scope| {
        let races: Vec<_> = circuits
            .into_iter()
            .flat_map(|id| seeds.map(|seed| (id, seed)))
            .map(|(id, seed)| {
                scope.spawn(move || {
                    let track = Track::named(id).unwrap();
                    let mut race = Race::new(&track, 8, None, 70.0, 5, seed);
                    let mut ahead = [[0i8; 8]; 8];
                    let mut passes = 0;
                    while race.phase() != Phase::Over {
                        race.step(&track, Controls::default());
                        let away = |k: usize| race.racers[k].finish.is_some() || race.racers[k].distance < track.length || race.racers[k].pitting || track.lane.is_some_and(|lane| lane.holds(race.racers[k].s, race.racers[k].d));
                        for (a, b) in (0..8).flat_map(|a| (0..a).map(move |b| (a, b))) {
                            let gap = race.racers[a].distance - race.racers[b].distance;
                            let side = if away(a) || away(b) { 0 } else if gap.abs() > 4.0 { gap.signum() as i8 } else { continue };
                            passes += (side * ahead[a][b] < 0) as usize;
                            ahead[a][b] = side;
                        }
                    }
                    println!("{id} {seed} {passes}");
                    passes
                })
            })
            .collect();
        races.into_iter().map(|race| race.join().unwrap()).sum()
    });
    assert!(passes >= 12 * seeds.len(), "{passes}");
}

#[test]
fn a_gap_is_the_time_since_the_leader_was_in_the_same_place() {
    let mut game = racing(8);
    let mut lead: Vec<(f32, f32)> = Vec::new();
    let mut checked = 0;
    for tick in 0..60 * 50 {
        game.advance(Controls { throttle: 0.4, ..Default::default() }, 1.0 / 60.0);
        let race = game.race.as_ref().unwrap();
        let order = race.order();
        lead.push((race.racers[order[0]].distance, race.clock));
        if tick < 60 * 25 || tick % 60 != 0 {
            continue;
        }
        let board = game.board().unwrap();
        for (row, &k) in board.rows.iter().zip(&order).skip(1) {
            let own = race.racers[k].distance;
            let Some(pair) = lead.windows(2).find(|pair| pair[0].0 <= own && pair[1].0 > own) else { continue };
            let since = race.clock - pair[1].1;
            assert!((row.gap - since).abs() < 0.25, "{} shows {} but the leader was there {since} s ago", row.code, row.gap);
            checked += 1;
        }
    }
    assert!(checked > 60, "{checked}");
}

#[test]
fn the_race_clock_keeps_time_in_a_long_race() {
    let track = Track::aurora();
    let mut race = Race::new(&track, 1, Some(0), 60.0, 3, 1);
    for start in [600.0, 5000.0] {
        race.clock = start;
        for _ in 0..240 * 20 {
            race.step(&track, Controls::default());
        }
        assert!((race.clock - start - 20.0).abs() < 0.005, "{} after {start}", race.clock - start);
    }
}

#[test]
fn a_car_that_slid_off_the_road_comes_back_without_spinning() {
    std::thread::scope(|scope| {
        for id in ["aurora_speedway", "monza", "silverstone", "bahrain"] {
            scope.spawn(move || {
                let track = Track::named(id).unwrap();
                let (mut cases, mut spun, mut hard) = (0, 0, 0);
                for s in (360..(track.length - 340.0) as usize).step_by(60).map(|s| s as f32) {
                    let sample = track.at(s);
                    let side = sample.line.signum();
                    if sample.line.abs() < 4.0 || sample.barrier[(side > 0.0) as usize] < track.half_width + 9.0 {
                        continue;
                    }
                    let mut race = Race::new(&track, 2, None, 70.0, 9, 1);
                    while race.phase() == Phase::Grid {
                        race.step(&track, Controls::default());
                    }
                    let speed = sample.speed.min(60.0) * 0.9;
                    race.racers[0].put(&track, s, sample.line);
                    race.racers[1].put(&track, s + 7.0, (track.half_width + 2.0) * side);
                    race.racers[1].car.rotation = Quat::from_rotation_y(-0.1 * side) * race.racers[1].car.rotation;
                    for racer in &mut race.racers {
                        racer.car.velocity = racer.car.forward() * speed;
                    }
                    let (mut sideways, mut hardest) = (false, 0.0f32);
                    for _ in 0..(4.0 / TICK) as usize {
                        race.step(&track, Controls::default());
                        hardest = hardest.max(race.bump);
                        let racer = &race.racers[1];
                        sideways |= racer.car.forward().dot(track.at(racer.s).right).abs() > 0.7;
                    }
                    cases += 1;
                    spun += sideways as usize;
                    hard += (hardest > 5.0) as usize;
                }
                println!("{id} cases {cases} spun {spun} hard {hard}");
                assert!(cases >= 5 && spun * 3 <= cases && hard * 4 <= cases, "{id} cases {cases} spun {spun} hard {hard}");
            });
        }
    });
}

#[test]
fn a_car_over_the_line_has_done_every_lap() {
    let track = Track::named("jeddah").unwrap();
    let mut race = Race::new(&track, 22, None, 60.0, 5, 4);
    let mut order = Vec::new();
    while race.phase() != Phase::Over {
        race.step(&track, Controls::default());
        for (k, racer) in race.racers.iter().enumerate() {
            if let (Some(finish), false) = (racer.finish, order.contains(&k)) {
                order.push(k);
                assert!((race.green() - finish).abs() < 0.05, "car {k} crossed at {:.3} and is booked at {finish:.3}", race.green());
            }
        }
    }
    assert!(order.len() > 15);
}
