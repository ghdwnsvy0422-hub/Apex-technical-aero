mod bodies;

use apex::crowd::Crowd;
use bodies::crowd_faces;
use apex::{assets, mesh::material, track::Track, world::World};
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
                if gap < -1.0 {
                    continue;
                }
                assert!(gap > 0.05 && gap < 0.3, "gap {gap} at {:.0} m", located.s);
                checked += 1;
            }
        }
    }
    assert!(checked > 1000);
}

struct Face {
    points: [glam::Vec3; 3],
    normal: glam::Vec3,
    material: u32,
}

fn faces(world: &World, smallest: f32, thinnest: f32) -> Vec<Face> {
    let mut faces = Vec::new();
    for chunk in &world.props {
        for t in chunk.indices.chunks(3) {
            let corner = [0, 1, 2].map(|k| &chunk.vertices[t[k] as usize]);
            let points = corner.map(|v| glam::Vec3::from(v.pos));
            let cross = (points[1] - points[0]).cross(points[2] - points[0]);
            let longest = (0..3).map(|k| points[k].distance(points[(k + 1) % 3])).fold(0.0, f32::max);
            if cross.length() * 0.5 > smallest && cross.length() > longest * thinnest {
                faces.push(Face { points, normal: cross.normalize(), material: corner[0].material });
            }
        }
    }
    faces
}

fn inside(face: &Face, p: glam::Vec3) -> bool {
    (0..3).all(|k| {
        let (a, b) = (face.points[k], face.points[(k + 1) % 3]);
        (b - a).cross(p - a).dot(face.normal) > 1e-3
    })
}

fn city() -> &'static World {
    static WORLD: OnceLock<World> = OnceLock::new();
    WORLD.get_or_init(|| World::build(&Track::named("monaco").unwrap()))
}

#[test]
fn no_two_surfaces_flicker_against_each_other() {
    steady(&world().1, 0.0, 0);
}

#[test]
fn no_two_surfaces_flicker_in_the_city() {
    steady(city(), 0.11, 4);
}

#[test]
fn no_two_surfaces_flicker_around_the_bridge() {
    let track = Track::named("suzuka").unwrap();
    let mut world = World::build(&track);
    let bridge = track.samples[track.crossings[0].upper].pos;
    for chunk in &mut world.props {
        let near = |t: &&[u32]| glam::Vec3::from(chunk.vertices[t[0] as usize].pos).distance(bridge) < 75.0;
        chunk.indices = chunk.indices.chunks(3).filter(near).flatten().copied().collect();
    }
    steady(&world, 0.0, 0);
}

fn steady(world: &World, thinnest: f32, spared: usize) {
    use std::collections::HashMap;
    let faces = faces(world, 0.04, thinnest);
    assert!(faces.len() > 5_000);
    let cell = |p: glam::Vec3| (p / 3.0).floor().as_ivec3().to_array();
    let mut grid: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
    for (i, face) in faces.iter().enumerate() {
        let low = cell(face.points[0].min(face.points[1]).min(face.points[2]) - 0.02);
        let high = cell(face.points[0].max(face.points[1]).max(face.points[2]) + 0.02);
        for x in low[0]..=high[0] {
            for y in low[1]..=high[1] {
                for z in low[2]..=high[2] {
                    grid.entry([x, y, z]).or_default().push(i);
                }
            }
        }
    }
    let mut found: Vec<(u32, u32, glam::Vec3)> = Vec::new();
    for (i, face) in faces.iter().enumerate() {
        for w in [[0.34, 0.33, 0.33], [0.7, 0.15, 0.15], [0.15, 0.7, 0.15], [0.15, 0.15, 0.7]] {
            let p = face.points[0] * w[0] + face.points[1] * w[1] + face.points[2] * w[2];
            for &k in grid.get(&cell(p)).into_iter().flatten() {
                let other = &faces[k];
                if k != i
                    && other.material != face.material
                    && other.normal.dot(face.normal) > 0.998
                    && (p - other.points[0]).dot(other.normal).abs() < 0.008
                    && inside(other, p)
                {
                    found.push((face.material, other.material, p));
                }
            }
        }
    }
    let mut pairs: HashMap<(u32, u32), (usize, glam::Vec3)> = HashMap::new();
    for (a, b, p) in &found {
        pairs.entry((*a, *b)).or_insert((0, *p)).0 += 1;
    }
    pairs.retain(|_, (count, _)| *count > spared);
    assert!(pairs.is_empty(), "{pairs:?}");
}

#[test]
fn every_team_has_its_own_garage() {
    let (_, world) = world();
    let mut seen = std::collections::BTreeSet::new();
    for chunk in &world.props {
        for vertex in chunk.vertices.iter().filter(|v| v.material == apex::mesh::material::TEAM) {
            seen.insert(vertex.uv[1] as usize);
        }
    }
    assert_eq!(seen.len(), apex::teams::Season::load().unwrap().teams.len());
}

#[test]
fn the_scenery_fits_the_triangle_budget() {
    let street = Track::named("monaco").unwrap();
    for (track, world) in [(&world().0, &world().1), (&street, city())] {
        let crowd = Crowd::new(&world.people);
        let largest = world.props.iter().map(|c| c.indices.len() / 3).max().unwrap();
        let drawn = |eye: glam::Vec3| -> usize {
            let near = world.props.iter().filter(|c| eye.clamp(c.bounds.low, c.bounds.high).distance(eye) >= c.from && eye.clamp(c.bounds.low, c.bounds.high).distance(eye) < c.reach);
            near.map(|c| c.indices.len() / 3).sum::<usize>() + crowd_faces(&crowd, eye).1
        };
        let most = (0..track.length as usize / 40).map(|k| drawn(track.at(k as f32 * 40.0).pos)).max().unwrap();
        println!("{most} triangles, {largest} in one stretch");
        assert!(most < 2_500_000 && largest < 400_000);
    }
}

#[test]
fn a_distant_crowd_is_drawn_plainly_and_does_not_vanish() {
    let track = Track::named("bahrain").unwrap();
    let world = World::build(&track);
    let crowd = Crowd::new(&world.people);
    let outside: Vec<glam::Vec3> = world.people.iter().map(|person| person.spot()).filter(|spot| spot.y > -200.0).collect();
    for from in outside.iter().step_by(outside.len() / 6) {
        let eye = *from + glam::Vec3::new(260.0, 90.0, 0.0);
        let near = outside.iter().filter(|spot| spot.distance(eye) < 1100.0).count();
        let (seen, drawn) = crowd_faces(&crowd, eye);
        assert!(seen >= near && near > 1000, "{seen} of {near}");
        assert!(drawn < seen * 260, "{} faces each", drawn / seen);
    }
    let drawn = |eye: glam::Vec3| -> usize {
        let away = |c: &apex::world::Chunk<apex::mesh::Vertex>| eye.clamp(c.bounds.low, c.bounds.high).distance(eye);
        world.props.iter().filter(|c| (c.from..c.reach).contains(&away(c))).map(|c| c.indices.len() / 3).sum::<usize>() + crowd_faces(&crowd, eye).1
    };
    let most = (0..track.length as usize / 40).map(|k| drawn(track.at(k as f32 * 40.0).pos)).max().unwrap();
    println!("{} people, {most} drawn", outside.len());
    assert!(most < 3_200_000, "{most}");
}

#[test]
fn round_shapes_waste_no_triangles_at_their_poles() {
    let mut mesh = apex::mesh::Mesh::default();
    let frame = apex::mesh::Frame { origin: glam::Vec3::ZERO, right: glam::Vec3::X, back: glam::Vec3::Z };
    mesh.blob(frame, glam::Vec3::ZERO, glam::Vec3::ONE, 3, 6, glam::Vec2::ZERO, material::STUCCO);
    let at = |i: u32| glam::Vec3::from(mesh.vertices[i as usize].pos);
    let thin = mesh.indices.chunks(3).filter(|t| (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0])).length() < 1e-5).count();
    assert_eq!((thin, mesh.indices.len() / 3), (0, 24));
}

#[test]
fn seats_keep_their_spacing_on_the_outside_of_a_bend() {
    let track = Track::named("suzuka").unwrap();
    let mut wide = 0;
    for stand in track.surroundings.stands.iter().filter(|stand| !stand.open) {
        let side = stand.side.index();
        let reach = apex::props::stand_reach(&track, stand.at_m, stand.length_m, side, stand.gap_m);
        let deep = (reach + stand.rows as f32 * 0.41) * if side == 0 { -1.0 } else { 1.0 };
        let at = |s: f32| { let p = track.at(s); p.pos + p.right * deep };
        let bays = (stand.length_m / 6.0).round();
        for k in 0..bays as usize {
            let s = stand.at_m + k as f32 * stand.length_m / bays;
            let width = at(s).distance(at(s + stand.length_m / bays));
            let pitch = width / apex::props::seats(width) as f32;
            assert!((0.45..0.68).contains(&pitch), "{} m wide, a seat each {pitch}", width);
            wide += (width > 8.0) as usize;
        }
    }
    assert!(wide > 0);
}

#[test]
fn the_ardennes_are_a_closed_forest() {
    let track = Track::named("spa").unwrap();
    let world = World::build(&track);
    let tall = world.trees.iter().flat_map(|patch| &patch.plants).filter(|plant| plant.kind < 6.0);
    let mut near = 0;
    for plant in tall {
        let place = glam::Vec2::new(plant.pos[0], plant.pos[2]);
        let away = track.samples.iter().step_by(8).map(|s| glam::Vec2::new(s.pos.x, s.pos.z).distance(place)).fold(f32::MAX, f32::min);
        near += (away < 450.0) as usize;
    }
    let area = track.length * 860.0;
    assert!(near as f32 / area > 1.0 / 260.0, "{near} trees, one per {:.0} m2", area / near as f32);
}

fn pieces(shape: &assets::TreeShape) -> Vec<Vec<glam::Vec3>> {
    let place = |i: u32| glam::Vec3::from_slice(&shape.vertices[i as usize][..3]);
    let mut parent: Vec<u32> = (0..shape.vertices.len() as u32).collect();
    fn top(parent: &mut [u32], mut k: u32) -> u32 {
        while parent[k as usize] != k {
            parent[k as usize] = parent[parent[k as usize] as usize];
            k = parent[k as usize];
        }
        k
    }
    let wood: Vec<&[u32]> = shape.indices.chunks(3).filter(|t| shape.vertices[t[0] as usize][9] <= 0.0).collect();
    for t in &wood {
        let [a, b, c] = [t[0], t[1], t[2]].map(|k| top(&mut parent, k));
        parent[b as usize] = a;
        let c = top(&mut parent, c);
        parent[c as usize] = top(&mut parent, a);
    }
    let mut found: std::collections::HashMap<u32, Vec<glam::Vec3>> = std::collections::HashMap::new();
    for t in wood {
        let name = top(&mut parent, t[0]);
        found.entry(name).or_default().extend(t.iter().map(|k| place(*k)));
    }
    found.into_values().collect()
}

#[test]
fn no_branch_hangs_in_the_air() {
    for (k, shape) in assets::tree_shapes().unwrap().iter().enumerate() {
        let tall = shape.vertices.iter().map(|v| v[1]).fold(0.0, f32::max);
        let mut loose = pieces(shape);
        let (mut held, mut rest): (Vec<_>, Vec<_>) = loose.drain(..).partition(|piece| piece.iter().any(|p| p.y < tall * 0.06));
        loop {
            let points: Vec<glam::Vec3> = held.iter().flatten().copied().collect();
            let near = |piece: &Vec<glam::Vec3>| piece.iter().any(|p| points.iter().any(|q| p.distance(*q) < tall * 0.03));
            let (joined, left): (Vec<_>, Vec<_>) = rest.into_iter().partition(near);
            rest = left;
            if joined.is_empty() {
                break;
            }
            held.extend(joined);
        }
        println!("tree {k}: {} held, {} loose, {} faces", held.len(), rest.len(), shape.indices.len() / 3);
        assert!(!held.is_empty() && rest.is_empty(), "tree {k}: {} loose", rest.len());
    }
}

#[test]
fn zandvoort_lies_between_dunes_that_no_wall_of_sand_cuts_off() {
    let track = Track::named("zandvoort").unwrap();
    let mut flat = Track::named("zandvoort").unwrap();
    flat.surroundings.dunes = 0.0;
    let mut highest = 0.0f32;
    for k in 0..400 {
        let sample = track.at(track.length * k as f32 / 400.0);
        for step in -16i32..=16 {
            let p = sample.pos + sample.right * step as f32 * 6.0;
            let extra = |x: f32, z: f32| track.terrain_height(x, z).0 - flat.terrain_height(x, z).0;
            let here = extra(p.x, p.z);
            highest = highest.max(here);
            if step.abs() <= 1 {
                assert!(here < 0.3, "sand on the road at {k}: {here}");
            }
            let steep = (extra(p.x + 1.0, p.z) - here).abs().max((extra(p.x, p.z + 1.0) - here).abs());
            assert!(steep < 2.2, "{k}, {} m aside: {steep}", step * 6);
        }
    }
    assert!(highest > 7.0, "{highest}");
}

#[test]
fn no_barrier_comes_through_the_signs_on_it() {
    use apex::mesh::material as m;
    let circuits = ["interlagos", "suzuka", "monaco", "budapest", "zandvoort", "singapore"];
    let check = |id: &str| {
        let track = Track::named(id).unwrap();
        let (props, ..) = apex::props::build(&track);
        let mut walls = std::collections::HashMap::<(i32, i32), Vec<[glam::Vec3; 3]>>::new();
        let mut signs = Vec::new();
        for chunk in &props {
            for t in chunk.indices.chunks(3) {
                let corner = [0, 1, 2].map(|k| &chunk.vertices[t[k] as usize]);
                let points = corner.map(|v| glam::Vec3::from(v.pos));
                if corner[0].material == m::BOARD {
                    signs.push(points);
                } else if [m::BELT, m::CONCRETE, m::GALVANISED].contains(&corner[0].material) {
                    let middle = (points[0] + points[1] + points[2]) / 3.0;
                    walls.entry(((middle.x / 6.0).floor() as i32, (middle.z / 6.0).floor() as i32)).or_default().push(points);
                }
            }
        }
        let (mut checked, mut hidden, mut worst) = (0, 0, String::new());
        let spots = [[0.34, 0.33, 0.33], [0.9, 0.05, 0.05], [0.05, 0.9, 0.05], [0.05, 0.05, 0.9]];
        for p in signs.iter().flat_map(|points| spots.map(|w| points[0] * w[0] + points[1] * w[1] + points[2] * w[2])) {
            let located = track.locate(p.x, p.z, None);
            let sample = track.interpolated(located.index, located.blend);
            let inward = -sample.right * located.d.signum();
            if sample.barrier[(located.d > 0.0) as usize] < located.d.abs() || track.pit_share(&sample, (located.d > 0.0) as usize) > 0.0 {
                continue;
            }
            if (p.y - sample.pos.y).abs() > 3.0 {
                continue;
            }
            checked += 1;
            let (x, z) = ((p.x / 6.0).floor() as i32, (p.z / 6.0).floor() as i32);
            let near = (-1..2).flat_map(|i| (-1..2).map(move |k| (x + i, z + k))).filter_map(|cell| walls.get(&cell)).flatten();
            for wall in near {
                if let Some(far) = reached(wall, p, inward).filter(|far| *far < 0.6) {
                    hidden += 1;
                    worst = format!("{far:.2} m in front of the sign at {:.0} m", located.s);
                    break;
                }
            }
        }
        assert!(checked > 300 && hidden == 0, "{id}: {hidden} of {checked} signs hidden, a barrier {worst}");
    };
    let check = &check;
    std::thread::scope(|scope| circuits.map(|id| scope.spawn(move || check(id))).map(|job| job.join())).into_iter().for_each(|done| done.unwrap());
}

fn reached(wall: &[glam::Vec3; 3], from: glam::Vec3, way: glam::Vec3) -> Option<f32> {
    let (a, b) = (wall[1] - wall[0], wall[2] - wall[0]);
    let across = way.cross(b);
    let det = a.dot(across);
    if det.abs() < 1e-6 {
        return None;
    }
    let offset = from - wall[0];
    let turned = offset.cross(a);
    let (u, v, far) = (offset.dot(across) / det, way.dot(turned) / det, b.dot(turned) / det);
    (u > -1e-3 && v > -1e-3 && u + v < 1.002 && far > 0.0).then_some(far)
}

#[test]
fn the_wall_beside_the_pit_lane_has_no_holes() {
    use apex::mesh::material as m;
    let circuits = ["monza", "bahrain", "singapore", "spielberg", "jeddah", "silverstone"];
    let check = |id: &str| {
        let track = Track::named(id).unwrap();
        let (props, ..) = apex::props::build(&track);
        let lane = track.lane.unwrap();
        let sign = if lane.side == 1 { 1.0 } else { -1.0 };
        let mut holes = Vec::new();
        for middle in [0.0, lane.end] {
            let centre = track.at(lane.at(middle)).pos;
            let walls: Vec<_> = props.iter().flat_map(|chunk| chunk.indices.chunks(3).map(move |t| [0, 1, 2].map(|k| &chunk.vertices[t[k] as usize]))).filter(|corner| [m::BELT, m::CONCRETE, m::GALVANISED].contains(&corner[0].material)).map(|corner| corner.map(|v| glam::Vec3::from(v.pos))).filter(|points| points[0].distance(centre) < 80.0).collect();
            for k in -60..=60 {
                let along = middle + k as f32 * 0.25;
                if (lane.building.0 - 1.0..lane.building.1 + 1.0).contains(&along) {
                    continue;
                }
                let sample = track.at(lane.at(along));
                let d = lane.wall + 1.0;
                let mut from = sample.pos + sample.right * sign * d;
                from.y = track.verge(&sample, sign * d) + 0.6;
                let way = sample.right * sign;
                if ![0.0, 0.12].iter().any(|lift| walls.iter().any(|wall| reached(wall, from + glam::Vec3::Y * *lift, way).is_some_and(|far| far < 24.0))) {
                    holes.push(along);
                }
            }
        }
        assert!(holes.is_empty(), "{id}: no wall at {holes:?} m along a lane of {} m", lane.end);
    };
    let check = &check;
    std::thread::scope(|scope| circuits.map(|id| scope.spawn(move || check(id))).map(|job| job.join())).into_iter().for_each(|done| done.unwrap());
}
