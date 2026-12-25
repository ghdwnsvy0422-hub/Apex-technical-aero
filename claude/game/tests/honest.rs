use apex::assist::Aids;
use apex::game::Game;
use apex::phantom::Reference;
use apex::race::{Phase, Race};
use apex::sim::Controls;
use apex::track::Track;
use apex::tyres::Compound;
use glam::Quat;

fn pushing() -> Controls {
    Controls { throttle: 1.0, ..Controls::default() }
}

fn together<const N: usize>(circuits: [&'static str; N], check: impl Fn(&'static str) + Sync) {
    let check = &check;
    std::thread::scope(|scope| circuits.map(|id| scope.spawn(move || check(id))).map(|job| job.join().unwrap()));
}

fn led(id: &str, cars: usize, laps: u32, seed: u32) -> Game {
    let mut game = Game::on(Track::named(id).unwrap(), None);
    game.set_aids(Aids::all());
    game.line_up(cars, 60.0, laps, seed);
    game
}

#[test]
fn every_aid_together_keeps_the_slow_speed_on_the_way_to_an_early_stop() {
    together(["monza", "spa", "bahrain", "austin"], |id| {
        let mut game = led(id, 8, 4, 3);
        let length = game.track.length;
        game.race.as_mut().unwrap().break_down(2, length * 0.8);
        let mut stopped_early = false;
        for _ in 0..500 * 30 {
            game.advance(pushing(), 1.0 / 30.0);
            let race = game.race.as_ref().unwrap();
            let own = &race.racers[race.player.unwrap()];
            stopped_early |= race.neutral().is_some() && own.pitting;
            if own.finish.is_some() || race.phase() == Phase::Over {
                break;
            }
        }
        let race = game.race.as_ref().unwrap();
        let own = &race.racers[race.player.unwrap()];
        println!("{id} {} s, early {stopped_early}", own.conduct.penalty);
        assert_eq!(own.conduct.penalty, 0.0, "{id}");
    });
}

#[test]
fn a_lap_is_counted_at_the_painted_line_however_long_the_race_is() {
    together(["austin", "spa", "jeddah"], |id| {
        let track = Track::named(id).unwrap();
        let mut race = Race::new(&track, 2, None, 80.0, 5, 3);
        while race.phase() != Phase::Over {
            race.step(&track, Controls::default());
            for racer in &race.racers {
                let off = (racer.distance - racer.s + track.length * 1.5).rem_euclid(track.length) - track.length * 0.5;
                assert!(off.abs() < 0.5, "{id} {off} m off after {} m", racer.distance);
            }
        }
    });
}

#[test]
fn a_saved_lap_survives_a_start_with_the_car_driving_itself() {
    let track = Track::named("spielberg").unwrap();
    let saved = Reference { length: track.length, marks: (0..200).map(|k| k as f32 * 0.3).collect(), trail: Vec::new(), wheels: Vec::new() };
    let goal = saved.marks.last().copied();
    let mut game = Game::on(track, None);
    game.set_aids(Aids { auto: true, ..Aids::default() });
    game.recall(saved);
    game.set_aids(Aids::default());
    assert_eq!(game.timer.goal(), goal);
}

#[test]
fn a_corner_cut_as_a_ghost_does_not_make_a_best_lap() {
    let track = Track::named("monza").unwrap();
    let mut race = Race::new(&track, 2, Some(0), 60.0, 3, 1);
    while race.phase() == Phase::Grid {
        race.step(&track, Controls::default());
    }
    race.racers[0].clean = true;
    race.racers[0].ghost = 4.0;
    let s = race.racers[0].s;
    let away = [-1.0, 1.0].into_iter().find(|side| {
        let sample = track.at(s);
        let at = sample.pos + sample.right * (side * (track.half_width + 4.0));
        track.is_outside(&track.locate(at.x, at.z, None))
    }).unwrap();
    race.racers[0].put(&track, s, away * (track.half_width + 4.0));
    for _ in 0..12 {
        race.step(&track, Controls::default());
    }
    assert!(track.is_outside(&track.locate(race.racers[0].car.position.x, race.racers[0].car.position.z, None)));
    assert!(!race.racers[0].clean);
}

#[test]
fn a_car_led_by_every_aid_is_put_back_when_it_can_not_move() {
    let mut game = led("monaco", 1, 3, 1);
    while game.race.as_ref().unwrap().phase() == Phase::Grid {
        game.advance(pushing(), 1.0 / 30.0);
    }
    let (s, length) = (1260.0, game.track.length);
    let wall = game.track.at(s).barrier[1];
    let race = game.race.as_mut().unwrap();
    race.racers[0].put(&game.track, s, wall - 2.6);
    race.racers[0].car.rotation = Quat::from_rotation_y(-1.4) * race.racers[0].car.rotation;
    game.car = game.race.as_ref().unwrap().racers[0].car.clone();
    let mut furthest = 0.0f32;
    for _ in 0..40 * 30 {
        game.advance(pushing(), 1.0 / 30.0);
        let along = (game.race.as_ref().unwrap().racers[0].s - s + length * 0.5).rem_euclid(length) - length * 0.5;
        furthest = furthest.max(along);
    }
    println!("went {furthest} m, rescues {}", game.race.as_ref().unwrap().racers[0].rescues);
    assert!(furthest > 60.0, "{furthest}");
}

#[test]
fn a_planned_second_stop_is_kept_when_the_aids_change_after_the_first() {
    let track = Track::named("spielberg").unwrap();
    let plan = (0..60).find_map(|seed| {
        let mut other = Race::new(&track, 4, Some(0), 60.0, 60, seed);
        other.lead_to_the_pits(true, true);
        (other.racers[0].plan.len() == 2).then_some(other)
    });
    let mut race = plan.expect("a plan with two stops");
    race.racers[0].stops = 1;
    race.lead_to_the_pits(false, false);
    race.lead_to_the_pits(true, true);
    assert_eq!(race.racers[0].plan.len(), 1);
}

#[test]
fn a_stop_called_off_before_the_pit_entry_is_not_made() {
    let mut game = led("monza", 1, 3, 1);
    game.race.as_mut().unwrap().racers[0].plan.clear();
    game.race.as_mut().unwrap().call(Some(Compound::Hard));
    while !game.race.as_ref().unwrap().racers[0].pitting {
        game.advance(pushing(), 1.0 / 60.0);
    }
    let race = game.race.as_mut().unwrap();
    race.call(None);
    race.step(&game.track, pushing());
    println!("damaged {}", race.racers[0].car.damage.is_serious());
    assert!(!race.racers[0].pitting);
}

#[test]
fn leaving_after_the_flag_does_not_make_anyone_wait_for_the_last_car() {
    let track = Track::named("spielberg").unwrap();
    let mut race = Race::new(&track, 12, Some(0), 50.0, 2, 4);
    race.racers[11].put(&track, track.length * 0.4, 0.0);
    while race.phase() == Phase::Grid {
        race.step(&track, Controls::default());
    }
    while race.racers.iter().filter(|racer| racer.finish.is_some()).count() < 2 {
        race.step(&track, Controls::default());
    }
    race.racers[0].finish = Some(race.clock - race.hold());
    let before = race.clock;
    race.conclude(&track);
    assert!(race.clock - before < 13.0, "{}", race.clock - before);
    assert_eq!(race.phase(), Phase::Over);
    let order = race.order();
    let settled: Vec<f32> = order.iter().filter_map(|k| race.racers[*k].finish).collect();
    println!("{settled:?}");
    assert!(settled.len() >= 11 && settled.iter().all(|time| time.is_finite() && *time < 400.0));
}

#[test]
fn a_rival_still_running_at_the_end_also_pays_for_using_one_tyre() {
    let track = Track::named("spielberg").unwrap();
    let mut race = Race::new(&track, 4, Some(0), 50.0, 5, 4);
    while race.racers[0].finish.is_none() && race.clock < 700.0 {
        race.step(&track, Controls::default());
        if race.phase() != Phase::Grid && race.clock > 20.0 && race.racers[0].rival.is_none() {
            race.racers[0].finish = race.racers[1].finish.map(|time| time + 1.0);
        }
    }
    let late = &mut race.racers[2];
    late.put(&track, track.length * 0.4, 0.0);
    (late.distance, late.finish, late.used) = (track.length * 4.4, None, vec![late.car.tyres.compound]);
    late.conduct.penalty = 0.0;
    race.conclude(&track);
    assert!(race.racers[2].finish.is_some());
    assert_eq!(race.racers[2].conduct.penalty, 30.0);
}

#[test]
fn a_pause_on_the_way_in_does_not_leave_the_car_in_one_gear() {
    let mut game = Game::on(Track::named("spielberg").unwrap(), None);
    let aids = Aids { gears: false, ..Aids::default() };
    game.set_aids(aids);
    game.line_up(1, 60.0, 1, 1);
    let race = game.race.as_mut().unwrap();
    while race.phase() == Phase::Grid {
        race.step(&game.track, Controls::default());
    }
    race.racers[0].distance = game.track.length * 2.0;
    race.step(&game.track, Controls::default());
    assert!(race.racers[0].finish.is_some() && !race.racers[0].car.manual);
    game.set_aids(aids);
    assert!(!game.race.as_ref().unwrap().racers[0].car.manual);
}

#[test]
fn the_brake_aid_also_sees_a_slow_car_ahead() {
    together(["monza", "bahrain", "austin"], |id| {
        let mut game = Game::on(Track::named(id).unwrap(), None);
        game.set_aids(Aids { brake: true, steer: true, ..Aids::default() });
        game.line_up(2, 60.0, 3, 3);
        while game.race.as_ref().unwrap().phase() == Phase::Grid {
            game.advance(Controls::default(), 1.0 / 30.0);
        }
        let race = game.race.as_mut().unwrap();
        for (k, racer) in race.racers.iter_mut().enumerate() {
            racer.put(&game.track, if Some(k) == race.player { 20.0 } else { 140.0 }, 0.0);
        }
        let mut hardest = 0.0f32;
        let mut nearest = f32::MAX;
        for _ in 0..30 * 25 {
            let race = game.race.as_mut().unwrap();
            let player = race.player.unwrap();
            let other = 1 - player;
            let speed = race.racers[other].car.velocity.length();
            if speed > 20.0 {
                race.racers[other].car.velocity *= 20.0 / speed;
            }
            game.advance(pushing(), 1.0 / 30.0);
            let race = game.race.as_ref().unwrap();
            hardest = hardest.max(race.racers[player].car.impact);
            nearest = nearest.min(race.racers[other].distance - race.racers[player].distance);
        }
        println!("{id} hardest {hardest} nearest {nearest}");
        assert!(hardest < 3.0, "{id} {hardest}");
        assert!(nearest < 15.0, "{id} never came close: {nearest}");
    });
}

#[test]
fn a_called_stop_is_made_with_only_the_steering_aid_on() {
    together(["bahrain", "monza", "monaco", "spa"], |id| {
        let mut game = Game::on(Track::named(id).unwrap(), None);
        game.set_aids(Aids { steer: true, ..Aids::none() });
        game.line_up(2, 0.0, 5, 1);
        while game.race.as_ref().unwrap().phase() == Phase::Grid {
            game.advance(Controls::default(), 1.0 / 30.0);
        }
        game.approach_the_pits();
        game.call_pit();
        for _ in 0..30 * 45 {
            game.advance(Controls { throttle: 0.6, ..Controls::default() }, 1.0 / 30.0);
        }
        let race = game.race.as_ref().unwrap();
        assert_eq!(race.racers[race.player.unwrap()].stops, 1, "{id}");
    });
}
