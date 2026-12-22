use apex::feel::{Feel, Push};
use apex::sim::{Car, Controls, Device, TICK};
use apex::track::Track;

const FRAME: usize = 4;

fn drive(car: &mut Car, feel: &mut Feel, track: &Track, frames: usize, controls: Controls) -> Vec<Push> {
    (0..frames)
        .map(|_| {
            for _ in 0..FRAME {
                car.controls = controls;
                car.step(track);
            }
            feel.watch(car, FRAME as f32 * TICK)
        })
        .collect()
}

fn turning(steer: f32) -> f32 {
    let track = Track::aurora();
    let mut car = Car::on_grid(&track, 60.0, 0.0);
    car.roll(38.0);
    let mut feel = Feel::default();
    let pushes = drive(&mut car, &mut feel, &track, 24, Controls { steer, throttle: 0.2, device: Device::Wheel, ..Default::default() });
    pushes[14..].iter().map(|push| push.turn).sum::<f32>() / 10.0
}

#[test]
fn the_wheel_pulls_back_to_the_middle() {
    let (left, right) = (turning(-0.15), turning(0.15));
    assert!(left > 0.15 && right < -0.15, "{left} {right}");
    assert!((left + right).abs() < 0.05, "{left} {right}");
    assert!(turning(0.0).abs() < 0.03);
}

#[test]
fn the_wheel_goes_light_when_the_front_tyres_let_go() {
    let (gripping, sliding) = (turning(0.25).abs(), turning(1.0).abs());
    assert!(sliding < gripping * 0.7, "{gripping} {sliding}");
}

#[test]
fn nothing_shakes_while_the_car_stands_still() {
    let track = Track::aurora();
    let mut car = Car::on_grid(&track, 20.0, 0.0);
    let mut feel = Feel::default();
    for steer in [0.0, 1.0, -1.0] {
        for push in drive(&mut car, &mut feel, &track, 120, Controls { steer, device: Device::Wheel, ..Default::default() }) {
            assert!(push.turn.abs() < 1e-3 && push.low < 1e-3 && push.high < 1e-3, "{push:?}");
        }
    }
}

#[test]
fn a_kerb_is_felt_in_the_hands_and_a_smooth_road_is_not() {
    let track = Track::aurora();
    let mean = |d: f32| {
        let mut car = Car::on_grid(&track, 60.0, d);
        car.roll(45.0);
        let pushes = drive(&mut car, &mut Feel::default(), &track, 20, Controls::default());
        pushes.iter().map(|push| push.low).sum::<f32>() / 20.0
    };
    let kerbed = (0..400).map(|k| k as f32 * 10.0).find(|s| (0..30).all(|k| track.at(s + k as f32).kerb[1] > 0.9)).unwrap();
    let mut car = Car::on_grid(&track, kerbed, track.half_width - 0.2);
    car.roll(25.0);
    let pushes = drive(&mut car, &mut Feel::default(), &track, 20, Controls::default());
    let kerb = pushes.iter().map(|push| push.low).fold(0.0, f32::max);
    assert!(kerb > 0.3 && mean(0.0) < 0.02, "{kerb} {}", mean(0.0));
}
