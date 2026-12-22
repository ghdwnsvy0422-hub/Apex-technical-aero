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
                assert!(near > 40.0, "{} has a building {near} m from the road", track.id);
                assert!(!scene.wet(*p, 0.0), "{} has a building in the water", track.id);
            }
        }
    }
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
                assert!(land < p.y + 0.5, "{} is buried by {} m at sample {i}", track.id, land - p.y);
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
