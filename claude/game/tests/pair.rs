use apex::pair::{Pair, Part, HELD};
use apex::setup::Setup;
use apex::testing::Day;
use apex::track::Track;

fn pair(circuit: &str, own: Setup, before: Setup) -> Pair {
    Pair::of(circuit, [own, before], &Day::dry(60.0, 10), (1, 0)).expect("a corner to compare")
}

fn play(pair: &mut Pair) -> Vec<[f32; 2]> {
    let mut seen = Vec::new();
    while !pair.is_over() {
        seen.push(pair.places());
        pair.advance(1.0 / 60.0);
    }
    seen
}

#[test]
fn both_cars_enter_the_deciding_corner_at_the_same_moment_and_leave_it_apart() {
    let (stuck, slim) = (Setup { wing: 1.0, ..Setup::default() }, Setup { wing: -1.0, ..Setup::default() });
    for circuit in ["spielberg", "monaco"] {
        let mut pair = pair(circuit, stuck, slim);
        let track = Track::named(circuit).unwrap();
        let first = pair.places();
        assert!((first[0] - first[1]).abs() < 0.5, "{circuit} {first:?}");
        let seen = play(&mut pair);
        let last = seen[seen.len() - 1];
        let told = pair.told();
        println!("{circuit} corner {} {:.1} s, {first:?} to {last:?}, {told:?}", pair.place.name(), seen.len() as f32 / 60.0);
        assert!(told.gap.abs() > 0.02, "{told:?}");
        assert_eq!(told.gap < 0.0, last[0] > last[1], "{told:?} {last:?}");
        assert!(seen.len() as f32 / 60.0 > 4.0 && (seen.len() as f32 / 60.0) < 24.0 + HELD);
        for pace in told.speeds {
            assert!(pace > 5.0 && pace < 110.0);
        }
        assert!(last.iter().all(|s| (0.0..=track.length).contains(s)));
    }
}

#[test]
fn the_new_car_is_solid_and_the_old_one_a_ghost_and_the_camera_keeps_both_in_view() {
    let mut pair = pair("spielberg", Setup { wing: 1.0, ..Setup::default() }, Setup { wing: -1.0, ..Setup::default() });
    let track = Track::named("spielberg").unwrap();
    let mut before = None;
    while !pair.is_over() {
        let still = pair.still(&track);
        assert_eq!(still.cars.iter().map(|car| car.ghost).collect::<Vec<_>>(), [false, true]);
        assert!(still.cars.iter().all(|car| (car.team, car.driver) == (1, 0)));
        let look = (still.camera.target - still.camera.eye).normalize();
        for car in &still.cars {
            let to = car.body.w_axis.truncate() - still.camera.eye;
            assert!(look.dot(to.normalize()) > (still.camera.fov * 0.5).cos(), "a car left the picture");
            assert!(to.length() > 4.0);
        }
        if let Some(before) = before.replace(still.camera.eye) {
            assert!(before.distance(still.camera.eye) < 2.5, "the camera jumped {}", before.distance(still.camera.eye));
        }
        let ground = track.ground(still.camera.eye.x, still.camera.eye.z, None).0;
        assert!(still.camera.eye.y > ground + 1.0);
        pair.advance(1.0 / 60.0);
    }
}

#[test]
fn two_setups_that_drive_alike_have_nothing_to_show() {
    let same = Setup::default();
    assert!(Pair::of("spielberg", [same, same], &Day::dry(60.0, 10), (0, 0)).is_none());
}

#[test]
fn a_wet_test_is_shown_on_a_wet_road() {
    let (stuck, slim) = (Setup { wing: 1.0, ..Setup::default() }, Setup { wing: -1.0, ..Setup::default() });
    let track = Track::named("spielberg").unwrap();
    let water = |day: Day| Pair::of("spielberg", [stuck, slim], &day, (1, 0)).unwrap().still(&track).air.unwrap().wet;
    let wet = water(Day { water: 0.5, ..Day::dry(60.0, 10) });
    assert!(wet.water == 0.5 && wet.rain > 0.0);
    let dry = water(Day::dry(60.0, 10));
    assert_eq!((dry.water, dry.rain), (0.0, 0.0));
}

#[test]
fn the_scene_begins_shortly_before_the_brakes_and_is_slowest_in_the_corner() {
    let (stuck, slim) = (Setup { wing: 1.0, ..Setup::default() }, Setup { wing: -1.0, ..Setup::default() });
    let (slow, late) = (Setup { balance: -1.0, ..Setup::default() }, Setup::default());
    let mut through = 0;
    for (circuit, own, before) in [("spielberg", stuck, slim), ("monza", stuck, slim), ("monaco", stuck, slim), ("budapest", stuck, slim), ("spielberg", slow, late), ("monza", slow, late), ("spielberg", late, slim)] {
        let mut pair = pair(circuit, own, before);
        let begun = pair.places()[0];
        let pace = |pair: &Pair| pair.told().speeds.iter().sum::<f32>() * 0.5;
        let (mut top, mut seen) = ((begun, 0.0), Vec::new());
        while !pair.is_over() {
            let now = pace(&pair);
            if seen.iter().all(|(speed, _)| *speed <= now + 0.5) {
                top = (pair.places()[0], now);
            }
            seen.push((now, pair.pace()));
            pair.advance(1.0 / 60.0);
        }
        println!("{circuit} corner {}: begins {:.0} m before the brakes, {}", pair.place.name(), top.0 - begun, pair.verdict());
        assert!(pair.later().is_none_or(|later| pair.place.part == Part::Through && later.abs() < 40.0));
        if pair.place.part != Part::Through {
            assert!(!pair.verdict().contains("코너를") && seen.iter().all(|(_, pace)| *pace == seen[0].1));
            continue;
        }
        through += 1;
        assert!(top.0 - begun < 90.0, "{circuit} {top:?} {begun}");
        let slow = seen.iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
        let fast = seen.iter().max_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
        assert!(slow < 0.45 && fast > 0.6, "{slow} {fast}");
        pair.rewind();
        assert_eq!(pair.places()[0], begun);
        assert!(!pair.is_over());
    }
    assert!(through >= 2, "only {through} scenes show a corner");
}
