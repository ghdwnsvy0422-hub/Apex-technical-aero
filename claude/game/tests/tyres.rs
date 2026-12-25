use apex::driver::LapTimer;
use apex::rival::{Ladder, Rival, HARDEST};
use apex::sim::{Car, Controls, TICK};
use apex::track::Track;
use apex::tyres::{Compound, Law, Tyres};
use std::sync::Arc;

const TABLE: [(Compound, f32, f32); 3] = [(Compound::Soft, 0.0, 2.4), (Compound::Medium, 1.3, 1.1), (Compound::Hard, 1.9, 0.5)];

#[test]
fn a_five_lap_race_loses_what_the_design_says() {
    for id in ["spa", "monza", "monaco"] {
        let ladder = Ladder::new(&Track::named(id).unwrap());
        let law = Law::new(&ladder, 5, 10.0);
        for (compound, fresh, fading) in TABLE {
            for lap in 0..5 {
                let grip = law.grip(compound, lap as f32 + 0.5);
                let lost = ladder.lap(grip) - ladder.lap(1.0);
                let wanted = fresh + fading * lap as f32;
                assert!((lost - wanted).abs() < 0.1, "{id} {compound:?} lap {lap} lost {lost:.2} wanted {wanted:.2} grip {grip:.3}");
            }
        }
    }
}

fn total(law: &Law, compound: Compound, laps: u32) -> f32 {
    (0..laps).map(|lap| law.loss(compound, lap as f32 + 0.5)).sum::<f32>()
}

fn onward(law: &Law, laps: u32, stop: f32, before: Compound) -> f32 {
    let legal = || Compound::ALL.into_iter().filter(move |next| *next != before);
    let straight = legal().map(|next| total(law, next, laps)).fold(f32::MAX, f32::min);
    let again = |next: Compound| (1..laps).flat_map(move |at| Compound::ALL.map(move |last| total(law, next, at) + total(law, last, laps - at) + stop));
    legal().flat_map(again).fold(straight, f32::min)
}

#[test]
fn several_plans_are_close_enough_to_choose_between_at_any_distance() {
    let ladder = Ladder::new(&Track::named("monza").unwrap());
    for (laps, stop) in [(5, 10.0), (5, 16.0), (10, 20.0), (25, 20.0), (53, 22.0)] {
        let law = Law::new(&ladder, laps, stop);
        let from = |start: Compound, next: Compound, at: u32| {
            let straight = total(&law, next, laps - at);
            let again = (1..laps - at).flat_map(|run| Compound::ALL.map(|last| total(&law, next, run) + total(&law, last, laps - at - run) + stop));
            total(&law, start, at) + again.fold(straight, f32::min)
        };
        let mut plans = Vec::new();
        for start in Compound::ALL {
            for next in Compound::ALL.into_iter().filter(|next| *next != start) {
                let costs = (1..laps).map(|at| (from(start, next, at), at));
                let (cost, at) = costs.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                plans.push((cost, start, next, at));
            }
        }
        plans.sort_by(|a, b| a.0.total_cmp(&b.0));
        println!("{laps} laps stop {stop} {plans:.1?}");
        let (best, worst) = (plans[0].0, plans[5].0);
        assert!(worst - best < stop * 0.20, "{laps} {stop} {plans:.1?}");
        let first = (laps / 5).max(1);
        let early = total(&law, Compound::Soft, first) + onward(&law, laps - first, stop, Compound::Soft);
        assert!(early - best < stop * 0.13, "{laps} {stop} an early stop costs {:.1}", early - best);
        let greedy = total(&law, Compound::Soft, laps - 1) + total(&law, Compound::Medium, 1);
        assert!(greedy - best > stop * 0.3, "{laps} {stop} {:.1}", greedy - best);
    }
}

#[test]
fn one_stop_and_two_stops_are_both_worth_it_in_a_long_race() {
    let ladder = Ladder::new(&Track::named("monza").unwrap());
    for (laps, stop) in [(24, 16.0), (27, 22.0), (40, 25.0), (53, 22.0), (78, 20.0)] {
        let law = Law::new(&ladder, laps, stop);
        let once = Compound::ALL.into_iter().flat_map(|start| (1..laps).map(move |at| (start, at)))
            .flat_map(|(start, at)| Compound::ALL.into_iter().filter(move |next| *next != start).map(move |next| (start, next, at)))
            .map(|(start, next, at)| (total(&law, start, at) + total(&law, next, laps - at), start, next, at))
            .min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        let mut twice = (f32::MAX, 0, 0, [Compound::Soft; 3]);
        for a in 1..laps - 1 {
            for b in a + 1..laps {
                for k in 1..26 {
                    let set = [k / 9, k / 3 % 3, k % 3].map(Compound::nth);
                    if set[0] == set[1] && set[1] == set[2] {
                        continue;
                    }
                    let cost = total(&law, set[0], a) + total(&law, set[1], b - a) + total(&law, set[2], laps - b) + stop;
                    if cost < twice.0 {
                        twice = (cost, a, b, set);
                    }
                }
            }
        }
        println!("{laps} laps stop {stop} once {once:.1?} twice {twice:.1?} end grip {:.2}", law.grip(once.2, (laps - once.3) as f32));
        assert!((once.0 - twice.0).abs() < stop * 0.25, "{laps} {stop} {once:.1?} {twice:.1?}");
    }
}

#[test]
fn a_set_lasts_about_a_stint_at_any_distance() {
    let ladder = Ladder::new(&Track::named("monza").unwrap());
    for laps in [5, 15, 30, 53] {
        let mut tyres = Tyres::new(Compound::Medium, Arc::new(Law::new(&ladder, laps, 20.0)));
        tyres.used = [laps as f32 / 3.0; 4];
        assert!(tyres.wear() > 0.25 && tyres.wear() < 0.75, "{laps} {}", tyres.wear());
    }
}

#[test]
fn nobody_has_to_race_on_tyres_without_grip() {
    for id in ["aurora_speedway", "spielberg", "monza", "monaco"] {
        let law = Law::new(&Ladder::new(&Track::named(id).unwrap()), 5, 24.0);
        for compound in [Compound::Medium, Compound::Hard] {
            assert!(law.grip(compound, 5.0) > 0.645, "{id} {compound:?} {}", law.grip(compound, 5.0));
        }
    }
}

#[test]
fn cold_and_overheated_tyres_grip_less() {
    let warmth = |heat: f32| apex::tyres::warmth(Compound::Medium, heat);
    assert!((warmth(100.0) - 1.0).abs() < 1e-3);
    assert!(warmth(40.0) < 0.95 && warmth(40.0) > 0.8);
    assert!(warmth(170.0) < 0.92 && warmth(170.0) > 0.7);
    assert!(warmth(60.0) < warmth(75.0) && warmth(150.0) < warmth(135.0));
}

fn lap_on(track: &Track, ladder: &Arc<Ladder>, tyres: Option<Tyres>) -> (f32, Car, [f32; 2]) {
    let start = track.length - 12.0;
    let mut car = Car::on_grid(track, start, 0.0);
    let mut timer = LapTimer::new(start);
    let mut rival = Rival::new(Arc::new(ladder.pace(HARDEST)), 0);
    let mut heat = [f32::MAX, f32::MIN];
    let mut worn = false;
    for _ in 0..(400.0 / TICK) as usize {
        if timer.lap == 2 && timer.current == 0.0 {
            car.charge = 1.0;
            if let (Some(tyres), false) = (&tyres, worn) {
                let kept = car.tyres.heat;
                car.tyres = tyres.clone();
                car.tyres.heat = kept;
                worn = true;
            }
        }
        if timer.lap == 2 {
            heat = car.tyres.heat.iter().fold(heat, |[low, high], t| [low.min(*t), high.max(*t)]);
        }
        car.controls = rival.alone(&car, track);
        car.step(track);
        let s = track.locate(car.position.x, car.position.z, Some(car.track_index())).s;
        timer.advance(s, track.length, TICK);
        if timer.lap == 3 {
            return (timer.last.unwrap(), car, heat);
        }
    }
    panic!("no lap");
}

#[test]
fn worn_tyres_cost_real_laps_about_what_the_plan_says() {
    std::thread::scope(|scope| {
        for id in ["budapest", "monza", "monaco"] {
            scope.spawn(move || {
                let track = Track::named(id).unwrap();
                let ladder = Arc::new(Ladder::new(&track));
                let law = Arc::new(Law::new(&ladder, 5, 10.0));
                let (fresh, ..) = lap_on(&track, &ladder, None);
                let (soft, car, heat) = lap_on(&track, &ladder, Some(Tyres::new(Compound::Soft, law.clone())));
                println!("{id} soft lap used {:?} heat {heat:?} lost {:.2}", car.tyres.used, soft - fresh);
                let mean = car.tyres.used.iter().sum::<f32>() / 4.0;
                assert!((mean - 1.0).abs() < 0.15, "{id} {mean}");
                assert!(heat[0] > 70.0 && heat[1] < 135.0, "{id} {heat:?}");
                for (compound, used, wanted) in [(Compound::Medium, 1.0, 1.95), (Compound::Hard, 3.0, 3.25), (Compound::Soft, 2.0, 4.8)] {
                    let mut worn = Tyres::new(compound, law.clone());
                    worn.used = [used; 4];
                    let (lap, ..) = lap_on(&track, &ladder, Some(worn));
                    println!("{id} {compound:?} used {used} lost {:.2} wanted {wanted}", lap - fresh);
                    assert!((lap - fresh - wanted).abs() < 0.9, "{id} {compound:?} {}", lap - fresh);
                }
            });
        }
    });
}

#[test]
fn sliding_wears_and_heats_the_tyres_sooner() {
    let track = Track::aurora();
    let law = Arc::new(Law::new(&Ladder::new(&track), 5, 10.0));
    let run = |steer: f32| {
        let mut car = Car::on_grid(&track, 100.0, 0.0);
        car.tyres = Tyres::new(Compound::Soft, law.clone());
        car.velocity = car.forward() * 35.0;
        for wheel in &mut car.wheels {
            wheel.spin = 35.0 / apex::sim::WHEEL_RADIUS;
        }
        let mut way = 0.0;
        for _ in 0..(1.5 / TICK) as usize {
            car.controls = Controls { throttle: 0.3, steer, device: apex::sim::Device::Wheel, ..Default::default() };
            way += car.velocity.length() * TICK;
            car.step(&track);
        }
        (car.tyres.used[0] / way, car.tyres.heat[0])
    };
    let (clean, slid) = (run(0.0), run(0.6));
    println!("clean {clean:?} slid {slid:?}");
    assert!(slid.0 > clean.0 * 1.5 && slid.1 > clean.1 + 3.0);
}

#[test]
fn a_race_notes_its_tyres_at_the_end_of_every_lap() {
    let mut game = apex::game::Game::on(Track::named("spielberg").unwrap(), None);
    game.set_aids(apex::assist::Aids { auto: true, ..Default::default() });
    game.begin(4, 70.0, 6, 3, false);
    for _ in 0..60 * 60 * 12 {
        game.advance(Default::default(), 1.0 / 60.0);
        let race = game.race.as_mut().unwrap();
        if race.phase() == apex::race::Phase::Over {
            break;
        }
        if race.racers[race.player.unwrap()].turns.len() == 1 {
            race.call(Some(Compound::Hard));
        }
    }
    let race = game.race.as_ref().unwrap();
    assert_eq!(race.phase(), apex::race::Phase::Over);
    let racer = &race.racers[race.player.unwrap()];
    println!("{:?}", racer.turns);
    assert_eq!(racer.turns.len(), 6);
    assert_eq!(racer.turns.last().unwrap().compound, Compound::Hard);
    assert!(racer.stops >= 1);
    for pair in racer.turns.windows(2) {
        assert!(pair[1].stops >= pair[0].stops);
        assert!(pair[1].stops > pair[0].stops || pair[1].life < pair[0].life, "{pair:?}");
    }
    for turn in &racer.turns {
        assert!((50.0..140.0).contains(&turn.time) && (60.0..150.0).contains(&turn.heat), "{turn:?}");
    }
    let fastest = racer.turns.iter().map(|turn| turn.time).fold(f32::MAX, f32::min);
    assert!((fastest - racer.best.unwrap()).abs() < 0.02, "{fastest} {:?}", racer.best);
}

#[test]
fn the_tyre_table_shows_the_tyre_a_lap_was_driven_on() {
    let mut game = apex::game::Game::on(Track::named("monza").unwrap(), None);
    game.set_aids(apex::assist::Aids { auto: true, ..Default::default() });
    game.begin(4, 70.0, 5, 3, false);
    let (mut called, mut on, mut left) = (false, None, 1.0);
    while game.race.as_ref().unwrap().phase() != apex::race::Phase::Over {
        game.advance(Controls::default(), 1.0 / 60.0);
        let race = game.race.as_mut().unwrap();
        let own = race.player.unwrap();
        if race.phase() == apex::race::Phase::Green && !called && race.racers[own].distance > race.ladder.length * 0.5 {
            race.call(Some(Compound::Hard));
            called = true;
        }
        let racer = &race.racers[own];
        if racer.turns.is_empty() && racer.stops == 0 {
            (on, left) = (Some(racer.car.tyres.compound), racer.car.tyres.life());
        }
    }
    let race = game.race.as_ref().unwrap();
    let racer = &race.racers[race.player.unwrap()];
    assert_eq!(Some(racer.turns[0].compound), on);
    assert!((racer.turns[0].life - left).abs() < 0.02, "{:?} {left}", racer.turns[0]);
    assert_eq!((racer.turns[0].stops, racer.turns[1].stops, racer.turns[1].compound), (0, 1, Compound::Hard));
}
