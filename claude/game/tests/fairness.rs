use apex::game::Game;
use apex::pits::SERVICE;
use apex::profile::Profile;
use apex::race::{Phase, Race};
use apex::rival::Ladder;
use apex::rules::{Conduct, Verdict, PENALTY};
use apex::sim::{Car, Controls, TICK};
use apex::store::Store;
use apex::track::Track;
use apex::tyres::Compound;

fn green(track: &Track, cars: usize, player: Option<usize>, level: f32, laps: u32) -> Race {
    let mut race = Race::new(track, cars, player, level, laps, 3);
    while race.phase() == Phase::Grid {
        race.step(track, Controls::default());
    }
    race
}

fn levels(race: &Race) -> Vec<f32> {
    race.racers.iter().filter_map(|racer| racer.rival.as_ref()).map(|rival| rival.pace.difficulty).collect()
}

fn move_to(race: &mut Race, track: &Track, k: usize, distance: f32, speed: f32) {
    let s = distance.rem_euclid(track.length);
    let racer = &mut race.racers[k];
    racer.put(track, s, track.at(s).line);
    racer.car.roll(speed);
    (racer.s, racer.distance) = (s, distance);
}

#[test]
fn every_field_size_has_a_spread_of_skill() {
    let track = Track::aurora();
    for count in 2..=22 {
        let mut found = levels(&Race::new(&track, count, Some(count - 1), 60.0, 3, 5));
        found.sort_by(f32::total_cmp);
        found.dedup();
        assert_eq!(found.len(), count - 1, "{count} {found:?}");
    }
}

#[test]
fn nudging_the_level_and_back_keeps_every_rival_as_it_was() {
    let track = Track::aurora();
    let mut race = Race::new(&track, 8, Some(7), 60.0, 3, 5);
    let before = levels(&race);
    race.set_difficulty(65.0);
    assert!(levels(&race).iter().zip(&before).all(|(now, old)| (now - old - 5.0).abs() < 1e-3));
    race.set_difficulty(60.0);
    assert_eq!(levels(&race), before);
}

#[test]
fn skipping_to_the_result_gives_the_result_that_watching_gives() {
    let track = Track::aurora();
    let result = |skip: bool| {
        let mut race = green(&track, 8, Some(7), 40.0, 2);
        for k in 0..8 {
            let distance = if k == 7 { track.length * 2.0 - 60.0 } else { track.length * 2.0 - 300.0 - k as f32 * 90.0 };
            move_to(&mut race, &track, k, distance, 50.0);
        }
        while race.phase() != Phase::Over {
            race.step(&track, Controls::default());
            if skip && race.is_done() {
                race.conclude(&track);
            }
        }
        (race.order(), race.racers.iter().map(|racer| racer.finish.unwrap()).collect::<Vec<_>>())
    };
    let (watched, skipped) = (result(false), result(true));
    assert_eq!(watched.0, skipped.0);
    for (a, b) in watched.1.iter().zip(&skipped.1) {
        assert!((a - b).abs() < 0.02, "{watched:?} {skipped:?}");
    }
}

#[test]
fn everybody_is_classified_when_the_leader_laps_the_field() {
    let track = Track::named("spa").unwrap();
    let mut race = green(&track, 4, Some(3), 60.0, 3);
    for (k, behind) in [40.0, 5000.0, track.length + 5000.0, track.length + 300.0].into_iter().enumerate() {
        move_to(&mut race, &track, k, track.length * 3.0 - behind, 50.0);
    }
    race.racers[3].rival = Some(apex::rival::Rival::new(std::sync::Arc::new(race.ladder.pace(40.0)), 3));
    while race.phase() != Phase::Over {
        race.step(&track, Controls::default());
    }
    assert!(race.racers.iter().all(|racer| racer.finish.is_some()));
    assert_eq!(race.racers.iter().map(|racer| racer.lapped).collect::<Vec<_>>(), [0, 0, 1, 1]);
    assert_eq!(race.order(), [0, 1, 3, 2]);
}

#[test]
fn the_crew_fits_a_compound_that_satisfies_the_rules_when_nobody_called() {
    let track = Track::named("spielberg").unwrap();
    for start in Compound::ALL {
        let mut race = green(&track, 1, Some(0), 60.0, 5);
        race.fit(0, start);
        assert_ne!(race.advised(0), start);
        let lane = track.lane.unwrap();
        let (along, d) = lane.stall(race.racers[0].stall);
        race.racers[0].put(&track, lane.at(along), d);
        (race.racers[0].s, race.racers[0].d) = (lane.at(along), d);
        race.racers[0].distance = track.length * 2.0 + lane.at(along);
        let advised = race.advised(0);
        for _ in 0..((SERVICE + 1.0) / TICK) as usize {
            race.step(&track, Controls { brake: 1.0, ..Default::default() });
        }
        assert_eq!(race.racers[0].used, [start, advised]);
    }
}

#[test]
fn the_first_press_of_the_pit_key_asks_for_the_advised_compound() {
    let mut game = Game::on(Track::named("monza").unwrap(), None);
    game.line_up(4, 60.0, 5, 1);
    while game.race.as_ref().unwrap().phase() == Phase::Grid {
        game.advance(Controls::default(), 0.1);
    }
    let advised = game.race.as_ref().unwrap().advised(3);
    let calls: Vec<_> = (0..4).map(|_| game.call_pit()).collect();
    assert_eq!(calls[0], Some(advised));
    assert_ne!(advised, Compound::Soft);
    assert_eq!(calls[3], None);
    assert!(Compound::ALL.iter().all(|compound| calls.contains(&Some(*compound))));
}

fn chicane(track: &Track, ladder: &Ladder) -> (f32, f32, f32) {
    let usual = |a: f32, b: f32| ((b - a) / 2.0) as usize;
    let mut best = (0.0, 0.0, 0.0);
    for k in 0..(track.length / 10.0) as usize {
        let a = k as f32 * 10.0;
        for long in [120.0, 160.0, 200.0, 240.0] {
            let b = a + long;
            let time: f32 = (0..usual(a, b)).map(|k| 2.0 / ladder.fastest(a + k as f32 * 2.0)).sum();
            let (from, to) = (track.at(a).pos, track.at(b).pos);
            let mut hint = track.sample_at(a).0;
            let clear = (1..60).all(|k| {
                let p = from.lerp(to, k as f32 / 60.0);
                let place = track.locate(p.x, p.z, Some(hint));
                hint = place.index;
                let sample = track.at(place.s);
                place.d.abs() < sample.barrier[(place.d > 0.0) as usize] - 2.0
            });
            let saved = time - from.distance(to) / 70.0;
            if clear && saved > best.2 && a > 800.0 {
                best = (a, b, saved);
            }
        }
    }
    best
}

#[test]
fn cutting_a_chicane_costs_more_than_it_saves() {
    for id in ["monza", "montreal", "mexico"] {
        let track = Track::named(id).unwrap();
        let mut race = green(&track, 1, Some(0), 60.0, 5);
        let (a, b, saved) = chicane(&track, &race.ladder);
        let (from, to) = (track.at(a).pos, track.at(b).pos);
        let heading = (to - from).with_y(0.0).normalize();
        race.racers[0].put(&track, a, 0.0);
        race.racers[0].ghost = 0.0;
        (race.racers[0].s, race.racers[0].d) = (a, 0.0);
        let mut car: Car = race.racers[0].car.clone();
        for k in 0..((from.distance(to) / 70.0 + 0.6) / TICK) as usize {
            let gone = k as f32 * 70.0 * TICK;
            let flat = from + heading * gone;
            let place = track.locate(flat.x, flat.z, Some(race.racers[0].car.track_index()));
            if gone > from.distance(to) {
                car = race.racers[0].car.clone();
                car = car.placed(&track, place.s, 0.0);
            } else {
                car.position = flat.with_y(track.ground(flat.x, flat.z, None).0 + 0.3);
            }
            car.velocity = heading * 70.0;
            car.spin = glam::Vec3::ZERO;
            race.racers[0].car.position = car.position;
            race.racers[0].car.velocity = car.velocity;
            race.racers[0].car.spin = car.spin;
            race.step(&track, Controls::default());
        }
        let conduct = &race.racers[0].conduct;
        println!("{id} {a}..{b} saved {saved:.2} penalty {} {:?}", conduct.penalty, conduct.last);
        assert!(saved > 1.0 && conduct.penalty >= PENALTY, "{id}");
        assert!(matches!(conduct.last, Some((Verdict::Gained(_), _))), "{id} {:?}", conduct.last);
    }
}

#[test]
fn running_wide_and_losing_time_is_only_a_warning() {
    let mut conduct = Conduct::default();
    for _ in 0..240 {
        conduct.advance(true, 40.0, 40.0, TICK * 0.9);
    }
    conduct.advance(false, 40.0, 40.0, TICK);
    assert_eq!((conduct.penalty, conduct.warnings), (0.0, 1));
}

#[test]
fn hitting_a_car_is_judged_by_how_fast_and_from_where() {
    let hit = |closing: f32, brake: f32, overlap: f32| {
        let mut conduct = Conduct::default();
        conduct.rammed(closing, brake, 40.0, overlap);
        conduct.penalty
    };
    assert_eq!(hit(3.0, 0.0, 0.0), 0.0);
    assert_eq!(hit(9.0, 0.0, 0.0), PENALTY);
    assert_eq!(hit(9.0, 1.0, 0.0), 0.0);
    assert_eq!(hit(13.0, 1.0, 0.0), PENALTY);
    assert_eq!(hit(25.0, 0.3, 0.0), PENALTY * 2.0);
    assert_eq!(hit(13.0, 1.0, 0.8), 0.0);
}

#[test]
fn one_bad_value_does_not_erase_the_whole_record() {
    let folder = std::env::temp_dir().join(format!("apex_lenient_{}", std::process::id()));
    let store = Store::at(folder.clone());
    let mut profile = Profile::default();
    profile.lap("monza", 81.5);
    profile.save(&store).unwrap();
    let path = folder.join("profile.json");
    let mut value: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    value["rating"] = serde_json::json!("broken");
    value["unknown"] = serde_json::json!(3);
    std::fs::write(&path, value.to_string()).unwrap();
    let loaded = Profile::load(&store);
    assert_eq!(loaded.circuits, profile.circuits);
    assert_eq!(loaded.rating, Profile::default().rating);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn rolling_back_over_the_line_is_not_a_new_lap() {
    let track = Track::aurora();
    let mut race = green(&track, 2, Some(1), 40.0, 5);
    let tank = race.racers[1].car.boost;
    move_to(&mut race, &track, 1, track.length - 20.0, 30.0);
    let roll = |race: &mut Race, speed: f32, until: &dyn Fn(f32) -> bool| {
        while !until(race.racers[1].distance / track.length) {
            let s = (race.racers[1].s + speed * TICK).rem_euclid(track.length);
            race.racers[1].put(&track, s, track.at(s).line);
            race.step(&track, Controls::default());
        }
    };
    roll(&mut race, 30.0, &|laps| laps > 1.003);
    race.racers[1].car.boost = 0.0;
    move_to(&mut race, &track, 1, track.length - 4.0, 0.0);
    for _ in 0..600 {
        race.racers[1].car.roll(0.0);
        race.step(&track, Controls::default());
    }
    roll(&mut race, 30.0, &|laps| laps > 1.003);
    assert_eq!(race.racers[1].best, None);
    assert!(tank > 0.0 && race.racers[1].car.boost < 1e-3, "{}", race.racers[1].car.boost);
    roll(&mut race, 90.0, &|laps| laps > 2.001);
    assert!(race.racers[1].best.is_some_and(|best| best > track.length / 100.0), "{:?}", race.racers[1].best);
}

fn over(game: &mut Game) {
    let race = game.race.as_mut().unwrap();
    while race.phase() == Phase::Grid {
        race.step(&game.track, Controls::default());
    }
    for k in 0..race.racers.len() {
        move_to(race, &game.track, k, game.track.length * 3.0 - 15.0 - k as f32 * 12.0, 50.0);
    }
    while race.phase() != Phase::Over {
        race.step(&game.track, Controls { throttle: 0.5, ..Default::default() });
    }
}

#[test]
fn a_rival_gets_away_from_behind_a_car_that_does_not_start() {
    for id in ["monza", "monaco"] {
        let track = Track::named(id).unwrap();
        let mut race = Race::new(&track, 4, Some(0), 60.0, 5, 3);
        while race.green() < 25.0 {
            race.step(&track, Controls::default());
        }
        let far: Vec<f32> = race.racers.iter().map(|racer| racer.distance).collect();
        assert!(far[1..].iter().all(|distance| *distance > 200.0), "{id} {far:?}");
    }
}

#[test]
fn a_reward_follows_the_easiest_level_of_the_race() {
    let mut game = Game::on(Track::aurora(), None);
    game.begin(4, 30.0, 3, 1, false);
    game.set_level(10.0);
    game.set_level(100.0);
    game.proceed();
    over(&mut game);
    assert_eq!(game.outcome().unwrap().level, 10.0);
    game.begin(4, 60.0, 3, 1, false);
    game.proceed();
    over(&mut game);
    assert_eq!(game.outcome().unwrap().level, 60.0);
}

#[test]
fn a_result_is_settled_as_soon_as_the_player_has_finished() {
    let mut game = Game::on(Track::aurora(), None);
    game.begin(4, 30.0, 3, 1, false);
    game.proceed();
    assert!(!game.settle() && game.outcome().is_none());
    let length = game.track.length;
    let race = game.race.as_mut().unwrap();
    while race.phase() == Phase::Grid {
        race.step(&game.track, Controls::default());
    }
    for (k, back) in [(3, 20.0), (0, 200.0), (1, 300.0), (2, 400.0)] {
        move_to(race, &game.track, k, length * 3.0 - back, 60.0);
    }
    while !race.is_done() {
        race.step(&game.track, Controls { throttle: 1.0, ..Default::default() });
    }
    assert!(race.phase() != Phase::Over);
    assert!(game.settle());
    assert_eq!(game.outcome().unwrap().place, 1);
    assert!(!game.settle());
}

#[test]
fn nobody_is_hit_in_the_pit_lane() {
    let counts: Vec<(String, usize)> = std::thread::scope(|scope| {
        let runs: Vec<_> = [("bahrain", 22, 1), ("jeddah", 12, 2), ("monza", 22, 3), ("silverstone", 22, 4)]
            .map(|(id, cars, seed)| {
                scope.spawn(move || {
                    let track = Track::named(id).unwrap();
                    let lane = track.lane.unwrap();
                    let mut race = Race::new(&track, cars, None, 70.0, 5, seed);
                    let mut harm: Vec<f32> = vec![0.0; cars];
                    let mut hits = 0;
                    while race.phase() != Phase::Over && race.racers.iter().any(|racer| racer.stops == 0 && racer.finish.is_none() || racer.pitting) {
                        race.step(&track, Controls::default());
                        for (k, racer) in race.racers.iter().enumerate() {
                            let now = racer.car.damage.repair();
                            hits += (now > harm[k] + 1e-3 && lane.holds(racer.s, racer.d)) as usize;
                            harm[k] = now;
                        }
                    }
                    (format!("{id} {cars}"), hits)
                })
            })
            .into_iter()
            .collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    });
    assert!(counts.iter().map(|(_, hits)| hits).sum::<usize>() <= 1, "{counts:?}");
    println!("{counts:?}");
}
