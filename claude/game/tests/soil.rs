use apex::sim::{Car, Controls, TICK};
use apex::soil::Soil;
use apex::track::{Surface, Track};

fn driven(laps: f32) -> Soil {
    let mut soil = Soil::default();
    (0..(laps * 5000.0) as usize).for_each(|_| soil.gather(1.0, 0.0));
    soil
}

#[test]
fn a_car_gets_dirtier_lap_after_lap() {
    let dust = [0.0, 1.0, 5.0, 20.0, 60.0].map(|laps| driven(laps).dust);
    println!("{dust:?}");
    assert_eq!(dust[0], 0.0);
    assert!((0.03..0.2).contains(&dust[1]));
    assert!((0.3..0.55).contains(&dust[2]));
    assert!((0.75..0.95).contains(&dust[3]));
    assert!(dust[4] <= 1.0);
}

#[test]
fn a_trip_through_the_grass_shows_at_once_and_wears_off() {
    let mut soil = driven(1.0);
    (0..80).for_each(|_| soil.gather(1.0, 1.0));
    assert!(soil.mud > 0.5, "{soil:?}");
    let muddy = soil.mud;
    (0..5000).for_each(|_| soil.gather(1.0, 0.0));
    assert!(soil.mud < muddy * 0.7 && soil.mud > 0.1, "{soil:?}");
}

#[test]
fn two_wheels_off_the_road_throw_less_mud_than_four() {
    let after = |loose: f32| {
        let mut soil = Soil::default();
        (0..40).for_each(|_| soil.gather(1.0, loose));
        soil.mud
    };
    assert!(after(0.5) < after(1.0) * 0.75 && after(0.5) > 0.0);
}

#[test]
fn driving_makes_the_car_dirty_and_a_rescue_does_not_wash_it() {
    let track = Track::named("aurora_speedway").unwrap();
    let mut car = Car::on_grid(&track, 0.0, 0.0);
    assert_eq!(car.soil, Soil::default());
    for _ in 0..(5.0 / TICK) as usize {
        car.controls = Controls { throttle: 1.0, ..Controls::default() };
        car.step(&track);
    }
    assert!(car.soil.dust > 0.0 && car.soil.mud == 0.0, "{:?}", car.soil);
    let before = car.soil;
    assert_eq!(car.placed(&track, 100.0, 0.0).soil, before);
    let d = track.half_width + 4.0;
    let lawn = |s: f32| (0..12).all(|k| track.profile(&track.at(s + k as f32 * 5.0), d).1 == Surface::Grass);
    let s = (0..200).map(|k| k as f32 * 15.0).find(|s| lawn(*s)).expect("grass");
    let mut car = car.placed(&track, s, d);
    car.velocity = car.forward() * 30.0;
    for _ in 0..(1.5 / TICK) as usize {
        car.step(&track);
    }
    assert!(car.soil.mud > 0.2, "{:?}", car.soil);
}
