use apex::assist::Aids;
use apex::course::BUNDLED;
use apex::game::Game;
use apex::pits::{self, STALLS};
use apex::race::{Phase, Race};
use apex::rival::Ladder;
use apex::sim::{Car, Controls, Device, TICK};
use apex::track::{Surface, Track};
use apex::tyres::Compound;

fn everywhere(check: impl Fn(&str, &Track) + Sync) {
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| {
                while let Some((id, _)) = BUNDLED.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    check(id, &Track::named(id).unwrap());
                }
            });
        }
    });
}

#[test]
fn every_circuit_has_a_clear_way_through_the_pits() {
    everywhere(|id, track| {
        let lane = track.lane.unwrap();
        assert!(lane.limited.1 - lane.limited.0 > 150.0, "{id} {lane:?}");
        let stalls: Vec<f32> = (0..STALLS).map(|k| lane.stall(k).0).collect();
        for (k, place) in stalls.iter().enumerate() {
            assert!(*place > lane.walled.0 + 20.0 && *place < lane.walled.1 - 10.0, "{id} stall {k} at {place} outside {:?}", lane.walled);
            assert!(stalls[..k].iter().all(|other| (other - place).abs() > 7.5), "{id} stall {k}");
        }
        for stall in [0, 9, STALLS - 1] {
            let mut along = -80.0;
            while along < lane.end + 60.0 {
                let s = lane.at(along);
                let sample = track.at(s);
                let d = lane.path(along, sample.line, track.half_width, Some(stall));
                let (low, high) = track.bounds(s, d);
                assert!(d - low > 1.1 && high - d > 1.1, "{id} stall {stall} along {along} d {d:.1} between {low:.1} and {high:.1}");
                let (_, surface) = track.profile(&sample, d);
                assert!(matches!(surface, Surface::Road | Surface::Asphalt | Surface::Kerb), "{id} along {along} {surface:?}");
                along += 3.0;
            }
        }
    });
}

#[test]
fn the_pit_wall_stops_cars_from_both_sides() {
    let track = Track::named("monza").unwrap();
    let lane = track.lane.unwrap();
    let s = lane.at((lane.walled.0 + lane.walled.1) * 0.5);
    for (d, push) in [(lane.wall - 3.0, 1.0), (lane.wall + 5.0, -1.0), (lane.outer - 3.0, 1.0)] {
        let mut car = Car::on_grid(&track, s, d * lane.sign());
        car.velocity = car.forward() * 20.0 + track.at(s).right * push * lane.sign() * 15.0;
        for _ in 0..(1.5 / TICK) as usize {
            car.controls = Controls::default();
            car.step(&track);
        }
        let end = track.locate(car.position.x, car.position.z, Some(car.track_index())).d * lane.sign();
        assert!((end > lane.wall) == (d > lane.wall) && end < lane.outer, "{d} {end} {lane:?}");
        assert!(!car.needs_rescue());
    }
}

#[test]
fn a_stop_costs_a_believable_time_everywhere() {
    everywhere(|id, track| {
        let loss = pits::loss(track, &Ladder::new(track));
        println!("{id} {loss:.1}");
        assert!((10.0..27.0).contains(&loss), "{id} {loss}");
    });
}

#[test]
fn a_rival_stops_changes_tyres_and_carries_on() {
    std::thread::scope(|scope| {
        for id in ["monza", "monaco", "baku", "silverstone"] {
            scope.spawn(move || {
                let track = Track::named(id).unwrap();
                let lane = track.lane.unwrap();
                let times = [false, true].map(|stopping| {
                    let mut race = Race::new(&track, 1, None, 90.0, 3, 1);
                    race.racers[0].plan = stopping.then_some((1, Compound::Hard)).into_iter().collect();
                    let mut fastest = 0.0f32;
                    let mut hits = 0.0f32;
                    for _ in 0..(500.0 / TICK) as usize {
                        race.step(&track, Controls::default());
                        let racer = &race.racers[0];
                        if lane.is_limited(racer.s, racer.d) {
                            fastest = fastest.max(racer.car.velocity.length());
                        }
                        hits = hits.max(racer.car.impact);
                        if race.phase() == Phase::Over {
                            break;
                        }
                    }
                    let racer = &race.racers[0];
                    println!("{id} stopping {stopping} stops {} fastest {:.1} limit {:.1} hits {hits:.1} finish {:?}", racer.stops, fastest * 3.6, lane.limit * 3.6, racer.finish);
                    assert_eq!(racer.stops, stopping as u32, "{id}");
                    assert_eq!(racer.rescues, 0, "{id}");
                    assert!(hits < 0.5, "{id} {hits}");
                    assert!(fastest <= lane.limit + 0.3, "{id} {fastest}");
                    if stopping {
                        assert_eq!(racer.car.tyres.compound, Compound::Hard);
                    }
                    racer.finish.expect("unfinished")
                });
                let planned = pits::loss(&track, &Ladder::new(&track));
                println!("{id} lost {:.1} planned {planned:.1}", times[1] - times[0]);
            });
        }
    });
}

#[test]
fn a_player_who_parks_badly_waits_longer() {
    let track = Track::named("monza").unwrap();
    let lane = track.lane.unwrap();
    let wait = |miss: f32| {
        let mut race = Race::new(&track, 1, Some(0), 90.0, 3, 1);
        while race.phase() == Phase::Grid {
            race.step(&track, Controls::default());
        }
        race.call(Some(Compound::Medium));
        let (along, d) = lane.stall(race.racers[0].stall);
        race.racers[0].put(&track, lane.at(along + miss), d);
        let mut time = 0.0;
        while race.racers[0].stops == 0 && time < 20.0 {
            race.step(&track, Controls { throttle: 1.0, ..Default::default() });
            time += TICK;
        }
        assert_eq!(race.racers[0].car.tyres.compound, Compound::Medium);
        time
    };
    let (good, bad) = (wait(0.1), wait(1.8));
    println!("good {good:.2} bad {bad:.2}");
    assert!((good - pits::SERVICE).abs() < 0.3 && bad > good + 0.7 && bad < good + 4.0);
}

#[test]
fn the_limiter_holds_a_player_in_the_lane() {
    let track = Track::named("monza").unwrap();
    let lane = track.lane.unwrap();
    let mut race = Race::new(&track, 1, Some(0), 90.0, 3, 1);
    while race.phase() == Phase::Grid {
        race.step(&track, Controls::default());
    }
    race.racers[0].put(&track, lane.at(lane.limited.0 + 5.0), lane.path(lane.limited.0, 0.0, track.half_width, None));
    let mut fastest = 0.0f32;
    for _ in 0..(8.0 / TICK) as usize {
        race.step(&track, Controls { throttle: 1.0, ..Default::default() });
        fastest = fastest.max(race.racers[0].car.velocity.length());
    }
    assert!(fastest > lane.limit * 0.9 && fastest < lane.limit + 0.5, "{fastest} {}", lane.limit);
}

#[test]
fn a_player_calls_the_crew_with_one_key() {
    use apex::input::{Command, Keyboard};
    assert_eq!(Keyboard::default().press(winit::keyboard::KeyCode::KeyP), Some(Command::Pit));
    let mut game = apex::game::Game::on(Track::named("monza").unwrap(), None);
    assert_eq!(game.call_pit(), None);
    game.tyre = 2;
    game.line_up(4, 60.0, 5, 1);
    assert_eq!(game.car.tyres.compound, Compound::Hard);
    while game.race.as_ref().unwrap().phase() == apex::race::Phase::Grid {
        game.advance(Controls::default(), 0.1);
    }
    let calls: Vec<_> = (0..4).map(|_| game.call_pit()).collect();
    assert_eq!((calls[3], calls[..3].iter().all(Option::is_some)), (None, true));
    let first = game.call_pit();
    let board = game.board().unwrap();
    assert_eq!(board.pit.call, first);
    assert_eq!(board.rows.iter().find(|row| row.player).unwrap().compound, Some(Compound::Hard));
    let race = game.race.as_ref().unwrap();
    let mut stalls: Vec<usize> = race.racers.iter().map(|racer| racer.stall).collect();
    stalls.sort();
    stalls.dedup();
    assert_eq!(stalls.len(), 4);
    game.car.tyres.used = [2.0; 4];
    game.reset();
    assert_eq!(game.car.tyres.compound, Compound::Hard);
}

fn rival_at_rest(track: &Track, along: f32, d: f32, seconds: f32) -> Race {
    let lane = track.lane.unwrap();
    let mut race = Race::new(track, 1, None, 70.0, 5, 1);
    while race.phase() == Phase::Grid {
        race.step(track, Controls::default());
    }
    let racer = &mut race.racers[0];
    let s = lane.at(along);
    racer.put(track, s, d);
    (racer.s, racer.d, racer.distance) = (s, d, track.length + s);
    racer.plan = vec![(1, Compound::Soft)];
    (racer.pitting, racer.stall) = (true, 10);
    for _ in 0..(seconds / TICK) as usize {
        race.step(track, Controls::default());
    }
    race
}

#[test]
fn a_rival_held_up_in_front_of_its_stall_is_served_where_it_stands() {
    let track = Track::named("budapest").unwrap();
    let lane = track.lane.unwrap();
    let (place, d) = lane.stall(10);
    let race = rival_at_rest(&track, place, d - lane.sign() * 3.0, 9.0);
    assert_eq!((race.racers[0].stops, race.racers[0].rescues), (1, 0));
}

#[test]
fn a_rival_put_back_on_the_road_forgets_the_pits() {
    let track = Track::named("budapest").unwrap();
    let place = track.lane.unwrap().stall(10).0;
    let race = rival_at_rest(&track, place, track.at(track.lane.unwrap().at(place)).line, 6.0);
    let racer = &race.racers[0];
    assert!(racer.car.velocity.length() > 30.0, "{}", racer.car.velocity.length());
    assert_eq!(racer.rescues, 0);
}

#[test]
fn no_ground_rises_through_a_garage_floor() {
    use apex::course::GARAGE;
    use apex::mesh::material as m;
    use glam::{Vec2, Vec3};
    use std::collections::HashMap;
    let height = |[a, b, c]: [Vec3; 3], p: Vec2| -> Option<f32> {
        let flat = |v: Vec3| Vec2::new(v.x, v.z);
        let area = (flat(b) - flat(a)).perp_dot(flat(c) - flat(a));
        let (v, w) = ((p - flat(a)).perp_dot(flat(c) - flat(a)) / area, (flat(b) - flat(a)).perp_dot(p - flat(a)) / area);
        (area.abs() > 1e-4 && v >= 0.0 && w >= 0.0 && v + w <= 1.0).then(|| a.y * (1.0 - v - w) + b.y * v + c.y * w)
    };
    let mut faults = Vec::new();
    for (id, _) in apex::course::BUNDLED {
        let track = Track::named(id).unwrap();
        let Some(pit) = &track.pit else { continue };
        let world = apex::world::World::build(&track);
        let mut cells: HashMap<(i32, i32), Vec<([Vec3; 3], bool)>> = HashMap::new();
        let start = track.at(pit.building_at_m).pos;
        let mut keep = |corners: [Vec3; 3], floor: bool| {
            if corners[0].distance(start) > pit.garages as f32 * GARAGE + 200.0 {
                return;
            }
            let low = corners[0].min(corners[1]).min(corners[2]) / 8.0;
            let high = corners[0].max(corners[1]).max(corners[2]) / 8.0;
            for x in low.x.floor() as i32..=high.x.floor() as i32 {
                for z in low.z.floor() as i32..=high.z.floor() as i32 {
                    cells.entry((x, z)).or_default().push((corners, floor));
                }
            }
        };
        for chunk in &world.ground {
            for t in chunk.indices.chunks(3) {
                keep([0, 1, 2].map(|k| chunk.vertices[t[k] as usize].pos.into()), false);
            }
        }
        for chunk in &world.props {
            for t in chunk.indices.chunks(3) {
                if chunk.vertices[t[0] as usize].material == m::FLOOR {
                    keep([0, 1, 2].map(|k| chunk.vertices[t[k] as usize].pos.into()), true);
                }
            }
        }
        let sign = if track.pit_side == 1 { 1.0 } else { -1.0 };
        let (mut seen, mut worst, mut count) = (0, (0.0, String::new()), 0);
        for bay in 0..pit.garages {
            let sample = track.at(pit.building_at_m + (bay as f32 + 0.5) * pit.bay_m);
            for depth in [0.6, 2.0, 4.0, 6.0, 8.0] {
                for across in [-0.37, 0.0, 0.37].map(|share| share * pit.bay_m) {
                    let p = sample.pos + sample.right * sign * (track.pit_wall + 17.0 + depth) + sample.tangent * across;
                    let p = Vec2::new(p.x, p.z);
                    let near = cells.get(&((p.x / 8.0).floor() as i32, (p.y / 8.0).floor() as i32)).into_iter().flatten();
                    let (floors, grounds): (Vec<_>, Vec<_>) = near.partition(|(_, floor)| *floor);
                    let Some(floor) = floors.iter().filter_map(|(t, _)| height(*t, p)).reduce(f32::min) else { continue };
                    seen += 1;
                    for ground in grounds.iter().filter_map(|(t, _)| height(*t, p)) {
                        if ground > floor && ground < floor + 3.2 {
                            count += 1;
                            if ground - floor > worst.0 {
                                worst = (ground - floor, format!("bay {bay} depth {depth} across {across}"));
                            }
                        }
                    }
                }
            }
        }
        assert!(seen > pit.garages * 8, "{id} {seen}");
        if count > 0 {
            faults.push(format!("{id}: {count} of {seen}, worst {:.2} m at {}", worst.0, worst.1));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_car_waiting_for_its_box_does_not_trap_the_car_in_front_of_it() {
    let track = Track::named("zandvoort").unwrap();
    let mut race = Race::new(&track, 8, None, 100.0, 4, 11);
    let mut held = [0.0f32; 8];
    let mut worst = 0.0f32;
    while race.phase() != Phase::Over {
        race.step(&track, Controls::default());
        for (racer, held) in race.racers.iter().zip(&mut held) {
            *held = if racer.service.is_some_and(|left| left <= 0.0) { *held + TICK } else { 0.0 };
            worst = worst.max(*held);
        }
    }
    assert!(race.racers.iter().any(|racer| racer.stops > 0));
    assert!(worst < 6.0, "{worst}");
}

#[test]
fn a_helped_player_never_stays_stuck_at_the_pit_entry() {
    let mut game = Game::on(Track::named("singapore").unwrap(), None);
    game.level = 60.0;
    game.set_aids(Aids::all());
    game.begin(22, 60.0, 3, 7, false);
    game.proceed();
    let held = Controls { throttle: 1.0, device: Device::Keys, ..Default::default() };
    let (mut still, mut longest) = (0, 0);
    for _ in 0..60 * 60 * 12 {
        game.advance(held, 1.0 / 60.0);
        let race = game.race.as_ref().unwrap();
        let own = &race.racers[race.player.unwrap()];
        if own.finish.is_some() || race.phase() == Phase::Over {
            break;
        }
        still = if race.green() > 8.0 && own.service.is_none() && own.car.velocity.length() < 1.0 { still + 1 } else { 0 };
        longest = longest.max(still);
        assert!(longest < 60 * 40, "stood still for 40 s at {:.0} m, {:.1} m aside", own.s, own.d);
    }
    let race = game.race.as_ref().unwrap();
    assert!(race.racers[race.player.unwrap()].finish.is_some());
}

#[test]
fn two_cars_turning_into_the_pits_side_by_side_do_not_wait_for_each_other() {
    let mut game = Game::on(Track::named("monza").unwrap(), None);
    game.level = 70.0;
    game.set_aids(Aids { auto: true, ..Aids::default() });
    game.begin(10, 70.0, 4, 7, false);
    let lane = game.track.lane.unwrap();
    let mut still = [0.0f32; 10];
    for _ in 0..30 * 400 {
        game.advance(Controls::default(), 1.0 / 30.0);
        let race = game.race.as_ref().unwrap();
        if race.phase() == Phase::Over {
            break;
        }
        for (racer, still) in race.racers.iter().zip(&mut still) {
            let waiting = racer.pitting && lane.along(racer.s) < 0.0 && racer.car.velocity.length() < 1.0;
            *still = if waiting { *still + 1.0 / 30.0 } else { 0.0 };
            assert!(*still < 5.0, "a car stood still before the pit lane at {:.0} m, {:.1} m aside", racer.s, racer.d);
        }
    }
    assert!(game.race.as_ref().unwrap().racers.iter().any(|racer| racer.stops > 0));
}

#[test]
fn a_finished_stop_in_a_busy_lane_is_let_out_within_a_few_seconds() {
    let worst: Vec<(u32, usize, f32)> = std::thread::scope(|scope| {
        let runs: Vec<_> = [1, 3, 4, 6]
            .map(|seed| {
                scope.spawn(move || {
                    let track = Track::named("monza").unwrap();
                    let mut race = Race::new(&track, 10, None, 70.0, 4, seed);
                    let mut held = [0.0f32; 10];
                    while race.phase() != Phase::Over {
                        race.step(&track, Controls::default());
                        for (racer, held) in race.racers.iter().zip(&mut held) {
                            *held = held.max(racer.service.map_or(0.0, |left| -left));
                        }
                    }
                    let (k, most) = held.into_iter().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
                    (seed, race.racers[k].stall, most)
                })
            })
            .into_iter()
            .collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    });
    println!("{worst:?}");
    assert!(worst.iter().all(|(_, _, held)| *held < 4.0), "{worst:?}");
}

#[test]
fn nobody_is_kept_long_in_the_first_box_of_a_busy_lane() {
    for seed in [1u32, 3, 4, 7] {
        let track = Track::named("bahrain").unwrap();
        let mut race = Race::new(&track, 22, None, 70.0, 4, seed);
        let mut longest = 0.0f32;
        while race.phase() != Phase::Over {
            race.step(&track, Controls::default());
            longest = race.racers.iter().filter_map(|racer| racer.service).fold(longest, |most, left| most.max(-left));
        }
        println!("seed {seed}: {longest:.1} s");
        assert!(longest < 5.0, "seed {seed}: {longest:.1} s after the wheels were on");
    }
}

#[test]
fn an_early_stop_makes_a_new_plan_for_the_laps_that_are_left() {
    let track = Track::named("spielberg").unwrap();
    std::thread::scope(|scope| {
        for (laps, start, plan, called) in [
            (30, Compound::Medium, vec![(12, Compound::Soft), (20, Compound::Medium)], None),
            (6, Compound::Medium, vec![(3, Compound::Soft)], Some(Compound::Medium)),
        ] {
            let track = &track;
            scope.spawn(move || {
                let mut race = Race::new(track, 2, Some(1), 60.0, laps, 3);
                race.drive_itself(true, |tune| std::sync::Arc::new(apex::rival::Course::new(track).ladder(tune)));
                race.fit(1, start);
                race.racers[1].plan = plan;
                let (mut longest, mut since, mut asked) = (0, (0, 0), false);
                for _ in 0..(laps as f32 * 110.0 / TICK) as usize {
                    if !asked && race.racers[1].distance > track.length {
                        asked = true;
                        race.call(Some(called.unwrap_or(Compound::Soft)));
                    }
                    race.step(track, Controls::default());
                    if race.racers[1].finish.is_some() {
                        break;
                    }
                    let racer = &race.racers[1];
                    if racer.stops != since.0 {
                        since = (racer.stops, racer.lap(track.length));
                    }
                    longest = longest.max(racer.lap(track.length) - since.1);
                }
                let racer = &race.racers[1];
                println!("{laps} laps: used {:?}, {longest} laps on one set, {:.0} s of penalties", racer.used, racer.conduct.penalty);
                assert!(racer.finish.is_some() && racer.used.iter().any(|used| *used != racer.used[0]), "{:?}", racer.used);
                assert!(longest <= 12, "{longest}");
            });
        }
    });
}

#[test]
fn a_released_car_never_blocks_the_pit_lane_behind_an_occupied_box() {
    let jobs: Vec<(&str, u32)> = ["silverstone", "montreal"].into_iter().flat_map(|name| (1..=4).map(move |seed| (name, seed))).collect();
    let watch = |name: &str, seed: u32| {
        let track = Track::named(name).unwrap();
        let lane = track.lane.unwrap();
        let mut race = Race::new(&track, 22, None, 60.0, 5, seed);
        let (mut still, mut stood, mut broken, mut worst) = ([0.0f32; 22], 0, 0, [0u8; 22]);
        while race.phase() != Phase::Over {
            race.step(&track, Controls::default());
            for (k, racer) in race.racers.iter().enumerate() {
                let halted = racer.pitting && racer.service.is_none() && racer.finish.is_none() && lane.holds(racer.s, racer.d) && racer.car.velocity.length() < 1.0;
                still[k] = if halted { still[k] + TICK } else { 0.0 };
                stood += (still[k] > 4.0 && still[k] <= 4.0 + TICK) as u32;
                let harm = racer.car.damage.wing + racer.car.damage.suspension;
                broken += (harm > worst[k] && lane.holds(racer.s, racer.d)) as u32;
                worst[k] = harm;
            }
        }
        println!("{name} {seed} stood {stood} broken {broken}");
        (stood, broken)
    };
    let found: Vec<(u32, u32)> = std::thread::scope(|scope| {
        let hands: Vec<_> = jobs.chunks(2).map(|part| scope.spawn(|| part.iter().map(|(name, seed)| watch(name, *seed)).collect::<Vec<_>>())).collect();
        hands.into_iter().flat_map(|hand| hand.join().unwrap()).collect()
    });
    let (stood, broken) = found.iter().fold((0, 0), |sum, one| (sum.0 + one.0, sum.1 + one.1));
    assert!(stood <= 1 && broken <= 1, "stood {stood} broken {broken}");
}

#[test]
fn every_team_stops_in_front_of_its_own_garage() {
    for (id, _) in apex::course::BUNDLED {
        let track = Track::named(id).unwrap();
        let (Some(lane), Some(pit)) = (track.lane, track.pit.as_ref()) else { continue };
        let teams = 11;
        for stall in 0..2 * teams {
            let (team, seat) = (stall / 2, stall % 2);
            let spare = pit.garages - teams * 4;
            let bay = if lane.side == 1 { spare + (teams - 1 - team) * 4 } else { team * 4 } + 2 * seat;
            let (from, to) = (lane.building.0 + bay as f32 * pit.bay_m, lane.building.0 + (bay + 2) as f32 * pit.bay_m);
            let place = lane.stall(stall).0;
            assert!((from + 2.0..to - 2.0).contains(&place), "{id} stall {stall}: {place} is not in {from}..{to}");
            assert!(place > lane.walled.0 + 23.0 && place < lane.walled.1 - 13.0, "{id} stall {stall}: {place} in {:?}", lane.walled);
        }
    }
}

#[test]
fn nobody_queues_behind_a_car_that_slid_off_on_the_other_side() {
    let track = Track::named("aurora_speedway").unwrap();
    let lane = track.lane.clone().unwrap();
    let mut race = Race::new(&track, 2, None, 60.0, 5, 3);
    let order = race.order();
    let (stray, own) = (order[0], order[1]);
    for k in 0..2 {
        race.racers[k].plan = vec![(1, apex::tyres::Compound::Hard)];
    }
    while !race.racers[own].pitting || lane.along(race.racers[own].s) < -120.0 {
        race.step(&track, Controls::default());
        assert!(race.clock < 200.0, "nobody came in");
    }
    let away = -lane.stall(0).1.signum() * (track.half_width + 20.0);
    let s = lane.at(42.0);
    let mut slowest = f32::MAX;
    while lane.along(race.racers[own].s) < lane.walled.0 {
        let distance = race.racers[own].distance + 100.0;
        let racer = &mut race.racers[stray];
        (racer.car, racer.s, racer.d, racer.distance, racer.pitting) = (Car::on_grid(&track, s, away), s, away, distance, true);
        race.step(&track, Controls::default());
        slowest = slowest.min(race.racers[own].car.velocity.length());
        assert!(slowest > 5.0, "stopped {} m before the lane", lane.walled.0 - lane.along(race.racers[own].s));
    }
    println!("{slowest}");
}

#[test]
fn cars_stay_on_the_road_on_their_way_into_the_pits() {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let wide = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| while let Some(id) = BUNDLED.get(next.fetch_add(1, std::sync::atomic::Ordering::SeqCst)).map(|circuit| circuit.0) {
                let track = Track::named(id).unwrap();
                let lane = track.lane.unwrap();
                let mut race = Race::new(&track, 2, None, 100.0, 4, 3);
                let mut out = 0.0f32;
                let (mut from, mut took) = (None, 0.0);
                while race.phase() != Phase::Over && race.clock < 500.0 {
                    race.step(&track, Controls::default());
                    let racer = &race.racers[0];
                    let along = lane.along(racer.s);
                    if racer.pitting && !racer.served && (-120.0..60.0f32.min(lane.walled.0)).contains(&along) {
                        let from = *from.get_or_insert(race.clock);
                        took = race.clock - from;
                        let to = lane.path(along, track.at(racer.s).line, track.half_width, None);
                        out = out.max((racer.d.abs() - track.half_width.max(to.abs())).min((racer.d - to).abs()));
                    }
                }
                println!("{id} {out:.1} m in {took:.1} s, stops {}", race.racers[0].stops);
                assert!(race.racers[0].stops > 0, "{id}");
                if out > 0.5 {
                    wide.lock().unwrap().push((id, out));
                }
            });
        }
    });
    let wide = wide.into_inner().unwrap();
    assert!(wide.is_empty(), "{wide:?}");
}

#[test]
fn letting_go_of_the_brake_while_reversing_stops_the_car_in_its_box() {
    use apex::sim::Controls;
    for past in [5.0, 9.0] {
        let mut game = apex::game::Game::on(Track::named("monza").unwrap(), None);
        game.set_aids(Aids { pits: false, ..Aids::default() });
        game.begin(2, 40.0, 5, 3, false);
        game.proceed();
        while game.race.as_ref().unwrap().green() < 12.0 {
            game.advance(Default::default(), 1.0 / 60.0);
        }
        let track = Track::named("monza").unwrap();
        let lane = track.lane.as_ref().unwrap();
        let race = game.race.as_mut().unwrap();
        let player = race.player.unwrap();
        let (place, d) = lane.stall(race.racers[player].stall);
        let s = lane.at(place + past);
        race.racers[player].put(&track, s, d);
        race.racers[player].car.roll(0.0);
        (race.racers[player].s, race.racers[player].d, race.racers[player].pitting) = (s, d, true);
        game.advance(Default::default(), 1.0 / 60.0);
        let miss = |game: &apex::game::Game| lane.along(game.race.as_ref().unwrap().racers[player].s) - place;
        let mut waited = 0.0;
        while miss(&game) > 2.0 && waited < 12.0 {
            game.advance(Controls { brake: 1.0, ..Default::default() }, 1.0 / 60.0);
            waited += 1.0 / 60.0;
        }
        assert!(miss(&game) <= 2.0, "{past} m past: still {:.1} m away", miss(&game));
        let served = (0..180).any(|_| {
            game.advance(Controls::default(), 1.0 / 60.0);
            game.race.as_ref().unwrap().racers[player].service.is_some()
        });
        assert!(served, "{past} m past: rolled to {:.1} m", miss(&game));
    }
}
