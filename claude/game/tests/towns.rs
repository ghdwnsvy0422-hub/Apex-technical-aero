use apex::{track::Track, world::World};
use glam::{Vec2, Vec3};

const TOWNS: [(&str, usize, f32); 6] = [("baku", 900, 0.55), ("las_vegas", 350, 0.30), ("singapore", 250, 0.18), ("jeddah", 25, 0.0), ("madrid", 150, 0.10), ("miami", 250, 0.03)];

fn each(test: impl Fn(&str, &Track) + Sync) {
    std::thread::scope(|scope| {
        for pair in TOWNS.chunks(3) {
            let test = &test;
            scope.spawn(move || pair.iter().for_each(|(name, _, _)| test(name, &Track::named(name).unwrap())));
        }
    });
}

#[test]
fn every_street_circuit_runs_through_its_own_town() {
    for (name, buildings, wanted) in TOWNS {
        let track = Track::named(name).unwrap();
        let city = track.city.as_deref().unwrap_or_else(|| panic!("{name} stands in a forest"));
        assert!(city.blocks.len() >= buildings, "{name}: {}", city.blocks.len());
        let mut lined = [0, 0];
        for i in (0..track.samples.len()).step_by(6) {
            let s = &track.samples[i];
            for (side, sign) in [(0, -1.0), (1, 1.0)] {
                let p = s.pos + s.right * sign * (s.barrier[side] + 10.0);
                let p = Vec2::new(p.x, p.z);
                lined[side] += city.blocks.iter().any(|b| b.centre.distance(p) < b.reach + 20.0 && b.away(p) < 20.0) as usize;
            }
        }
        let share = (lined[0] + lined[1]) as f32 / (track.samples.len() as f32 / 6.0);
        println!("{name} lined {share}");
        assert!(share >= wanted, "{name}: {share}");
    }
}

#[test]
fn buildings_keep_clear_of_the_road_and_the_water() {
    each(|name, track| {
        let city = track.city.as_deref().unwrap();
        for block in &city.blocks {
            let n = block.ring.len();
            for a in 0..n {
                for t in [0.0, 0.25, 0.5, 0.75] {
                    let p = block.ring[a].lerp(block.ring[(a + 1) % n], t);
                    let located = track.locate(p.x, p.y, None);
                    let sample = track.interpolated(located.index, located.blend);
                    let gap = p.distance(Vec2::new(sample.pos.x, sample.pos.z)) - sample.barrier[(located.d > 0.0) as usize];
                    assert!(gap > 0.4, "{name}: {p} is {gap} from the wall at {} {}, walls {:?}, pit {}", located.s, located.d, sample.barrier, sample.pit);
                    assert!(city.sea(p.x, p.y) < -0.3, "{name}: {p} stands in the water");
                }
            }
        }
    });
}

#[test]
fn the_road_and_its_walls_stay_dry_in_every_town() {
    each(|name, track| {
        let city = track.city.as_deref().unwrap();
        for s in &track.samples {
            assert!(s.pos.y > 0.8, "{name}");
            for (side, sign) in [(0, -1.0), (1, 1.0)] {
                let p = s.pos + s.right * sign * s.barrier[side];
                assert!(city.sea(p.x, p.z) < 0.0, "{name}: {p}");
            }
        }
    });
}

#[test]
fn the_ground_never_rises_through_the_road_in_any_town() {
    for name in TOWNS.map(|t| t.0).into_iter().chain(["monaco"]) {
        let track = Track::named(name).unwrap();
        let world = World::build(&track);
        let largest = world.props.iter().map(|c| c.indices.len() / 3).max().unwrap();
        let near = |p: Vec3| {
            let close = |c: &&apex::world::Chunk<apex::mesh::Vertex>| p.clamp(c.bounds.low, c.bounds.high).distance(p) < c.reach.min(1500.0);
            world.props.iter().filter(close).map(|c| c.indices.len() / 3).sum::<usize>()
        };
        let busiest = track.samples.iter().step_by(100).map(|s| near(s.pos)).max().unwrap();
        println!("{name}: largest {largest}, busiest {busiest}, whole {}", world.props.iter().map(|c| c.indices.len() / 3).sum::<usize>());
        assert!(busiest < 3_600_000 && largest < 400_000, "{name}: {busiest}, {largest}");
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
                    assert!(p.y < height - 0.05, "{name}: {p} is above {height} at {} {}", located.s, located.d);
                }
            }
        }
    }
}

#[test]
fn every_landmark_rises_to_its_real_height_where_it_really_stands() {
    let wanted = [("las_vegas", vec![((-17.0, -1322.0), 112.0), ((-922.0, -352.0), 165.0), ((-559.0, -920.0), 167.0)]), ("singapore", vec![((-123.0, 254.0), 165.0), ((-380.0, 862.0), 207.0)]), ("baku", vec![((-2211.0, 1484.0), 182.0), ((-1329.0, 712.0), 29.5)]), ("miami", vec![((-72.0, 160.0), 100.0)])];
    for (name, marks) in wanted {
        let track = Track::named(name).unwrap();
        let city = track.city.as_deref().unwrap();
        let chunks = apex::landmarks::build(&track, city);
        for ((x, z), tall) in marks {
            let ground = track.terrain_height(x, z).0;
            let top = chunks.iter().flat_map(|c| &c.vertices).filter(|v| Vec2::new(v.pos[0] - x, v.pos[2] - z).length() < 200.0).map(|v| v.pos[1]).fold(f32::MIN, f32::max);
            assert!((top - ground - tall).abs() < tall * 0.06 + 2.0, "{name} {x} {z}: {} not {tall}", top - ground);
        }
        for v in chunks.iter().flat_map(|c| &c.vertices) {
            assert!(v.pos.iter().chain(&v.normal).all(|n| n.is_finite()), "{name}: {:?}", v.pos);
            let located = track.locate(v.pos[0], v.pos[2], None);
            let sample = track.interpolated(located.index, located.blend);
            let away = Vec2::new(v.pos[0] - sample.pos.x, v.pos[2] - sample.pos.z).length();
            assert!(away > sample.barrier[(located.d > 0.0) as usize] + 0.3 || v.pos[1] > sample.pos.y + 12.0, "{name}: {:?} stands on the road", v.pos);
        }
    }
}

#[test]
fn landmarks_of_permanent_circuits_rise_where_they_really_stand() {
    let wanted = [("suzuka", (-168.0, -320.0), 50.0, 40.0), ("montreal", (-683.0, -1550.0), 62.0, 45.0), ("bahrain", (94.0, -327.0), 40.0, 25.0), ("austin", (188.0, -260.0), 76.5, 12.0), ("yas_marina", (2.0, -304.0), 48.0, 75.0)];
    for (name, (x, z), tall, wide) in wanted {
        let track = Track::named(name).unwrap();
        let town = &track.scene.as_deref().unwrap().town;
        let chunks = apex::landmarks::build(&track, town);
        let ground = track.terrain_height(x, z).0;
        let top = chunks.iter().flat_map(|c| &c.vertices).filter(|v| Vec2::new(v.pos[0] - x, v.pos[2] - z).length() < wide).map(|v| v.pos[1]).fold(f32::MIN, f32::max);
        assert!((top - ground - tall).abs() < tall * 0.08 + 2.0, "{name}: {} not {tall}", top - ground);
    }
}

#[test]
fn no_landmark_of_a_permanent_circuit_blocks_the_road() {
    for name in ["suzuka", "montreal", "bahrain", "austin", "yas_marina", "monza"] {
        let track = Track::named(name).unwrap();
        for v in apex::landmarks::build(&track, &track.scene.as_deref().unwrap().town).iter().flat_map(|c| &c.vertices) {
            assert!(v.pos.iter().chain(&v.normal).all(|n| n.is_finite()), "{name}: {:?}", v.pos);
            let located = track.locate(v.pos[0], v.pos[2], None);
            let sample = track.interpolated(located.index, located.blend);
            let away = Vec2::new(v.pos[0] - sample.pos.x, v.pos[2] - sample.pos.z).length();
            assert!(away > sample.barrier[(located.d > 0.0) as usize] + 0.3 || v.pos[1] > sample.pos.y + 5.0, "{name}: {:?} stands on the road", v.pos);
        }
    }
}
