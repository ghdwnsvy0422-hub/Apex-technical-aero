use apex::rival::{Pace, Rival, HARDEST};
use apex::sim::{Car, TICK};
use apex::track::Track;
use std::sync::Arc;

fn main() {
    for id in std::env::args().skip(1) {
        let track = Track::named(&id).unwrap();
        let pace = Arc::new(Pace::new(&track, HARDEST));
        let mut rival = Rival::new(pace.clone(), 0);
        let mut car = Car::on_grid(&track, track.length - 12.0, 0.0);
        let cells = (track.length / 10.0) as usize + 1;
        let mut held = vec![(f32::MAX, 0.0f32, 0.0f32); cells];
        let (mut travelled, mut before, mut time) = (0.0, track.length - 12.0, 0.0);
        while travelled < track.length * 2.0 && time < 400.0 {
            car.controls = rival.alone(&car, &track);
            car.step(&track);
            time += TICK;
            let found = track.locate(car.position.x, car.position.z, Some(car.track_index()));
            travelled += (found.s - before + track.length * 1.5).rem_euclid(track.length) - track.length * 0.5;
            before = found.s;
            if travelled > track.length {
                let cell = &mut held[(found.s / 10.0) as usize];
                if car.speed_kph() < cell.0 {
                    *cell = (car.speed_kph(), found.d, car.controls.throttle - car.controls.brake);
                }
            }
        }
        println!("{id} plan {:.1} half width {:.1}", pace.lap, track.half_width);
        for k in 0..cells {
            let near = |j: i32| held[(k as i32 + j).rem_euclid(cells as i32) as usize].0;
            if (-6..=6).all(|j| near(j) >= held[k].0) && held[k].0 < 330.0 {
                let s = k as f32 * 10.0;
                let sample = track.at(s);
                let radius = 1.0 / (-3..4).map(|j| track.at(s + j as f32 * 5.0).curvature.abs()).fold(1e-5, f32::max);
                println!("  s {s:5.0} real {:4.0} plan {:4.0} d {:5.1} line {:5.1} road radius {radius:5.0} pedal {:.2}", held[k].0, pace.at(s) * 3.6, held[k].1, sample.line, held[k].2);
            }
        }
    }
}
