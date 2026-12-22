use apex::race::{Phase, Race};
use apex::sim::Controls;
use apex::track::Track;

fn main() {
    let values: Vec<String> = std::env::args().skip(1).collect();
    let (count, laps) = (values[0].parse::<usize>().unwrap(), values[1].parse::<u32>().unwrap());
    std::thread::scope(|scope| {
        for id in &values[2..] {
            scope.spawn(move || {
                let track = Track::named(id).unwrap();
                let lane = track.lane.unwrap();
                let mut race = Race::new(&track, count, None, number("LEVEL", 70), laps, number("SEED", 5) as u32);
                let plans: Vec<String> = race.racers.iter().map(|r| format!("{}{}", r.car.tyres.compound.letter(), r.plan.iter().map(|(lap, c)| format!("-{lap}-{}", c.letter())).collect::<String>())).collect();
                let mut hardest = 0.0f32;
                let mut shunts = Vec::new();
                while race.phase() != Phase::Over && race.clock < 1500.0 {
                    race.step(&track, Controls::default());
                    if race.bump > 15.0 {
                        let worst = race.racers.iter().max_by(|a, b| a.car.impact.total_cmp(&b.car.impact)).unwrap().s;
                        let near: Vec<String> = race.racers.iter().enumerate().filter(|(_, r)| ((r.s - worst + track.length * 1.5).rem_euclid(track.length) - track.length * 0.5).abs() < 40.0).map(|(k, r)| format!("{} s{:.0} d{:.1} v{:.0} b{:.1} t{:.1} g{:.2} h{:.0} wear {:?} gh {:.0} {}", k + 1, r.s, r.d, r.car.velocity.length(), r.car.controls.brake, r.car.controls.throttle, r.car.tyres.overall(), r.car.tyres.heat[2], r.car.tyres.used.map(|u| (u * 10.0) as u32), r.ghost, r.pitting)).collect();
                        println!("{id} {:.1}s bump {:.0}\n    {}", race.clock, race.bump, near.join("\n    "));
                    }
                    if race.bump > 5.0 {
                        let worst = race.racers.iter().max_by(|a, b| a.car.impact.total_cmp(&b.car.impact)).unwrap();
                        shunts.push(format!("{:.0}s {:.0} at {:.0} d {:.1} pitting {}", race.clock, race.bump, lane.along(worst.s), worst.d, worst.pitting));
                    }
                    hardest = hardest.max(race.bump);
                }
                let mut text = format!("{id} hardest {hardest:.1} shunts {shunts:?} pit limit {:.0}\n", lane.limit * 3.6);
                for k in race.order() {
                    let r = &race.racers[k];
                    text += &format!("  start {:2} {:8} stops {} finish {:?} pace {:.1} rescues {} wear {:.2} heat {:.0}\n", k + 1, plans[k], r.stops, r.finish, r.rival.as_ref().unwrap().pace.lap, r.rescues, r.car.tyres.wear(), r.car.tyres.heat[2]);
                }
                print!("{text}");
            });
        }
    });
}

fn number(name: &str, usual: u32) -> f32 {
    std::env::var(name).ok().and_then(|value| value.parse().ok()).unwrap_or(usual as f32)
}
