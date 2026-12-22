use apex::rival::{Pace, Rival, HARDEST};
use apex::sim::{Car, TICK};
use apex::track::Track;
use std::sync::Arc;

fn main() {
    let mut words = std::env::args().skip(1);
    let track = Track::named(&words.next().unwrap()).unwrap();
    let every: f32 = words.next().map_or(200.0, |w| w.parse().unwrap());
    let pace = Arc::new(Pace::new(&track, HARDEST));
    let mut rival = Rival::new(pace.clone(), 0);
    let mut car = Car::on_grid(&track, track.length - 12.0, 0.0);
    let (mut lap, mut before, mut next, mut time, mut plan) = (0, 0.0, 0.0, 0.0f32, 0.0f32);
    for _ in 0..(400.0 / TICK) as usize {
        car.controls = rival.alone(&car, &track);
        car.step(&track);
        let s = track.locate(car.position.x, car.position.z, Some(car.track_index())).s;
        if s < before - 1000.0 {
            lap += 1;
            (next, time, plan) = (0.0, 0.0, 0.0);
        }
        if lap == 2 && time == 0.0 {
            car.charge = 1.0;
        }
        if lap == 2 {
            time += TICK;
            plan += (s - before).abs().min(5.0) / pace.at(s);
            if s >= next {
                println!("s {s:5.0} kph {:3.0} plan {:3.0} lost {:5.2} throttle {:.2} brake {:.2} gear {} rpm {:5.0} charge {:.2} wing {:.1} slip {:.2}", car.speed_kph(), pace.at(s) * 3.6, time - plan, car.controls.throttle, car.controls.brake, car.gear + 1, car.rpm, car.charge, car.wing, car.wheels[2].slip_ratio);
                next += every;
            }
        }
        before = s;
        if lap == 3 {
            break;
        }
    }
}
