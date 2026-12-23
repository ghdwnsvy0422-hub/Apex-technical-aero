use apex::mesh::material as m;
use apex::track::Track;
use apex::world::World;
use glam::{Vec2, Vec3};
use std::collections::HashMap;

const CELL: f32 = 8.0;

fn drawn(world: &World) -> HashMap<(i32, i32), Vec<[Vec3; 3]>> {
    let mut grid: HashMap<(i32, i32), Vec<[Vec3; 3]>> = HashMap::new();
    let ground = world.ground.iter().flat_map(|chunk| chunk.indices.chunks(3).map(|face| [0, 1, 2].map(|k| Vec3::from(chunk.vertices[face[k] as usize].pos))));
    let built = world.props.iter().flat_map(|chunk| chunk.indices.chunks(3).map(|face| [0, 1, 2].map(|k| &chunk.vertices[face[k] as usize])));
    let floors = built.filter(|face| face[0].material != m::PERSON).map(|face| face.map(|v| Vec3::from(v.pos)));
    let floors = floors.filter(|p| (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero().y.abs() > 0.7);
    for corners in ground.chain(floors) {
        let low = corners[0].min(corners[1]).min(corners[2]) / CELL;
        let high = corners[0].max(corners[1]).max(corners[2]) / CELL;
        for x in low.x.floor() as i32..=high.x.floor() as i32 {
            for z in low.z.floor() as i32..=high.z.floor() as i32 {
                grid.entry((x, z)).or_default().push(corners);
            }
        }
    }
    grid
}

fn under(grid: &HashMap<(i32, i32), Vec<[Vec3; 3]>>, foot: Vec3) -> f32 {
    let at = Vec2::new(foot.x, foot.z);
    let cell = ((at.x / CELL).floor() as i32, (at.y / CELL).floor() as i32);
    let heights = grid.get(&cell).into_iter().flatten().filter_map(|face| {
        let [a, b, c] = face.map(|p| Vec2::new(p.x, p.z));
        let whole = (b - a).perp_dot(c - a);
        let (u, v) = ((at - a).perp_dot(c - a) / whole, (b - a).perp_dot(at - a) / whole);
        (whole.abs() > 1e-6 && u >= 0.0 && v >= 0.0 && u + v <= 1.0).then(|| face[0].y + (face[1].y - face[0].y) * u + (face[2].y - face[0].y) * v)
    });
    heights.filter(|y| *y < foot.y + 0.3).fold(f32::MIN, f32::max)
}

fn soles(chunk: &apex::world::Chunk<apex::mesh::Vertex>) -> Vec<Vec3> {
    fn root(parent: &mut [usize], mut k: usize) -> usize {
        while parent[k] != k {
            parent[k] = parent[parent[k]];
            k = parent[k];
        }
        k
    }
    let mut parent: Vec<usize> = (0..chunk.vertices.len()).collect();
    for face in chunk.indices.chunks(3) {
        for k in [face[1], face[2]] {
            let (a, b) = (root(&mut parent, face[0] as usize), root(&mut parent, k as usize));
            parent[b] = a;
        }
    }
    let mut limbs: HashMap<usize, (Vec3, Vec3)> = HashMap::new();
    let trousers = |uv: f32| (uv - 20.0).rem_euclid(40.0) / 2.0;
    for (k, vertex) in chunk.vertices.iter().enumerate().filter(|(_, vertex)| trousers(vertex.uv[0]).floor() == 2.0) {
        let p = Vec3::from(vertex.pos);
        let limb = limbs.entry(root(&mut parent, k)).or_insert((p, p));
        *limb = (limb.0.min(p), limb.1.max(p));
    }
    limbs.into_values().filter(|(low, high)| (0.8..1.1).contains(&(high.y - low.y))).map(|(low, high)| ((low + high) * 0.5).with_y(low.y)).collect()
}

#[test]
fn people_beside_the_track_stand_on_the_ground_that_is_drawn() {
    for id in ["zandvoort", "barcelona", "spa"] {
        let track = Track::named(id).unwrap();
        let world = World::build(&track);
        let ground = drawn(&world);
        let mut stood = 0;
        for chunk in world.props.iter().filter(|c| c.from > 0.0 && c.vertices.iter().all(|v| v.material == m::PERSON)) {
            for foot in soles(chunk) {
                let located = track.locate(foot.x, foot.z, None);
                let sample = track.interpolated(located.index, located.blend);
                let side = (located.d > 0.0) as usize;
                let past = located.d.abs() - sample.barrier[side];
                if !(6.6..16.5).contains(&past) || sample.runoff[side] < 0.75 || apex::props::in_front_of_stand(&track, located.s, side) || track.pit_share(&sample, side) > 0.0 {
                    continue;
                }
                let gap = foot.y - under(&ground, foot);
                stood += 1;
                assert!(gap < 0.12, "{id} s {:.0} d {:.1}: {gap:.2} m above the ground", located.s, located.d);
            }
        }
        assert!(stood > 200, "{id} {stood}");
    }
}
