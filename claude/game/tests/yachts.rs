use apex::mesh::{material, Frame, Mesh};
use apex::yacht::Yacht;
use glam::Vec3;

const FRAME: Frame = Frame { origin: Vec3::ZERO, right: Vec3::X, back: Vec3::Z };

fn built(length: f32, seed: f32) -> (Mesh, Mesh) {
    let (mut whole, mut fine) = (Mesh::default(), Mesh::default());
    let yacht = Yacht::new(length, 1.6 + length * 0.165, seed);
    yacht.build(FRAME, &mut whole);
    yacht.trim(FRAME, &mut fine);
    (whole, fine)
}

fn points(mesh: &Mesh) -> impl Iterator<Item = Vec3> + '_ {
    mesh.vertices.iter().map(|v| Vec3::from(v.pos))
}

#[test]
fn a_yacht_stays_inside_its_berth_and_grows_with_length() {
    let mut last = 0.0;
    for length in [8.0, 15.0, 27.0, 45.0, 56.0] {
        for seed in [0.05, 0.35, 0.65, 0.95] {
            let (whole, fine) = built(length, seed);
            let half = 0.8 + length * 0.0825;
            for p in points(&whole).chain(points(&fine)) {
                assert!(p.is_finite() && p.x.abs() < half + 0.45 && p.z > -2.0 && p.z < length + 0.6, "{length} {seed} {p}");
            }
        }
        let top = points(&built(length, 0.35).0).map(|p| p.y).fold(0.0, f32::max);
        assert!(top > last && top < 4.0 + length * 0.42, "{length} {top}");
        last = top;
    }
}

#[test]
fn every_face_of_a_yacht_is_lit_from_its_own_side() {
    for length in [9.0, 22.0, 45.0] {
        let (whole, fine) = built(length, 0.65);
        for mesh in [whole, fine] {
            for t in mesh.indices.chunks(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(mesh.vertices[i as usize].pos));
                let face = (b - a).cross(c - a);
                let normal: Vec3 = t.iter().map(|i| Vec3::from(mesh.vertices[*i as usize].normal)).sum();
                assert!(face.length() < 1e-4 || face.dot(normal) > 0.0, "{length} {a} {b} {c}");
            }
        }
    }
}

#[test]
fn a_hull_is_round_and_carries_long_windows_and_teak() {
    let (whole, fine) = built(45.0, 0.35);
    let hull: Vec<_> = whole.vertices.iter().filter(|v| v.material == material::HULL && v.uv[1] <= 0.5).collect();
    let mut ways: Vec<i32> = hull.iter().map(|v| (v.normal[2].atan2(v.normal[0].abs()) * 40.0) as i32).collect();
    ways.sort();
    ways.dedup();
    assert!(ways.len() > 15, "{}", ways.len());
    let of = |low: f32, high: f32| whole.vertices.iter().filter(|v| v.material == material::HULL && (low..high).contains(&v.uv[1])).count();
    assert!(of(5.0, 6.01) > 200 && of(100.0, 1e6) > 20, "{} {}", of(5.0, 6.01), of(100.0, 1e6));
    let count = |mesh: &Mesh| mesh.indices.len() / 3;
    assert!((1500..7000).contains(&count(&whole)) && (1000..9000).contains(&count(&fine)), "{} {}", count(&whole), count(&fine));
}

#[test]
fn a_distant_yacht_keeps_its_outline_with_a_third_of_the_faces() {
    let yacht = Yacht::new(45.0, 9.0, 0.35);
    let (mut near, mut far) = (Mesh::default(), Mesh::default());
    yacht.build(FRAME, &mut near);
    yacht.plain().build(FRAME, &mut far);
    let top = |mesh: &Mesh| points(mesh).fold(Vec3::MIN, Vec3::max);
    assert!(far.indices.len() * 3 < near.indices.len(), "{} {}", far.indices.len() / 3, near.indices.len() / 3);
    assert!((top(&near) - top(&far)).abs().max_element() < 0.3, "{} {}", top(&near), top(&far));
}
