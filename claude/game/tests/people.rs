use apex::mesh::{Frame, Mesh};
use apex::people::{distant, fan, figure, reach, Head, Pose, Who};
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
        assert!((350..5000).contains(&(mesh.indices.len() / 3)), "{}", mesh.indices.len() / 3);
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
    assert!((1.70..1.86).contains(&top) && mesh.indices.len() / 3 < 60, "{top}");
    let round = |part: usize| parts(&mesh, part).iter().map(|p| (p.z.atan2(p.x) * 100.0).round() as i32).collect::<std::collections::BTreeSet<_>>().len();
    assert!(round(0) >= 7, "{}", round(0));
}

#[test]
fn a_crew_at_work_never_cheers() {
    for k in 0..200 {
        let pose = apex::people::Pose::working(k as f32 / 200.0);
        assert!(pose.hands.iter().all(|hand| hand.y < 1.55), "{k} {:?}", pose.hands);
    }
}

fn parts(mesh: &Mesh, part: usize) -> Vec<Vec3> {
    let of = |uv: [f32; 2]| ((uv[0] - if uv[0] > 59.0 { 60.0 } else { 20.0 }) / 2.0) as usize;
    mesh.vertices.iter().filter(|v| v.material == apex::mesh::material::PERSON && of(v.uv) == part).map(|v| Vec3::from(v.pos)).collect()
}

#[test]
fn a_person_seen_from_near_has_a_face() {
    let (mesh, ..) = of(&Pose::standing(0.1), &PUBLIC);
    let skin = parts(&mesh, 1);
    let eyes = parts(&mesh, 10);
    let lips = parts(&mesh, 11);
    let face: Vec<Vec3> = skin.iter().copied().filter(|p| (1.50..1.80).contains(&p.y)).collect();
    let front = face.iter().map(|p| p.x).fold(0.0, f32::min);
    let tip = face.iter().find(|p| p.x == front).unwrap();
    assert!(tip.z.abs() < 0.02, "the nose is the foremost point: {tip}");
    assert!([-1.0, 1.0].iter().all(|side| eyes.iter().any(|p| p.z * side > 0.02 && p.z * side < 0.05 && p.y > tip.y)));
    assert!(!lips.is_empty() && lips.iter().all(|p| p.y < tip.y && p.z.abs() < 0.04));
    let far = Who { fine: false, ..PUBLIC };
    assert!(parts(&of(&Pose::standing(0.1), &far).0, 10).is_empty());
}

#[test]
fn a_hand_has_fingers_and_a_thumb() {
    let near = parts(&of(&Pose::standing(0.1), &PUBLIC).0, 1).into_iter().filter(|p| p.y < 1.0 && p.z > 0.0).count();
    let far = parts(&of(&Pose::standing(0.1), &Who { fine: false, ..PUBLIC }).0, 1).into_iter().filter(|p| p.y < 1.0 && p.z > 0.0).count();
    assert!(near > far * 3, "{near} {far}");
}

#[test]
fn a_mechanic_wears_the_team_logo_on_chest_and_back() {
    let crew = Who { crew: Some(3.0), head: Head::Headset, ..PUBLIC };
    let (mesh, ..) = of(&Pose::standing(0.1), &crew);
    let logo: Vec<_> = mesh.vertices.iter().filter(|v| v.material == apex::mesh::material::EMBLEM).collect();
    for way in [-1.0, 1.0] {
        let print: Vec<_> = logo.iter().filter(|v| v.normal[0] * way > 0.8 && v.pos[0] * way > 0.08).collect();
        assert!(!print.is_empty(), "{way}");
        let by = |v: &&&&apex::mesh::Vertex| apex::logos::read(v.uv).1;
        let (left, right) = (print.iter().min_by(|a, b| by(a).total_cmp(&by(b))).unwrap(), print.iter().max_by(|a, b| by(a).total_cmp(&by(b))).unwrap());
        assert!((right.pos[2] - left.pos[2]) * way < -0.02, "mirrored: {way}");
    }
    assert!(logo.iter().all(|v| apex::logos::read(v.uv).0 == 3));
}

#[test]
fn neighbouring_faces_of_a_person_never_turn_opposite_ways() {
    for head in [Head::Bare, Head::Cap, Head::Headset, Head::Helmet] {
        for pose in [Pose::standing(0.3), Pose::working(0.6), Pose::crouching()] {
            let who = Who { head, ..Who::crew(0.4, 2.0).close() };
            let (mesh, _, _) = of(&pose, &who);
            let mut seen = std::collections::HashSet::new();
            let torn = mesh.indices.chunks(3).flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]).filter(|edge| !seen.insert(*edge)).count();
            assert_eq!(torn, 0, "{head:?}");
        }
    }
}

fn holes(mesh: &Mesh) -> usize {
    let place = |i: u32| mesh.vertices[i as usize].pos.map(|x| (x * 20_000.0).round() as i32);
    let mut edges = std::collections::HashMap::new();
    for t in mesh.indices.chunks(3) {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let (a, b) = (place(a), place(b));
            if a != b {
                *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
    }
    edges.values().filter(|count| **count % 2 == 1).count()
}

#[test]
fn a_person_has_no_holes_even_from_far() {
    for who in [Who { fine: false, ..PUBLIC }, Who::crew(0.4, 3.0), Who::crew(0.8, 3.0)] {
        for pose in [Pose::standing(0.1), Pose::seated(), Pose::working(0.4)] {
            assert_eq!(holes(&of(&pose, &who).0), 0, "{who:?}");
        }
    }
    for k in 0..20 {
        let mut mesh = Mesh::default();
        fan(&mut mesh, FRAME, &PUBLIC, k as f32 / 20.0, k % 2 == 0);
        assert_eq!(holes(&mesh), 0, "{k}");
    }
}

#[test]
fn a_seated_fan_has_legs_and_hands_and_does_one_of_many_things() {
    let mut poses = std::collections::BTreeSet::new();
    for k in 0..20 {
        let mut mesh = Mesh::default();
        fan(&mut mesh, FRAME, &PUBLIC, (k as f32 + 0.5) / 20.0, true);
        let low = mesh.vertices.iter().map(|v| v.pos[1]).fold(f32::MAX, f32::min);
        assert!((-0.46..-0.36).contains(&low), "{low}");
        assert!(mesh.indices.len() / 3 < 460, "{}", mesh.indices.len() / 3);
        let hands = parts(&mesh, 1).into_iter().filter(|p| p.y < 0.5 || p.z.abs() > 0.12 || p.x < -0.2);
        let sum = hands.fold(Vec3::ZERO, |sum, p| sum + p);
        poses.insert((sum * 0.5).round().to_array().map(|x| x as i32));
    }
    assert!(poses.len() >= 6, "{poses:?}");
}

#[test]
fn the_legs_of_a_distant_person_reach_the_ground_with_full_width() {
    let mut mesh = Mesh::default();
    distant(&mut mesh, FRAME, &PUBLIC, false);
    let feet: Vec<Vec3> = parts(&mesh, 2).into_iter().filter(|p| p.y.abs() < 0.02).collect();
    let wide = feet.iter().map(|p| p.z).fold(0.0, f32::max) - feet.iter().map(|p| p.z).fold(0.0, f32::min);
    assert!(wide > 0.24, "{wide}");
}

#[test]
fn a_fan_behind_others_costs_half_and_looks_the_same_from_the_front() {
    for k in 0..20 {
        let (mut full, mut plain) = (Mesh::default(), Mesh::default());
        fan(&mut full, FRAME, &PUBLIC, k as f32 / 20.0, true);
        fan(&mut plain, FRAME, &PUBLIC, k as f32 / 20.0, false);
        assert!(plain.indices.len() / 3 < 210, "{}", plain.indices.len() / 3);
        for part in [1, 3, 12, 13] {
            assert!(!parts(&plain, part).is_empty(), "{part}");
            let reach = |mesh: &Mesh| parts(mesh, part).into_iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)));
            let (a, b) = (reach(&full), reach(&plain));
            assert!((a.0 - b.0).abs().max_element() < 0.05 && (a.1 - b.1).abs().max_element() < 0.05, "{k} {part} {a:?} {b:?}");
        }
    }
}
