use apex::mesh::Mesh;
use apex::teams::Season;
use glam::Vec3;
use std::sync::OnceLock;

const PAINT: u32 = 0;
const METAL: u32 = 10;
const CARBON: u32 = 1;

fn bodies() -> &'static [Mesh] {
    static BODIES: OnceLock<Vec<Mesh>> = OnceLock::new();
    BODIES.get_or_init(|| Season::load().unwrap().teams.iter().map(|team| Mesh::car_body(&team.shape, 0.05)).collect())
}

fn body() -> &'static [(Vec3, u32)] {
    static BODY: OnceLock<Vec<(Vec3, u32)>> = OnceLock::new();
    BODY.get_or_init(|| bodies()[0].vertices.iter().map(|v| (Vec3::from(v.pos), v.material & 255)).collect())
}

fn count(material: u32, low: Vec3, high: Vec3) -> usize {
    [-1.0f32, 1.0]
        .map(|side| {
            body()
                .iter()
                .filter(|(p, m)| *m == material && p.x * side > 0.0)
                .map(|(p, _)| p.abs().with_y(p.y).with_z(p.z))
                .filter(|p| p.cmpge(low).all() && p.cmple(high).all())
                .count()
        })
        .into_iter()
        .min()
        .unwrap()
}

#[test]
fn both_wings_are_bolted_to_their_end_plates() {
    assert!(count(METAL, Vec3::new(0.60, 0.05, -2.95), Vec3::new(0.70, 0.40, -2.20)) >= 100);
    assert!(count(METAL, Vec3::new(0.54, 0.70, 1.70), Vec3::new(0.60, 0.99, 2.34)) >= 100);
}

#[test]
fn a_small_wing_runs_along_the_floor_edge() {
    let edge = count(CARBON, Vec3::new(0.74, 0.07, -0.45), Vec3::new(0.86, 0.16, 0.90));
    assert!(edge > 1500, "{edge}");
}

#[test]
fn nothing_sticks_out_past_the_wheels_or_into_the_road() {
    for (p, material) in body().iter().filter(|(_, material)| *material != PAINT) {
        assert!(p.x.abs() < 0.95 && p.y > 0.02 && p.y < 1.2 && p.z > -3.1 && p.z < 2.42, "{p} {material}");
    }
}

#[test]
fn every_part_of_the_car_has_a_place() {
    for (team, body) in bodies().iter().enumerate() {
        let lost = body.vertices.iter().filter(|v| !Vec3::from(v.pos).is_finite() || !Vec3::from(v.normal).is_finite()).count();
        assert_eq!(lost, 0, "team {team}");
    }
}
