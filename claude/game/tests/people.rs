use apex::mesh::{Frame, Mesh};
use apex::people::{distant, figure, reach, Head, Pose, Who};
use glam::Vec3;

const FRAME: Frame = Frame { origin: Vec3::ZERO, right: Vec3::X, back: Vec3::Z };
const PUBLIC: Who = Who { fine: true, tone: 0.3, shade: 0.4, crew: None, head: Head::Bare };

fn of(pose: &Pose, who: &Who) -> (Mesh, Vec3, Vec3) {
    let mut mesh = Mesh::default();
    figure(&mut mesh, FRAME, who, pose);
    let points = || mesh.vertices.iter().map(|v| Vec3::from(v.pos));
    let (low, high) = (points().fold(Vec3::MAX, Vec3::min), points().fold(Vec3::MIN, Vec3::max));
    (mesh, low, high)
}

#[test]
fn people_have_human_measures_and_stand_on_the_ground() {
    for k in 0..12 {
        let (mesh, low, high) = of(&Pose::standing(k as f32 / 12.0), &PUBLIC);
        assert!(low.y.abs() < 0.02 && (1.70..1.86).contains(&(high.y - low.y)) || high.y > 1.86, "{k} {low} {high}");
        assert!((0.40..1.3).contains(&(high.z - low.z)), "{k} {low} {high}");
        assert!((350..1700).contains(&(mesh.indices.len() / 3)), "{}", mesh.indices.len() / 3);
    }
    assert!(of(&Pose::crouching(), &PUBLIC).2.y < 1.35);
    let (_, low, high) = of(&Pose::seated(), &PUBLIC);
    assert!(low.y < -0.35 && high.y < 1.0, "{low} {high}");
}

#[test]
fn every_face_of_a_person_is_lit_from_its_own_side() {
    let crew = Who { crew: Some(3.0), head: Head::Helmet, ..PUBLIC };
    for (pose, who) in [(Pose::standing(0.1), PUBLIC), (Pose::crouching(), crew), (Pose::seated(), PUBLIC)] {
        let (mesh, ..) = of(&pose, &who);
        let mut wrong = 0;
        for t in mesh.indices.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(mesh.vertices[i as usize].pos));
            let face = (b - a).cross(c - a);
            let normal: Vec3 = t.iter().map(|i| Vec3::from(mesh.vertices[*i as usize].normal)).sum();
            wrong += (face.length() > 1e-7 && face.normalize().dot(normal) < -0.05) as usize;
        }
        assert_eq!(wrong, 0);
    }
}

#[test]
fn an_arm_bends_at_the_elbow_and_never_stretches() {
    let (root, bend) = (Vec3::ZERO, Vec3::Y);
    for goal in [Vec3::new(0.3, 0.1, 0.0), Vec3::new(2.0, 0.0, 0.0), Vec3::new(0.02, 0.0, 0.0)] {
        let [elbow, hand] = reach(root, goal, 0.29, 0.26, bend);
        assert!((elbow.distance(root) - 0.29).abs() < 1e-3 && (hand.distance(elbow) - 0.26).abs() < 1e-3, "{goal}");
        assert!(goal.length() > 0.55 || goal.length() < 0.04 || hand.distance(goal) < 1e-3, "{goal} {hand}");
    }
}

#[test]
fn a_distant_person_is_as_tall_with_few_faces() {
    let mut mesh = Mesh::default();
    distant(&mut mesh, FRAME, &PUBLIC, false);
    let top = mesh.vertices.iter().map(|v| v.pos[1]).fold(0.0, f32::max);
    assert!((1.70..1.86).contains(&top) && mesh.indices.len() / 3 < 30, "{top}");
}

#[test]
fn a_crew_at_work_never_cheers() {
    for k in 0..200 {
        let pose = apex::people::Pose::working(k as f32 / 200.0);
        assert!(pose.hands.iter().all(|hand| hand.y < 1.55), "{k} {:?}", pose.hands);
    }
}
