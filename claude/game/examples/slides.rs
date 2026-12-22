use apex::driver::autopilot;
use apex::sim::{Car, TICK};
use apex::track::Track;

fn main() {
    let track = Track::aurora();
    let mut car = Car::on_grid(&track, 0.0, 0.0);
    let mut tally = std::collections::BTreeMap::new();
    for _ in 0..(90.0 / TICK) as usize {
        car.controls = autopilot(&car, &track);
        car.step(&track);
        let speed = car.velocity.length();
        for (k, wheel) in car.wheels.iter().enumerate() {
            if wheel.sliding > 5.5 + speed * 0.02 {
                let pedal = if car.controls.brake > 0.05 { "brake" } else if car.controls.throttle > 0.5 { "drive" } else { "coast" };
                let s = track.locate(car.position.x, car.position.z, Some(car.track_index())).s;
                let cell = tally.entry((k, pedal, (s / 200.0) as usize * 200)).or_insert((0, 0.0f32, 0.0f32, 0.0f32, 0.0f32));
                *cell = (cell.0 + 1, cell.1.max(wheel.sliding), cell.2.max(wheel.slip_ratio.abs()), cell.3.max(wheel.slip_angle.abs()), cell.4.max(speed));
            }
        }
    }
    for (place, cell) in tally {
        if cell.0 > 60 {
            println!("{place:?} ticks {} sliding {:.1} ratio {:.3} angle {:.3} speed {:.0}", cell.0, cell.1, cell.2, cell.3, cell.4);
        }
    }
}
