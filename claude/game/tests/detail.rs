use apex::detail::{apparent, choose, levels, thinned, LEVELS};
use glam::Vec3;
use apex::menu::QUALITIES;
use apex::mesh::{Bounds, Mesh, Vertex};
use apex::render::Quality;
use apex::teams::Season;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

struct Built {
    body: Vec<Mesh>,
    wheels: Vec<Vec<Mesh>>,
}

fn built() -> &'static Built {
    static BUILT: OnceLock<Built> = OnceLock::new();
    BUILT.get_or_init(|| {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/cache");
        let wheels = Mesh::wheels(&folder);
        let season = Season::load().unwrap();
        let body = Mesh::body(&folder, &season.teams[0].shape, 0.016, &wheels);
        let spread = |mesh: Mesh| std::iter::once(mesh.clone()).chain(levels(&mesh)).collect::<Vec<_>>();
        Built { body: spread(body), wheels: wheels.into_iter().map(spread).collect() }
    })
}

fn area(mesh: &Mesh) -> BTreeMap<u32, f32> {
    let mut sums = BTreeMap::new();
    for t in mesh.indices.chunks(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| glam::Vec3::from(mesh.vertices[i as usize].pos));
        *sums.entry(mesh.vertices[t[0] as usize].material & 255).or_insert(0.0) += (b - a).cross(c - a).length() * 0.5;
    }
    sums
}

#[test]
fn a_flat_sheet_stays_flat_and_whole() {
    let mut sheet = Mesh::default();
    for i in 0..=100u32 {
        for k in 0..=100u32 {
            sheet.vertices.push(Vertex { pos: [i as f32 * 0.01, 0.5, k as f32 * 0.01], normal: [0.0, 1.0, 0.0], uv: [i as f32, k as f32], material: 7 });
        }
    }
    for i in 0..100u32 {
        for k in 0..100u32 {
            let a = i * 101 + k;
            sheet.indices.extend([a, a + 1, a + 101, a + 1, a + 102, a + 101]);
        }
    }
    let thin = thinned(&sheet, 0.05);
    assert!(thin.indices.len() * 15 < sheet.indices.len(), "{}", thin.indices.len());
    assert!(thin.vertices.iter().all(|v| v.pos[1] == 0.5 && v.normal == [0.0, 1.0, 0.0] && v.material == 7));
    let total: f32 = area(&thin).values().sum();
    assert!((0.88..=1.001).contains(&total), "{total}");
}

#[test]
fn simpler_cars_keep_their_outline_and_colours() {
    let shapes = std::iter::once(&built().body).chain(&built().wheels);
    for shape in shapes {
        let full = Bounds::around(shape[0].vertices.iter().map(|v| &v.pos));
        let whole = area(&shape[0]);
        let total: f32 = whole.values().sum();
        for (level, mesh) in shape.iter().enumerate().skip(1) {
            let cell = LEVELS[level - 1].cell;
            let own = Bounds::around(mesh.vertices.iter().map(|v| &v.pos));
            assert!((own.low - full.low).abs().max_element() < cell && (own.high - full.high).abs().max_element() < cell);
            for (material, size) in area(mesh) {
                let was = whole[&material];
                assert!((size - was).abs() < total * 0.12, "level {level} material {material}: {was} became {size}");
            }
            for (material, was) in &whole {
                let kept = area(mesh).get(material).copied().unwrap_or(0.0);
                assert!(kept > was * 0.5 || *was < 0.006, "level {level} lost material {material}: {was} became {kept}");
            }
            assert!(mesh.vertices.iter().all(|v| (glam::Vec3::from(v.normal).length() - 1.0).abs() < 0.01));
        }
    }
}

#[test]
fn cars_close_by_are_drawn_in_full() {
    assert_eq!(choose(0.0, 1.0), 0);
    assert_eq!(choose(12.0, 1.0), 0);
    assert!(choose(30.0, 1.0) > 0);
    assert_eq!(choose(400.0, 1.0), LEVELS.len());
}

#[test]
fn a_long_lens_asks_for_more_detail() {
    assert!(choose(60.0, 0.15) < choose(60.0, 1.0));
}

#[test]
fn no_simplification_is_larger_than_a_pixel() {
    for wide in [0.2f32, 0.6, 1.0, 1.3] {
        for metres in 1..500 {
            let metres = metres as f32;
            let level = choose(metres, wide);
            if level > 0 {
                let pixel = 2.0 * metres * (wide * 0.5).tan() / 1080.0;
                assert!(LEVELS[level - 1].cell * 0.5 <= pixel, "{metres} m through {wide}");
            }
        }
    }
}

#[test]
fn twenty_two_cars_cost_a_fifth_of_the_full_models() {
    let car = |level: usize| (built().body[level].indices.len() + built().wheels.iter().map(|w| w[level].indices.len()).sum::<usize>()) / 3;
    let distances = |gap: f32| (0..22).map(move |k| 6.0 + k as f32 * gap);
    println!("{:?}", (0..=LEVELS.len()).map(car).collect::<Vec<_>>());
    for gap in [8.0, 20.0] {
        let drawn: usize = distances(gap).map(|d| car(choose(d, 1.0))).sum();
        assert!(drawn * 5 <= car(0) * 22, "{gap} m apart: {drawn} of {}", car(0) * 22);
    }
}

#[test]
fn every_quality_drives_the_cars_that_ship_with_the_game() {
    let shipped = Quality::named("high").body_cell;
    for name in QUALITIES {
        assert_eq!(Quality::named(name).body_cell, shipped, "{name}");
    }
}

#[test]
fn a_lower_quality_turns_to_simpler_cars_sooner() {
    let first = |name: &str| (1..400).find(|metres| choose(*metres as f32 * Quality::named(name).plainness, 0.7) > 0).unwrap();
    let steps = QUALITIES.map(first);
    println!("{steps:?}");
    assert!(steps[0] < steps[1] && steps[1] < steps[2] && steps[2] <= steps[3], "{steps:?}");
}

#[test]
fn a_long_lens_brings_the_far_crowd_near() {
    let wide = 74f32.to_radians();
    assert!((apparent(100.0, wide) - 100.0).abs() < 0.5);
    assert!(apparent(100.0, 15f32.to_radians()) < 20.0);
    assert_eq!(apparent(100.0, 100f32.to_radians()), 100.0);
}

#[test]
fn the_bodywork_flows_on_without_a_step_behind_the_halo() {
    let shape = apex::teams::Season::load().unwrap().teams[0].shape;
    let mesh = apex::mesh::Mesh::car_body(&shape, 0.0075);
    let mut steps = 0;
    for t in mesh.indices.chunks(3) {
        let corner = [0, 1, 2].map(|k| &mesh.vertices[t[k] as usize]);
        let points = corner.map(|v| glam::Vec3::from(v.pos));
        let side = points[0].x > 0.05 && (0.56..0.98).contains(&points[0].y) && (0.13..0.19).contains(&points[0].z);
        let normal = (points[1] - points[0]).cross(points[2] - points[0]).normalize_or_zero();
        if side && corner[0].material & 255 == 0 && normal != glam::Vec3::ZERO {
            steps += corner.iter().any(|v| normal.dot(glam::Vec3::from(v.normal)) < 0.8) as usize;
        }
    }
    assert_eq!(steps, 0);
}

#[test]
fn moving_wings_stay_apart_from_the_body_in_simpler_cars() {
    let tag = |v: &Vertex| ((9.5..11.5).contains(&v.uv[0])) as usize * (1 + (v.uv[0] > 10.5) as usize);
    let full = &built().body[0];
    for (level, mesh) in built().body.iter().enumerate().skip(1) {
        let cell = LEVELS[level - 1].cell;
        for wing in [1, 2] {
            let room = Bounds::around(full.vertices.iter().filter(|v| tag(v) == wing).map(|v| &v.pos));
            let moving: Vec<_> = mesh.vertices.iter().filter(|v| tag(v) == wing).collect();
            assert!(!moving.is_empty(), "level {level} lost wing {wing}");
            for v in moving {
                let away = glam::Vec3::from(v.pos).clamp(room.low, room.high).distance(v.pos.into());
                assert!(away < cell * 0.1, "level {level}: a point at {:?} turns with wing {wing}", v.pos);
            }
        }
    }
}

#[test]
fn a_slanted_edge_stays_straight_when_the_plate_is_simplified() {
    let turn = glam::Quat::from_rotation_y(0.37);
    let (across, along, pitch) = (90u32, 60u32, 0.005f32);
    let mut plate = Mesh::default();
    for j in 0..=along {
        for i in 0..=across {
            let p = turn * Vec3::new(i as f32 * pitch, 0.01, j as f32 * pitch);
            plate.vertices.push(Vertex { pos: p.into(), normal: [0.0, 1.0, 0.0], uv: [0.0; 2], material: 1 });
        }
    }
    for j in 0..along {
        for i in 0..across {
            let a = j * (across + 1) + i;
            let b = a + across + 1;
            plate.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    let thin = thinned(&plate, 0.022);
    let mut uses = std::collections::HashMap::new();
    for t in thin.indices.chunks(3) {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *uses.entry((a.min(b), a.max(b))).or_insert(0) += 1;
        }
    }
    let (wide, long) = (across as f32 * pitch, along as f32 * pitch);
    let off = uses.iter().filter(|(_, count)| **count == 1).flat_map(|((a, b), _)| [*a, *b]).map(|k| {
        let p = turn.inverse() * Vec3::from(thin.vertices[k as usize].pos);
        p.x.abs().min((p.x - wide).abs()).min(p.z.abs()).min((p.z - long).abs())
    });
    let off = off.fold(0.0f32, f32::max);
    println!("{off} of {} vertices", thin.vertices.len());
    assert!(off < 0.002, "{off}");
    assert!(thin.vertices.len() < plate.vertices.len() / 8);
}

#[test]
fn a_folded_normal_opens_to_the_same_direction() {
    use glam::Vec3;
    let unfolded = |[x, y]: [i16; 2]| {
        let (x, y) = (x as f32 / 32767.0, y as f32 / 32767.0);
        let depth = 1.0 - x.abs() - y.abs();
        let under = (-depth).max(0.0);
        let back = |v: f32| if v >= 0.0 { v - under } else { v + under };
        Vec3::new(back(x), back(y), depth).normalize()
    };
    for i in 0..60 {
        for k in 0..=30 {
            let (turn, up) = (i as f32 * 0.10472, k as f32 / 15.0 - 1.0);
            let level = (1.0 - up * up).max(0.0).sqrt();
            for normal in [Vec3::new(level * turn.cos(), up, level * turn.sin()), Vec3::new(level * turn.cos(), level * turn.sin(), up)] {
                let told = unfolded(apex::render::folded(normal.to_array()));
                assert!(told.distance(normal) < 2e-4, "{normal} came back as {told}");
            }
        }
    }
}
