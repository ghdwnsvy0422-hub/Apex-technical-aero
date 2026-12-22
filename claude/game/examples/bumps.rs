use apex::race::{Phase, Race};
use apex::sim::Controls;
use apex::track::Track;

fn main() {
    let names: Vec<String> = std::env::args().skip(1).collect();
    std::thread::scope(|scope| {
        for name in &names {
            scope.spawn(move || {
                let (id, rest) = name.split_once(':').unwrap_or((name, "60:1"));
                let (level, seed) = rest.split_once(':').unwrap_or((rest, "1"));
                let track = Track::named(id).unwrap();
                let mut race = Race::new(&track, 8, None, level.parse().unwrap(), 3, seed.parse().unwrap());
                let mut quiet = 0.0;
                let (mut all, mut hard) = (0, 0);
                while race.phase() != Phase::Over && race.clock < 700.0 {
                    race.step(&track, Controls::default());
                    if race.bump > 1.0 && race.clock > quiet {
                        all += 1;
                        quiet = race.clock + 1.0;
                    }
                    if race.bump > 4.0 {
                        hard += 1;
                        let mut text = format!("{id} t {:.1} bump {:.1}:", race.clock, race.bump);
                        for (k, r) in race.racers.iter().enumerate().filter(|(_, r)| r.car.impact >= race.bump * 0.98) {
                            text += &format!("  [{k} s {:.0} d {:.1} v {:.0} line {:.1} curv {:.3}]", r.s, r.d, r.car.velocity.length(), track.at(r.s).line, track.at(r.s).curvature);
                        }
                        println!("{text}");
                    }
                }
                let done = race.racers.iter().filter(|r| r.finish.is_some()).count();
                let rescues: usize = race.racers.iter().map(|r| r.rescues).sum();
                println!("== {name} finished {done} touches {all} hard {hard} rescues {rescues}");
            });
        }
    });
}
