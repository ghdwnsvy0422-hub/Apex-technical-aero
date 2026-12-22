use apex::{assets, track::Track, world::World};
use std::sync::OnceLock;

fn world() -> &'static (Track, World) {
    static WORLD: OnceLock<(Track, World)> = OnceLock::new();
    WORLD.get_or_init(|| {
        let track = Track::aurora();
        let world = World::build(&track);
        (track, world)
    })
}

fn sizes() -> Vec<f32> {
    serde_json::from_str(include_str!("../data/trees.json")).unwrap()
}

#[test]
fn every_kind_of_tree_has_a_solid_shape_inside_its_size() {
    let shapes = assets::tree_shapes().unwrap();
    let sizes = sizes();
    assert_eq!(shapes.len(), sizes.len());
    for (shape, size) in shapes.iter().zip(sizes) {
        assert!(shape.indices.iter().all(|i| (*i as usize) < shape.vertices.len()));
        let bark = shape.vertices.iter().filter(|v| v[9] == 0.0).count();
        assert!(bark > 100 && shape.vertices.len() > bark + 400);
        let top = shape.vertices.iter().map(|v| v[1]).fold(f32::MIN, f32::max);
        let low = shape.vertices.iter().map(|v| v[1]).fold(f32::MAX, f32::min);
        assert!(top > size * 0.4 && top < size * 1.2, "{top} of {size}");
        assert!(low > -size * 0.15 && low < size * 0.05, "{low} of {size}");
    }
}

#[test]
fn every_kind_of_tree_grows_somewhere() {
    let (_, world) = world();
    for kind in 0..sizes().len() {
        let count = world.trees.iter().flat_map(|p| &p.plants).filter(|p| p.kind as usize == kind).count();
        assert!(count > 150, "kind {kind} grows {count} times");
    }
}

#[test]
fn nothing_grows_inside_the_barriers() {
    let (track, world) = world();
    for plant in world.trees.iter().flat_map(|p| &p.plants) {
        let located = track.locate(plant.pos[0], plant.pos[2], None);
        let sample = track.interpolated(located.index, located.blend);
        let side = (located.d > 0.0) as usize;
        assert!(located.d.abs() > sample.barrier[side] + 2.5, "{:?}", plant.pos);
    }
}

#[test]
fn signs_stand_clear_of_the_barrier_behind_them() {
    let (track, world) = world();
    let mut checked = 0;
    for chunk in &world.props {
        for t in chunk.indices.chunks(3) {
            let corner = [0, 1, 2].map(|k| &chunk.vertices[t[k] as usize]);
            if corner[0].material != apex::mesh::material::BOARD {
                continue;
            }
            let points = corner.map(|v| glam::Vec3::from(v.pos));
            for weights in [[0.98, 0.01, 0.01], [0.5, 0.49, 0.01], [0.01, 0.5, 0.49], [0.49, 0.01, 0.5], [0.33, 0.33, 0.34]] {
                let p = points[0] * weights[0] + points[1] * weights[1] + points[2] * weights[2];
                let located = track.locate(p.x, p.z, None);
                let sample = track.interpolated(located.index, located.blend);
                let side = (located.d > 0.0) as usize;
                if track.pit_share(&sample, side) > 0.0 {
                    continue;
                }
                let gap = sample.barrier[side] - located.d.abs();
                assert!(gap > 0.05 && gap < 0.3, "gap {gap} at {:.0} m", located.s);
                checked += 1;
            }
        }
    }
    assert!(checked > 1000);
}
