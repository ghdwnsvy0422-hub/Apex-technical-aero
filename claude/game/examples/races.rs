use apex::course::BUNDLED;
use apex::race::{Phase, Race};
use apex::sim::Controls;
use apex::track::Track;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

fn main() {
    let values: Vec<usize> = std::env::args().skip(1).filter_map(|value| value.parse().ok()).collect();
    let (from, to) = (values[0], values[1]);
    let next = AtomicUsize::new(from);
    let (finished, started) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let (poles, stopless) = (AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|scope| {
        for _ in 0..values.get(2).copied().unwrap_or(2) {
            scope.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                if k >= to {
                    return;
                }
                let clock = Instant::now();
                let track = Track::named(BUNDLED[k % BUNDLED.len()].0).unwrap();
                let level = 20.0 + (k * 37 % 81) as f32;
                let mut race = Race::qualifying(&track, 8, None, level, k as u32);
                while race.phase() != Phase::Over && race.clock < 600.0 {
                    race.step(&track, Controls::default());
                }
                let timed = race.racers.iter().filter(|r| r.finish.is_some()).count();
                let mut race = race.grid(&track, apex::race::ranked_laps(&std::sync::Arc::new(apex::rival::Ladder::new(&track))));
                let pole = race.order()[0];
                let mut hardest = 0.0f32;
                while race.phase() != Phase::Over && race.clock < 2000.0 {
                    race.step(&track, Controls::default());
                    hardest = hardest.max(race.bump);
                }
                let won = race.order()[0];
                poles.fetch_add((won == pole) as usize, Ordering::Relaxed);
                stopless.fetch_add((race.racers[won].stops == 0) as usize, Ordering::Relaxed);
                let home = race.racers.iter().filter(|r| r.finish.is_some()).count();
                finished.fetch_add(home, Ordering::Relaxed);
                started.fetch_add(8, Ordering::Relaxed);
                let best = race.racers.iter().filter_map(|r| r.finish).fold(f32::MAX, f32::min);
                let last = race.racers.iter().filter_map(|r| r.finish).fold(0.0, f32::max);
                let rescues: usize = race.racers.iter().map(|r| r.rescues).sum();
                let stops: u32 = race.racers.iter().map(|r| r.stops).sum();
                let penalties: f32 = race.racers.iter().map(|r| r.conduct.penalty).sum();
                println!("{k} {} level {level:.0} timed {timed} home {home} spread {:.1} rescues {rescues} stops {stops} penalties {penalties:.0} hardest {hardest:.1} clock {:.0} in {:.0?}", track.id, last - best, race.clock, clock.elapsed());
            });
        }
    });
    println!("{} of {} finished", finished.into_inner(), started.into_inner());
    println!("pole won {} and no stop won {} of {}", poles.into_inner(), stopless.into_inner(), to - from);
}
