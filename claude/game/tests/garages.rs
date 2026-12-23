use apex::render::CarView;
use apex::track::Track;
use apex::world::{parked, World};
use glam::Vec3;
use std::collections::BTreeSet;

fn seat(car: &CarView) -> (usize, usize) {
    (car.team, car.driver)
}

#[test]
fn every_car_has_a_place_in_its_own_garage() {
    for id in ["barcelona", "monza", "singapore"] {
        let track = Track::named(id).unwrap();
        let world = World::build(&track);
        assert_eq!(world.bays.iter().map(seat).collect::<BTreeSet<_>>().len(), 22, "{id}");
        assert_eq!(world.bays.len(), 22);
        for car in &world.bays {
            let nose = car.body.transform_point3(Vec3::new(0.0, 0.0, -3.0));
            let tail = car.body.transform_point3(Vec3::new(0.0, 0.0, 2.0));
            let away = |p: Vec3| track.locate(p.x, p.z, None).d.abs() - track.pit_wall;
            assert!(away(nose) > apex::track::GARAGE_DOOR + 0.4 && away(tail) > away(nose) + 4.0, "{id} {} {}", away(nose), away(tail));
            let floor = car.wheels.iter().map(|wheel| wheel.w_axis.y).sum::<f32>() / 4.0;
            let ground = track.verge(&track.at(track.locate(nose.x, nose.z, None).s), track.locate(nose.x, nose.z, None).d);
            assert!((0.25..1.3).contains(&(floor - ground)), "{id} {floor} {ground}");
        }
    }
}

#[test]
fn a_car_on_the_track_is_not_in_its_garage_as_well() {
    let track = Track::named("barcelona").unwrap();
    let world = World::build(&track);
    let eye = world.bays[4].body.w_axis.truncate();
    let racing = [world.bays[3], world.bays[4]];
    let shown = parked(&world.bays, &racing, eye);
    assert!(!shown.is_empty() && shown.iter().all(|car| car.body.w_axis.truncate().distance(eye) < 100.0));
    assert!(shown.iter().all(|car| racing.iter().all(|other| seat(other) != seat(car))));
    assert!(parked(&world.bays, &racing, eye + Vec3::Y * 900.0).is_empty());
}
