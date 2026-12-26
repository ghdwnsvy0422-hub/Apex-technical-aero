use apex::race::{Phase, Race};
use apex::sim::Controls;
use apex::track::Track;

fn passes(circuit: &str, seed: u32) -> usize {
    let track = Track::named(circuit).unwrap();
    let mut race = Race::new(&track, 8, None, 40.0, 5, seed);
    let last = *race.order().last().unwrap();
    race.racers[last].rival.as_mut().unwrap().aim_for(46.2);
    let (mut before, mut counted) = (race.order(), 0);
    for tick in 0.. {
        if race.phase() == Phase::Over || race.clock > 1200.0 {
            break;
        }
        race.step(&track, Controls::default());
        if tick % 60 != 0 {
            continue;
        }
        let order = race.order();
        for (at, k) in order.iter().enumerate() {
            let was = before.iter().position(|x| x == k).unwrap();
            let racing = |k: &usize| !race.racers[*k].pitting;
            if at < was && racing(k) && race.racers[*k].lap(track.length) > 1 {
                counted += before[at..was].iter().filter(|x| racing(x)).count();
            }
        }
        before = order;
    }
    counted
}

#[test]
fn cars_pass_each_other_after_the_first_lap_where_the_corners_are_fast() {
    let counts: Vec<usize> = std::thread::scope(|scope| {
        let runs: Vec<_> = ["silverstone", "barcelona"].into_iter().map(|circuit| scope.spawn(move || (1..=6).map(|seed| passes(circuit, seed)).collect::<Vec<_>>())).collect();
        runs.into_iter().flat_map(|run| run.join().unwrap()).collect()
    });
    let mean = counts.iter().sum::<usize>() as f32 / counts.len() as f32;
    println!("{counts:?} {mean}");
    assert!(mean > 7.5, "{counts:?}");
}
