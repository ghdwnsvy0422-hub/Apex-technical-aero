use apex::driver::LapTimer;
use apex::rival::{Ladder, Rival, HARDEST};
use apex::sim::{Car, Controls, TICK};
use apex::track::Track;
use apex::tyres::{warmth, Compound, Law, Tyres};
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

fn total(law: &Law, compound: Compound, stints: &[u32]) -> f32 {
    stints.iter().flat_map(|laps| (0..*laps).map(|lap| law.loss(compound, lap as f32 + 0.5))).sum::<f32>()
}

#[test]
fn several_plans_are_close_enough_to_choose_between_at_any_distance() {
    let ladder = Ladder::new(&Track::named("monza").unwrap());
    for (laps, stop) in [(5, 10.0), (5, 16.0), (10, 20.0), (25, 20.0), (53, 22.0)] {
        let law = Law::new(&ladder, laps, stop);
        let mut plans = Vec::new();
        for start in Compound::ALL {
            for next in Compound::ALL.into_iter().filter(|next| *next != start) {
                let costs = (1..laps).map(|at| (total(&law, start, &[at]) + total(&law, next, &[laps - at]), at));
                let (cost, at) = costs.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                plans.push((cost, start, next, at));
            }
        }
        plans.sort_by(|a, b| a.0.total_cmp(&b.0));
        println!("{laps} laps stop {stop} {plans:.1?}");
        let (best, worst) = (plans[0].0, plans[5].0);
        assert!(worst - best < stop * 0.20, "{laps} {stop} {plans:.1?}");
        let early = total(&law, Compound::Soft, &[(laps / 5).max(1)]) + total(&law, Compound::Hard, &[laps - (laps / 5).max(1)]);
        assert!(early - best < stop * 0.13, "{laps} {stop} an early stop costs {:.1}", early - best);
        let greedy = total(&law, Compound::Soft, &[laps - 1]) + total(&law, Compound::Medium, &[1]);
        assert!(greedy - best > stop * 0.3, "{laps} {stop} {:.1}", greedy - best);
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
