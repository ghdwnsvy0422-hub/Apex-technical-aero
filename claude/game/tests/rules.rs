use apex::damage::{Damage, WORST};
use apex::pits::{self, SERVICE};
use apex::game::Game;
use apex::race::{Phase, Race, TANK};
use apex::setup::Setup;
use apex::rival::{Ladder, Rival};
use apex::rules::{Verdict, PENALTY, WARNINGS};
use apex::sim::{collide, Car, Controls, Device, TICK, WHEEL_RADIUS};
use apex::track::Track;
use apex::tyres::Compound;
use std::sync::Arc;

fn rolling(track: &Track, s: f32, d: f32, speed: f32) -> Car {
    let mut car = Car::on_grid(track, s, d);
    car.velocity = car.forward() * speed;
    for wheel in &mut car.wheels {
        wheel.spin = speed / WHEEL_RADIUS;
    }
    car
}

fn green(track: &Track, cars: usize, player: Option<usize>, laps: u32) -> Race {
    let mut race = Race::new(track, cars, player, 80.0, laps, 3);
    while race.phase() == Phase::Grid {
        race.step(track, Controls::default());
    }
    race
}

#[test]
fn hard_hits_break_the_wing_or_the_suspension_and_light_ones_do_not() {
    let track = Track::aurora();
    let bump = |closing: f32, ahead: f32| {
        let mut cars = [rolling(&track, 40.0, 0.0, 30.0 + closing), rolling(&track, 40.0 + ahead, 0.0, 30.0)];
        for _ in 0..240 {
            let [a, b] = &mut cars;
            a.step(&track);
            b.step(&track);
            collide(a, b);
        }
        cars.map(|car| car.damage)
    };
    let [light, _] = bump(2.0, 5.4);
    let [behind, hit] = bump(12.0, 5.6);
    let [worst, _] = bump(45.0, 6.0);
    println!("{light:?} {behind:?} {hit:?} {worst:?}");
    assert_eq!(light, Damage::default());
    assert!(behind.wing == 1 || behind.wing == 2);
    assert_eq!(hit.wing, 0);
    assert!(worst.wing == WORST && worst.suspension <= WORST);
    let mut car = rolling(&track, 2000.0, track.at(2000.0).barrier[1] - 2.5, 30.0);
    car.velocity += track.at(2000.0).right * 16.0;
    for _ in 0..480 {
        car.controls = Controls::default();
        car.step(&track);
    }
    assert!(car.damage.suspension > 0, "{:?}", car.damage);
}

#[test]
fn a_damaged_car_is_slower_but_can_still_race() {
    let laps: Vec<(f32, f32)> = std::thread::scope(|scope| {
        let jobs: Vec<_> = [Damage::default(), Damage { wing: 1, ..Default::default() }, Damage { wing: 2, ..Default::default() }, Damage { wing: 2, suspension: 2, side: 1.0, corner: 1.0 }]
            .into_iter()
            .map(|damage| {
                scope.spawn(move || {
                    let track = Track::named("barcelona").unwrap();
                    let ladder = Arc::new(Ladder::new(&track));
                    let mut rival = Rival::new(Arc::new(ladder.pace(90.0)), 0);
                    let mut car = Car::on_grid(&track, track.length - 12.0, 0.0);
                    car.damage = damage;
                    let mut timer = apex::driver::LapTimer::new(track.length - 12.0);
                    let mut hits = 0.0f32;
                    while timer.lap < 3 {
                        car.controls = rival.alone(&car, &track);
                        car.step(&track);
                        hits = hits.max(car.impact);
                        timer.advance(track.locate(car.position.x, car.position.z, Some(car.track_index())).s, track.length, TICK);
                    }
                    (timer.last.unwrap(), hits)
                })
            })
            .collect();
        jobs.into_iter().map(|job| job.join().unwrap()).collect()
    });
    println!("{laps:?}");
    assert!(laps.iter().all(|(_, hits)| *hits < 0.5));
    assert!(laps[1].0 > laps[0].0 * 1.004 && laps[2].0 > laps[1].0 * 1.004 && laps[3].0 > laps[2].0);
    assert!(laps[3].0 < laps[0].0 * 1.09);
}

#[test]
fn repairs_in_the_pits_take_longer_than_tyres_alone() {
    let track = Track::named("monza").unwrap();
    let lane = track.lane.unwrap();
    let wait = |damage: Damage| {
        let mut race = green(&track, 1, Some(0), 3);
        let (along, d) = lane.stall(race.racers[0].stall);
        race.racers[0].put(&track, lane.at(along), d);
        race.racers[0].car.damage = damage;
        let mut time = 0.0;
        while race.racers[0].stops == 0 {
            race.step(&track, Controls::default());
            time += TICK;
            assert!(time < 30.0);
        }
        assert_eq!(race.racers[0].car.damage, Damage::default());
        time
    };
    let (tyres, wing, both) = (wait(Damage::default()), wait(Damage { wing: 1, ..Default::default() }), wait(Damage { wing: 2, suspension: 2, side: 1.0, corner: 1.0 }));
    println!("{tyres} {wing} {both}");
    assert!((tyres - SERVICE).abs() < 0.3 && wing > tyres + 2.0 && both > wing + 2.0 && both < 16.0);
}

#[test]
fn a_badly_damaged_rival_comes_in_for_repairs() {
    let track = Track::named("monza").unwrap();
    let stops = |laps: u32| {
        let mut race = green(&track, 1, None, laps);
        race.racers[0].plan.clear();
        race.racers[0].car.damage = Damage { wing: 2, ..Default::default() };
        while race.racers[0].stops == 0 && race.clock < 200.0 {
            race.step(&track, Controls::default());
        }
        race.racers[0].stops
    };
    assert_eq!((stops(30), stops(3)), (1, 0), "worth it with a long way to go, but not two laps from the end");
    assert!(pits::loss(&track, &Ladder::new(&track)) < 27.0);
}

#[test]
fn leaving_the_track_warns_first_and_then_costs_time() {
    let track = Track::named("spielberg").unwrap();
    let mut race = green(&track, 1, Some(0), 5);
    let mut verdicts = Vec::new();
    for k in 0..WARNINGS + 2 {
        let s = 900.0 + k as f32 * 40.0;
        race.racers[0].put(&track, s, track.half_width + 3.2);
        race.racers[0].s = s;
        race.racers[0].car.velocity = race.racers[0].car.forward() * 20.0;
        for _ in 0..120 {
            race.step(&track, Controls::default());
        }
        race.racers[0].put(&track, s, 0.0);
        race.racers[0].car.velocity = race.racers[0].car.forward() * 20.0;
        for _ in 0..240 {
            race.step(&track, Controls::default());
        }
        verdicts.push(race.racers[0].conduct.penalty);
    }
    println!("{verdicts:?}");
    assert!(verdicts[..WARNINGS as usize].iter().all(|penalty| *penalty == 0.0));
    assert_eq!(verdicts[WARNINGS as usize], PENALTY);
    assert_eq!(verdicts[WARNINGS as usize + 1], PENALTY * 2.0);
    assert!(matches!(race.racers[0].conduct.last, Some((Verdict::Penalised(5), _))));
}

#[test]
fn a_penalty_can_change_the_result() {
    let track = Track::aurora();
    let mut race = green(&track, 2, None, 1);
    for (racer, (time, penalty)) in race.racers.iter_mut().zip([(100.0, 5.0), (103.0, 0.0)]) {
        racer.finish = Some(time);
        racer.conduct.penalty = penalty;
    }
    assert_eq!(race.order(), [1, 0]);
}

#[test]
fn driving_the_wrong_way_ends_back_on_the_road() {
    let track = Track::named("monza").unwrap();
    let mut race = green(&track, 1, Some(0), 5);
    race.racers[0].put(&track, 1500.0, 0.0);
    let car = &mut race.racers[0].car;
    car.rotation = glam::Quat::from_rotation_y(std::f32::consts::PI) * car.rotation;
    let mut warned = false;
    for _ in 0..(12.0 / TICK) as usize {
        race.step(&track, Controls { throttle: 0.6, ..Default::default() });
        warned |= matches!(race.racers[0].conduct.last, Some((Verdict::WrongWay, _)));
    }
    let racer = &race.racers[0];
    assert!(warned && racer.rescues >= 1);
    assert!(racer.car.forward().dot(track.at(racer.s).tangent) > 0.5);
}

#[test]
fn a_lapped_car_does_not_block_the_leader() {
    let track = Track::aurora();
    let mut race = green(&track, 2, None, 5);
    race.racers[0].put(&track, 300.0, 0.0);
    race.racers[1].put(&track, 303.0, 0.0);
    race.racers[0].distance = track.length + 300.0;
    race.racers[1].distance = 303.0;
    (race.racers[0].s, race.racers[1].s) = (300.0, 303.0);
    race.racers[0].car.velocity = race.racers[0].car.forward() * 60.0;
    for _ in 0..120 {
        race.step(&track, Controls::default());
        assert!(race.bump == 0.0);
    }
    assert!(race.racers[0].car.velocity.length() > 45.0);
}

#[test]
fn the_boost_is_worth_speed_on_a_straight_and_runs_out() {
    let track = Track::named("monza").unwrap();
    let run = |boost: bool| {
        let mut car = rolling(&track, 60.0, 0.0, 81.0);
        car.boost = 0.5;
        for _ in 0..(5.0 / TICK) as usize {
            car.controls = Controls { throttle: 1.0, boost, ..apex::driver::steer_along(&car, &track, &track.locate(car.position.x, car.position.z, Some(car.track_index())), 0.0) };
            car.step(&track);
        }
        (car.speed_kph(), car.boost)
    };
    let (plain, boosted) = (run(false), run(true));
    println!("{plain:?} {boosted:?}");
    assert!(boosted.0 > plain.0 + 3.0 && boosted.0 < plain.0 + 20.0);
    assert!(plain.1 == 0.5 && boosted.1 < 0.25);
}

#[test]
fn the_boost_works_with_an_empty_battery() {
    let track = Track::named("monza").unwrap();
    let run = |boost: bool| {
        let mut car = rolling(&track, 60.0, 0.0, 70.0);
        (car.boost, car.charge) = (0.5, 0.05);
        for _ in 0..(4.0 / TICK) as usize {
            car.controls = Controls { throttle: 1.0, boost, ..apex::driver::steer_along(&car, &track, &track.locate(car.position.x, car.position.z, Some(car.track_index())), 0.0) };
            car.step(&track);
        }
        (car.speed_kph(), car.boost, car.charge)
    };
    let (plain, boosted) = (run(false), run(true));
    println!("{plain:?} {boosted:?}");
    assert!(boosted.0 > plain.0 + 4.0, "{plain:?} {boosted:?}");
    assert!(boosted.1 < 0.3 && boosted.2 > plain.2 - 0.02);
}

#[test]
fn the_boost_comes_back_every_lap_and_more_so_behind_another_car() {
    let track = Track::aurora();
    let mut race = green(&track, 3, None, 4);
    let length = track.length;
    for (racer, s) in race.racers.iter_mut().zip([length - 5.0, length - 30.0, length - 400.0]) {
        racer.put(&track, s, 0.0);
        (racer.s, racer.distance) = (s, s);
        racer.car.velocity = racer.car.forward() * 60.0;
        racer.car.boost = 0.0;
    }
    let mut tanks = vec![0.0f32; race.racers.len()];
    for _ in 0..(1.0 / TICK) as usize {
        race.step(&track, Controls { device: Device::Keys, ..Default::default() });
        for (tank, racer) in tanks.iter_mut().zip(&race.racers) {
            *tank = tank.max(racer.car.boost / racer.car.tune.surge);
        }
    }
    println!("{tanks:?}");
    assert!(tanks[0] > 0.3 && tanks[1] > tanks[0] + 0.2 && tanks[2] == 0.0);
}

#[test]
fn a_lap_with_all_wheels_off_the_track_does_not_count() {
    let mut game = apex::game::Game::on(Track::named("spielberg").unwrap(), Some(600.0));
    game.timer.valid = true;
    game.advance(Controls::default(), 0.05);
    assert!(game.timer.valid);
    let d = game.track.half_width + 3.0;
    game.car = Car::on_grid(&game.track, 620.0, d);
    game.advance(Controls::default(), 0.05);
    assert!(!game.timer.valid);
}

#[test]
fn the_board_shows_verdicts_and_penalties() {
    let mut game = apex::game::Game::on(Track::aurora(), None);
    game.line_up(3, 60.0, 5, 1);
    let race = game.race.as_mut().unwrap();
    let player = race.player.unwrap();
    race.racers[player].conduct.penalty = 5.0;
    race.racers[player].conduct.last = Some((Verdict::Warned(2), 1.0));
    let board = game.board().unwrap();
    assert_eq!(board.verdict, Some(Verdict::Warned(2)));
    assert_eq!(board.rows.iter().find(|row| row.player).unwrap().penalty, 5.0);
}

#[test]
fn a_rescue_repairs_nothing() {
    let track = Track::aurora();
    let mut race = green(&track, 1, Some(0), 3);
    let bent = Damage { wing: 1, suspension: 2, side: 1.0, corner: 1.0 };
    race.racers[0].car.damage = bent;
    race.racers[0].car.boost = 0.1;
    race.racers[0].car.charge = 0.4;
    race.racers[0].put(&track, 500.0, 0.0);
    let car = &race.racers[0].car;
    assert_eq!((car.damage, car.boost, car.charge), (bent, 0.1, 0.4));
}

#[test]
fn nothing_after_the_flag_changes_the_result() {
    let track = Track::named("spielberg").unwrap();
    let mut race = green(&track, 2, Some(0), 1);
    race.racers[0].finish = Some(90.0);
    race.racers[0].conduct.warnings = WARNINGS;
    for k in 0..3 {
        race.racers[0].put(&track, 900.0 + k as f32 * 40.0, track.half_width + 3.2);
        race.racers[0].car.velocity = race.racers[0].car.forward() * 40.0;
        for _ in 0..120 {
            race.step(&track, Controls::default());
        }
    }
    assert_eq!(race.racers[0].conduct.penalty, 0.0);
    race.racers[0].put(&track, 1500.0, 0.0);
    race.racers[1].put(&track, 1506.5, 0.0);
    race.racers[0].ghost = 0.0;
    race.racers[1].ghost = 0.0;
    race.racers[0].distance = 1500.0;
    race.racers[1].distance = 1506.5;
    race.racers[0].car.velocity = race.racers[0].car.forward() * 70.0;
    race.racers[1].car.velocity = race.racers[1].car.forward() * 20.0;
    for _ in 0..60 {
        race.step(&track, Controls { throttle: 1.0, ..Default::default() });
    }
    assert_eq!(race.racers[0].conduct.penalty, 0.0);
}

#[test]
fn a_lap_that_leaves_the_track_is_not_a_best_lap() {
    let track = Track::aurora();
    let run = |wide: bool| {
        let mut race = green(&track, 1, Some(0), 5);
        race.racers[0].put(&track, 5.0, 0.0);
        (race.racers[0].s, race.racers[0].distance) = (track.length - 5.0, track.length - 5.0);
        for step in 0.. {
            let racer = &mut race.racers[0];
            if wide && step == 2000 {
                racer.car = rolling(&track, racer.s, track.half_width + 3.5, 30.0);
            }
            if racer.distance > track.length * 2.0 + 10.0 {
                break;
            }
            let controls = apex::driver::autopilot(&race.racers[0].car, &track);
            race.step(&track, controls);
        }
        race.racers[0].best
    };
    assert!(run(false).is_some());
    assert_eq!(run(true), None);
}

#[test]
fn coming_back_to_the_track_costs_the_lap_and_makes_a_ghost_of_the_car() {
    let track = Track::named("monza").unwrap();
    let mut race = green(&track, 2, Some(0), 5);
    race.racers[0].put(&track, 1500.0, 8.0);
    (race.racers[0].s, race.racers[0].d) = (1500.0, 8.0);
    race.racers[0].car.velocity = race.racers[0].car.forward() * 40.0;
    race.recover(&track);
    let racer = &race.racers[0];
    assert!(racer.ghost > 3.0 && racer.car.velocity.length() < 0.1);
    assert!((track.locate(racer.car.position.x, racer.car.position.z, None).s - 1500.0).abs() < 1.0);
}

#[test]
fn coming_back_in_the_pit_lane_stays_in_the_pit_lane() {
    let track = Track::named("monza").unwrap();
    let lane = track.lane.unwrap();
    let mut race = green(&track, 2, Some(0), 5);
    let (along, d) = lane.stall(race.racers[0].stall);
    let s = lane.at(along + 40.0);
    race.racers[0].put(&track, s, d);
    (race.racers[0].s, race.racers[0].d) = (s, d);
    race.recover(&track);
    let place = track.locate(race.racers[0].car.position.x, race.racers[0].car.position.z, None);
    assert!(lane.encloses(place.s, place.d), "{place:?}");
    assert!((lane.along(place.s) - along - 40.0).abs() < 1.5);

    race.racers[0].service = Some(1.0);
    let before = race.racers[0].car.position;
    race.recover(&track);
    assert_eq!(race.racers[0].car.position, before);
}

#[test]
fn the_boost_also_helps_out_of_a_slow_corner() {
    let track = Track::named("monza").unwrap();
    let run = |boost: bool| {
        let mut car = rolling(&track, 60.0, 0.0, 45.0);
        car.boost = 0.5;
        for _ in 0..(2.0 / TICK) as usize {
            car.controls = Controls { throttle: 1.0, boost, ..apex::driver::steer_along(&car, &track, &track.locate(car.position.x, car.position.z, Some(car.track_index())), 0.0) };
            car.step(&track);
        }
        (car.speed_kph(), car.boost)
    };
    let (plain, boosted) = (run(false), run(true));
    println!("{plain:?} {boosted:?}");
    assert!(boosted.0 > plain.0 + 2.5 && boosted.0 < plain.0 + 20.0);
    assert!(boosted.1 < plain.1);
}

#[test]
fn a_stopped_car_ahead_brings_out_a_yellow_flag_and_a_lapping_car_a_blue_one() {
    use apex::race::Flag;
    let track = Track::named("monza").unwrap();
    let place = |race: &mut Race, k: usize, distance: f32, speed: f32| {
        let s = distance.rem_euclid(track.length);
        race.racers[k].put(&track, s, 0.0);
        (race.racers[k].s, race.racers[k].distance) = (s, distance);
        race.racers[k].car.roll(speed);
    };
    let mut race = green(&track, 3, Some(0), 5);
    race.clock += 30.0;
    let watch = |race: &mut Race| {
        for _ in 0..(1.4 / TICK) as usize {
            let own = &race.racers[0].car;
            let controls = apex::driver::autopilot(own, &track);
            race.step(&track, controls);
            race.racers[1].car.damage = Damage::default();
        }
        race.flag(&track)
    };
    place(&mut race, 0, 1000.0, 60.0);
    place(&mut race, 1, 1600.0, 60.0);
    place(&mut race, 2, 800.0, 60.0);
    assert_eq!(watch(&mut race), None);
    place(&mut race, 0, 1000.0, 60.0);
    place(&mut race, 1, 1300.0, 0.0);
    race.racers[1].rival = None;
    race.racers[1].car.controls = Controls { brake: 1.0, ..Default::default() };
    assert_eq!(watch(&mut race), Some(Flag::Yellow));
    place(&mut race, 0, 1000.0, 60.0);
    place(&mut race, 1, 1600.0, 60.0);
    place(&mut race, 2, track.length + 950.0, 65.0);
    race.step(&track, Controls { throttle: 1.0, ..Default::default() });
    assert_eq!(race.flag(&track), Some(Flag::Blue));
    race.racers[0].finish = Some(400.0);
    assert_eq!(race.flag(&track), None);
}

#[test]
fn an_expert_who_moves_before_the_lights_go_out_is_penalised() {
    let track = Track::aurora();
    let run = |expert: bool, throttle: f32| {
        let mut race = Race::new(&track, 2, Some(1), 60.0, 3, 3);
        (race.racers[1].car.aided, race.racers[1].car.manual) = (!expert, expert);
        let place = race.racers[1].car.position;
        while race.lights() < 1.0 {
            race.step(&track, Controls { throttle, ..Default::default() });
        }
        assert!(race.racers[1].car.position.distance(place) < 0.3);
        for _ in 0..(2.0 / TICK) as usize {
            race.step(&track, Controls { throttle, ..Default::default() });
        }
        assert_eq!(race.phase(), Phase::Grid);
        (race.racers[1].conduct.penalty, race.racers[1].conduct.last.map(|(verdict, _)| verdict), race.racers[1].car.rpm)
    };
    assert_eq!(run(true, 1.0).0, PENALTY);
    assert_eq!(run(true, 1.0).1, Some(Verdict::JumpStart));
    assert_eq!(run(true, 0.0).0, 0.0);
    let held = run(false, 1.0);
    assert_eq!(held.0, 0.0);
    assert!(held.2 > 9000.0 && run(false, 0.0).2 < 4500.0, "{held:?}");
}

#[test]
fn a_slow_hairpin_is_not_a_yellow_flag() {
    use apex::race::Flag;
    let track = Track::named("monaco").unwrap();
    let mut race = Race::new(&track, 8, Some(7), 60.0, 2, 4);
    let mut shown = 0.0;
    while race.clock < 130.0 {
        let controls = apex::driver::autopilot(&race.racers[7].car, &track);
        race.step(&track, controls);
        let stuck = race.racers.iter().any(|racer| racer.rescues > 0);
        shown += if race.flag(&track) == Some(Flag::Yellow) && !stuck { TICK } else { 0.0 };
    }
    assert!(shown < 1.0, "{shown} s of yellow flags");
}

#[test]
fn passing_under_a_yellow_flag_is_penalised() {
    let track = Track::named("monza").unwrap();
    let run = |hazard: bool| {
        let mut race = green(&track, 3, Some(0), 5);
        race.clock += 30.0;
        let mut put = |k: usize, s: f32, d: f32, speed: f32| {
            race.racers[k].put(&track, s, d);
            (race.racers[k].s, race.racers[k].d, race.racers[k].distance) = (s, d, s);
            race.racers[k].car.roll(speed);
            race.racers[k].ghost = 0.0;
        };
        put(0, 300.0, -3.0, 62.0);
        put(1, 365.0, 3.0, 45.0);
        put(2, if hazard { 760.0 } else { 3000.0 }, 5.5, 0.0);
        race.racers[1].rival = None;
        race.racers[2].rival = None;
        for step in 0..(6.5 / TICK) as usize {
            race.racers[0].put(&track, 300.0 + 62.0 * TICK * step as f32, -3.0);
            race.racers[0].car.roll(62.0);
            race.racers[1].put(&track, 365.0 + 45.0 * TICK * step as f32, 3.0);
            race.racers[1].car.roll(45.0);
            race.racers[2].car.roll(0.0);
            race.step(&track, Controls::default());
        }
        assert!(race.racers[0].distance > race.racers[1].distance, "no pass");
        (race.racers[0].conduct.penalty, race.racers[0].conduct.last.map(|(verdict, _)| verdict))
    };
    assert_eq!(run(false), (0.0, None));
    assert_eq!(run(true), (PENALTY, Some(Verdict::PassedUnderYellow)));
}

#[test]
fn a_jumped_start_gains_nothing_and_the_brake_allows_revving() {
    let track = Track::named("monza").unwrap();
    let run = |brake: f32| {
        let mut race = Race::new(&track, 2, Some(0), 60.0, 3, 3);
        (race.racers[0].car.aided, race.racers[0].car.manual) = (false, true);
        let place = race.racers[0].car.position;
        let mut revs = 0.0f32;
        while race.phase() == Phase::Grid {
            race.step(&track, Controls { throttle: 1.0, brake, ..Default::default() });
            revs = revs.max(race.racers[0].car.rpm);
        }
        (race.racers[0].car.position.distance(place), race.racers[0].conduct.penalty, revs)
    };
    let (moved, penalty, _) = run(0.0);
    assert!(moved < 3.0 && penalty == PENALTY, "{moved} m for {penalty} s");
    let (moved, penalty, revs) = run(1.0);
    assert!(moved < 0.2 && penalty == 0.0 && revs > 9000.0, "{moved} m, {penalty} s, {revs} rpm");
}

#[test]
fn a_race_with_stops_asks_for_two_compounds() {
    let mut picks = [0; 3];
    for circuit in ["monza", "monaco", "silverstone", "suzuka"] {
        let track = Track::named(circuit).unwrap();
        for seed in 0..3 {
            let race = Race::new(&track, 8, None, 60.0, 5, seed);
            assert!(race.needs_two_compounds());
            for racer in &race.racers {
                let start = racer.car.tyres.compound;
                assert!(racer.plan.len() == 1 && racer.plan[0].1 != start, "{start:?} {:?}", racer.plan);
                picks[start.index()] += 1;
                picks[racer.plan[0].1.index()] += 1;
            }
        }
        assert!(!Race::new(&track, 2, None, 60.0, 3, 1).needs_two_compounds());
        assert!(apex::pits::loss(&track, &Race::new(&track, 1, None, 60.0, 5, 1).ladder) < apex::rules::ONE_COMPOUND);
    }
    println!("{picks:?}");
    assert!(picks.iter().all(|count| *count > 15), "{picks:?}");
    let track = Track::named("spielberg").unwrap();
    let end = |used: Vec<Compound>| {
        let mut race = green(&track, 1, Some(0), 5);
        race.racers[0].put(&track, track.length - 20.0, 0.0);
        (race.racers[0].s, race.racers[0].distance) = (track.length - 20.0, track.length * 5.0 - 20.0);
        race.racers[0].car.roll(60.0);
        race.racers[0].used = used;
        while race.racers[0].finish.is_none() {
            race.step(&track, Controls::default());
        }
        race.racers[0].conduct.penalty
    };
    assert_eq!(end(vec![Compound::Soft, Compound::Soft]), apex::rules::ONE_COMPOUND);
    assert_eq!(end(vec![Compound::Soft, Compound::Medium]), 0.0);
}

#[test]
fn the_energy_part_fills_the_boost_from_the_first_lap_in_every_session() {
    let started = |energy: usize, begin: fn(&mut Game)| {
        let mut game = Game::on(Track::aurora(), None);
        game.set_setup(Setup { energy, ..Setup::default() });
        begin(&mut game);
        game.race.as_ref().map_or(&game.car, |race| &race.racers[race.player.unwrap()].car).boost
    };
    let sessions: [fn(&mut Game); 3] = [|game| game.line_up(4, 60.0, 3, 1), |game| game.begin(4, 60.0, 3, 1, true), |_| ()];
    for begin in sessions {
        let tanks = [0, 1, 2].map(|energy| started(energy, begin));
        assert!((tanks[1] - TANK).abs() < 1e-4 && tanks[0] > tanks[1] + 0.2 && tanks[2] < tanks[1] - 0.1, "{tanks:?}");
    }
}

#[test]
fn a_practice_lap_refills_the_boost_the_race_would_give() {
    for energy in 0..3 {
        let track = Track::aurora();
        let mut game = Game::on(track.clone(), Some(track.length - 60.0));
        game.set_setup(Setup { energy, ..Setup::default() });
        game.car.velocity = game.car.forward() * 50.0;
        game.car.boost = 0.0;
        for _ in 0..180 {
            game.advance(Controls { throttle: 0.5, ..Default::default() }, 1.0 / 60.0);
        }
        let wanted = TANK * Setup { energy, ..Setup::default() }.tune().surge;
        assert!((game.car.boost - wanted).abs() < 1e-4, "{energy} {} {wanted}", game.car.boost);
    }
}

#[test]
fn a_queue_at_the_first_corner_is_not_a_yellow_flag() {
    use apex::race::Flag;
    std::thread::scope(|scope| {
        for id in ["monza", "bahrain"] {
            scope.spawn(move || {
                let track = Track::named(id).unwrap();
                for seed in 1..=3 {
                    let mut race = Race::new(&track, 20, Some(19), 60.0, 2, seed);
                    let mut shown = 0.0;
                    while race.clock < 40.0 {
                        let controls = apex::driver::autopilot(&race.racers[19].car, &track);
                        race.step(&track, controls);
                        let trouble = race.racers.iter().any(|racer| racer.rescues > 0 || racer.car.velocity.dot(track.at(racer.s).tangent) < 1.0 || racer.d.abs() > track.half_width);
                        shown += if race.flag(&track) == Some(Flag::Yellow) && !trouble { TICK } else { 0.0 };
                    }
                    assert!(shown < 0.5, "{id} {seed}: {shown} s of yellow flags");
                }
            });
        }
    });
}

#[test]
fn a_car_on_its_way_into_the_pits_is_not_warned_for_leaving_the_track() {
    let track = Track::named("suzuka").unwrap();
    let lane = track.lane.clone().unwrap();
    let side = lane.stall(0).1.signum();
    let mut stopped = 0;
    for seed in 1..=3 {
        let mut race = Race::new(&track, 6, None, 100.0, 5, seed);
        let mut known = [0; 6];
        while race.phase() != Phase::Over {
            race.step(&track, Controls::default());
            for (k, racer) in race.racers.iter().enumerate() {
                let into = racer.pitting && !racer.served && racer.d * side > 0.0 && (-90.0..0.0).contains(&lane.along(racer.s));
                assert!(racer.conduct.warnings == known[k] || !into, "warned {} m before the pits", -lane.along(racer.s));
                known[k] = racer.conduct.warnings;
            }
        }
        stopped += race.racers.iter().map(|racer| racer.stops).sum::<u32>();
    }
    assert!(stopped > 12);
}

#[test]
fn a_beginners_strength_forgives_leaving_the_track_without_a_gain() {
    let penalty = |level: f32, strict: bool| {
        let mut game = Game::on(Track::named("spielberg").unwrap(), None);
        game.strict = strict;
        game.begin(2, level, 5, 3, false);
        while game.race.as_ref().unwrap().phase() == Phase::Grid {
            game.advance(Controls::default(), 0.1);
        }
        let track = game.track.clone();
        let race = game.race.as_mut().unwrap();
        let own = race.player.unwrap();
        for k in 0..8 {
            for (d, ticks) in [(track.half_width + 3.2, 120), (0.0, 240)] {
                let s = 900.0 + k as f32 * 40.0;
                race.racers[own].put(&track, s, d);
                race.racers[own].s = s;
                race.racers[own].car.velocity = race.racers[own].car.forward() * 20.0;
                (0..ticks).for_each(|_| race.step(&track, Controls::default()));
            }
        }
        (race.racers[own].conduct.penalty, race.racers[own].conduct.last)
    };
    let (forgiven, last) = penalty(10.0, false);
    assert_eq!(forgiven, 0.0);
    assert!(matches!(last, Some((Verdict::Pardoned, _))), "{last:?}");
    assert!(penalty(40.0, false).0 >= PENALTY && penalty(10.0, true).0 >= PENALTY);
}

#[test]
fn cutting_a_corner_is_punished_at_every_strength() {
    let mut conduct = apex::rules::Conduct::default();
    conduct.mild = true;
    (0..240).for_each(|_| { conduct.advance(true, 40.0, 40.0, TICK * 3.0); });
    conduct.advance(false, 40.0, 40.0, TICK);
    assert!(conduct.penalty >= PENALTY && matches!(conduct.last, Some((Verdict::Gained(_), _))));
}

#[test]
fn nothing_is_promised_before_the_car_is_back_on_the_road() {
    let mut conduct = apex::rules::Conduct::default();
    conduct.mild = true;
    let mut leave = |gain: f32| {
        (0..240).for_each(|_| { conduct.advance(true, 40.0, 40.0, TICK * gain); });
        let during = conduct.last;
        conduct.advance(false, 40.0, 40.0, TICK);
        let after = conduct.last;
        (0..2400).for_each(|_| { conduct.advance(false, 40.0, 40.0, TICK); });
        (during, after)
    };
    (0..3).for_each(|_| { leave(0.5); });
    let (during, after) = leave(3.0);
    assert!(during.is_none() && matches!(after, Some((Verdict::Gained(_), _))), "{during:?} {after:?}");
    let (during, after) = leave(0.5);
    assert!(during.is_none() && matches!(after, Some((Verdict::Pardoned, _))), "{during:?} {after:?}");
}
