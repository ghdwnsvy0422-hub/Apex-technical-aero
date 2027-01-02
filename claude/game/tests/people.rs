mod bodies;

use bodies::{cast, posed};
use apex::crowd::{Crowd, View, LEVELS};
use apex::mesh::{Frame, Mesh};
use apex::people::{self, fan, figure, Head, Held, Person, Pose, Who, FRAMES, SLOTS};
use apex::track::Track;
use apex::world::World;
use glam::{Mat4, Vec3};
use std::collections::BTreeSet;

const FRAME: Frame = Frame { origin: Vec3::ZERO, right: Vec3::X, back: Vec3::Z };

fn made(who: &Who, pose: &Pose) -> Person {
    let mut mesh = Mesh::default();
    figure(&mut mesh, FRAME, who, pose);
    mesh.people[0]
}

#[test]
fn every_figure_is_a_whole_person_and_grows_simpler_with_distance() {
    assert!(cast().figures.len() >= 30, "{}", cast().figures.len());
    for (figure, dress) in cast().figures.iter().zip(&people::table().figures) {
        let child = dress.name.contains("Child");
        let points = |level: usize| figure.levels[level].vertices.iter().map(|v| Vec3::from(v.pos));
        let (low, high) = (points(0).map(|p| p.y).fold(f32::MAX, f32::min), points(0).map(|p| p.y).fold(0.0, f32::max));
        assert!(low.abs() < 0.03 && if child { (1.3..1.55).contains(&high) } else { (1.62..1.92).contains(&high) }, "{} {low} {high}", dress.name);
        for (level, most) in [9500, 2200, 600, 190, 70, 40].into_iter().enumerate() {
            let shape = &figure.levels[level];
            assert!((10..most).contains(&(shape.indices.len() / 3)), "{} {level} {}", dress.name, shape.indices.len() / 3);
            assert!(shape.indices.iter().all(|i| (*i as usize) < shape.vertices.len()));
            assert!(shape.vertices.iter().all(|v| v.share.iter().map(|s| *s as u32).sum::<u32>() == 255 && v.bones.iter().all(|b| (*b as usize) < SLOTS)));
            let top = points(level).map(|p| p.y).fold(0.0, f32::max);
            assert!((top - high).abs() < 0.12, "{} {level} {top} {high}", dress.name);
        }
    }
}

#[test]
fn feet_rest_on_the_ground_and_the_seated_sit_on_their_seat() {
    for (figure, dress) in cast().figures.iter().zip(&people::table().figures) {
        for (k, clip) in people::clips_for(dress).enumerate() {
            for frame in [0, FRAMES / 2] {
                let points = posed(figure, 1, k, frame);
                let low = points.iter().map(|p| p.y).fold(f32::MAX, f32::min);
                let high = points.iter().map(|p| p.y).fold(f32::MIN, f32::max);
                if clip.seat {
                    let child = dress.name.contains("Child");
                    assert!((-0.50..if child { -0.2 } else { -0.36 }).contains(&low) && (0.5..1.35).contains(&high), "{} {} {low} {high}", dress.name, clip.name);
                    let lap = points.iter().filter(|p| p.x.abs() < 0.12 && p.z.abs() < 0.12).map(|p| p.y).fold(f32::MAX, f32::min);
                    assert!((-0.06..0.09).contains(&lap), "{} {} {lap}", dress.name, clip.name);
                } else {
                    assert!((-0.05..0.05).contains(&low), "{} {} {low}", dress.name, clip.name);
                }
            }
        }
    }
}

#[test]
fn nobody_is_stretched_and_every_movement_returns_to_where_it_began() {
    for (figure, dress) in cast().figures.iter().zip(&people::table().figures) {
        let shape = &figure.levels[1];
        let sides: Vec<(usize, usize, f32)> = shape
            .indices
            .chunks(3)
            .flat_map(|t| [(t[0], t[1]), (t[1], t[2])])
            .map(|(a, b)| (a as usize, b as usize, Vec3::from(shape.vertices[a as usize].pos).distance(Vec3::from(shape.vertices[b as usize].pos))))
            .filter(|(.., long)| *long > 0.03)
            .collect();
        for (k, clip) in people::clips_for(dress).enumerate() {
            let points = posed(figure, 1, k, 3);
            let torn = sides.iter().filter(|(a, b, long)| points[*a].distance(points[*b]) > long * 2.2).count();
            assert!(torn * 50 < sides.len(), "{} {} {torn} of {}", dress.name, clip.name, sides.len());
            let shapes: Vec<Vec<Vec3>> = (0..FRAMES).map(|frame| posed(figure, 4, k, frame)).collect();
            let step = |a: usize, b: usize| shapes[a].iter().zip(&shapes[b]).map(|(p, q)| p.distance(*q)).fold(0.0, f32::max);
            let usual = (1..FRAMES).map(|frame| step(frame - 1, frame)).fold(0.0, f32::max);
            assert!(step(FRAMES - 1, 0) <= usual * 1.2 + 0.01, "{} {}: {} {usual}", dress.name, clip.name, step(FRAMES - 1, 0));
        }
    }
}

#[test]
fn a_crew_wears_the_team_and_never_cheers() {
    let table = people::table();
    for k in 0..200 {
        let tone = k as f32 / 200.0;
        let person = made(&Who::crew(tone, 3.0), &Pose::working(tone));
        assert_eq!(table.figures[person.figure()].kind, "crew");
        assert_eq!(person.team(), Some(3.0));
        assert!(!["cheer", "clap", "photo", "text", "drink"].contains(&person.clip().name.as_str()), "{}", person.clip().name);
    }
    let helmet = made(&Who { head: Head::Helmet, ..Who::crew(0.4, 2.0) }, &Pose::crouching());
    assert_eq!((table.figures[helmet.figure()].kind.as_str(), helmet.head()), ("suit", Head::Helmet));
}

#[test]
fn a_crowd_is_made_of_many_people_doing_many_things() {
    let mut mesh = Mesh::default();
    for k in 0..400 {
        let pick = |p: f32| (k as f32 * p).fract();
        fan(&mut mesh, FRAME, &Who::public(pick(0.6180), pick(0.7548)), pick(0.5698));
    }
    let table = people::table();
    assert!(mesh.people.iter().all(|p| table.figures[p.figure()].kind == "public" && p.team().is_none() && p.clip().seat));
    assert!(mesh.people.iter().map(|p| p.figure()).collect::<BTreeSet<_>>().len() >= 18);
    assert!(mesh.people.iter().map(|p| p.clip().name.as_str()).collect::<BTreeSet<_>>().len() >= 8);
    let held = |held: Held| mesh.people.iter().filter(|p| p.held() == held).count();
    assert!([Held::Phone, Held::Cup, Held::Flag].map(held).into_iter().all(|count| (4..100).contains(&count)));
    let early = mesh.people.iter().filter(|p| p.act[1] < 0.5).count();
    assert!((120..280).contains(&early), "everyone moves at once: {early}");
}

#[test]
fn local_dress_is_seen_only_where_it_is_worn() {
    let gulf = |id: &str| {
        let world = World::build(&Track::named(id).unwrap());
        let local = world.people.iter().filter(|p| people::table().figures[p.figure()].kind == "gulf").count();
        (local, world.people.len())
    };
    let (local, all) = gulf("bahrain");
    assert!(local * 8 > all && local * 2 < all, "{local} of {all}");
    assert_eq!(gulf("zandvoort").0, 0);
}

#[test]
fn a_person_near_the_eye_is_drawn_in_full_and_a_far_one_plainly() {
    let place = |x: f32| made(&Who::public(0.3, 0.4), &Pose::standing(0.05)).moved(Vec3::new(x, 0.0, 0.0));
    let crowd = Crowd::new(&[3.0, 8.0, 20.0, 40.0, 100.0, 400.0, 5000.0].map(place));
    let matrix = Mat4::perspective_infinite_reverse_rh(0.8, 1.5, 0.1) * Mat4::look_to_rh(Vec3::ZERO, Vec3::X, Vec3::Y);
    let view = View { eye: Vec3::Y, matrix: Some(matrix), zoom: 1.0, finest: 0, reach: f32::MAX, sparse: f32::MAX };
    let levels = |view: &View| crowd.order(view, &[]).runs.iter().filter(|(shape, _)| *shape < cast().figures.len() * LEVELS).map(|(shape, range)| (shape % LEVELS, range.len())).collect::<Vec<_>>();
    assert_eq!(levels(&view), [(0, 1), (1, 1), (2, 1), (3, 1), (4, 1), (5, 1)]);
    assert_eq!(levels(&View { zoom: 6.0, ..view }), [(0, 3), (1, 1), (2, 1), (4, 1), (5, 1)]);
    assert_eq!(levels(&View { finest: 3, matrix: None, reach: 90.0, ..view }), [(3, 4)]);
}
