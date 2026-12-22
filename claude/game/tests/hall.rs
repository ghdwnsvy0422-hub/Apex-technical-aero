use apex::game::Game;
use apex::hall;
use apex::light::LampGrid;
use apex::menu::{circuits, Page};
use apex::track::Track;
use glam::{Vec2, Vec3};

#[test]
fn the_garage_is_far_below_and_beside_every_circuit() {
    for circuit in circuits() {
        let track = Track::named(&circuit.id).unwrap();
        let frame = hall::frame(&track);
        let lowest = track.samples.iter().map(|sample| sample.pos.y).fold(f32::MAX, f32::min);
        assert!(frame.origin.y < lowest - 150.0, "{}", circuit.id);
        let near = track.samples.iter().map(|sample| Vec2::new(sample.pos.x - frame.origin.x, sample.pos.z - frame.origin.z).length()).fold(f32::MAX, f32::min);
        assert!(near > 150.0, "{} {near}", circuit.id);
    }
}

#[test]
fn the_camera_stays_in_the_garage_and_looks_at_the_car() {
    let track = Track::aurora();
    let frame = hall::frame(&track);
    for size in [Vec2::new(1280.0, 720.0), Vec2::new(3440.0, 1440.0), Vec2::new(1024.0, 768.0)] {
        for k in 0..200 {
            let camera = hall::camera(&track, size, k as f32);
            let out = camera.eye - frame.origin;
            let place = Vec3::new(out.dot(frame.right), out.y, out.dot(frame.back));
            assert!(place.x.abs() < hall::HALF.x - 0.3 && place.z.abs() < hall::HALF.z - 0.3, "{size} {k} {place}");
            assert!(place.y > 0.4 && place.y < hall::HALF.y - 0.3, "{size} {k} {place}");
            let to = (frame.origin + Vec3::Y * 0.5 - camera.eye).normalize();
            let facing = to.dot((camera.target - camera.eye).normalize());
            assert!(facing > (camera.fov * 0.5 * size.x / size.y).cos(), "{size} {k} {facing}");
        }
    }
}

#[test]
fn the_car_stands_on_the_garage_floor() {
    let game = Game::new(None);
    let track = &game.track;
    let parked = hall::park(track, &game.car_view());
    let frame = hall::frame(track);
    for wheel in parked.wheels {
        let centre = wheel.w_axis.truncate();
        assert!((centre.y - apex::sim::WHEEL_RADIUS - frame.origin.y).abs() < 0.03, "{}", centre.y - frame.origin.y);
        assert!((centre - frame.origin).length() < 2.5);
    }
    assert!((parked.body.transform_vector3(Vec3::Y) - Vec3::Y).length() < 0.02);
    assert_eq!(parked.team, game.team);
}

#[test]
fn the_garage_is_lit_from_all_sides() {
    let track = Track::aurora();
    let (chunk, lamps) = hall::build(&track);
    assert!(chunk.vertices.len() > 500);
    let grid = LampGrid::new(&lamps);
    let frame = hall::frame(&track);
    for (x, z) in [(0.0, 0.0), (1.5, -2.5), (-1.5, 2.0)] {
        let p = frame.at(Vec3::new(x, 0.5, z));
        let near = grid.near(p);
        assert_eq!(near.len(), lamps.len());
        for normal in [Vec3::Y, Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
            let light: f32 = near.iter().map(|k| lamps[*k as usize].light(p, normal).x).sum();
            assert!(light > 0.3, "{x} {z} {normal} {light}");
        }
    }
}

#[test]
fn home_pages_are_in_the_garage_and_race_choices_on_the_circuit() {
    for page in [Page::Main, Page::Shop, Page::Garage, Page::Settings, Page::Records] {
        assert!(page.is_indoors(), "{page:?}");
    }
    for page in [Page::Race, Page::Free, Page::Prepare, Page::Pause, Page::Result] {
        assert!(!page.is_indoors(), "{page:?}");
    }
}
