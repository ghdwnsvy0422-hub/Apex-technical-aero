use apex::course::BUNDLED;
use apex::race::{grid_paint, slot, FRONT_ROW, SLOT};
use apex::sim::FRONT_AXLE_Z;
use apex::track::Track;

const HALF_CAR: f32 = 0.95;

#[test]
fn every_car_stops_behind_the_front_line_of_its_own_box() {
    for (id, _) in BUNDLED {
        let track = Track::named(id).unwrap();
        let paint = grid_paint(&track);
        for place in 0..paint.boxes {
            let (s, d) = slot(&track, place);
            let line = track.length - paint.first - place as f32 * paint.gap;
            let axle = s - FRONT_AXLE_Z;
            assert!((0.2..0.9).contains(&(line - axle)), "{id} {place}: axle {axle}, line {line}");
            let middle = if place % 2 == 0 { -paint.offset } else { paint.offset };
            assert!((middle - d).abs() < 0.01, "{id} {place}: box {middle}, car {d}");
            assert!(paint.half_width > HALF_CAR + 0.2, "{id}");
            assert!(d.abs() + paint.half_width < track.half_width - 0.2, "{id}: the box leaves the road");
        }
        assert_eq!(paint.boxes, 22);
        assert!(2.0 * paint.offset > 2.0 * paint.half_width + 0.3, "{id}: neighbouring boxes touch");
    }
    assert_eq!((FRONT_ROW, SLOT), (12.0, 8.0));
}

#[test]
fn a_car_set_down_on_a_slope_stands_on_all_its_tyres() {
    for id in ["spa", "spielberg", "austin", "suzuka", "monaco"] {
        let track = Track::named(id).unwrap();
        for k in 0..40 {
            let s = k as f32 / 40.0 * track.length;
            let car = apex::sim::Car::on_grid(&track, s, 0.0);
            for wheel in 0..4 {
                let hub = car.wheel_transform(wheel).w_axis;
                let gap = hub.y - apex::sim::WHEEL_RADIUS - track.ground(hub.x, hub.z, Some(car.track_index())).0;
                assert!(gap.abs() < 0.03, "{id} at {s:.0} wheel {wheel}: {gap:.3}");
            }
        }
    }
}
