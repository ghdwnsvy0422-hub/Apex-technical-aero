use apex::course::BUNDLED;
use apex::rival::Course;
use apex::setup::{best, changes, proven, Setup};
use apex::testing::Ground;
use apex::track::Track;
use std::sync::Mutex;

#[test]
#[ignore]
fn prove() {
    let names: Vec<&str> = std::env::var("T").ok().map(|names| BUNDLED.iter().map(|(id, _)| *id).filter(|id| names.split(',').any(|name| name == *id)).collect()).unwrap_or_else(|| BUNDLED.iter().map(|(id, _)| *id).collect());
    let jobs = Mutex::new(names);
    std::thread::scope(|scope| for _ in 0..3 { scope.spawn(|| loop {
        let Some(name) = jobs.lock().unwrap().pop() else { return };
        let track = Track::named(name).unwrap();
        let first = best(&Course::new(&track)).0;
        let ground = Ground::new(track);
        let lap = |setup: &Setup| ground.drive(setup, 60.0).map_or(f32::MAX, |told| told.lap);
        let climb = |start: Setup| {
            let (mut own, mut now) = (start, lap(&start));
            for _ in 0..12 {
                let next = changes(&own).into_iter().map(|change| change.on(own)).map(|setup| (setup, lap(&setup))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
                if next.1 > now - 0.015 { break; }
                (own, now) = next;
            }
            (own, now)
        };
        let (from, told) = (lap(&first), climb(first));
        let other = climb(Setup { energy: first.energy, ..Setup::default() });
        let (setup, found) = if other.1 < told.1 { other } else { told };
        println!("PROVED {name} {} was {from:.2} now {found:.2} (other start {:.2})", serde_json::to_string(&setup).unwrap(), other.1.max(told.1));
    }); });
}

#[test]
fn a_test_drive_gives_the_same_answer_twice() {
    let ground = Ground::new(Track::aurora());
    let told = ground.drive(&Setup::default(), 60.0).unwrap();
    assert_eq!(ground.drive(&Setup::default(), 60.0), Some(told));
    assert!((told.bends + told.straights - told.lap).abs() < 0.02 && told.top > 60.0, "{told:?}");
    assert!(ground.drive(&Setup::default(), 90.0).unwrap().lap < told.lap);
}

#[test]
fn no_single_change_beats_a_proven_setup() {
    for (id, _) in BUNDLED {
        assert!(proven(id).is_some_and(|setup| setup.sane() == setup), "{id}");
    }
    for name in ["budapest", "monza"] {
        let (ground, right) = (Ground::new(Track::named(name).unwrap()), proven(name).unwrap());
        let lap = |setup: &Setup| ground.drive(setup, 60.0).unwrap().lap;
        let told = lap(&right);
        for change in changes(&right) {
            let other = lap(&change.on(right));
            assert!(other > told - 0.03, "{name} {change:?} {:.3}", other - told);
        }
    }
}
