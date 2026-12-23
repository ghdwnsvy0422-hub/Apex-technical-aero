use apex::driver::{steer_along, LapTimer};
use apex::rival::{Pace, Rival, HARDEST};
use apex::sim::{Car, Controls, TICK};
use apex::track::Track;
use std::sync::Arc;

const POLES: [(&str, f32); 18] = [
    ("melbourne", 78.518),
    ("monaco", 72.051),
    ("barcelona", 74.679),
    ("spielberg", 66.113),
    ("silverstone", 88.111),
    ("spa", 104.361),
    ("budapest", 77.207),
    ("zandvoort", 71.163),
    ("monza", 81.786),
    ("madrid", 91.824),
    ("baku", 102.526),
    ("bahrain", 95.130),
    ("singapore", 91.373),
    ("austin", 94.035),
    ("mexico", 76.514),
    ("las_vegas", 93.893),
    ("lusail", 81.695),
    ("yas_marina", 83.956),
];

struct Lap {
    time: f32,
    fastest: f32,
    closest: f32,
}

fn flying_lap(track: &Track) -> Option<Lap> {
    let start = track.length - 12.0;
    let mut car = Car::on_grid(track, start, 0.0);
    let mut timer = LapTimer::new(start);
    let mut rival = Rival::new(Arc::new(Pace::new(track, HARDEST)), 0);
    let mut lap = Lap { time: 0.0, fastest: 0.0, closest: f32::MAX };
    for _ in 0..(420.0 / TICK) as usize {
        if timer.lap == 2 && timer.current == 0.0 {
            car.charge = 1.0;
        }
        car.controls = rival.alone(&car, track);
        car.step(track);
        let found = track.locate(car.position.x, car.position.z, Some(car.track_index()));
        let sample = track.interpolated(found.index, found.blend);
        lap.closest = lap.closest.min(sample.barrier[(found.d > 0.0) as usize] - found.d.abs());
        lap.fastest = lap.fastest.max(car.speed_kph());
        timer.advance(found.s, track.length, TICK);
        if timer.lap == 3 {
            lap.time = timer.last?;
            return Some(lap);
        }
    }
    None
}

#[test]
fn the_best_rival_laps_like_a_real_pole_sitter() {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let found = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| {
                while let Some(&(id, pole)) = POLES.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let track = Track::named(id).unwrap();
                    let lap = flying_lap(&track);
                    match &lap {
                        Some(lap) => println!("{id:12} {:7.2} pole {pole:7.2} {:+.1}% top {:.0} gap {:.1}", lap.time, (lap.time / pole - 1.0) * 100.0, lap.fastest, lap.closest),
                        None => println!("{id:12} no lap"),
                    }
                    found.lock().unwrap().push((id, pole, lap));
                }
            });
        }
    });
    let found = found.into_inner().unwrap();
    let far: Vec<_> = found
        .iter()
        .filter(|(_, pole, lap)| lap.as_ref().is_none_or(|lap| (lap.time / pole - 1.0).abs() > 0.05 || lap.closest < 0.9))
        .map(|(id, pole, lap)| (*id, lap.as_ref().map(|lap| lap.time / pole - 1.0)))
        .collect();
    let mean = found.iter().filter_map(|(_, pole, lap)| Some(lap.as_ref()?.time / pole - 1.0)).sum::<f32>() / found.len() as f32;
    println!("mean {:+.2}%", mean * 100.0);
    assert!(far.is_empty(), "{far:?}");
    assert!(mean.abs() < 0.018, "{mean}");
}

fn launch(track: &Track, s: f32) -> (Car, Vec<(f32, f32, f32)>) {
    let mut car = Car::on_grid(track, s, 0.0);
    let start = car.position;
    let mut trace = Vec::new();
    for tick in 0..(15.0 / TICK) as usize {
        let s = track.locate(car.position.x, car.position.z, Some(car.track_index()));
        car.controls = Controls { throttle: 1.0, ..steer_along(&car, track, &s, 0.0) };
        car.step(track);
        trace.push((tick as f32 * TICK, car.speed_kph(), car.position.distance(start)));
    }
    (car, trace)
}

#[test]
fn standing_starts_and_top_speed_match_the_real_car() {
    let track = Track::named("baku").unwrap();
    let (car, trace) = launch(&track, 4750.0);
    let reach = |kph: f32| trace.iter().find(|t| t.1 >= kph).map_or(f32::MAX, |t| t.0);
    println!("0-100 {:.2} 0-200 {:.2} 0-300 {:.2} end {:.0} after {:.0} m, wing {:.2}", reach(100.0), reach(200.0), reach(300.0), car.speed_kph(), trace.last().unwrap().2, car.wing);
    assert!((2.1..2.9).contains(&reach(100.0)), "{}", reach(100.0));
    assert!((4.0..5.4).contains(&reach(200.0)), "{}", reach(200.0));
    assert!((325.0..362.0).contains(&car.speed_kph()), "{}", car.speed_kph());
    assert!(car.wing > 0.9);
}

#[test]
fn braking_from_three_hundred_takes_under_a_hundred_metres() {
    let track = Track::named("baku").unwrap();
    let (mut car, _) = launch(&track, 4750.0);
    while car.speed_kph() > 300.0 {
        car.controls = Controls { brake: 1.0, ..Default::default() };
        car.step(&track);
    }
    let start = car.position;
    while car.speed_kph() > 80.0 {
        car.controls = Controls { brake: 1.0, ..Default::default() };
        car.step(&track);
    }
    let far = car.position.distance(start);
    println!("300-80 {far:.0} m, wing {:.2}", car.wing);
    assert!((68.0..100.0).contains(&far), "{far}");
    assert!(car.wing < 0.1);
}

#[test]
fn the_battery_empties_on_straights_and_fills_under_braking() {
    let track = Track::named("baku").unwrap();
    let (mut car, _) = launch(&track, 4750.0);
    let low = car.charge;
    assert!((0.0..0.8).contains(&low), "{low}");
    for _ in 0..(2.0 / TICK) as usize {
        car.controls = Controls { brake: 0.8, ..Default::default() };
        car.step(&track);
    }
    assert!(car.charge > low + 0.05 && car.charge <= 1.0, "{low} {}", car.charge);
}
