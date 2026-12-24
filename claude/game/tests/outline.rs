use apex::outline::{Outline, POINTS};
use apex::track::Track;
use glam::{Vec2, Vec3};

#[test]
fn the_pit_screens_draw_the_circuit_being_raced() {
    for id in ["monaco", "silverstone", "las_vegas"] {
        let track = Track::named(id).unwrap();
        let outline = Outline::new(&track);
        let points: Vec<Vec2> = outline.points.iter().flat_map(|p| [Vec2::new(p.x, p.y), Vec2::new(p.z, p.w)]).collect();
        assert_eq!(points.len(), POINTS);
        assert!(points.iter().all(|p| p.x > 0.05 && p.x < 0.80 && p.y > 0.03 && p.y < 0.47), "{id}");
        for sample in track.samples.iter().step_by(50) {
            let p = outline.place(sample.pos);
            let near = (0..POINTS).map(|k| {
                let (a, b) = (points[k], points[(k + 1) % POINTS]);
                let share = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                p.distance(a.lerp(b, share))
            });
            let off = near.fold(f32::MAX, f32::min);
            assert!(off < 0.012, "{id} {off}");
        }
    }
}

#[test]
fn the_pit_screens_show_each_car_where_it_is() {
    let track = Track::named("spa").unwrap();
    let outline = Outline::new(&track);
    let places: Vec<Vec3> = [0.0, 2000.0].map(|s| track.at(s).pos).to_vec();
    let dots = outline.dots(places.iter().copied().zip([3, 7]));
    assert_eq!((dots[0].z, dots[1].z, dots[1].w, dots[2].w), (3.0, 7.0, 1.0, 0.0));
    assert!(Vec2::new(dots[1].x, dots[1].y).distance(outline.place(places[1])) < 1e-5);
    let north = outline.place(places[0] - Vec3::Z * 100.0);
    assert!(north.y > outline.place(places[0]).y);
}
