use apex::assist::Aids;
use apex::game::Game;
use glam::{Quat, Vec3};
use apex::driver::{autopilot, LapTimer};
use apex::race::{Phase, Race};
use apex::rival::{Ladder, Near, Pace, Rival, HARDEST};
use apex::sim::{Car, Controls, TICK};
use apex::track::Track;
use std::sync::Arc;

struct Run {
    laps: Vec<f32>,
    closest: f32,
    widest: f32,
}

fn run(track: &Track, laps: usize, mut drive: impl FnMut(&Car) -> Controls) -> Run {
    let start = track.length - 12.0;
    let mut car = Car::on_grid(track, start, 0.0);
    let mut timer = LapTimer::new(start);
    let mut result = Run { laps: Vec::new(), closest: f32::MAX, widest: 0.0 };
    let mut seen = 1;
    for _ in 0..((laps + 1) as f32 * 200.0 / TICK) as usize {
        car.controls = drive(&car);
        car.step(track);
        let found = track.locate(car.position.x, car.position.z, Some(car.track_index()));
        let sample = track.interpolated(found.index, found.blend);
        result.closest = result.closest.min(sample.barrier[(found.d > 0.0) as usize] - found.d.abs());
        result.widest = result.widest.max(found.d.abs() - track.half_width);
        timer.advance(found.s, track.length, TICK);
        if timer.lap > seen {
            seen = timer.lap;
            result.laps.push(timer.last.unwrap_or(f32::MAX));
            if result.laps.len() == laps {
                break;
            }
        }
    }
    assert_eq!(result.laps.len(), laps, "unfinished, stopped at {:?}", track.locate(car.position.x, car.position.z, None));
    result
}

fn rival_run(track: &Track, difficulty: f32, seed: u32, laps: usize) -> Run {
    let pace = Arc::new(Pace::new(track, difficulty));
    let mut rival = Rival::new(pace, seed);
    run(track, laps, |car| rival.alone(car, track))
}

fn together<T: Send>(jobs: Vec<Box<dyn Fn() -> T + Send + Sync>>) -> Vec<T> {
    std::thread::scope(|scope| {
        let handles: Vec<_> = jobs.iter().map(|job| scope.spawn(job)).collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

#[test]
fn the_best_rival_beats_the_autopilot() {
    let jobs = ["aurora_speedway", "monaco", "monza"].map(|id| {
        Box::new(move || {
            let track = Track::named(id).unwrap();
            let plain = run(&track, 1, |car| autopilot(car, &track));
            let best = rival_run(&track, HARDEST, 0, 1);
            println!("{id} autopilot {:.2} rival {:.2} gap {:.2} wide {:.2}", plain.laps[0], best.laps[0], best.closest, best.widest);
            assert!(best.laps[0] < plain.laps[0] * 0.99, "{id} {} {}", best.laps[0], plain.laps[0]);
            assert!(best.closest > 0.85 && best.widest < 0.8, "{id} {} {}", best.closest, best.widest);
        }) as Box<dyn Fn() + Send + Sync>
    });
    together(jobs.into());
}

#[test]
fn every_step_of_difficulty_is_worth_the_same_time() {
    for id in ["aurora_speedway", "monaco", "monza"] {
        let jobs = (0..5)
            .map(|k| {
                Box::new(move || {
                    let track = Track::named(id).unwrap();
                    rival_run(&track, k as f32 * 25.0, 0, 4).laps[1..].iter().copied().fold(f32::MAX, f32::min)
                }) as Box<dyn Fn() -> f32 + Send + Sync>
            })
            .collect();
        let laps = together(jobs);
        let steps: Vec<f32> = laps.windows(2).map(|w| w[0] - w[1]).collect();
        let mean = steps.iter().sum::<f32>() / 4.0;
        println!("{id} {laps:?} steps {steps:?}");
        assert!(mean > laps[4] * 0.015, "{id} {mean}");
        for step in steps {
            assert!((step / mean - 1.0).abs() < 0.45, "{id} {step} {mean}");
        }
    }
}

#[test]
fn rivals_stay_on_the_road_for_a_long_run() {
    let jobs = [("aurora_speedway", 100.0, 1), ("monaco", 60.0, 2), ("monza", 20.0, 3)].map(|(id, difficulty, seed)| {
        Box::new(move || {
            let track = Track::named(id).unwrap();
            let run = rival_run(&track, difficulty, seed, 20);
            println!("{id} {:.2} {:.2} gap {:.2} wide {:.2}", run.laps[1], run.laps[19], run.closest, run.widest);
            assert!(run.closest > 0.8 && run.widest < 1.5, "{id} {} {}", run.closest, run.widest);
        }) as Box<dyn Fn() + Send + Sync>
    });
    together(jobs.into());
}

#[test]
fn weaker_rivals_make_more_mistakes() {
    let jobs = [100.0, 0.0].map(|difficulty| {
        Box::new(move || {
            let track = Track::aurora();
            let laps = rival_run(&track, difficulty, 7, 9).laps.split_off(1);
            let mean = laps.iter().sum::<f32>() / laps.len() as f32;
            println!("{difficulty} {laps:?}");
            (laps.iter().map(|t| (t - mean).powi(2)).sum::<f32>() / laps.len() as f32).sqrt()
        }) as Box<dyn Fn() -> f32 + Send + Sync>
    });
    let spread = together(jobs.into());
    assert!(spread[0] > 0.005 && spread[1] > spread[0] * 2.0, "{spread:?}");
}

#[test]
fn the_best_rivals_race_without_penalties_for_running_wide() {
    let jobs = ["spa", "suzuka", "interlagos", "madrid", "spielberg", "silverstone"].map(|id| {
        Box::new(move || {
            let track = Track::named(id).unwrap();
            let mut race = apex::race::Race::new(&track, 6, None, 100.0, 5, 22);
            while race.phase() != apex::race::Phase::Over {
                race.step(&track, Controls::default());
            }
            let warnings: Vec<u32> = race.racers.iter().map(|racer| racer.conduct.warnings).collect();
            println!("{id} {warnings:?}");
            assert!(warnings.iter().all(|count| *count <= apex::rules::WARNINGS), "{id} {warnings:?}");
            assert!(warnings.iter().sum::<u32>() <= 3, "{id} {warnings:?}");
        }) as Box<dyn Fn() + Send + Sync>
    });
    together(jobs.into());
}

#[test]
fn a_much_faster_rival_comes_through_the_field() {
    let jobs = [("monza", 1), ("bahrain", 1), ("silverstone", 1), ("spa", 1), ("monza", 2), ("bahrain", 2), ("silverstone", 2), ("spa", 2)].map(|(id, seed)| {
        Box::new(move || {
            let track = Track::named(id).unwrap();
            let mut race = apex::race::Race::new(&track, 8, None, 60.0, 5, seed);
            race.racers[7].rival = Some(Rival::new(Arc::new(race.ladder.pace(90.0)), 36));
            while race.phase() != apex::race::Phase::Over {
                race.step(&track, Controls::default());
            }
            race.order().iter().position(|k| *k == 7).unwrap() + 1
        }) as Box<dyn Fn() -> usize + Send + Sync>
    });
    let places = together(jobs.into());
    println!("{places:?}");
    assert!(places.iter().sum::<usize>() <= 26 && places.iter().filter(|place| **place == 1).count() >= 3, "{places:?}");
}

#[test]
fn a_quick_car_does_not_run_into_the_car_ahead_while_both_cross_the_road() {
    let jobs = [10, 11, 12, 13].map(|seed| {
        Box::new(move || {
            let track = Track::named("silverstone").unwrap();
            let mut race = apex::race::Race::new(&track, 8, None, 60.0, 5, seed);
            race.racers[7].rival = Some(Rival::new(Arc::new(race.ladder.pace(90.0)), 36));
            let (mut hits, mut before) = (0, 0.0);
            while race.phase() != apex::race::Phase::Over {
                race.step(&track, Controls::default());
                let own = &race.racers[7];
                let now = own.car.damage.repair();
                hits += (now > before + 0.1 && (3500.0..3650.0).contains(&own.s)) as usize;
                before = now;
            }
            hits
        }) as Box<dyn Fn() -> usize + Send + Sync>
    });
    let hits = together(jobs.into());
    assert!(hits.iter().sum::<usize>() <= 1, "{hits:?}");
}

#[test]
fn rivals_spend_their_boost_on_every_lap() {
    let track = Track::named("bahrain").unwrap();
    let mut race = apex::race::Race::new(&track, 4, None, 70.0, 4, 3);
    let mut left = vec![vec![f32::MAX; 5]; 4];
    while race.phase() != apex::race::Phase::Over {
        race.step(&track, Controls::default());
        for (k, racer) in race.racers.iter().enumerate() {
            if racer.s < track.length * 0.98 {
                let lap = racer.lap(track.length) as usize;
                left[k][lap.min(4)] = racer.car.boost / racer.car.tune.surge;
            }
        }
    }
    println!("{left:?}");
    assert!(left.iter().all(|laps| laps[2..=3].iter().all(|tank| *tank < 0.15)), "{left:?}");
}

#[test]
fn rivals_run_wide_now_and_then_and_more_often_under_pressure() {
    let track = Track::named("bahrain").unwrap();
    let slips = |level: f32, pressed: bool| {
        let pace = Arc::new(Pace::new(&track, level));
        (0..12u32)
            .map(|seed| {
                let mut rival = Rival::new(pace.clone(), seed * 7919 + 3);
                let mut car = Car::on_grid(&track, 10.0, 0.0);
                let (mut count, mut before) = (0, false);
                for _ in 0..(110.0 / TICK) as usize {
                    let place = track.locate(car.position.x, car.position.z, Some(car.track_index()));
                    let speed = car.velocity.length();
                    let own = Near { s: place.s, d: place.d, speed, drift: 0.0, distance: place.s, pitting: false, joining: false };
                    let chaser = Near { s: place.s - speed * 0.4, distance: place.s - speed * 0.4, ..own };
                    let near = [own, chaser];
                    car.controls = rival.drive(&car, &track, &near[..1 + pressed as usize], 0);
                    car.step(&track);
                    let now = rival.has_slipped();
                    count += (now && !before) as u32;
                    before = now;
                }
                count
            })
            .sum::<u32>()
    };
    let counts = [slips(90.0, false), slips(30.0, false), slips(30.0, true)];
    println!("{counts:?}");
    assert!(counts[0] <= 3 && counts[1] > counts[0] && counts[2] > counts[1] && counts[2] < 24, "{counts:?}");
}

#[test]
fn starting_first_does_not_settle_the_race() {
    let jobs = [("monza", 1), ("silverstone", 2), ("bahrain", 1), ("austin", 1), ("spa", 3), ("shanghai", 2), ("montreal", 3), ("suzuka", 3), ("monza", 2), ("austin", 2)].map(|(id, seed)| {
        Box::new(move || {
            let track = Track::named(id).unwrap();
            let mut race = apex::race::Race::new(&track, 8, None, 60.0, 5, seed);
            while race.phase() != apex::race::Phase::Over {
                race.step(&track, Controls::default());
            }
            (id, race.order()[0])
        }) as Box<dyn Fn() -> (&'static str, usize) + Send + Sync>
    });
    let results = together(jobs.into());
    let held = results.iter().filter(|(_, winner)| *winner == 0).count();
    println!("{results:?}");
    assert!((3..=8).contains(&held), "{results:?}");
}

#[test]
fn a_car_sliding_exactly_sideways_still_gets_usable_controls() {
    let track = Track::aurora();
    let car = Car::on_grid(&track, 200.0, 0.0);
    for k in 0..20_000 {
        let mut car = car.clone();
        car.rotation = Quat::from_rotation_y(k as f32 * 0.000_7) * car.rotation;
        let right = car.forward().cross(Vec3::Y).normalize();
        for side in [30.0, -30.0] {
            car.velocity = right * side;
            let given = autopilot(&car, &track);
            assert!([given.steer, given.throttle, given.brake].iter().all(|value| value.is_finite()), "turn {k}: {} {} {}", given.steer, given.throttle, given.brake);
        }
    }
}

#[test]
fn a_rival_beside_the_road_comes_back_even_past_a_train_of_cars() {
    for id in ["suzuka", "miami"] {
        let track = Track::named(id).unwrap();
        let mut fresh = Race::new(&track, 8, None, 60.0, 3, 7);
        fresh.skip();
        while fresh.phase() == Phase::Grid {
            fresh.clock += 1.0;
        }
        let spots = (1..(track.length / 460.0) as usize).flat_map(|k| [-1.0, 1.0].map(|side| (k as f32 * 460.0, side)));
        for (s, side) in spots {
            let d = side * (track.half_width + 1.4).min(track.at(s).barrier[(side > 0.0) as usize] - 1.2);
            if d.abs() < track.half_width + 0.6 {
                continue;
            }
            let mut race = Race::new(&track, 8, None, 60.0, 3, 7);
            race.skip();
            race.clock = fresh.clock + 15.0;
            let speed = (track.at(s).speed * 0.85).clamp(20.0, 70.0);
            for (k, racer) in race.racers.iter_mut().enumerate() {
                let (s, d) = if k == 0 { (s, d) } else { (s - 66.0 + 14.0 * k as f32, track.at(s).line * 0.6) };
                racer.put(&track, s, d);
                racer.car.roll(speed);
                (racer.s, racer.d, racer.distance) = (s, d, s);
                racer.plan.clear();
            }
            let (mut out, mut hit) = (0.0, 0.0f32);
            for _ in 0..(14.0 / TICK) as usize {
                race.step(&track, Controls::default());
                let racer = &race.racers[0];
                out += if racer.d.abs() > track.half_width + 0.5 { TICK } else { 0.0 };
                hit = hit.max(racer.car.impact);
            }
            assert!(out < 8.0, "{id}: {out:.1} s beside the road from {s:.0} m, side {side}");
            assert!(hit < 12.0, "{id}: came back into a car at {hit:.1} m/s from {s:.0} m");
        }
    }
}

#[test]
fn few_cars_break_on_each_other() {
    let jobs: Vec<(&str, u32)> = ["spa", "budapest", "monaco"].into_iter().flat_map(|name| (1..5).map(move |seed| (name, seed))).collect();
    let broken = |name: &str, seed: u32| {
        let mut game = Game::on(Track::named(name).unwrap(), None);
        game.level = 60.0;
        game.set_aids(Aids { auto: true, ..Aids::default() });
        game.line_up(20, 60.0, 2, seed);
        let mut worst = [0u8; 20];
        let mut hits = 0;
        for _ in 0..200 * 60 {
            game.advance(Controls::default(), 1.0 / 60.0);
            for (racer, worst) in game.race.as_ref().unwrap().racers.iter().zip(&mut worst) {
                let now = racer.car.damage.wing + racer.car.damage.suspension * 10;
                hits += (now > *worst) as u32;
                *worst = now;
            }
        }
        hits
    };
    let hits: Vec<u32> = std::thread::scope(|scope| {
        let hands: Vec<_> = jobs.chunks(4).map(|part| scope.spawn(move || part.iter().map(|(name, seed)| broken(name, *seed)).collect::<Vec<_>>())).collect();
        hands.into_iter().flat_map(|hand| hand.join().unwrap()).collect()
    });
    println!("{hits:?}");
    assert!(hits.iter().sum::<u32>() < 20, "{hits:?}");
}

#[test]
fn a_rival_far_from_its_line_comes_back_without_swinging_across_the_road() {
    let track = Track::aurora();
    let ladder = Arc::new(Ladder::new(&track));
    for (s, aside) in [(2360.0f32, 9.0f32), (3650.0, 9.0), (3650.0, 12.0), (2360.0, 12.0)] {
        let mut car = Car::on_grid(&track, s, track.at(s).line + aside * -track.at(s + 40.0).line.signum());
        car.roll(ladder.fastest(s).min(68.0) * 0.8);
        let mut rival = Rival::new(Arc::new(ladder.pace(80.0)), 3);
        car.controls = rival.alone(&car, &track);
        let mut hardest = 0.0f32;
        for _ in 0..(5.0 / TICK) as usize {
            car.controls = rival.alone(&car, &track);
            car.step(&track);
            let place = track.locate(car.position.x, car.position.z, Some(car.track_index()));
            hardest = hardest.max(car.velocity.dot(track.at(place.s).right).abs());
        }
        assert!(hardest < 16.0, "from {aside} m aside at {s} m it crosses the road at {hardest:.1} m/s");
    }
}

#[test]
fn the_field_keeps_rolling_through_the_first_corners() {
    let jobs = ["monza", "bahrain", "spielberg"].into_iter().flat_map(|id| (1..=3).map(move |seed| (id, seed)));
    let slow = together(jobs.map(|(id, seed)| {
        Box::new(move || {
            let track = Track::named(id).unwrap();
            let ladder = Ladder::new(&track);
            let mut race = apex::race::Race::new(&track, 16, None, 60.0, 3, seed);
            while race.phase() == apex::race::Phase::Grid {
                race.step(&track, Controls::default());
            }
            let mut crawled = [0.0; 16];
            for tick in 0..240 * 45 {
                race.step(&track, Controls::default());
                for (k, racer) in race.racers.iter().enumerate().filter(|_| tick > 240 * 6) {
                    if racer.car.velocity.length() < ladder.speed(racer.s, 0.8) * 0.45 {
                        crawled[k] += apex::sim::TICK;
                    }
                }
            }
            crawled.sort_by(f32::total_cmp);
            crawled[8]
        }) as Box<dyn Fn() -> f32 + Send + Sync>
    }).collect());
    println!("{slow:.1?}");
    assert!(slow.iter().sum::<f32>() / slow.len() as f32 <= 1.2, "{slow:?}");
}

#[test]
fn the_field_gets_through_the_monaco_hairpin_on_the_first_lap() {
    let track = Track::named("monaco").unwrap();
    let rescued: usize = std::thread::scope(|scope| {
        let runs: Vec<_> = [1, 2, 3, 4, 7, 11]
            .into_iter()
            .map(|seed| {
                let track = &track;
                scope.spawn(move || {
                    let mut race = Race::new(track, 22, None, 60.0, 5, seed);
                    while race.green() < 62.0 {
                        race.step(track, Controls::default());
                    }
                    let rescued = race.racers.iter().map(|racer| racer.rescues).sum::<usize>();
                    println!("{seed} {rescued}");
                    rescued
                })
            })
            .collect();
        runs.into_iter().map(|run| run.join().unwrap()).sum()
    });
    assert!(rescued <= 2, "{rescued}");
}
