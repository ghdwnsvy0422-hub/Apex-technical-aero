use apex::course::KERB_WIDTH;
use apex::driver::{autopilot, LapTimer};
use apex::sim::{Car, TICK};
use apex::track::Track;
use apex::world::World;
use glam::{Vec2, Vec3};
use std::sync::OnceLock;

const NEAR: f32 = 60.0;
const CLEAR: f32 = 5.0;

struct Scene {
    track: Track,
    world: World,
    lower: usize,
    upper: usize,
}

fn scene() -> &'static Scene {
    static SCENE: OnceLock<Scene> = OnceLock::new();
    SCENE.get_or_init(|| {
        let track = Track::named("suzuka").unwrap_or_else(|reason| panic!("{reason}"));
        let (lower, upper) = crossing(&track);
        Scene { world: World::build(&track), track, lower, upper }
    })
}

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

fn crossing(track: &Track) -> (usize, usize) {
    let at = |s: f32| track.sample_at(s).0;
    let mut best = (f32::MAX, 0, 0);
    for i in at(2100.0)..at(2400.0) {
        for k in at(4450.0)..at(4800.0) {
            let gap = flat(track.samples[i].pos).distance(flat(track.samples[k].pos));
            if gap < best.0 {
                best = (gap, i, k);
            }
        }
    }
    assert!(best.0 < 1.5, "{best:?}");
    (best.1, best.2)
}

fn walk(points: [Vec3; 3], gap: f32, mut visit: impl FnMut(Vec3)) {
    let longest = (0..3).map(|k| points[k].distance(points[(k + 1) % 3])).fold(0.0, f32::max);
    let parts = (longest / gap).ceil().clamp(1.0, 400.0) as usize;
    for i in 0..=parts {
        for k in 0..=parts - i {
            let (u, v) = (i as f32 / parts as f32, k as f32 / parts as f32);
            visit(points[0] * (1.0 - u - v) + points[1] * u + points[2] * v);
        }
    }
}

fn solids(scene: &Scene, around: f32, ground: bool) -> Vec<[Vec3; 3]> {
    let middle = flat(scene.track.samples[scene.lower].pos);
    let mut found = Vec::new();
    let mut keep = |points: [Vec3; 3]| {
        let (low, high) = (points[0].min(points[1]).min(points[2]), points[0].max(points[1]).max(points[2]));
        if middle.clamp(flat(low), flat(high)).distance(middle) < around {
            found.push(points);
        }
    };
    if ground {
        for chunk in &scene.world.ground {
            chunk.indices.chunks(3).for_each(|t| keep([0, 1, 2].map(|k| Vec3::from(chunk.vertices[t[k] as usize].pos))));
        }
    } else {
        for chunk in &scene.world.props {
            chunk.indices.chunks(3).for_each(|t| keep([0, 1, 2].map(|k| Vec3::from(chunk.vertices[t[k] as usize].pos))));
        }
    }
    found
}

fn above(triangle: &[Vec3; 3], p: Vec2) -> Option<f32> {
    let [a, b, c] = triangle.map(flat);
    let whole = (b - a).perp_dot(c - a);
    if whole.abs() < 1e-6 {
        return None;
    }
    let (u, v) = ((p - a).perp_dot(c - a) / whole, (b - a).perp_dot(p - a) / whole);
    (u >= -1e-3 && v >= -1e-3 && u + v <= 1.001).then(|| triangle[0].y + (triangle[1].y - triangle[0].y) * u + (triangle[2].y - triangle[0].y) * v)
}

#[test]
fn the_upper_road_leaves_five_clear_metres_above_the_lower_one() {
    let scene = scene();
    let track = &scene.track;
    let (low, high) = (track.samples[scene.lower].pos.y, track.samples[scene.upper].pos.y);
    assert!((6.2..7.0).contains(&(high - low)), "{low} {high}");
    let mut solid = solids(scene, 40.0, false);
    solid.extend(solids(scene, 40.0, true));
    let mut roofed = 0;
    for i in scene.lower - 15..=scene.lower + 15 {
        let sample = &track.samples[i];
        let wide = track.half_width + KERB_WIDTH;
        for k in -12..=12 {
            let d = wide * k as f32 / 12.0;
            let place = flat(sample.pos + sample.right * d);
            let road = track.profile(sample, d).0;
            let roof = solid.iter().filter_map(|t| above(t, place)).filter(|y| *y > road + 0.15).fold(f32::MAX, f32::min);
            assert!(roof - road >= CLEAR, "{:.2} m clear at {:.0} m, {d:.1} m aside", roof - road, i as f32 * track.step);
            roofed += (roof < road + 6.5) as usize;
        }
    }
    assert!(roofed > 60, "{roofed}");
}

#[test]
fn nothing_solid_stands_in_the_way_of_either_road() {
    let scene = scene();
    let track = &scene.track;
    for ground in [false, true] {
        let solid = solids(scene, NEAR + 30.0, ground);
        for (name, middle) in [("lower", scene.lower), ("upper", scene.upper)] {
            let mut hits = Vec::new();
            for triangle in &solid {
                walk(*triangle, 0.4, |p| {
                    let found = track.locate(p.x, p.z, Some(middle));
                    let sample = track.interpolated(found.index, found.blend);
                    let away = flat(p).distance(flat(sample.pos + sample.right * found.d));
                    let rise = p.y - track.profile(&sample, found.d).0;
                    let barrier = sample.barrier[(found.d > 0.0) as usize];
                    let room = if rise > 3.5 { barrier - 0.6 } else { barrier - 0.25 };
                    let room = if ground { room } else { room.min(track.half_width + 4.0) };
                    let along = (found.s - middle as f32 * track.step).abs();
                    if away < 0.5 && along < NEAR && found.d.abs() < room && (0.15..CLEAR).contains(&rise) {
                        hits.push((found.s, found.d, rise));
                    }
                });
            }
            assert!(hits.is_empty(), "{name} ground {ground}: {} such as {:?}", hits.len(), &hits[..hits.len().min(6)]);
        }
    }
}

#[test]
fn both_roads_lie_on_top_of_the_ground() {
    let scene = scene();
    let track = &scene.track;
    let ground = solids(scene, NEAR + 30.0, true);
    for middle in [scene.lower, scene.upper] {
        for i in (middle - 30..=middle + 30).step_by(2) {
            let sample = &track.samples[i];
            for d in [-7.0, -3.5, 0.3, 3.5, 7.0] {
                let place = flat(sample.pos + sample.right * d);
                let road = track.profile(sample, d).0;
                let near = ground.iter().filter_map(|t| above(t, place)).any(|y| (y - road).abs() < 0.1);
                assert!(near, "no road at {:.0} m, {d} m aside", i as f32 * track.step);
            }
        }
    }
}

#[test]
fn the_bridge_is_narrow_and_the_road_below_is_not() {
    let scene = scene();
    let track = &scene.track;
    let kerb = track.half_width + KERB_WIDTH;
    for i in scene.upper - 3..=scene.upper + 3 {
        let sample = &track.samples[i];
        for side in 0..2 {
            assert!((kerb..kerb + 0.6).contains(&sample.barrier[side]), "{:?}", sample.barrier);
            assert!((0.2..0.7).contains(&(sample.reach[side] - sample.barrier[side])), "{:?} {:?}", sample.barrier, sample.reach);
        }
    }
    for i in scene.lower - 30..=scene.lower + 30 {
        assert!(track.samples[i].barrier.iter().all(|b| *b > kerb + 1.5), "{i} {:?}", track.samples[i].barrier);
    }
    for i in [scene.lower - 48, scene.lower + 48, scene.upper - 48] {
        assert!(track.samples[i].barrier.iter().all(|b| *b > 13.0), "{i} {:?}", track.samples[i].barrier);
    }
}

#[test]
fn walls_hold_up_both_ends_of_the_bridge() {
    let scene = scene();
    let track = &scene.track;
    let solid = solids(scene, 40.0, false);
    let (under, over) = (&track.samples[scene.lower], &track.samples[scene.upper]);
    for sign in [-1.0, 1.0] {
        for aside in [-5.0, 0.0, 5.0] {
            for height in [0.5, 2.0, 3.5, 4.5, 5.2] {
                let from = (over.pos + over.right * aside).with_y(under.pos.y + height);
                let toward = over.tangent.with_y(0.0).normalize() * sign;
                let hit = solid.iter().filter_map(|t| struck(t, from, toward)).fold(f32::MAX, f32::min);
                let away = (from + toward * hit - under.pos).dot(under.right).abs();
                assert!((9.5..11.5).contains(&away), "{away} at {height} m, {aside} m aside");
            }
        }
    }
}

fn struck(t: &[Vec3; 3], from: Vec3, toward: Vec3) -> Option<f32> {
    let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
    let p = toward.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-7 {
        return None;
    }
    let u = (from - t[0]).dot(p) / det;
    let q = (from - t[0]).cross(e1);
    let v = toward.dot(q) / det;
    let far = e2.dot(q) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far > 0.0).then_some(far)
}

#[test]
fn no_gap_opens_between_the_walls_and_the_deck() {
    let scene = scene();
    let track = &scene.track;
    let mut solid = solids(scene, 40.0, false);
    solid.extend(solids(scene, 40.0, true));
    for i in scene.lower - 14..=scene.lower + 14 {
        for half in [0.0, 0.5] {
            let sample = track.at((i as f32 + half) * track.step);
            for side in 0..2 {
                let sign = if side == 0 { -1.0 } else { 1.0 };
                let wall = sample.pos + sample.right * sign * (sample.barrier[side] + 0.75);
                let found = track.locate(wall.x, wall.z, Some(scene.upper));
                let over = track.interpolated(found.index, found.blend);
                let past = found.d.abs() - over.barrier[(found.d > 0.0) as usize] - 0.4;
                let road = track.profile(&over, found.d).0;
                if !(-6.0..2.0).contains(&past) {
                    continue;
                }
                for below in [0.15, 0.5, 0.8, 1.1, 1.5, 2.5] {
                    if past < 0.0 && below < 1.1 {
                        continue;
                    }
                    let from = sample.pos.with_y(road - below - past.max(0.0) / 1.6);
                    let hit = solid.iter().filter_map(|t| struck(t, from, sample.right * sign)).fold(f32::MAX, f32::min);
                    assert!(hit < sample.barrier[side] + 1.8, "open {below} m under the road at {:.0} m, side {side}, {past:.1} m past the deck", (i as f32 + half) * track.step);
                }
            }
        }
    }
}

#[test]
fn the_ground_is_whole_right_up_to_the_walls() {
    let scene = scene();
    let track = &scene.track;
    let ground = solids(scene, 60.0, true);
    let middle = flat(track.samples[scene.lower].pos);
    let past = |p: Vec2, own: usize| {
        let found = track.locate(p.x, p.y, Some(own));
        found.d.abs() - track.interpolated(found.index, found.blend).barrier[(found.d > 0.0) as usize] - 0.4
    };
    let (mut holes, mut checked) = (Vec::new(), 0);
    for i in -70..=70 {
        for k in -70..=70 {
            let p = middle + Vec2::new(i as f32, k as f32) * 0.5;
            let (low, high) = (past(p, scene.lower), past(p, scene.upper));
            if low < 0.8 || high < 0.2 {
                continue;
            }
            checked += 1;
            let top = ground.iter().filter_map(|t| above(t, p)).fold(f32::MIN, f32::max);
            let wanted = track.terrain_height(p.x, p.y).0;
            if top < wanted - 0.7 || top > wanted + 1.0 {
                holes.push((p - middle, low, high, top - wanted));
            }
        }
    }
    assert!(checked > 3000, "{checked}");
    assert!(holes.is_empty(), "{} of {checked} such as {:?}", holes.len(), &holes[..holes.len().min(200)]);
}

#[test]
fn the_banks_face_the_sky() {
    let scene = scene();
    let middle = flat(scene.track.samples[scene.lower].pos);
    let near = scene.world.ground.iter().flat_map(|c| &c.vertices).filter(|v| flat(v.pos.into()).distance(middle) < 90.0);
    let bad: Vec<_> = near.filter(|v| !(v.normal[1] > 0.6)).map(|v| (Vec3::from(v.pos), v.normal, v.path[0])).collect();
    assert!(bad.is_empty(), "{} such as {:?}", bad.len(), &bad[..bad.len().min(4)]);
}

#[test]
fn no_ground_hangs_over_the_lower_road_outside_the_bridge() {
    let scene = scene();
    let track = &scene.track;
    let mut flaps = Vec::new();
    for triangle in solids(scene, 40.0, true) {
        walk(triangle, 0.3, |p| {
            let found = track.locate(p.x, p.z, Some(scene.lower));
            let sample = track.interpolated(found.index, found.blend);
            let over = track.locate(p.x, p.z, Some(scene.upper));
            let bridge = track.interpolated(over.index, over.blend);
            let past = over.d.abs() - bridge.barrier[(over.d > 0.0) as usize] - 0.4;
            let within = found.d.abs() < sample.barrier[(found.d > 0.0) as usize] + 0.35;
            if within && past > 0.2 && p.y - track.profile(&sample, found.d).0 > 0.3 {
                flaps.push((found.s, found.d, past));
            }
        });
    }
    assert!(flaps.is_empty(), "{} such as {:?}", flaps.len(), &flaps[..flaps.len().min(4)]);
}

#[test]
fn the_banks_behind_the_barriers_are_not_paved() {
    let scene = scene();
    let middle = flat(scene.track.samples[scene.lower].pos);
    let near = |v: &&apex::mesh::GroundVertex| flat(v.pos.into()).distance(middle) < 60.0 && v.path[0].abs() < 100.0;
    let banks = scene.world.ground.iter().flat_map(|c| &c.vertices).filter(near).filter(|v| v.path[0].abs() > v.edge[2] + 0.55);
    let paved = banks.clone().filter(|v| v.edge[1] > 0.2).count();
    assert!(banks.count() > 200 && paved == 0, "{paved}");
}

#[test]
fn a_hint_never_leads_to_the_other_road() {
    let scene = scene();
    let track = &scene.track;
    for (own, other) in [(scene.lower, scene.upper), (scene.upper, scene.lower)] {
        for i in own - 20..=own + 20 {
            let sample = &track.samples[i];
            for d in [-7.0, 0.0, 7.0] {
                let p = sample.pos + sample.right * d;
                let found = track.locate(p.x, p.z, Some(i));
                assert!((found.s - i as f32 * track.step).abs() < 4.0 && (found.d - d).abs() < 0.5, "{i} {d} {found:?}");
                assert!(found.index.abs_diff(other) > 1000);
            }
        }
    }
}

#[test]
fn plants_stand_on_the_ground_and_clear_of_both_roads() {
    let scene = scene();
    let track = &scene.track;
    let middle = flat(track.samples[scene.lower].pos);
    let ground = solids(scene, 50.0, true);
    let mut checked = 0;
    for (tall, patches) in [(true, &scene.world.trees), (false, &scene.world.grass)] {
        for plant in patches.iter().flat_map(|p| &p.plants) {
            let p = Vec3::from(plant.pos);
            if flat(p).distance(middle) > 45.0 {
                continue;
            }
            checked += 1;
            for own in [scene.lower, scene.upper] {
                let found = track.locate(p.x, p.z, Some(own));
                let sample = track.interpolated(found.index, found.blend);
                let barrier = sample.barrier[(found.d > 0.0) as usize];
                assert!(!tall || found.d.abs() > barrier + 2.5, "{p} {found:?}");
            }
            if !tall && checked % 7 != 0 {
                continue;
            }
            let top = ground.iter().filter_map(|t| above(t, flat(p))).fold(f32::MIN, f32::max);
            assert!((-0.8..0.45).contains(&(p.y - top)), "{p} over ground at {top}");
        }
    }
    assert!(checked > 200, "{checked}");
}

#[test]
fn the_ground_around_the_bridge_has_no_steps_but_the_walls() {
    let scene = scene();
    let track = &scene.track;
    let ground = solids(scene, 60.0, true);
    let middle = flat(track.samples[scene.lower].pos);
    let top = |p: Vec2| ground.iter().filter_map(|t| above(t, p)).fold(f32::MIN, f32::max);
    let held = |p: Vec2| {
        let found = track.locate(p.x, p.y, Some(scene.lower));
        let sample = track.interpolated(found.index, found.blend);
        found.d.abs() < sample.barrier[(found.d > 0.0) as usize] + 2.5
    };
    for i in -40..=40 {
        for k in -40..=40 {
            let p = middle + Vec2::new(i as f32, k as f32);
            for next in [p + Vec2::X, p + Vec2::Y] {
                if held(p) || held(next) {
                    continue;
                }
                let step = (top(p) - top(next)).abs();
                assert!(step < 1.3, "a step of {step:.1} m at {p}");
            }
        }
    }
}

#[test]
fn a_lap_goes_under_and_then_over_the_bridge() {
    let track = &scene().track;
    let (lower, upper) = (scene().lower as f32 * track.step, scene().upper as f32 * track.step);
    let start = track.length - 12.0;
    let mut car = Car::on_grid(track, start, 0.0);
    let mut timer = LapTimer::new(start);
    let mut before = start;
    let mut passed = Vec::new();
    for _ in 0..(260.0 / TICK) as usize {
        car.controls = autopilot(&car, track);
        car.step(track);
        let found = track.locate(car.position.x, car.position.z, Some(car.track_index()));
        let sample = track.interpolated(found.index, found.blend);
        let height = car.position.y - track.profile(&sample, found.d).0;
        assert!((-0.3..1.5).contains(&height), "{height} above the road at {:.0} m", found.s);
        assert!(sample.barrier[(found.d > 0.0) as usize] - found.d.abs() > 0.9, "{found:?}");
        let moved = (found.s - before + track.length * 1.5).rem_euclid(track.length) - track.length * 0.5;
        assert!((-0.1..2.0).contains(&moved), "jumped {moved} m at {:.0} m", found.s);
        for (name, at) in [("under", lower), ("over", upper)] {
            if before < at && found.s >= at && found.s - at < 5.0 {
                passed.push((name, car.position.y));
            }
        }
        before = found.s;
        timer.advance(found.s, track.length, TICK);
        if timer.lap == 2 {
            break;
        }
    }
    assert!(timer.best.is_some());
    assert_eq!(passed.iter().map(|p| p.0).collect::<Vec<_>>(), ["under", "over"]);
    assert!(passed[1].1 - passed[0].1 > 6.0, "{passed:?}");
}
