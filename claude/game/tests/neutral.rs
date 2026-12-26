use apex::game::Game;
use apex::hud::clock;
use apex::race::{Flag, Phase, Race};
use apex::rival::Rival;
use apex::rules::{Verdict, PENALTY};
use apex::sim::{Controls, TICK};
use apex::track::Track;
use std::sync::Arc;

const CIRCUITS: [&str; 4] = ["monza", "monaco", "spa", "bahrain"];

fn broken_down(track: &Track, cars: usize, player: Option<usize>, laps: u32, seed: u32, at: f32) -> Race {
    let mut race = Race::new(track, cars, player, 60.0, laps, seed);
    race.break_down(2, track.length * at);
    race
}

#[test]
fn a_broken_car_parks_off_the_line_and_is_taken_away() {
    std::thread::scope(|scope| {
        for id in CIRCUITS {
            scope.spawn(move || {
                let track = Track::named(id).unwrap();
                let mut race = broken_down(&track, 8, None, 4, 3, 1.3);
                let mut lowest = f32::MAX;
                let mut slowed = 0.0;
                while race.phase() != Phase::Over {
                    race.step(&track, Controls::default());
                    if race.neutral().is_some() {
                        slowed += TICK;
                        lowest = lowest.min(race.racers[2].car.velocity.length());
                    }
                }
                let car = &race.racers[2];
                println!("{id} slowed for {slowed:.1} s, d {:.1} of {:.1}, order {:?}", car.d, track.half_width, race.order());
                assert!(car.retired && car.finish.is_none() && lowest < 1.0, "{id} {lowest}");
                assert!(car.d.abs() > track.half_width - 2.2, "{id} parked at {}", car.d);
                assert!((30.0..70.0).contains(&slowed), "{id} {slowed}");
                assert_eq!(race.order()[7], 2, "{id}");
                assert!(race.racers.iter().enumerate().all(|(k, racer)| k == 2 || racer.finish.is_some()), "{id}");
                assert!(race.racers.iter().all(|racer| racer.conduct.penalty < 6.0), "{id} {:?}", race.racers.iter().map(|racer| racer.conduct.penalty).collect::<Vec<_>>());
            });
        }
    });
}

#[test]
fn everyone_slows_down_together_while_the_race_is_neutral() {
    let track = Track::named("bahrain").unwrap();
    let mut race = broken_down(&track, 8, None, 4, 3, 1.3);
    let mut worst = 0.0f32;
    let mut since = 0.0;
    while race.phase() != Phase::Over {
        race.step(&track, Controls::default());
        since = if race.neutral().is_some() { since + TICK } else { 0.0 };
        if since > 7.0 {
            for racer in race.racers.iter().filter(|racer| !racer.retired && !racer.pitting && racer.finish.is_none()) {
                worst = worst.max(racer.car.velocity.length() / race.allowed(racer.s).unwrap());
            }
        }
    }
    assert!(worst < 1.12, "{worst}");
}

fn neutral_drive(share: Option<f32>) -> (f32, Vec<Verdict>) {
    let track = Track::named("bahrain").unwrap();
    let mut race = broken_down(&track, 4, Some(0), 4, 3, 1.3);
    let pace = apex::rival::Pace::new(&track, 90.0);
    let mut driver = apex::rival::Rival::new(std::sync::Arc::new(pace), 1);
    let (mut seen, mut verdicts) = (0.0, Vec::new());
    while race.phase() != Phase::Green {
        race.step(&track, Controls::default());
    }
    let racer = &mut race.racers[0];
    racer.put(&track, 250.0, 0.0);
    (racer.s, racer.d, racer.distance) = (250.0, 0.0, 250.0);
    while race.phase() != Phase::Over && (seen == 0.0 || race.neutral().is_some()) {
        let mut controls = driver.alone(&race.racers[0].car, &track);
        if let Some((limit, share)) = race.allowed(race.racers[0].s).zip(share) {
            let over = race.racers[0].car.velocity.length() - limit * share;
            if over > -0.5 {
                (controls.throttle, controls.brake) = (0.0, (over * 0.5).clamp(0.0, 1.0));
            }
        }
        let before = race.racers[0].conduct.penalty;
        race.step(&track, controls);
        seen += if race.neutral().is_some() { TICK } else { 0.0 };
        if race.racers[0].conduct.penalty > before {
            verdicts.push(race.racers[0].conduct.last.unwrap().0);
        }
    }
    assert!(seen > 20.0);
    (race.racers[0].conduct.penalty, verdicts)
}

#[test]
fn ignoring_the_slow_speed_costs_more_than_it_gains() {
    let (careful, told) = neutral_drive(Some(0.98));
    assert_eq!(careful, 0.0, "{told:?}");
    let (greedy, told) = neutral_drive(Some(1.06));
    assert!(greedy >= PENALTY, "{greedy} {told:?}");
    let (careless, told) = neutral_drive(None);
    assert!(careless > PENALTY + 10.0, "{careless}");
    assert!(told.iter().all(|verdict| matches!(verdict, Verdict::TooFast(_))), "{told:?}");
    assert_eq!(*told.last().unwrap(), Verdict::TooFast(careless as u32));
}

#[test]
fn passing_a_healthy_car_in_a_neutral_race_is_penalised_even_at_the_allowed_speed() {
    let track = Track::named("monza").unwrap();
    for (closing, expected) in [(1.0, true), (0.75, false)] {
        let mut race = broken_down(&track, 4, Some(0), 5, 3, 1.02);
        while race.neutral().is_none_or(|left| left > 30.0) {
            race.step(&track, Controls::default());
            assert!(race.phase() != Phase::Over, "{:?} {:?}", race.fate(), race.racers.iter().map(|racer| racer.distance / track.length).collect::<Vec<_>>());
        }
        let at = 180.0;
        let limit = race.allowed(at).unwrap();
        let slower = limit * 0.88 * closing;
        for (k, (s, d, speed)) in [(0, (at, 3.0, limit)), (1, (at + 7.0, -3.0, slower)), (3, (at + 900.0, 0.0, limit))] {
            let racer = &mut race.racers[k];
            racer.put(&track, s, d);
            racer.car.roll(speed);
            (racer.s, racer.d, racer.distance) = (s, d, track.length * 2.0 + s);
            racer.conduct.penalty = 0.0;
        }
        for _ in 0..(4.0 / TICK) as usize {
            race.racers[1].car.roll(slower);
            let own = limit.min(race.allowed(race.racers[0].s).unwrap()) * 0.99;
            race.racers[0].car.roll(own);
            race.step(&track, Controls::default());
        }
        assert!(race.racers[0].distance > race.racers[1].distance);
        let told = race.racers[0].conduct.last.map(|(verdict, _)| verdict);
        assert_eq!(told == Some(Verdict::PassedUnderYellow), expected, "{closing} {told:?} {}", race.racers[0].conduct.penalty);
    }
}

#[test]
fn rivals_use_the_slow_laps_to_stop() {
    let track = Track::named("bahrain").unwrap();
    let stops = |broken: bool| {
        (1..4)
            .map(|seed| {
                let mut race = Race::new(&track, 10, None, 60.0, 6, seed);
                if broken {
                    race.break_down(2, track.length * 1.7);
                }
                let mut early = 0;
                while race.racers.iter().filter(|racer| !racer.retired).any(|racer| racer.distance < track.length * 2.3) {
                    race.step(&track, Controls::default());
                }
                early += race.racers.iter().map(|racer| racer.stops).sum::<u32>();
                early
            })
            .sum::<u32>()
    };
    let (usual, slowed) = (stops(false), stops(true));
    assert!(slowed > usual, "{slowed} stops with a neutral race and {usual} without");
}

#[test]
fn some_races_are_eventful_but_most_are_not_and_the_player_never_breaks_down() {
    let track = Track::aurora();
    let mut eventful = 0;
    for seed in 0..40 {
        let mut race = Race::new(&track, 8, Some(7), 60.0, 5, seed);
        race.tempt_fate();
        if let Some((racer, at)) = race.fate() {
            eventful += 1;
            assert!(racer != 7 && Some(racer) != race.nemesis());
            assert!((track.length..track.length * 3.8).contains(&at), "{at}");
        }
        let mut short = Race::new(&track, 8, Some(7), 60.0, 3, seed);
        short.tempt_fate();
        assert_eq!(short.fate(), None);
    }
    assert!((8..=20).contains(&eventful), "{eventful}");
}

#[test]
fn the_board_shows_the_slow_speed_and_the_car_that_is_out() {
    let mut game = Game::on(Track::named("bahrain").unwrap(), None);
    game.autopilot = true;
    game.line_up(6, 60.0, 4, 3);
    let far = game.track.length * 1.1;
    game.race.as_mut().unwrap().break_down(1, far);
    let mut seen = false;
    let mut cars = 7;
    for _ in 0..(400.0 * 60.0) as usize {
        game.advance(Controls::default(), 1.0 / 60.0);
        let board = game.board().unwrap();
        if board.flag == Some(Flag::Virtual) {
            seen = true;
            assert!(board.allowed.is_some_and(|limit| limit > 5.0 && limit < 100.0));
        }
        if seen && board.flag != Some(Flag::Virtual) {
            assert_eq!(board.rows.iter().filter(|row| row.out).count(), 1);
            assert!(board.rows[5].out);
            cars = game.views().iter().filter(|view| !view.ghost).count();
            break;
        }
    }
    assert!(seen, "no neutral race by {}", clock(game.time));
    assert_eq!(cars, 5);
}

#[test]
fn passing_a_car_that_turns_into_the_pits_is_allowed_in_a_neutral_race() {
    let track = Track::named("zandvoort").unwrap();
    let mut race = broken_down(&track, 4, Some(0), 5, 3, 1.02);
    while race.neutral().is_none_or(|left| left > 30.0) {
        race.step(&track, Controls::default());
        assert!(race.phase() != Phase::Over);
    }
    let lane = track.lane.unwrap();
    let at = lane.at(-90.0);
    let side = lane.path(0.0, 0.0, track.half_width, None).signum() * 3.0;
    let limit = race.allowed(at).unwrap();
    for (k, (s, d)) in [(0, (at, -side)), (1, (at + 7.0, side)), (3, (at - 900.0, 0.0))] {
        let racer = &mut race.racers[k];
        racer.put(&track, s, d);
        racer.car.roll(limit);
        (racer.s, racer.d, racer.distance) = (s, d, track.length * 2.0 + s);
        racer.conduct.penalty = 0.0;
    }
    race.racers[1].pitting = true;
    let mut driver = Rival::new(Arc::new(race.ladder.pace(60.0)), 9);
    let start = race.clock;
    while race.racers[0].distance < race.racers[1].distance + 6.0 {
        let own = limit.min(race.allowed(race.racers[0].s).unwrap()) * 0.99;
        race.racers[0].car.roll(own);
        race.racers[1].car.roll(own * 0.88);
        let steer = driver.alone(&race.racers[0].car, &track).steer;
        race.step(&track, Controls { steer, ..Default::default() });
        let (own, other) = (&race.racers[0], &race.racers[1]);
        assert!(race.clock < start + 6.0 && other.pitting, "{:?} {} {} {} {} {}", own.conduct.last, own.car.velocity.length(), own.d, other.pitting, other.distance - own.distance, lane.along(other.s));
    }
    let told = race.racers[0].conduct.last.map(|(verdict, _)| verdict);
    assert_ne!(told, Some(Verdict::PassedUnderYellow));
}

#[test]
fn cars_that_run_side_by_side_in_a_neutral_race_owe_nothing() {
    let owed = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for id in ["budapest", "suzuka", "shanghai", "mexico"] {
            let owed = &owed;
            scope.spawn(move || {
                let track = Track::named(id).unwrap();
                for seed in 1..=4 {
                    let mut race = broken_down(&track, 20, None, 4, seed, 1.3);
                    let mut passed = std::collections::BTreeSet::new();
                    while race.phase() != Phase::Over && race.clock < 330.0 {
                        race.step(&track, Controls::default());
                        passed.extend((0..20).filter(|k| matches!(race.racers[*k].conduct.last, Some((Verdict::PassedUnderYellow, _)))));
                    }
                    owed.lock().unwrap().extend(passed.into_iter().map(|k| (id, seed, k)));
                }
            });
        }
    });
    let owed = owed.into_inner().unwrap();
    assert!(owed.is_empty(), "{owed:?}");
}

#[test]
fn a_lap_with_a_neutral_part_is_not_compared_with_a_free_one() {
    let track = Track::named("bahrain").unwrap();
    let mut race = broken_down(&track, 4, None, 5, 3, 1.3);
    let (mut slow, mut laps) = ([false; 4], [0; 4]);
    let (mut left_out, mut kept) = (0, 0);
    while race.phase() != Phase::Over {
        let neutral = race.neutral().is_some();
        race.step(&track, Controls::default());
        for k in [0, 1, 3] {
            slow[k] |= neutral;
            let trace = &race.racers[k].trace;
            if trace.laps() > laps[k] {
                laps[k] = trace.laps();
                if std::mem::take(&mut slow[k]) {
                    left_out += 1;
                    assert!(trace.last().is_none(), "car {k} lap {}", laps[k]);
                } else {
                    kept += trace.last().is_some() as usize;
                }
            }
        }
    }
    println!("{left_out} left out, {kept} kept");
    assert!(left_out > 2 && kept > 2);
}

#[test]
fn the_edge_of_the_road_still_counts_in_a_neutral_race() {
    let track = Track::named("bahrain").unwrap();
    let mut race = broken_down(&track, 4, Some(0), 5, 3, 1.3);
    while race.clock < 300.0 && race.neutral().is_none_or(|left| left > 25.0) {
        race.step(&track, Controls::default());
    }
    let straight = (0..).map(|k| track.length * 0.3 + k as f32 * 10.0).find(|s| (0..12).all(|k| track.at(s + k as f32 * 10.0).curvature.abs() < 0.0005)).unwrap();
    race.racers[0].put(&track, straight, track.half_width + 4.0);
    race.racers[0].car.roll(30.0);
    race.racers[0].ghost = 0.0;
    let before = race.racers[0].conduct.warnings;
    (0..(2.5 / TICK) as usize).for_each(|_| race.step(&track, Controls { throttle: 0.4, ..Controls::default() }));
    assert!(race.neutral().is_some(), "the race is still neutral");
    let told = race.racers[0].conduct.warnings - before;
    assert!(told > 0, "nobody was warned for leaving the road");
}

#[test]
fn the_lap_from_the_grid_is_left_out_when_two_cars_are_compared() {
    let track = Track::named("bahrain").unwrap();
    let mut game = Game::on(track, None);
    game.set_aids(apex::assist::Aids { auto: true, ..Default::default() });
    game.begin(4, 60.0, 7, 3, false);
    let mut shown = Vec::new();
    while game.race.as_ref().unwrap().phase() != Phase::Over {
        game.advance(Controls::default(), 1.0 / 30.0);
        let race = game.race.as_ref().unwrap();
        for racer in &race.racers {
            let lap = racer.lap(game.track.length);
            assert!(lap > 2 || racer.trace.last().is_none(), "lap {lap} is compared with a standing start");
        }
        shown.extend(race.duel().map(|_| race.racers[race.player.unwrap()].lap(game.track.length)));
    }
    assert!(shown.first().is_some_and(|lap| *lap > 2), "{:?}", shown.first());
}
