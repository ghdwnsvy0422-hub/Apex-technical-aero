use apex::race::{slot, Kind, Phase, Race};
use apex::report::{corners, report, Tip, Trace};
use apex::sim::{Car, Controls, TICK};
use apex::track::Track;
use apex::tyres::Compound;

fn finish(race: &mut Race, track: &Track, limit: f32) {
    while race.phase() != Phase::Over {
        race.step(track, Controls::default());
        assert!(race.clock < limit);
    }
}

#[test]
fn one_flying_lap_sets_the_grid() {
    let track = Track::named("spielberg").unwrap();
    let mut session = Race::qualifying(&track, 6, None, 90.0, 5);
    assert!(session.kind == Kind::Qualifying && session.phase() == Phase::Green);
    assert!(session.racers.iter().all(|r| r.car.velocity.length() > 20.0 && r.car.tyres.compound == Compound::Soft));
    finish(&mut session, &track, 130.0);
    let order = session.order();
    let times: Vec<f32> = order.iter().map(|k| session.racers[*k].finish.unwrap()).collect();
    println!("{times:?}");
    assert!(times.windows(2).all(|w| w[0] <= w[1]));
    assert!(times[0] > 58.0 && times[5] < times[0] * 1.05);
    assert!(session.racers.iter().all(|r| r.splits.iter().all(|split| split.is_some())));
    for racer in &session.racers {
        assert!((racer.splits.iter().flatten().sum::<f32>() - racer.finish.unwrap()).abs() < 0.02);
    }
    let race = session.grid(&track, 5);
    assert_eq!(race.order(), order);
    for (place, k) in order.iter().enumerate() {
        let (s, d) = slot(&track, place);
        assert!((race.racers[*k].s - s).abs() < 0.1 && (race.racers[*k].d - d).abs() < 0.1);
    }
    assert!(race.kind == Kind::Race && race.phase() == Phase::Grid && race.laps == 5);
}

#[test]
fn qualifying_cars_pass_through_each_other() {
    let track = Track::aurora();
    let mut session = Race::qualifying(&track, 4, None, 80.0, 2);
    for racer in &mut session.racers {
        racer.put(&track, 400.0, 0.0);
    }
    for _ in 0..480 {
        session.step(&track, Controls::default());
        assert!(session.bump == 0.0 && session.racers.iter().all(|r| r.car.impact == 0.0));
    }
}

#[test]
fn no_time_means_the_back_of_the_grid() {
    let track = Track::aurora();
    let mut session = Race::qualifying(&track, 3, Some(1), 60.0, 2);
    finish(&mut session, &track, 200.0);
    assert!(session.racers[1].finish.is_none());
    assert_eq!(session.order()[2], 1);
    assert_eq!(session.grid(&track, 3).order()[2], 1);
}

#[test]
fn cutting_the_track_in_qualifying_costs_time_at_once() {
    let track = Track::named("spielberg").unwrap();
    let mut session = Race::qualifying(&track, 1, Some(0), 80.0, 2);
    session.racers[0].put(&track, 900.0, track.half_width + 3.2);
    session.racers[0].car.velocity = session.racers[0].car.forward() * 40.0;
    for _ in 0..120 {
        session.step(&track, Controls::default());
    }
    assert!((0.5..3.0).contains(&session.racers[0].conduct.penalty));
}

#[test]
fn the_grid_waits_for_a_tyre_choice_and_can_be_skipped() {
    let track = Track::aurora();
    let mut race = Race::new(&track, 2, Some(1), 60.0, 3, 1);
    race.prepare(15.0);
    let until_lights = |race: &mut Race| {
        while race.lights() < 1.0 {
            race.step(&track, Controls::default());
        }
        race.clock
    };
    assert!((until_lights(&mut race) - 16.0).abs() < 0.1);
    let mut hasty = Race::new(&track, 2, Some(1), 60.0, 3, 1);
    hasty.prepare(15.0);
    for _ in 0..(2.0 / TICK) as usize {
        hasty.step(&track, Controls::default());
    }
    assert!((hasty.waiting().unwrap() - 13.0).abs() < 0.1);
    hasty.skip();
    assert!((until_lights(&mut hasty) - 3.0).abs() < 0.1);
    assert_eq!(hasty.waiting(), None);
}

#[test]
fn corners_cover_the_lap_once() {
    for (name, few, many) in [("monza", 6, 13), ("monaco", 10, 20), ("spielberg", 6, 12)] {
        let track = Track::named(name).unwrap();
        let found = corners(&track);
        println!("{name} {}", found.len());
        assert!((few..=many).contains(&found.len()));
        let total: f32 = found.iter().map(|c| (c.to - c.from).rem_euclid(track.length)).sum();
        assert!((total - track.length).abs() < 1.0);
    }
}

#[test]
fn the_report_finds_the_corner_that_costs_the_most() {
    let track = Track::named("spielberg").unwrap();
    let mut race = Race::new(&track, 2, None, 90.0, 3, 4);
    let slow = &corners(&track)[2];
    let (from, to) = (slow.from, slow.to);
    race.player = Some(1);
    race.racers[0].rival = Some(apex::rival::Rival::new(std::sync::Arc::new(race.ladder.pace(96.0)), 9));
    while race.phase() != Phase::Over {
        let inside = (race.racers[1].s - from).rem_euclid(track.length) < (to - from).rem_euclid(track.length);
        race.step(&track, Controls::default());
        if inside {
            race.racers[1].car.velocity *= 1.0 - 0.17 * TICK;
        }
        assert!(race.clock < 400.0);
    }
    let result = report(&race).unwrap();
    println!("{result:?}");
    assert_eq!((result.place, result.of), (2, 2));
    assert!(result.best.unwrap() > 60.0 && result.best.unwrap() < 90.0);
    let loss = result.worst.unwrap();
    assert_eq!(loss.place, [slow.from, slow.to].map(|s| s / race.ladder.length));
    assert!(loss.seconds > 0.1 && loss.seconds < 4.0);
}

#[test]
fn the_advice_names_the_difference() {
    use apex::report::{tip, Passage};
    let rival = Passage { time: 6.0, slowest: 40.0, brake: Some(100.0), power: Some(180.0), held: 0.0 };
    assert_eq!(tip(&Passage { brake: Some(80.0), ..rival }, &rival), Tip::BrakeLater);
    assert_eq!(tip(&Passage { brake: Some(125.0), slowest: 36.0, ..rival }, &rival), Tip::BrakeEarlier);
    assert_eq!(tip(&Passage { slowest: 35.0, ..rival }, &rival), Tip::MoreSpeed);
    assert_eq!(tip(&Passage { power: Some(215.0), ..rival }, &rival), Tip::PowerEarlier);
    assert_eq!(tip(&Passage { slowest: 35.0, held: 0.8, ..rival }, &rival), Tip::Traffic);
    assert_eq!(tip(&Passage { slowest: 35.0, held: 0.2, ..rival }, &rival), Tip::MoreSpeed);
}

#[test]
fn rivals_in_qualifying_are_not_held_up_by_each_other() {
    let track = Track::named("bahrain").unwrap();
    let mut session = Race::qualifying(&track, 8, None, 100.0, 3);
    finish(&mut session, &track, 200.0);
    let times: Vec<f32> = session.order().iter().map(|k| session.racers[*k].finish.unwrap()).collect();
    assert!(times[7] < times[0] * 1.012, "{times:?}");
}

#[test]
fn a_corner_taken_behind_another_car_is_told_apart_from_a_slow_one() {
    let track = Track::aurora();
    let corners = corners(&track);
    let held = |behind: bool| {
        let mut trace = Trace::default();
        let mut car = Car::on_grid(&track, 0.0, 0.0);
        car.roll(50.0);
        for k in 0..(track.length * 2.2) as usize {
            trace.record(&corners, track.length, (k as f32).rem_euclid(track.length), &car, false, true, behind);
        }
        (0..corners.len()).map(|k| trace.passage(k).unwrap().held).fold(0.0, f32::max)
    };
    assert_eq!((held(false), held(true)), (0.0, 1.0));
}

#[test]
fn one_accident_does_not_decide_which_corner_was_the_worst() {
    let track = Track::aurora();
    let corners = corners(&track);
    let mut trace = Trace::default();
    let mut car = Car::on_grid(&track, 0.0, 0.0);
    car.roll(50.0);
    let stuck = (corners[0].from + 30.0) as usize;
    for k in 0..(track.length * 4.2) as usize {
        let ticks = if k == track.length as usize + stuck { 60 * 240 } else { 1 };
        for _ in 0..ticks {
            trace.record(&corners, track.length, (k as f32).rem_euclid(track.length), &car, false, true, false);
        }
    }
    let usual = trace.passage(1).unwrap().time;
    assert!(trace.passage(0).unwrap().time < usual * 4.0 + 5.0, "{:?} {usual}", trace.passage(0));
}
