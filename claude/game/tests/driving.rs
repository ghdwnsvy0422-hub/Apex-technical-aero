use apex::driver::{autopilot, LapTimer};
use apex::sim::{lateral_grip, Car, Controls, TICK};
use apex::track::Track;

fn drive(car: &mut Car, track: &Track, seconds: f32, controls: Controls) {
    for _ in 0..(seconds / TICK) as usize {
        car.controls = controls;
        car.step(track);
    }
}

#[test]
fn track_closes_and_keeps_its_length() {
    let track = Track::aurora();
    let first = track.samples[0].pos;
    let last = track.samples[track.samples.len() - 1].pos;
    assert!(first.distance(last) < 3.0);
    assert!((3900.0..4100.0).contains(&track.length), "{}", track.length);
}

#[test]
fn locate_recovers_the_offset_it_was_given() {
    let track = Track::aurora();
    for s in [3.0, 900.0, 1500.5, 2700.0, track.length - 1.0] {
        for d in [-9.0, 0.0, 6.0] {
            let sample = track.at(s);
            let p = sample.pos + sample.right * d;
            let found = track.locate(p.x, p.z, None);
            assert!((found.d - d).abs() < 0.1, "{s} {d} {found:?}");
            assert!((found.s - s).abs() < 0.6, "{s} {d} {found:?}");
        }
    }
}

#[test]
fn lateral_grip_peaks_at_a_small_slip_angle() {
    let peak = (1..60)
        .max_by(|a, b| {
            let grip = |d: &i32| lateral_grip((*d as f32).to_radians());
            grip(a).total_cmp(&grip(b))
        })
        .unwrap();
    assert!((5..=11).contains(&peak), "{peak}");
}

#[test]
fn parked_car_stays_put() {
    let track = Track::aurora();
    let mut car = Car::on_grid(&track, 20.0, 0.0);
    let start = car.position;
    drive(&mut car, &track, 5.0, Controls::default());
    assert!(car.position.distance(start) < 0.1, "{}", car.position.distance(start));
    assert!(car.speed_kph() < 0.5);
}

#[test]
fn right_steering_turns_right() {
    let track = Track::aurora();
    let mut car = Car::on_grid(&track, 20.0, 0.0);
    drive(&mut car, &track, 2.5, Controls { throttle: 0.4, ..Default::default() });
    let right = car.forward().cross(glam::Vec3::Y);
    drive(&mut car, &track, 0.6, Controls { steer: 0.4, ..Default::default() });
    assert!(car.forward().dot(right) > 0.02, "{}", car.forward().dot(right));
}

#[test]
fn barriers_contain_a_car_aimed_at_them() {
    let track = Track::aurora();
    let mut car = Car::on_grid(&track, 100.0, 0.0);
    drive(&mut car, &track, 6.0, Controls { throttle: 0.6, steer: -0.5, ..Default::default() });
    let found = track.locate(car.position.x, car.position.z, None);
    assert!(found.d.abs() < 40.0 && car.up().y > 0.8, "{found:?}");
}

#[test]
fn autopilot_completes_a_flying_lap_on_the_road() {
    let track = Track::aurora();
    let mut car = Car::on_grid(&track, track.length - 12.0, 0.0);
    let mut timer = LapTimer::new(track.length - 12.0);
    let mut widest = 0.0f32;
    let mut fastest = 0.0f32;
    for _ in 0..(160.0 / TICK) as usize {
        car.controls = autopilot(&car, &track);
        car.step(&track);
        let found = track.locate(car.position.x, car.position.z, Some(car.track_index()));
        widest = widest.max(found.d.abs());
        fastest = fastest.max(car.speed_kph());
        timer.advance(found.s, track.length, TICK);
        if timer.lap == 3 {
            break;
        }
    }
    let lap = timer.best.expect("no completed lap");
    println!("lap {lap:.3} widest {widest:.2} fastest {fastest:.0}");
    assert!((50.0..60.0).contains(&lap), "{lap}");
    assert!(widest < 8.2, "{widest}");
    assert!(fastest > 270.0, "{fastest}");
}

#[test]
fn the_clock_compares_every_metre_with_the_best_lap() {
    let mut timer = LapTimer::new(990.0);
    let mut s = 990.0f32;
    let mut drive = |timer: &mut LapTimer, metres: f32, speed: f32| {
        for _ in 0..(metres / speed / TICK).round() as usize {
            s = (s + speed * TICK) % 1000.0;
            timer.advance(s, 1000.0, TICK);
        }
    };
    drive(&mut timer, 20.0, 50.0);
    assert_eq!(timer.delta(), None);
    drive(&mut timer, 1000.0, 50.0);
    assert!(timer.last.is_some());
    drive(&mut timer, 200.0, 40.0);
    let slower = timer.delta().unwrap();
    assert!((slower - 1.0).abs() < 0.1, "{slower}");
    drive(&mut timer, 400.0, 100.0);
    let faster = timer.delta().unwrap();
    assert!((faster + 3.0).abs() < 0.15, "{faster}");
    let [first, second, third] = timer.sectors;
    assert!(first.unwrap().quickest && (6.2..6.6).contains(&first.unwrap().seconds), "{first:?}");
    assert!(third.is_none() && second.is_none());
}
