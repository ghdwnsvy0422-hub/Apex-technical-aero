use apex::city::City;
use apex::{track::Track, world::World};
use glam::{Vec2, Vec3};
use std::sync::OnceLock;

fn monaco() -> &'static (Track, World) {
    static WORLD: OnceLock<(Track, World)> = OnceLock::new();
    WORLD.get_or_init(|| {
        let track = Track::named("monaco").unwrap();
        let world = World::build(&track);
        (track, world)
    })
}

fn city() -> &'static City {
    monaco().0.city.as_deref().expect("a street circuit stands in a city")
}

fn road_gap(track: &Track, p: Vec2) -> f32 {
    track
        .samples
        .iter()
        .map(|s| {
            let away = p - Vec2::new(s.pos.x, s.pos.z);
            let side = (away.dot(Vec2::new(s.right.x, s.right.z)) > 0.0) as usize;
            away.length() - s.barrier[side]
        })
        .fold(f32::MAX, f32::min)
}

#[test]
fn buildings_stand_clear_of_the_road_the_water_and_each_other() {
    let (track, _) = monaco();
    let blocks = &city().blocks;
    assert!(blocks.len() > 1500, "{}", blocks.len());
    for block in blocks.iter().filter(|b| !b.over) {
        let n = block.ring.len();
        for a in 0..n {
            for t in [0.0, 0.25, 0.5, 0.75] {
                let p = block.ring[a].lerp(block.ring[(a + 1) % n], t);
                assert!(road_gap(track, p) > 0.4, "{p} is {} from the wall", road_gap(track, p));
                assert!(city().sea(p.x, p.y) < -0.3, "{p} stands in the water");
            }
        }
    }
}

#[test]
fn the_street_runs_between_buildings() {
    let (track, _) = monaco();
    let blocks = &city().blocks;
    let mut lined = [0, 0];
    let mut steps = 0;
    for i in (0..track.samples.len()).step_by(4) {
        let s = &track.samples[i];
        steps += 1;
        for side in 0..2 {
            let sign = if side == 0 { -1.0 } else { 1.0 };
            let p = s.pos + s.right * sign * (s.barrier[side] + 6.0);
            lined[side] += blocks.iter().any(|b| b.holds(Vec2::new(p.x, p.z)) || b.away(Vec2::new(p.x, p.z)) < 9.0) as usize;
        }
    }
    let share = lined.map(|n| n as f32 / steps as f32);
    println!("lined {share:?}");
    assert!(share[0] > 0.35 && share[0] + share[1] > 0.6, "{share:?}");
}

#[test]
fn the_ground_never_rises_through_the_road() {
    let (track, world) = monaco();
    for chunk in &world.ground {
        for t in chunk.indices.chunks(3) {
            let corners = [0, 1, 2].map(|k| &chunk.vertices[t[k] as usize]);
            if corners[0].path[0] < 900.0 {
                continue;
            }
            let p: Vec3 = corners.iter().map(|v| Vec3::from(v.pos) / 3.0).sum();
            let located = track.locate(p.x, p.z, None);
            let sample = track.interpolated(located.index, located.blend);
            let away = Vec2::new(p.x - sample.pos.x, p.z - sample.pos.z).length();
            if away < track.half_width + 1.0 {
                let (height, _) = track.profile(&sample, located.d);
                assert!(p.y < height - 0.05, "{p} of kind {} is above {height} at {} {}, corners {:?}", corners[0].path[0], located.s, located.d, corners.map(|v| v.pos));
            }
        }
    }
}

#[test]
fn the_road_and_its_walls_stay_dry() {
    let track = &monaco().0;
    let mut closest = (f32::MIN, Vec3::ZERO);
    for s in &track.samples {
        assert!(s.pos.y > 0.8);
        for (side, sign) in [(0, -1.0), (1, 1.0)] {
            let p = s.pos + s.right * sign * s.barrier[side];
            let sea = city().sea(p.x, p.z);
            if sea > closest.0 {
                closest = (sea, p);
            }
        }
    }
    assert!(closest.0 < 0.0, "{closest:?}");
}
