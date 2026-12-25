mod bodies;

use bodies::stood;
use apex::game::Game;
use apex::hall::{self, Look};
use apex::menu::Item;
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
            let camera = hall::camera(&track, size, k as f32, Look::default());
            let out = camera.eye - frame.origin;
            let place = Vec3::new(out.dot(frame.right), out.y, out.dot(frame.back));
            assert!(place.cmpgt(hall::LOW + 0.3).all() && place.cmplt(hall::HIGH - 0.3).all(), "{size} {k} {place}");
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
    let parked = hall::park(track, &game.car_view(), Look::default());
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
fn choosing_a_part_puts_the_part_itself_in_view() {
    use apex::sim::wheel_centre;
    let game = Game::new(None);
    let track = &game.track;
    let frame = hall::frame(track);
    let place = |p: Vec3| {
        let away = p - frame.origin;
        Vec3::new(away.dot(frame.right), away.y, away.dot(frame.back))
    };
    let size = Vec2::new(1920.0, 1080.0);
    let seen = |look: Look, spot: Vec3| {
        let camera = hall::camera(track, size, 0.0, look);
        let at = (glam::Mat4::perspective_infinite_reverse_rh(camera.fov, size.x / size.y, 0.1) * glam::Mat4::look_at_rh(camera.eye, camera.target, camera.up)).project_point3(frame.at(spot));
        (0.0..0.95).contains(&at.x) && (-0.55..0.4).contains(&at.y)
    };
    for item in [Item::Suspension, Item::Balance] {
        let look = Look::at(Some(item));
        let (on, off) = (hall::park(track, &game.car_view(), Look::default()), hall::park(track, &game.car_view(), look));
        let moved: Vec<f32> = (0..4).map(|k| on.wheels[k].w_axis.distance(off.wheels[k].w_axis)).collect();
        assert!(moved[1] > 1.2 && moved[0] + moved[2] + moved[3] < 1e-3, "{moved:?}");
        assert!(seen(look, wheel_centre(1)), "the bare hub is out of view");
    }
    let (chunk, _) = hall::build(track);
    let stand = hall::STAND;
    let parts = chunk.vertices.iter().map(|v| place(v.pos.into())).filter(|p| (p.x - stand.x).abs() < 0.5 && (p.z - stand.z).abs() < 1.3 && (0.5..1.3).contains(&p.y)).count();
    assert!(parts > 5000, "{parts}");
    assert!(seen(Look::at(Some(Item::Energy)), stand + Vec3::new(0.0, 0.75, -0.9)) && seen(Look::at(Some(Item::Gearbox)), stand + Vec3::new(0.0, 0.7, 0.6)));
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

#[test]
fn the_crew_works_around_the_car_without_hiding_it() {
    use apex::mesh::material as m;
    let track = Track::aurora();
    let (chunk, _) = hall::build(&track);
    let frame = hall::frame(&track);
    let place = |p: [f32; 3]| {
        let away = Vec3::from(p) - frame.origin;
        Vec3::new(away.dot(frame.right), away.y, away.dot(frame.back))
    };
    let staff = hall::staff(&track);
    assert!(staff.len() >= 9, "{}", staff.len());
    let people: Vec<Vec3> = staff.iter().flat_map(|person| [0, 11, 22].map(|frame| stood(person, 1, frame))).flatten().map(|p| place(p.into())).collect();
    assert!(people.iter().all(|p| p.x > hall::LOW.x && p.x < hall::HIGH.x && p.z > hall::LOW.z && p.z < hall::HIGH.z && p.y > -0.02 && p.y < 2.2));
    assert!(people.iter().all(|p| !(p.x.abs() < 0.55 && (-2.6..2.2).contains(&p.z) && p.y < 0.8)), "someone stands in the car");
    assert!(people.iter().any(|p| p.x.abs() < 2.4 && p.z.abs() < 3.0), "nobody works on the car");
    let near: Vec<Vec3> = chunk.vertices.iter().filter(|v| !matches!(v.material, m::FLOOR | m::TUBE)).map(|v| place(v.pos)).chain(people).filter(|p| p.y > 0.1).collect();
    for k in 0..20 {
        let eye = place(hall::camera(&track, Vec2::new(1920.0, 1080.0), k as f32 * 4.0, Look::default()).eye.into());
        for goal in [Vec3::new(0.9, 0.4, -1.8), Vec3::new(0.9, 0.4, 1.6), Vec3::new(0.0, 0.8, 0.0), Vec3::new(0.0, 0.3, -2.9), Vec3::new(0.0, 0.8, 2.3)] {
            let way = goal - eye;
            let hidden = near.iter().any(|p| {
                let t = (*p - eye).dot(way) / way.length_squared();
                (0.05..0.94).contains(&t) && (eye + way * t).distance(*p) < 0.15
            });
            assert!(!hidden, "{k} {goal}");
        }
    }
    for item in [Item::Aero, Item::Gearbox, Item::Suspension, Item::Energy] {
        for k in 0..20 {
            let camera = hall::camera(&track, Vec2::new(1920.0, 1080.0), k as f32 * 4.0, Look::at(Some(item)));
            let (eye, goal) = (place(camera.eye.into()), place(camera.target.into()));
            let ahead = (goal - eye).normalize();
            let close = near.iter().find(|p| {
                let way = **p - eye;
                way.length() < 1.7 && way.normalize().dot(ahead) > 0.82
            });
            assert!(close.is_none(), "{item:?} {k} sees {close:?} from {eye}");
        }
    }
}

#[test]
fn the_garage_is_as_bright_beside_every_circuit() {
    for circuit in circuits().iter().step_by(3) {
        let track = Track::named(&circuit.id).unwrap();
        let (_, own) = hall::build(&track);
        let road = track.samples.iter().step_by(200).map(|s| apex::light::Lamp::new(s.pos + Vec3::Y * 20.0, s.pos, 60.0, Vec3::ONE, 1.0));
        let lamps: Vec<_> = road.chain(own.iter().copied()).collect();
        let grid = LampGrid::new(&lamps);
        let frame = hall::frame(&track);
        for k in 0..60 {
            let p = frame.at(Vec3::new(-5.0 + (k % 10) as f32 * 1.7, 1.0, -9.5 + (k / 10) as f32 * 3.4));
            let whole: f32 = own.iter().map(|lamp| lamp.light(p, Vec3::Y).x).sum();
            let near: f32 = grid.near(p).iter().map(|k| lamps[*k as usize].light(p, Vec3::Y).x).sum();
            assert!(near > whole * 0.98, "{} {p} {near} {whole}", circuit.id);
        }
    }
}

#[test]
fn the_gap_under_the_car_is_in_view_and_grows_with_its_height() {
    use apex::game::standing;
    use apex::setup::Setup;
    let size = Vec2::new(1600.0, 900.0);
    let look = Look::at(Some(Item::Height));
    let mut game = Game::new(None);
    let gaps = [-1.0, 0.0, 1.0].map(|height| {
        game.car.fit(Setup { height, ..Setup::default() }.tune());
        let camera = hall::camera(&game.track, size, 0.0, look);
        let ([floor, ground], gap) = hall::gap(&camera, &hall::park(&game.track, &standing(&game.car, (0, 0), 0), look), size);
        assert!(floor.x > size.x * 0.48 && floor.x < size.x * 0.8 && ground.y < size.y * 0.74 && floor.y > size.y * 0.45, "{floor} {ground}");
        assert!((ground.y - floor.y) > 25.0, "{floor} {ground}");
        gap
    });
    for pair in gaps.windows(2) {
        assert!((pair[1] - pair[0] - 0.024).abs() < 0.002, "{gaps:?}");
    }
}
