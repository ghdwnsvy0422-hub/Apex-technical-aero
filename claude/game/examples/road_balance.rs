use apex::rival::{Ladder, Rival};
use apex::setup::Tune;
use apex::sim::{Car, TICK};
use apex::track::Track;
use std::sync::Arc;

fn lap(name: &str, tune: Tune) -> (f32, f32, f32, f32) {
    let track = Track::named(name).unwrap();
    let ladder = Arc::new(Ladder::tuned(&track, &tune));
    let mut rival = Rival::new(Arc::new(ladder.pace(96.0)), 0);
    let start = track.length - 12.0;
    let mut car = Car::on_grid(&track, start, 0.0);
    car.tune = tune;
    let mut timer = apex::driver::LapTimer::new(start);
    let (mut fastest, mut charge, mut count) = (0.0f32, 0.0, 0.0);
    while timer.lap < 3 {
        car.controls = rival.alone(&car, &track);
        car.step(&track);
        if timer.lap == 2 {
            fastest = fastest.max(car.speed_kph());
            charge += car.charge;
            count += 1.0;
        }
        timer.advance(track.locate(car.position.x, car.position.z, Some(car.track_index())).s, track.length, TICK);
    }
    (timer.last.unwrap(), ladder.lap(1.0), fastest, charge / count)
}

fn main() {
    let plain = Tune::default();
    let variants = [plain, Tune { downforce: 1.05, ..plain }, Tune { drag: 1.1, ..plain }, Tune { thrust: 0.1, ..plain }, Tune { gearing: 1.05, ..plain }, Tune { mechanical: 0.02, ..plain }];
    std::thread::scope(|scope| {
        for name in std::env::args().skip(1) {
            scope.spawn(move || {
                let base = lap(&name, variants[0]);
                let shifts: Vec<String> = variants[1..].iter().map(|tune| lap(&name, *tune)).map(|l| format!("{:+.2}/{:+.2}", (l.0 - base.0) * 70.0 / base.0, (l.1 - base.1) * 70.0 / base.1)).collect();
                println!("{name:12} road {:.1} plan {:.1} top {:.0} charge {:.2} | down+5 drag+10 thrust+10 gearing+5 hold+2: {}", base.0, base.1, base.2, base.3, shifts.join("  "));
            });
        }
    });
}
