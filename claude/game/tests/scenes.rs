use apex::city::Look;
use apex::course::BUNDLED;
use apex::mesh::material as m;
use apex::track::Track;
use apex::world::World;
use glam::Vec2;
use std::sync::LazyLock;

static OPEN: LazyLock<Vec<Track>> = LazyLock::new(|| BUNDLED.iter().map(|(id, _)| Track::named(id).unwrap()).filter(|track| track.surveyed && !track.street).collect());

#[test]
fn every_open_circuit_stands_in_its_real_surroundings() {
    for track in OPEN.iter() {
        let scene = track.scene.as_ref().unwrap_or_else(|| panic!("{} has no surroundings", track.id));
        assert!(scene.town.blocks.len() >= 25, "{} {} buildings", track.id, scene.town.blocks.len());
    }
    let lakes = |id: &str| OPEN.iter().find(|t| t.id == id).unwrap().scene.as_ref().unwrap().lakes.len();
    for id in ["melbourne", "montreal", "yas_marina", "interlagos"] {
        assert!(lakes(id) > 0, "{id} has no water");
    }
}

#[test]
fn water_lies_in_a_hollow_and_never_on_the_road() {
    for track in OPEN.iter() {
        let scene = track.scene.as_ref().unwrap();
        for chunk in scene.water() {
            for vertex in &chunk.vertices {
                let p = Vec2::new(vertex.pos[0], vertex.pos[2]);
                let land = track.terrain_height(p.x, p.y).0;
                if scene.wet(p, 0.0) {
                    assert!(land < vertex.pos[1] - 1.0, "{} is dry at {p}", track.id);
                } else {
                    assert!(land > vertex.pos[1], "{} is flooded at {p}", track.id);
                }
            }
        }
        for sample in &track.samples {
            assert!(!scene.wet(Vec2::new(sample.pos.x, sample.pos.z), 20.0), "{} road is wet", track.id);
        }
    }
}

#[test]
fn buildings_and_trees_keep_off_the_road_and_the_water() {
    for track in OPEN.iter() {
        let scene = track.scene.as_ref().unwrap();
        for block in &scene.town.blocks {
            for p in &block.ring {
                let near = track.samples.iter().map(|s| Vec2::new(s.pos.x, s.pos.z).distance(*p)).fold(f32::MAX, f32::min);
                let surveyed = scene.town.landmarks.iter().any(|mark| mark.covers(*p, 1.0));
                assert!(surveyed || near > 40.0, "{} has a building {near} m from the road", track.id);
                assert!(surveyed || !scene.wet(*p, 0.0), "{} has a building in the water", track.id);
            }
        }
    }
}

#[test]
fn no_old_flats_stand_at_a_circuit_or_in_the_desert() {
    for track in OPEN.iter() {
        let scene = track.scene.as_ref().unwrap();
        let away = |p: Vec2| track.samples.iter().step_by(4).map(|s| Vec2::new(s.pos.x, s.pos.z).distance(p)).fold(f32::MAX, f32::min);
        let flats = |look| matches!(look, Some(Look::Old | Look::Balconies) | None);
        let odd = scene.town.blocks.iter().filter(|block| flats(block.look) && (track.sand() > 0.5 || block.ring.iter().any(|p| away(*p) < 150.0))).count();
        assert_eq!(odd, 0, "{}", track.id);
    }
    let old = OPEN.iter().map(|track| track.scene.as_ref().unwrap().town.blocks.iter().filter(|block| block.look == Some(Look::Old)).count()).sum::<usize>();
    assert!(old > 500, "{old}");
}

#[test]
fn a_scene_fits_the_triangle_budget() {
    for id in ["interlagos", "mexico", "melbourne", "montreal"] {
        let track = Track::named(id).unwrap();
        let world = World::build(&track);
        let scene = track.scene.as_ref().unwrap();
        for plant in world.trees.iter().flat_map(|p| &p.plants) {
            assert!(scene.free(Vec2::new(plant.pos[0], plant.pos[2]), 0.0), "{id} has a tree in a house or a lake");
        }
        let town = apex::street::settlement(&track, &scene.town);
        let whole = town.iter().map(|c| c.indices.len() / 3).sum::<usize>();
        let walls = town.iter().flat_map(|c| &c.vertices).filter(|v| v.material == m::FACADE).count();
        println!("{id}: {whole} triangles, walls {walls}");
        assert!(whole < 700_000 && walls > 400, "{id}");
    }
}

#[test]
fn the_land_never_rises_over_the_road() {
    for track in OPEN.iter().filter(|track| track.crossings.is_empty()) {
        for (i, sample) in track.samples.iter().enumerate().step_by(4) {
            for d in [-1.0, -0.5, 0.0, 0.5, 1.0] {
                let p = sample.pos + sample.right * d * track.half_width;
                let land = track.terrain_height(p.x, p.z).0;
                let road = track.profile(sample, d * track.half_width).0;
                assert!(land < road + 0.5, "{} is buried by {} m at sample {i}", track.id, land - road);
            }
        }
    }
}

#[test]
fn the_land_has_no_torn_cliffs() {
    for track in OPEN.iter().filter(|track| track.crossings.is_empty()) {
        let scene = track.scene.as_ref().unwrap();
        let (mut torn, mut seen, mut worst) = (0, 0, 0.0f32);
        for i in (0..track.samples.len()).step_by(10) {
            let sample = &track.samples[i];
            for d in (-60..=60).map(|k| k as f32 * 8.0).filter(|d| d.abs() > 80.0) {
                let p = sample.pos + sample.right * d;
                let (here, nearest) = track.terrain_height(p.x, p.z);
                if nearest < 80.0 || scene.wet(Vec2::new(p.x, p.z), 12.0) {
                    continue;
                }
                let step = (track.terrain_height(p.x + 4.0, p.z).0 - here).abs();
                worst = worst.max(step);
                torn += (step > 4.0) as usize;
                seen += 1;
            }
        }
        println!("{} torn {torn} of {seen}, worst {worst}", track.id);
        assert!(torn * 2000 < seen, "{} is torn at {torn} of {seen} places by up to {worst} m", track.id);
    }
}

#[test]
fn the_ground_runs_smoothly_from_one_road_to_the_next() {
    let mut wrong = Vec::new();
    for track in OPEN.iter() {
        let n = track.samples.len();
        let scene = track.scene.as_ref().unwrap();
        let (mut torn, mut open, mut worst, mut steepest) = (0, 0, (0.0f32, 0.0f32), (0.0f32, 0.0, 0.0, 0.0));
        for i in (0..n).step_by(4) {
            let sample = &track.samples[i];
            if track.near_crossing(sample.pos.x, sample.pos.z, 300.0) {
                continue;
            }
            for side in 0..2 {
                let sign = if side == 0 { -1.0 } else { 1.0 };
                let (wall, reach) = (sample.barrier[side] + 0.5, sample.reach[side]);
                let spot = |d: f32| sample.pos + sample.right * sign * d;
                if reach > wall + 1.0 && reach < 41.0 {
                    let edge = spot(reach);
                    let seen = track.terrain_height(edge.x, edge.z).0;
                    let gap = (track.verge(sample, sign * reach) - seen).abs();
                    open += (gap > 1.05) as usize;
                    if gap > worst.0 {
                        worst = (gap, i as f32 * track.step);
                    }
                }
                for k in 0..60 {
                    let d = wall + 0.5 + k as f32;
                    let (p, q) = (spot(d), spot(d + 1.0));
                    if !track.off_road(p.x, p.z, 0.6) || !track.off_road(q.x, q.z, 0.6) {
                        break;
                    }
                    let step = (track.terrain_height(p.x, p.z).0 - track.terrain_height(q.x, q.z).0).abs();
                    if step > 3.8 && !scene.wet(Vec2::new(p.x, p.z), 20.0) {
                        torn += 1;
                        if step > steepest.0 {
                            steepest = (step, i as f32 * track.step, sign * d, track.terrain_height(p.x, p.z).1);
                        }
                    }
                }
            }
        }
        if torn + open > 0 {
            wrong.push(format!("{} torn {torn} {steepest:?}, open {open} {worst:?}", track.id));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_far_land_never_pokes_through_the_roadside() {
    let mut wrong = Vec::new();
    for id in ["barcelona", "spa", "interlagos", "spielberg"] {
        let track = Track::named(id).unwrap();
        let world = apex::world::World::build(&track);
        let mut cells: std::collections::HashMap<(i32, i32), Vec<[glam::Vec3; 3]>> = Default::default();
        let (mut strips, cell) = (Vec::new(), |x: f32| (x / 12.0).floor() as i32);
        for chunk in &world.ground {
            let far = chunk.vertices[0].path[0] > 900.0;
            for corners in chunk.indices.chunks(3) {
                let spots = [0, 1, 2].map(|k| glam::Vec3::from(chunk.vertices[corners[k] as usize].pos));
                if far {
                    let (low, high) = (spots[0].min(spots[1]).min(spots[2]), spots[0].max(spots[1]).max(spots[2]));
                    if high.x - low.x > 40.0 {
                        continue;
                    }
                    for x in cell(low.x)..=cell(high.x) {
                        for z in cell(low.z)..=cell(high.z) {
                            cells.entry((x, z)).or_default().push(spots);
                        }
                    }
                } else {
                    let d = chunk.vertices[corners[0] as usize].path[0].abs();
                    if d < 38.0 {
                        strips.push((spots[0] + spots[1] + spots[2]) / 3.0);
                    }
                }
            }
        }
        let mut worst = (0.0f32, 0.0);
        let mut poking = 0;
        for p in strips.iter().step_by(5).filter(|p| !track.near_crossing(p.x, p.z, 240.0)) {
            for [a, b, c] in cells.get(&(cell(p.x), cell(p.z))).into_iter().flatten() {
                let area = (b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z);
                let u = ((p.x - a.x) * (c.z - a.z) - (c.x - a.x) * (p.z - a.z)) / area;
                let v = ((b.x - a.x) * (p.z - a.z) - (p.x - a.x) * (b.z - a.z)) / area;
                if u < 0.0 || v < 0.0 || u + v > 1.0 {
                    continue;
                }
                let over = a.y + (b.y - a.y) * u + (c.y - a.y) * v - p.y;
                if over > 0.05 {
                    poking += 1;
                    if over > worst.0 {
                        worst = (over, track.locate(p.x, p.z, None).s);
                    }
                }
            }
        }
        if poking * 4000 > strips.len() / 5 {
            wrong.push(format!("{id}: {poking} of {}, worst {worst:?}", strips.len() / 5));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_pit_lane_lies_level_with_the_road_beside_it() {
    let mut wrong = Vec::new();
    for track in OPEN.iter() {
        let lane = track.lane.unwrap();
        for along in (0..lane.end as i32).step_by(5) {
            let s = lane.at(along as f32);
            let inside = (lane.building.0..lane.building.1).contains(&(along as f32));
            for d in [lane.wall + 1.0, lane.outer - 1.0, lane.outer + if inside { 10.0 } else { -1.0 }] {
                let sample = track.at(s);
                let step = (track.verge(&sample, d * lane.sign()) - track.verge(&sample, 0.0) - d * lane.sign() * -sample.bank.tan()).abs();
                if step > 1.2 && !track.near_crossing(sample.pos.x, sample.pos.z, 200.0) {
                    wrong.push(format!("{} at {s:.0}, {d:.1} m out: {step:.1} m off", track.id));
                    break;
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} places\n{}", wrong.len(), wrong.iter().step_by(12).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn the_city_centre_stands_where_it_really_is() {
    for (name, towers, west, north) in [("montreal", 100, -4600.0..-2100.0, -900.0..1000.0), ("melbourne", 150, -1800.0..600.0, 2200.0..5100.0)] {
        let track = Track::named(name).unwrap();
        let tall = track.scene.as_ref().unwrap().town.blocks.iter().filter(|block| block.tall > 55.0 && west.contains(&block.centre.x) && north.contains(&-block.centre.y)).count();
        assert!(tall > towers, "{name} {tall}");
    }
}
