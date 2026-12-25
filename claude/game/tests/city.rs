use apex::city::{area, City};
use apex::mesh::material;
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

#[test]
fn boats_float_clear_of_each_other() {
    let (_, world) = monaco();
    assert!(world.berths.len() > 60, "{}", world.berths.len());
    for berth in &world.berths {
        for p in berth.outline() {
            assert!(city().sea(p.x, p.y) > 0.0, "{p}");
        }
    }
    for (i, a) in world.berths.iter().enumerate() {
        assert!(world.berths[i + 1..].iter().all(|b| !a.touches(b)), "{}", a.centre);
    }
}

#[test]
fn the_tunnel_covers_the_road_and_leaves_room_to_drive() {
    let (track, world) = monaco();
    let tunnel = track.surroundings.tunnel.unwrap();
    let above = |s: f32| {
        let sample = track.at(s);
        let mut lowest = f32::MAX;
        for chunk in &world.props {
            for t in chunk.indices.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(chunk.vertices[t[k] as usize].pos));
                let flat = |p: Vec3| Vec2::new(p.x - sample.pos.x, p.z - sample.pos.z);
                let (u, v, w) = (flat(a), flat(b), flat(c));
                let turns = [u.perp_dot(v), v.perp_dot(w), w.perp_dot(u)];
                if turns.iter().all(|k| *k > 0.0) || turns.iter().all(|k| *k < 0.0) {
                    let area: f32 = turns.iter().sum();
                    let height = (a.y * turns[1] + b.y * turns[2] + c.y * turns[0]) / area - sample.pos.y;
                    lowest = lowest.min(height);
                }
            }
        }
        lowest
    };
    for t in [0.113, 0.517, 0.923] {
        let clear = above(tunnel.from_m + (tunnel.to_m - tunnel.from_m) * t);
        assert!((4.0..7.0).contains(&clear), "{clear}");
    }
    assert!(above(tunnel.to_m + 60.0) > 100.0);
}

#[test]
fn every_kind_of_street_scenery_is_there() {
    let (_, world) = monaco();
    let mut seen = std::collections::BTreeSet::new();
    for chunk in &world.props {
        seen.extend(chunk.vertices.iter().map(|v| v.material));
    }
    for wanted in [material::STUCCO, material::FACADE, material::TILES, material::AWNING, material::FROND, material::HULL, material::QUAY, material::TUNNEL, material::TUBE, material::RAIL] {
        assert!(seen.contains(&wanted), "material {wanted} is missing");
    }
}

#[test]
fn nothing_blocks_the_road() {
    use std::collections::HashMap;
    let (track, world) = monaco();
    let mut spots: HashMap<(i32, i32), Vec<(Vec3, f32)>> = HashMap::new();
    for (i, sample) in track.samples.iter().enumerate() {
        for d in [-4.6, -2.3, 0.1, 2.3, 4.6] {
            let p = sample.pos + sample.right * d;
            let height = track.profile(sample, d).0;
            spots.entry(((p.x / 4.0).floor() as i32, (p.z / 4.0).floor() as i32)).or_default().push((p.with_y(height), i as f32 * track.step));
        }
    }
    for chunk in &world.props {
        for t in chunk.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(chunk.vertices[t[k] as usize].pos));
            let (low, high) = (a.min(b).min(c), a.max(b).max(c));
            for x in (low.x / 4.0).floor() as i32..=(high.x / 4.0).floor() as i32 {
                for z in (low.z / 4.0).floor() as i32..=(high.z / 4.0).floor() as i32 {
                    for (p, s) in spots.get(&(x, z)).into_iter().flatten() {
                        let flat = |q: Vec3| Vec2::new(q.x - p.x, q.z - p.z);
                        let (u, v, w) = (flat(a), flat(b), flat(c));
                        let turns = [v.perp_dot(w), w.perp_dot(u), u.perp_dot(v)];
                        if turns.iter().all(|k| *k > 0.0) || turns.iter().all(|k| *k < 0.0) {
                            let height = (a.y * turns[0] + b.y * turns[1] + c.y * turns[2]) / turns.iter().sum::<f32>() - p.y;
                            let material = chunk.vertices[t[0] as usize].material;
                            assert!(!(0.0..4.3).contains(&height), "material {material} hangs {height} m above the road at {s} m");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn stone_walls_hold_up_the_higher_road() {
    let (track, world) = monaco();
    let walls: Vec<Vec3> = world
        .props
        .iter()
        .flat_map(|c| &c.vertices)
        .filter(|v| v.material == material::QUAY && v.normal[1].abs() < 0.2)
        .map(|v| Vec3::from(v.pos))
        .collect();
    let mut drops = 0;
    for (i, sample) in track.samples.iter().enumerate().step_by(5) {
        for (side, sign) in [(0, -1.0), (1, 1.0)] {
            let d = sign * sample.reach[side];
            let edge = (sample.pos + sample.right * d).with_y(track.beside(i, d));
            let below = sample.pos + sample.right * (d + sign * 0.4);
            if edge.y - track.terrain_height(below.x, below.z).0 < 1.0 {
                continue;
            }
            drops += 1;
            assert!(walls.iter().any(|w| w.distance(edge) < 1.5), "bare drop at {} m, {edge}", i as f32 * track.step);
        }
    }
    assert!(drops > 5, "{drops}");
}

#[test]
fn houses_by_the_road_have_real_depth() {
    let (track, world) = monaco();
    let near = |p: &[f32; 3]| track.samples.iter().step_by(4).any(|s| Vec2::new(s.pos.x - p[0], s.pos.z - p[2]).length() < 40.0);
    let mut shutters = 0;
    let mut roofs = 0;
    for chunk in &world.props {
        for v in chunk.vertices.iter().step_by(4).filter(|v| v.material == material::STUCCO) {
            shutters += (v.uv[1] == 4.0 && near(&v.pos)) as usize;
            roofs += (v.uv[1] == 3.0) as usize;
        }
    }
    assert!(shutters > 1500, "{shutters}");
    assert!(roofs > 100, "{roofs}");
}

#[test]
fn piers_face_the_sky() {
    let (_, world) = monaco();
    let tops: Vec<f32> = world
        .props
        .iter()
        .flat_map(|c| &c.vertices)
        .filter(|v| v.material == material::QUAY && v.normal[1].abs() > 0.9 && (v.pos[1] - 0.85).abs() < 0.01)
        .map(|v| v.normal[1])
        .collect();
    assert!(tops.len() > 100 && tops.iter().all(|y| *y > 0.0), "{} of {}", tops.iter().filter(|y| **y < 0.0).count(), tops.len());
}

#[test]
fn race_day_fills_the_streets() {
    let (track, world) = monaco();
    let count = |kind: u32, seat: f32| {
        let vertices = world.props.iter().flat_map(|c| &c.vertices);
        vertices.filter(|v| v.material == kind && (seat < 0.0 || v.uv[1] == seat)).count()
    };
    assert!(count(material::STUCCO, 8.0) > 5000, "no parked cars");
    assert!(world.people.len() > 2000, "{}", world.people.len());
    let open: Vec<_> = track.surroundings.stands.iter().filter(|s| s.open).collect();
    assert!(open.len() >= 4);
    for stand in open {
        let at = track.at(stand.at_m + stand.length_m * 0.5);
        let seats = world.props.iter().flat_map(|c| &c.vertices).filter(|v| v.material == material::SEAT);
        let near = seats.filter(|v| Vec3::from(v.pos).distance(at.pos) < stand.length_m * 0.5 + 20.0).count();
        assert!(near > 400, "{near} at {}", stand.at_m);
    }
}

#[test]
fn street_furniture_keeps_out_of_houses() {
    let (_, world) = monaco();
    let inside = |at: Vec3| city().blocks_near(Vec2::new(at.x, at.z)).any(|b| { let p = Vec2::new(at.x, at.z); b.holds(p) && !b.over && b.away(p) > 0.35 && at.y < b.low + b.tall });
    let mut buried = 0;
    let mut seen = 0;
    for chunk in world.props.iter().filter(|c| c.reach < 1000.0) {
        for v in chunk.vertices.iter().step_by(7).filter(|v| v.uv[1] == 8.0) {
            seen += 1;
            buried += inside(v.pos.into()) as usize;
        }
    }
    let trapped: Vec<Vec3> = world.people.iter().map(|person| person.spot()).filter(|spot| spot.y > -200.0 && inside(*spot)).collect();
    assert!(trapped.len() * 500 < world.people.len(), "{trapped:?}");
    assert!(seen > 10_000 && buried * 500 < seen, "{buried} of {seen}");
}

#[test]
fn every_surface_has_a_direction() {
    let (_, world) = monaco();
    let bad = world.ground.iter().flat_map(|c| &c.vertices).filter(|v| !v.normal.iter().all(|n| n.is_finite())).count();
    assert_eq!(bad, 0);
    let bad = world.props.iter().flat_map(|c| &c.vertices).filter(|v| !v.normal.iter().all(|n| n.is_finite())).count();
    assert_eq!(bad, 0);
}

#[test]
fn famous_houses_look_the_part() {
    let grand: Vec<_> = city().blocks.iter().filter(|b| b.grand).collect();
    assert!(grand.len() >= 4, "{}", grand.len());
    assert!(grand.iter().all(|b| b.tall > 12.0 && !b.office));
    let (_, world) = monaco();
    let copper = world.props.iter().flat_map(|c| &c.vertices).filter(|v| v.material == material::STUCCO && v.uv[1] == 13.0);
    let casino = copper.filter(|v| Vec2::new(v.pos[0], v.pos[2]).distance(Vec2::new(544.0, -457.0)) < 110.0).count();
    assert!(casino > 100, "{casino}");
}

#[test]
fn posts_over_the_harbour_stand_on_a_footing() {
    use material as m;
    let (track, world) = monaco();
    let city = city();
    let near = |x: f32, z: f32, wide: f32, wanted: u32, low: f32, high: f32| {
        world.props.iter().flat_map(|c| &c.vertices).any(|v| v.material == wanted && (v.pos[0] - x).hypot(v.pos[2] - z) < wide && v.pos[1] > low && v.pos[1] < high)
    };
    let mut wet = 0;
    let mut bare = Vec::new();
    let mut check = |x: f32, z: f32, what: String| {
        if city.sea(x, z) > 0.2 {
            wet += 1;
            let corners = |b: &apex::street::Berth| b.outline();
            let hit = world.berths.iter().any(|b| {
                let ring = corners(b);
                let centre = ring.iter().sum::<Vec2>() / 4.0;
                let p = Vec2::new(x, z);
                (0..4).all(|k| {
                    let (a, c) = (ring[k], ring[(k + 1) % 4]);
                    let normal = (c - a).perp().normalize();
                    let out = if normal.dot(centre - a) > 0.0 { -normal } else { normal };
                    out.dot(p - a) < 0.8
                })
            });
            if hit || !near(x, z, 2.2, m::CONCRETE, -9.0, 0.1) {
                bare.push(format!("{what} hit {hit}"));
            }
        }
    };
    for lamp in &world.lamps {
        let at = |rise: f32| near(lamp.pos[0], lamp.pos[2], 0.2, m::STEEL, lamp.pos[1] - rise - 1.0, lamp.pos[1] - rise + 1.0);
        if at(17.0) {
            check(lamp.pos[0], lamp.pos[2], format!("mast {:.0} {:.0}", lamp.pos[0], lamp.pos[2]));
        }
    }
    for k in 0..track.length as usize / 160 {
        let s = 120.0 + k as f32 * 160.0;
        let side = ((s / 160.0) as usize) % 2;
        let sample = track.at(s);
        let p = sample.pos + sample.right * if side == 0 { -1.0 } else { 1.0 } * (sample.barrier[side] + 5.8);
        if near(p.x, p.z, 0.3, m::STEEL, p.y + 11.0, p.y + 15.0) {
            check(p.x, p.z, format!("camera post {s}"));
        }
    }
    assert!(wet > 0 && bare.is_empty(), "{wet} over water, bare: {bare:?}");
}

#[test]
fn nobody_stands_on_the_water() {
    let (_, world) = monaco();
    let aboard = |p: Vec2| {
        world.berths.iter().any(|b| {
            let away = p - b.centre;
            away.dot(b.ahead).abs() < b.length * 0.5 + 1.0 && away.dot(b.ahead.perp()).abs() < b.beam * 0.5 + 1.0
        })
    };
    let footings: Vec<Vec2> = world.props.iter().flat_map(|c| &c.vertices).filter(|v| v.material == material::CONCRETE && v.pos[1] < -2.0).map(|v| Vec2::new(v.pos[0], v.pos[2])).collect();
    let mut adrift = std::collections::BTreeSet::new();
    for spot in world.people.iter().map(|person| person.spot()).filter(|spot| (-200.0..5.0).contains(&spot.y)) {
        let p = Vec2::new(spot.x, spot.z);
        if city().sea(p.x, p.y) > 0.5 && !aboard(p) && footings.iter().all(|q| q.distance(p) > 4.0) {
            adrift.insert((p.x as i32, p.y as i32));
        }
    }
    assert!(adrift.is_empty(), "{adrift:?}");
}

#[test]
fn a_park_fades_into_the_street_instead_of_stepping() {
    let track = Track::named("monaco").unwrap();
    let city = track.city.as_deref().unwrap();
    let park = city.parks.iter().max_by(|a, b| area(a).abs().total_cmp(&area(b).abs())).unwrap();
    let soft = 6.0;
    let mut met = [false; 3];
    for pair in park.windows(2) {
        let middle = (pair[0] + pair[1]) * 0.5;
        let out = (pair[1] - pair[0]).normalize_or(Vec2::X).perp();
        assert!((city.park(middle, soft) - 0.5).abs() < 0.02 || city.park(middle, soft) > 0.5);
        let line: Vec<f32> = (-30..=30).map(|k| city.park(middle + out * k as f32 * 0.5, soft)).collect();
        assert!(line.windows(2).all(|two| (two[1] - two[0]).abs() < 0.05), "{line:?}");
        met[0] |= line.contains(&0.0);
        met[1] |= line.contains(&1.0);
        met[2] |= line.iter().any(|share| (0.2..0.8).contains(share));
    }
    assert_eq!(met, [true; 3]);
}
