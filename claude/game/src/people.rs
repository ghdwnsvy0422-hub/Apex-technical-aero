use crate::mesh::{material as m, Frame, Mesh, Vertex};
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

const PUBLIC: f32 = 20.0;
const CREW: f32 = 60.0;
const THIGH: f32 = 0.45;
const SHIN: f32 = 0.42;
const UPPER: f32 = 0.29;
const LOWER: f32 = 0.26;
const ANKLE: f32 = 0.085;

#[derive(Clone, Copy)]
enum Part {
    Shirt,
    Skin,
    Legs,
    Hair,
    Shoe,
    Dark,
    Glove,
    Accent,
    Helmet,
    Visor,
    Eye,
    Lip,
    Face,
    Print,
    Banner,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Head {
    Bare,
    Cap,
    Headset,
    Helmet,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Who {
    pub fine: bool,
    pub tone: f32,
    pub shade: f32,
    pub crew: Option<f32>,
    pub head: Head,
}

impl Who {
    pub fn public(tone: f32, shade: f32) -> Who {
        Who { fine: false, tone, shade, crew: None, head: if tone > 0.52 { Head::Cap } else { Head::Bare } }
    }

    pub fn crew(tone: f32, team: f32) -> Who {
        Who { fine: false, tone, shade: (tone * 23.7).fract(), crew: Some(team), head: if tone < 0.7 { Head::Headset } else { Head::Cap } }
    }

    pub fn close(self) -> Who {
        Who { fine: true, ..self }
    }

    fn sides(&self, full: u32) -> u32 {
        if self.fine { full + full / 3 } else { (full * 5 / 8).max(5) }
    }

    pub fn dressed(uv: Vec2) -> Who {
        if uv.x >= 6.0 { Who::crew((uv.x - 6.0) / 0.9, uv.y) } else { Who::public(uv.x, uv.y) }
    }

    fn uv(&self, part: Part) -> Vec2 {
        let base = if self.crew.is_some() { CREW } else { PUBLIC };
        Vec2::new(base + part as u32 as f32 * 2.0 + self.tone.clamp(0.0, 0.99), self.crew.unwrap_or(self.shade))
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose {
    pub hips: Vec3,
    pub lean: f32,
    pub look: Vec2,
    pub hands: [Vec3; 2],
    pub feet: [Vec3; 2],
    pub knees: Vec3,
    pub elbows: Vec3,
}

const UPRIGHT: Pose = Pose {
    hips: Vec3::new(0.0, 0.945, 0.0),
    lean: 0.02,
    look: Vec2::ZERO,
    hands: [Vec3::new(-0.05, 0.86, -0.27), Vec3::new(-0.05, 0.86, 0.27)],
    feet: [Vec3::new(0.0, 0.0, -0.10), Vec3::new(-0.03, 0.0, 0.11)],
    knees: Vec3::new(-1.0, 0.0, 0.0),
    elbows: Vec3::new(1.0, -0.2, 0.0),
};

impl Pose {
    pub fn standing(pick: f32) -> Pose {
        let v = Vec3::new;
        let turn = Vec2::new((pick * 13.7).fract() - 0.5, ((pick * 7.9).fract() - 0.5) * 0.3);
        let shift = v(0.0, -0.012, ((pick * 5.3).fract() - 0.5) * 0.07);
        let base = Pose { look: turn, hips: UPRIGHT.hips + shift, ..UPRIGHT };
        match (pick * 12.0) as u32 {
            0 | 1 => base,
            2 => Pose { hands: [v(-0.05, 0.86, -0.27), v(-0.27, 1.30, 0.10)], look: Vec2::new(0.15, 0.35), ..base },
            3 | 4 => Pose { hands: [v(-0.215, 1.175, 0.035), v(-0.170, 1.130, -0.030)], elbows: v(0.0, -1.0, 0.0), ..base },
            5 => Pose { hands: [v(0.0, 1.0, -0.17), v(0.0, 1.0, 0.17)], elbows: v(0.2, 0.0, 0.0), ..base },
            6 => Pose { hands: [v(-0.24, 1.60, -0.14), v(-0.24, 1.60, 0.14)], look: Vec2::new(0.0, -0.1), ..base },
            7 => Pose { hands: [v(-0.12, 1.98, -0.32), v(-0.12, 1.98, 0.32)], elbows: v(0.0, 0.0, 0.0), ..base },
            8 => Pose { hands: [v(-0.05, 0.86, -0.27), v(-0.42, 1.52, 0.30)], ..base },
            9 => Pose { hands: [v(-0.16, 1.02, -0.05), v(-0.17, 1.03, 0.05)], ..base },
            10 => Pose { feet: [v(-0.20, 0.0, -0.09), v(0.18, 0.0, 0.10)], hands: [v(0.14, 0.88, -0.26), v(-0.24, 0.92, 0.26)], hips: v(0.0, 0.92, 0.0), lean: 0.06, ..base },
            _ => Pose { hands: [v(0.12, 1.02, -0.07), v(0.12, 1.02, 0.07)], ..base },
        }
    }

    pub fn working(pick: f32) -> Pose {
        let calm = [0.0, 2.0, 3.0, 4.0, 8.0, 9.0, 10.0, 11.0];
        let at = pick.clamp(0.0, 0.999) * calm.len() as f32;
        Pose::standing((calm[at as usize] + at.fract().clamp(0.01, 0.99)) / 12.0)
    }

    pub fn crouching() -> Pose {
        let v = Vec3::new;
        Pose {
            hips: v(0.12, 0.42, 0.0),
            lean: 0.55,
            look: Vec2::ZERO,
            hands: [v(-0.52, 0.52, -0.13), v(-0.52, 0.40, 0.13)],
            feet: [v(-0.18, 0.0, -0.16), v(0.24, 0.02, 0.13)],
            knees: v(-1.0, 0.25, 0.0),
            elbows: v(0.0, -1.0, 0.0),
        }
    }

    pub fn holding(height: f32) -> Pose {
        let v = Vec3::new;
        Pose {
            hands: [v(-0.46, height, -0.18), v(-0.46, height, 0.18)],
            feet: [v(-0.16, 0.0, -0.13), v(0.22, 0.0, 0.13)],
            hips: v(0.05, 0.90, 0.0),
            lean: 0.18,
            look: Vec2::new(0.0, 0.15),
            elbows: v(0.2, -1.0, 0.0),
            ..UPRIGHT
        }
    }

    pub fn seated() -> Pose {
        let v = Vec3::new;
        Pose {
            hips: v(0.0, 0.10, 0.0),
            lean: 0.10,
            hands: [v(-0.34, 0.24, -0.12), v(-0.34, 0.24, 0.12)],
            feet: [v(-0.46, -0.42, -0.13), v(-0.44, -0.42, 0.13)],
            knees: v(-1.0, 1.0, 0.0),
            elbows: v(0.4, -1.0, 0.0),
            look: Vec2::ZERO,
        }
    }

    pub fn driving_desk() -> Pose {
        let v = Vec3::new;
        Pose { hands: [v(-0.46, 0.34, -0.17), v(-0.46, 0.34, 0.10)], lean: 0.20, ..Pose::seated() }
    }
}

pub fn reach(root: Vec3, goal: Vec3, upper: f32, lower: f32, bend: Vec3) -> [Vec3; 2] {
    let way = (goal - root).normalize_or(-Vec3::Y);
    let far = (goal - root).length().clamp((upper - lower).abs() + 0.02, upper + lower - 0.004);
    let along = (upper * upper - lower * lower + far * far) / (2.0 * far);
    let out = (bend - way * bend.dot(way)).try_normalize().unwrap_or(way.any_orthonormal_vector());
    let middle = root + way * along + out * (upper * upper - along * along).max(0.0).sqrt();
    [middle, root + way * far]
}

#[derive(Clone, Copy)]
struct Ring {
    centre: Vec3,
    u: Vec3,
    v: Vec3,
}

fn loft(mesh: &mut Mesh, frame: Frame, rings: &[Ring], sides: u32, uv: Vec2) {
    let base = mesh.vertices.len() as u32;
    let point = |ring: &Ring, k: u32| {
        let (s, c) = (k as f32 / sides as f32 * TAU).sin_cos();
        ring.centre + ring.u * c + ring.v * s
    };
    for (i, ring) in rings.iter().enumerate() {
        let (before, after) = (&rings[i.saturating_sub(1)], &rings[(i + 1).min(rings.len() - 1)]);
        let axis = (after.centre - before.centre).normalize_or(Vec3::Y);
        for k in 0..=sides {
            let p = point(ring, k);
            let (s, c) = (k as f32 / sides as f32 * TAU).sin_cos();
            let around = ring.v * c - ring.u * s;
            let along = point(after, k) - point(before, k);
            let away = p - ring.centre;
            let end = if i == 0 { -axis } else if i + 1 == rings.len() { axis } else { Vec3::ZERO };
            let slope = around.cross(along).try_normalize().unwrap_or(end);
            let normal = if away.length() < 0.0006 { end } else { slope }.normalize_or(Vec3::Y);
            mesh.vertices.push(Vertex { pos: frame.at(p).into(), normal: frame.turn(normal).into(), uv: uv.into(), material: m::PERSON });
        }
    }
    let (first, inner, mut volume) = (mesh.indices.len(), frame.at(rings[rings.len() / 2].centre), 0.0);
    let flat = |ring: &Ring| ring.u.length() + ring.v.length() < 0.0012;
    let at = |mesh: &Mesh, i: u32| (Vec3::from(mesh.vertices[i as usize].pos), Vec3::from(mesh.vertices[i as usize].normal));
    for i in 0..rings.len() as u32 - 1 {
        for k in 0..sides {
            let a = base + i * (sides + 1) + k;
            let up = a + sides + 1;
            for (t, empty) in [([a, a + 1, up], flat(&rings[i as usize])), ([a + 1, up + 1, up], flat(&rings[i as usize + 1]))] {
                if !empty {
                    let [p, q, r] = t.map(|i| at(mesh, i));
                    volume += (p.0 - inner).dot((q.0 - inner).cross(r.0 - inner));
                    mesh.indices.extend(t);
                }
            }
        }
    }
    if volume < 0.0 {
        mesh.indices[first..].chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
        for i in 0..mesh.vertices.len() - base as usize {
            let ring = &rings[i / (sides as usize + 1)];
            if point(ring, i as u32 % (sides + 1)).distance(ring.centre) >= 0.0006 {
                let vertex = &mut mesh.vertices[base as usize + i];
                vertex.normal = (-Vec3::from(vertex.normal)).into();
            }
        }
    }
}

fn limb(mesh: &mut Mesh, frame: Frame, a: Vec3, b: Vec3, girth: [f32; 3], sides: u32, uv: Vec2) {
    let way = (b - a).normalize_or(Vec3::Y);
    let u = way.any_orthonormal_vector();
    let v = way.cross(u);
    let ring = |p: Vec3, r: f32| Ring { centre: p, u: u * r, v: v * r };
    let rings = [
        ring(a - way * girth[0] * 0.85, 0.0),
        ring(a - way * girth[0] * 0.62, girth[0] * 0.60),
        ring(a - way * girth[0] * 0.22, girth[0] * 0.92),
        ring(a.lerp(b, 0.12), girth[0] * 0.98),
        ring(a.lerp(b, 0.36), girth[1]),
        ring(b, girth[2]),
        ring(b + way * girth[2] * 0.45, girth[2] * 0.72),
        ring(b + way * girth[2] * 0.80, 0.0),
    ];
    if sides > 6 {
        return loft(mesh, frame, &rings, sides, uv);
    }
    let plain = [&rings[0], &rings[2], &rings[4], &rings[5], &rings[7]].map(|ring| *ring);
    let slim = [plain[0], plain[1], plain[3], plain[4]];
    loft(mesh, frame, if girth[0] < 0.02 { &slim } else { &plain }, sides, uv);
}

pub fn figure(mesh: &mut Mesh, frame: Frame, who: &Who, pose: &Pose) {
    let v = Vec3::new;
    let spine = v(-pose.lean.sin(), pose.lean.cos(), 0.0);
    let front = v(-pose.lean.cos(), -pose.lean.sin(), 0.0);
    let along = |k: f32| pose.hips + spine * k;
    let slab = |k: f32, deep: f32, wide: f32, shift: f32| Ring { centre: along(k) + front * shift, u: front * deep, v: Vec3::Z * wide };
    let crew = who.crew.is_some();
    let belly = 0.012 * (who.shade * 2.0 - 0.6).max(0.0);
    let torso = [
        slab(0.02, 0.0, 0.0, 0.0),
        slab(0.03, 0.108, 0.158, 0.0),
        slab(0.14, 0.104 + belly, 0.146, belly),
        slab(0.28, 0.112 + belly, 0.158, 0.008 + belly),
        slab(0.38, 0.114, 0.178, 0.010),
        slab(0.445, 0.098, 0.176, 0.004),
        slab(0.487, 0.076, 0.146, -0.002),
        slab(0.522, 0.060, 0.088, -0.004),
        slab(0.54, 0.0, 0.0, 0.0),
    ];
    loft(mesh, frame, &torso, who.sides(10).max(4), who.uv(Part::Shirt));
    if let Some(team) = who.crew.filter(|_| who.fine) {
        let round = |k: f32, turn: f32, out: f32| {
            let at = torso.iter().position(|ring| (ring.centre - pose.hips).dot(spine) > k).unwrap_or(1).max(1);
            let (a, b) = (&torso[at - 1], &torso[at]);
            let (from, to) = ((a.centre - pose.hips).dot(spine), (b.centre - pose.hips).dot(spine));
            let share = (k - from) / (to - from);
            let (sin, cos) = turn.sin_cos();
            a.centre.lerp(b.centre, share) + a.u.lerp(b.u, share) * cos * out + a.v.lerp(b.v, share) * sin * out
        };
        let layer = |k: f32, out: f32| {
            let at = torso.iter().position(|ring| (ring.centre - pose.hips).dot(spine) > k).unwrap_or(1).max(1);
            let (a, b) = (&torso[at - 1], &torso[at]);
            let (from, to) = ((a.centre - pose.hips).dot(spine), (b.centre - pose.hips).dot(spine));
            let share = (k - from) / (to - from);
            Ring { centre: a.centre.lerp(b.centre, share), u: a.u.lerp(b.u, share) * out, v: a.v.lerp(b.v, share) * out }
        };
        let sides = who.sides(10);
        let yoke = [layer(0.435, 0.0), layer(0.435, 1.035), layer(0.460, 1.045), layer(0.486, 1.045), layer(0.505, 1.03), layer(0.505, 0.0)];
        loft(mesh, frame, &yoke, sides, who.uv(Part::Legs));
        let collar = [slab(0.495, 0.0, 0.0, 0.0), slab(0.495, 0.074, 0.084, -0.004), slab(0.548, 0.064, 0.066, 0.002), slab(0.548, 0.0, 0.0, 0.0)];
        loft(mesh, frame, &collar, sides, who.uv(Part::Glove));
        let pack = |k: f32, deep: f32, wide: f32| Ring { centre: along(k) - front * 0.128 + Vec3::Z * 0.075, u: front * deep, v: Vec3::Z * wide };
        loft(mesh, frame, &[pack(-0.005, 0.0, 0.0), pack(-0.004, 0.022, 0.036), pack(0.105, 0.022, 0.036), pack(0.106, 0.0, 0.0)], 8, who.uv(Part::Dark));
        for (turn, wide, from, tall) in [(PI, 0.66, 0.24, 0.15), (0.42, 0.34, 0.35, 0.075)] {
            let grid: Vec<Vec<(Vec3, Vec3)>> = (0..=4)
                .map(|j| {
                    (0..=8)
                        .map(|i| {
                            let (k, angle) = (from + tall * (1.0 - j as f32 / 4.0), turn + wide * (i as f32 / 8.0 * 2.0 - 1.0));
                            let place = round(k, angle, 1.035);
                            let normal = (round(k, angle + 0.05, 1.035) - round(k, angle - 0.05, 1.035)).cross(round(k + 0.01, angle, 1.035) - round(k - 0.01, angle, 1.035));
                            let out = place - round(k, angle, 0.5);
                            (frame.at(place), frame.turn(if normal.dot(out) < 0.0 { -normal } else { normal }.normalize_or(out)))
                        })
                        .collect()
                })
                .collect();
            mesh.print(&grid, team);
        }
    }
    let seat = [slab(-0.13, 0.0, 0.0, 0.0), slab(-0.10, 0.085, 0.115, 0.0), slab(0.0, 0.118, 0.166, -0.004), slab(0.055, 0.110, 0.158, 0.0), slab(0.056, 0.0, 0.0, 0.0)];
    loft(mesh, frame, &seat, who.sides(10).max(4), who.uv(Part::Legs));
    if crew && who.fine {
        loft(mesh, frame, &[slab(0.050, 0.0, 0.0, 0.0), slab(0.050, 0.113, 0.162, 0.0), slab(0.085, 0.113, 0.160, 0.0), slab(0.085, 0.0, 0.0, 0.0)], who.sides(10).max(4), who.uv(Part::Dark));
    }

    for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
        let hip = along(-0.02) + Vec3::Z * side * 0.088;
        let foot = pose.feet[i];
        let [knee, ankle] = reach(hip, foot + Vec3::Y * ANKLE, THIGH, SHIN, pose.knees + Vec3::Z * side * 0.18);
        limb(mesh, frame, hip, knee, [0.088, 0.080, 0.056], who.sides(7).max(4), who.uv(Part::Legs));
        limb(mesh, frame, knee, ankle, [0.056, 0.055, 0.042], who.sides(7).max(4), who.uv(Part::Legs));
        let toe = v(-1.0, 0.0, side * 0.16).normalize();
        let across = v(-toe.z, 0.0, toe.x);
        let sole = |k: f32, tall: f32, wide: f32| Ring { centre: v(ankle.x, ankle.y - ANKLE, ankle.z) + toe * k + Vec3::Y * tall * 0.5, u: Vec3::Y * tall * 0.5, v: across * wide };
        loft(mesh, frame, &[sole(-0.075, 0.0, 0.0), sole(-0.07, 0.10, 0.034), sole(0.02, 0.11, 0.042), sole(0.12, 0.068, 0.047), sole(0.19, 0.045, 0.034), sole(0.20, 0.0, 0.0)], who.sides(7).max(4), who.uv(Part::Shoe));

        let shoulder = along(0.428) + Vec3::Z * side * 0.164;
        let [elbow, wrist] = reach(shoulder, pose.hands[i], UPPER, LOWER, pose.elbows + Vec3::Z * side * 0.45);
        let bare = !crew && who.shade > 0.35;
        limb(mesh, frame, shoulder, elbow, [0.066, 0.053, 0.042], who.sides(7).max(4), who.uv(Part::Shirt));
        limb(mesh, frame, elbow, wrist, [0.042, 0.040, 0.029], who.sides(7).max(4), who.uv(if bare { Part::Skin } else { Part::Shirt }));
        if crew && who.fine {
            limb(mesh, frame, elbow.lerp(wrist, 0.86), elbow.lerp(wrist, 0.98), [0.034, 0.034, 0.033], who.sides(7), who.uv(Part::Legs));
        }
        let way = (wrist - elbow).normalize_or(-Vec3::Y);
        let flat = way.cross(Vec3::Z).normalize_or(Vec3::X);
        let palm = way.cross(flat);
        let worn = who.uv(if who.head == Head::Helmet || (crew && who.tone > 0.4) { Part::Glove } else { Part::Skin });
        if who.fine {
            fingers(mesh, frame, wrist, [way, flat, palm], side, worn);
            continue;
        }
        let hand = |k: f32, a: f32, b: f32| Ring { centre: wrist + way * k, u: flat * a, v: palm * b };
        loft(mesh, frame, &[hand(-0.01, 0.0, 0.0), hand(0.0, 0.026, 0.024), hand(0.05, 0.042, 0.021), hand(0.12, 0.032, 0.016), hand(0.17, 0.0, 0.0)], who.sides(6).max(4), worn);
    }
    head(mesh, frame, who, pose, along(0.50), spine);
}

fn fingers(mesh: &mut Mesh, frame: Frame, wrist: Vec3, [way, flat, palm]: [Vec3; 3], side: f32, uv: Vec2) {
    let slab = |k: f32, a: f32, b: f32| Ring { centre: wrist + way * k, u: flat * a, v: palm * b };
    loft(mesh, frame, &[slab(-0.012, 0.0, 0.0), slab(-0.004, 0.027, 0.023), slab(0.035, 0.038, 0.018), slab(0.080, 0.041, 0.014), slab(0.092, 0.0, 0.0)], 10, uv);
    let inward = if palm.z * side > 0.0 { -palm } else { palm };
    let lead = if flat.x > 0.0 { -flat } else { flat };
    for (k, long) in [0.070, 0.079, 0.074, 0.058].into_iter().enumerate() {
        let root = wrist + way * 0.080 + lead * (0.029 - 0.0195 * k as f32);
        let bend = 0.20 + 0.08 * k as f32;
        let middle = root + (way + inward * bend).normalize() * long * 0.55;
        limb(mesh, frame, root, middle, [0.0098, 0.0092, 0.0086], 6, uv);
        limb(mesh, frame, middle, middle + (way + inward * bend * 3.4).normalize() * long * 0.45, [0.0086, 0.0082, 0.0070], 6, uv);
    }
    let root = wrist + way * 0.022 + lead * 0.030;
    let knuckle = root + (way + lead * 0.62 + inward * 0.35).normalize() * 0.042;
    limb(mesh, frame, root, knuckle, [0.0145, 0.0125, 0.0105], 6, uv);
    limb(mesh, frame, knuckle, knuckle + (way + inward * 0.45).normalize() * 0.030, [0.0105, 0.0100, 0.0080], 6, uv);
}

const FEATURES: [[f32; 5]; 13] = [
    [0.0, -0.030, 0.0145, 0.0115, 0.0185],
    [0.0, -0.012, 0.0085, 0.0160, 0.0130],
    [0.0, 0.010, 0.0080, 0.0130, 0.0060],
    [0.012, -0.034, 0.0060, 0.0070, 0.0060],
    [0.031, 0.011, 0.0135, 0.0105, -0.0105],
    [0.028, 0.031, 0.0190, 0.0070, 0.0045],
    [0.042, -0.016, 0.0150, 0.0130, 0.0050],
    [0.0, -0.060, 0.0230, 0.0100, 0.0065],
    [0.0, -0.081, 0.0220, 0.0050, -0.0045],
    [0.0, -0.100, 0.0200, 0.0110, 0.0110],
    [0.045, -0.055, 0.0140, 0.0160, -0.0050],
    [0.022, -0.045, 0.0050, 0.0130, -0.0020],
    [0.0, 0.060, 0.0350, 0.0200, 0.0030],
];

fn relief(across: f32, y: f32, odd: f32) -> f32 {
    let bump = |a: f32, wide: f32| (-(a / wide).powi(2) * 0.5).exp();
    FEATURES
        .iter()
        .enumerate()
        .map(|(k, [x, at, wide, tall, high])| {
            let own = 1.0 + ((odd * (17.0 + k as f32 * 5.3)).fract() - 0.5) * 0.5;
            let sides = if *x == 0.0 { bump(across, *wide) } else { bump(across - x, *wide) + bump(across + x, *wide) };
            sides * bump(y - at, *tall) * high * own
        })
        .sum()
}

struct Skull {
    middle: Vec3,
    crown: Vec3,
    face: Vec3,
    side: Vec3,
    odd: f32,
}

impl Skull {
    const RINGS: [[f32; 4]; 9] = [
        [-0.119, 0.034, 0.010, 0.008],
        [-0.112, 0.029, 0.045, 0.037],
        [-0.088, 0.019, 0.071, 0.057],
        [-0.050, 0.008, 0.086, 0.068],
        [0.000, 0.0, 0.094, 0.073],
        [0.045, -0.004, 0.098, 0.077],
        [0.080, -0.007, 0.084, 0.067],
        [0.105, -0.009, 0.055, 0.045],
        [0.120, -0.010, 0.006, 0.006],
    ];

    fn at(&self, turn: f32, y: f32) -> Vec3 {
        let rings = &Self::RINGS;
        let k = rings.iter().position(|ring| ring[0] >= y).unwrap_or(rings.len() - 1).max(1);
        let (a, b) = (rings[k - 1], rings[k]);
        let share = ((y - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0);
        let (last, next) = (rings[k.max(2) - 2], rings[(k + 1).min(rings.len() - 1)]);
        let [ahead, deep, wide] = [1, 2, 3].map(|i| {
            let (from, to) = ((b[i] - last[i]) * 0.5, (next[i] - a[i]) * 0.5);
            let (t, t2, t3) = (share, share * share, share * share * share);
            a[i] * (2.0 * t3 - 3.0 * t2 + 1.0) + from * (t3 - 2.0 * t2 + t) + b[i] * (3.0 * t2 - 2.0 * t3) + to * (t3 - t2)
        });
        let (sin, cos) = turn.sin_cos();
        let across = wide * sin;
        let front = ((cos - 0.1) / 0.5).clamp(0.0, 1.0);
        self.middle + self.crown * y + self.face * (ahead + deep * cos + relief(across, y, self.odd) * front) + self.side * across
    }

    fn draw(&self, mesh: &mut Mesh, frame: Frame, who: &Who) {
        const TURNS: usize = 32;
        const ROWS: usize = 30;
        let (low, high) = (Self::RINGS[0][0], Self::RINGS[8][0]);
        let base = mesh.vertices.len() as u32;
        let turn = |k: usize| {
            let t = k as f32 / TURNS as f32 * 2.0 - 1.0;
            PI * (0.45 * t + 0.55 * t * t * t)
        };
        let place = |j: usize| low + (high - low) * j as f32 / ROWS as f32;
        for j in 0..=ROWS {
            for k in 0..=TURNS {
                let (a, y) = (turn(k), place(j));
                let p = self.at(a, y);
                let normal = (self.at(a, (y + 0.003).min(high)) - self.at(a, (y - 0.003).max(low))).cross(self.at(a + 0.04, y) - self.at(a - 0.04, y));
                let away = p - self.middle;
                let normal = if normal.dot(away) < 0.0 { -normal } else { normal }.normalize_or(away);
                mesh.vertices.push(Vertex { pos: frame.at(p).into(), normal: frame.turn(normal).into(), uv: who.uv(Part::Skin).into(), material: m::PERSON });
            }
        }
        let wide = TURNS as u32 + 1;
        for j in 0..ROWS as u32 {
            for k in 0..TURNS as u32 {
                let a = base + j * wide + k;
                for t in [[a, a + 1, a + wide], [a + 1, a + wide + 1, a + wide]] {
                    let [p, q, r] = t.map(|i| Vec3::from(mesh.vertices[i as usize].pos));
                    let normal: Vec3 = t.iter().map(|i| Vec3::from(mesh.vertices[*i as usize].normal)).sum();
                    mesh.indices.extend(if (q - p).cross(r - p).dot(normal) >= 0.0 { t } else { [t[0], t[2], t[1]] });
                }
            }
        }
        let (face, side, crown) = (self.face, self.side, self.crown);
        for hand in [-1.0, 1.0] {
            let turn = |x: f32| (x * hand / 0.073).asin();
            let socket = self.at(turn(0.031), 0.010);
            let ball = socket - face * 0.0085;
            let sphere = |centre: Vec3, r: f32| [-1.0_f32, -0.7, 0.0, 0.7, 1.0].map(|k| Ring { centre: centre + face * k * r, u: side * r * (1.0 - k * k).sqrt(), v: crown * r * (1.0 - k * k).sqrt() });
            loft(mesh, frame, &sphere(ball, 0.0122), 10, who.uv(Part::Eye));
            loft(mesh, frame, &sphere(ball + face * 0.0078, 0.0052), 8, who.uv(Part::Hair));
            let line = |from: [f32; 2], to: [f32; 2], out: f32, girth: f32, part: Part, mesh: &mut Mesh| {
                let [a, b] = [from, to].map(|[x, y]| self.at(turn(x), y) + face * out);
                limb(mesh, frame, a, b, [girth; 3], 5, who.uv(part));
            };
            line([0.0195, 0.0145], [0.031, 0.0185], 0.0045, 0.0034, Part::Skin, mesh);
            line([0.031, 0.0185], [0.044, 0.0135], 0.0040, 0.0034, Part::Skin, mesh);
            line([0.021, 0.0025], [0.042, 0.0025], 0.0030, 0.0028, Part::Skin, mesh);
            line([0.015, 0.0290], [0.032, 0.0335], 0.0008, 0.0036, Part::Hair, mesh);
            line([0.032, 0.0335], [0.049, 0.0280], 0.0008, 0.0030, Part::Hair, mesh);
            line([0.0, -0.0590], [0.021, -0.0640], -0.0005, 0.0034, Part::Lip, mesh);
            line([0.0, -0.0680], [0.020, -0.0650], -0.0010, 0.0040, Part::Lip, mesh);
            let ear = self.middle + side * hand * 0.076 - face * 0.012 - crown * 0.004;
            let shell = |k: f32, r: f32| Ring { centre: ear + (side * hand + face * -0.5) * k, u: crown * r * 1.55, v: face * r };
            loft(mesh, frame, &[shell(-0.006, 0.0), shell(-0.005, 0.016), shell(0.009, 0.019), shell(0.012, 0.013), shell(0.007, 0.0)], 10, who.uv(Part::Skin));
        }
    }
}

fn head(mesh: &mut Mesh, frame: Frame, who: &Who, pose: &Pose, neck: Vec3, spine: Vec3) {
    let up = (spine + Vec3::Y * 1.4).normalize();
    let (sin, cos) = pose.look.x.sin_cos();
    let (nod, level) = pose.look.y.sin_cos();
    let face = Vec3::new(-cos * level, -nod, sin * level);
    let side = face.cross(Vec3::Y).normalize_or(Vec3::Z);
    let crown = side.cross(face).normalize_or(Vec3::Y);
    limb(mesh, frame, neck - up * 0.01, neck + up * 0.085, [0.062, 0.056, 0.053], who.sides(8).max(4), who.uv(Part::Skin));
    let middle = neck + up * 0.085 + crown * 0.10 + face * 0.018;
    let slice = |y: f32, ahead: f32, deep: f32, wide: f32| Ring { centre: middle + crown * y + face * ahead, u: face * deep, v: side * wide };
    let skull = [
        slice(-0.115, 0.030, 0.0, 0.0),
        slice(-0.108, 0.030, 0.040, 0.034),
        slice(-0.070, 0.014, 0.080, 0.060),
        slice(-0.010, 0.0, 0.096, 0.074),
        slice(0.045, -0.004, 0.098, 0.076),
        slice(0.090, -0.008, 0.075, 0.060),
        slice(0.118, -0.010, 0.0, 0.0),
    ];
    if who.head == Head::Helmet {
        let shell = [
            slice(-0.125, 0.0, 0.0, 0.0),
            slice(-0.122, 0.0, 0.100, 0.092),
            slice(-0.050, 0.004, 0.142, 0.122),
            slice(0.030, 0.0, 0.146, 0.128),
            slice(0.105, -0.004, 0.112, 0.100),
            slice(0.150, -0.006, 0.0, 0.0),
        ];
        loft(mesh, frame, &shell, who.sides(12).max(4), who.uv(Part::Helmet));
        let glass = [slice(-0.030, 0.024, 0.0, 0.0), slice(-0.030, 0.024, 0.126, 0.110), slice(0.035, 0.022, 0.129, 0.114), slice(0.036, 0.022, 0.0, 0.0)];
        loft(mesh, frame, &glass, who.sides(12).max(4), who.uv(Part::Visor));
        return;
    }
    if who.fine {
        Skull { middle, crown, face, side, odd: who.tone }.draw(mesh, frame, who);
    } else {
        let first = mesh.vertices.len();
        loft(mesh, frame, &skull, who.sides(10).max(4), who.uv(Part::Skin));
        let depth = if who.crew.is_some() { (who.tone * 23.7).fract() } else { who.shade };
        Chart { middle, face, side, up: crown, wide: 0.075, low: -0.262, high: 0.194 }.draw(mesh, first, frame, Part::Face, step(depth));
    }
    if !who.fine && (who.shade > 0.55 || who.crew.is_some() && who.tone > 0.5) {
        let glasses = [slice(0.0, 0.012, 0.0, 0.0), slice(0.0, 0.012, 0.092, 0.072), slice(0.028, 0.012, 0.093, 0.073), slice(0.029, 0.012, 0.0, 0.0)];
        loft(mesh, frame, &glasses, who.sides(10).max(4), who.uv(Part::Dark));
    }
    if who.head == Head::Cap {
        if who.fine {
            let nape = [slice(-0.050, -0.044, 0.0, 0.0), slice(-0.048, -0.044, 0.050, 0.052), slice(0.0, -0.030, 0.073, 0.077), slice(0.040, -0.022, 0.084, 0.081), slice(0.042, -0.022, 0.0, 0.0)];
            loft(mesh, frame, &nape, who.sides(10), who.uv(Part::Hair));
        }
        let dome = [slice(0.034, -0.006, 0.0, 0.0), slice(0.034, -0.006, 0.106, 0.084), slice(0.085, -0.008, 0.096, 0.077), slice(0.122, -0.010, 0.052, 0.044), slice(0.132, -0.010, 0.0, 0.0)];
        loft(mesh, frame, &dome, who.sides(10).max(4), who.uv(Part::Accent));
        let brim = [slice(0.030, 0.095, 0.0, 0.0), slice(0.031, 0.095, 0.080, 0.066), slice(0.040, 0.092, 0.074, 0.062), slice(0.042, 0.092, 0.0, 0.0)];
        loft(mesh, frame, &brim, who.sides(10).max(4), who.uv(Part::Accent));
    } else {
        let long = if who.tone < 0.22 { 0.10 } else { 0.0 };
        let hair = [
            slice(-0.030 - long, -0.040, 0.0, 0.0),
            slice(-0.028 - long, -0.040, 0.064, 0.066),
            slice(0.030, -0.022, 0.090, 0.083),
            slice(0.088, -0.010, 0.088, 0.071),
            slice(0.126, -0.012, 0.040, 0.035),
            slice(0.132, -0.012, 0.0, 0.0),
        ];
        loft(mesh, frame, &hair, who.sides(10).max(4), who.uv(Part::Hair));
    }
    if who.head == Head::Headset {
        for turn in [-1.0, 1.0] {
            let ear = middle - crown * 0.005 - face * 0.005 + side * turn * 0.070;
            limb(mesh, frame, ear, ear + side * turn * 0.022, [0.044, 0.044, 0.040], who.sides(8).max(4), who.uv(Part::Dark));
        }
        let steps = if who.fine { 8 } else { 3 };
        for k in 0..steps {
            let at = |k: usize| {
                let (s, c) = (PI * k as f32 / steps as f32).sin_cos();
                middle + side * c * 0.090 + crown * (s * 0.142 - 0.005)
            };
            limb(mesh, frame, at(k), at(k + 1), [0.010, 0.010, 0.010], who.sides(4).max(4), who.uv(Part::Dark));
        }
        if !who.fine {
            return;
        }
        let mouth = middle - crown * 0.065 + face * 0.110 + side * 0.03;
        limb(mesh, frame, middle - crown * 0.02 + side * 0.085, mouth, [0.006, 0.006, 0.008], who.sides(4).max(4), who.uv(Part::Dark));
    }
}

pub fn distant(mesh: &mut Mesh, frame: Frame, who: &Who, seated: bool) {
    let b = Vec3::new;
    let mut blob = |centre: Vec3, radius: Vec3, rows: u32, columns: u32, part: Part| mesh.blob(frame, centre, radius, rows, columns, who.uv(part), m::PERSON);
    let lift = if seated {
        blob(b(-0.22, 0.09, 0.0), b(0.32, 0.12, 0.22), 2, 3, Part::Legs);
        -0.84
    } else {
        0.0
    };
    blob(b(-0.01, 1.18 + lift, 0.0), b(0.15, 0.36, 0.27), 2, 6, Part::Shirt);
    blob(b(-0.02, 1.645 + lift, 0.0), b(0.11, 0.14, 0.10), 2, 4, if who.head == Head::Cap { Part::Accent } else { Part::Hair });
    if !seated {
        for side in [-1.0, 1.0] {
            let ring = |y: f32, r: f32| Ring { centre: b(0.0, y, side * 0.095), u: Vec3::X * r, v: Vec3::Z * r * side };
            loft(mesh, frame, &[ring(0.0, 0.065), ring(0.48, 0.080), ring(0.95, 0.105)], 3, who.uv(Part::Legs));
        }
    }
}

const FAN_POSES: usize = 9;

fn gesture(pick: usize, side: f32, loose: f32) -> (Vec3, Vec3) {
    let v = Vec3::new;
    let first = side < 0.0;
    match pick {
        0 | 1 => (v(-0.02, 0.20, side * 0.27), v(-0.26, 0.17, side * (0.08 + loose * 0.10))),
        2 => (v(-0.14, 0.24, side * 0.22), v(-0.30, 0.42, side * 0.035)),
        3 => (v(-0.10, 0.22, side * 0.24), v(-0.17, 0.27, side * -0.07)),
        4 => (v(-0.12, 0.62, side * 0.31), v(-0.16, 0.90, side * 0.27)),
        5 if first => (v(-0.12, 0.60, side * 0.29), v(-0.20, 0.88, side * 0.30)),
        5 => (v(-0.02, 0.20, side * 0.27), v(-0.26, 0.17, side * 0.12)),
        6 => (v(-0.20, 0.34, side * 0.25), v(-0.32, 0.56, side * 0.055)),
        7 if first => (v(-0.18, 0.26, side * 0.26), v(-0.24, 0.50, side * 0.09)),
        7 => (v(0.0, 0.20, side * 0.27), v(-0.24, 0.16, side * 0.14)),
        _ => (v(-0.16, 0.56, side * 0.33), v(-0.18, 0.86, side * 0.38)),
    }
}

struct Chart {
    middle: Vec3,
    face: Vec3,
    side: Vec3,
    up: Vec3,
    wide: f32,
    low: f32,
    high: f32,
}

impl Chart {
    fn draw(&self, mesh: &mut Mesh, first: usize, frame: Frame, part: Part, pick: f32) {
        for vertex in &mut mesh.vertices[first..] {
            let from = Vec3::from(vertex.pos) - frame.origin;
            let p = Vec3::new(from.dot(frame.right), from.y, from.dot(frame.back)) - self.middle;
            let across = (p.dot(self.side) / self.wide).clamp(-1.0, 1.0);
            let level = ((p.dot(self.up) - self.low) / (self.high - self.low)).clamp(0.0, 1.0);
            let level = if p.dot(self.face) < -0.002 { 0.0 } else { level };
            vertex.uv = [PUBLIC + part as u32 as f32 * 2.0 + 0.05 + (across * 0.5 + 0.5) * 1.8, pick.floor() + 0.04 + level * 0.90];
        }
    }
}

fn step(value: f32) -> f32 {
    (value.clamp(0.0, 0.99) * 16.0).floor()
}

fn bone(mesh: &mut Mesh, frame: Frame, points: &[(Vec3, f32)], sides: u32, uv: Vec2) {
    let last = points.len() - 1;
    let rings: Vec<Ring> = (0..=last)
        .map(|k| {
            let way = (points[(k + 1).min(last)].0 - points[k.saturating_sub(1)].0).normalize_or(Vec3::Y);
            let u = way.cross(Vec3::Z).try_normalize().unwrap_or(Vec3::X);
            Ring { centre: points[k].0, u: u * points[k].1, v: way.cross(u) * points[k].1 }
        })
        .collect();
    loft(mesh, frame, &rings, sides, uv);
}

pub fn fan(mesh: &mut Mesh, frame: Frame, who: &Who, pose: f32, front: bool) {
    let v = Vec3::new;
    let who = &Who { tone: (step(who.tone) + 0.5) / 16.0, shade: (step(who.shade) + 0.5) / 16.0, ..*who };
    let cloth = step(who.tone) * 16.0 + step(who.shade);
    let shirt = Vec2::new(PUBLIC + Part::Print as u32 as f32 * 2.0 + 0.05, cloth + 0.04);
    let pose = pose.rem_euclid(1.0);
    let pick = ((pose * 16.0) as usize).saturating_sub(7).min(FAN_POSES - 1);
    let loose = (pose * 16.0).fract();
    let lean = if pick == 2 || pick == 3 { -0.20 } else { (loose - 0.6) * 0.16 };
    let (round, thin) = if front { (8, 5) } else { (6, 4) };
    let ring = |x: f32, y: f32, deep: f32, wide: f32| Ring { centre: v(x + lean * y * 1.6, y, 0.0), u: Vec3::X * deep, v: Vec3::Z * wide };
    let chest = [ring(0.0, -0.02, 0.0, 0.0), ring(0.0, 0.0, 0.125, 0.170), ring(0.0, 0.32, 0.112, 0.170), ring(0.0, 0.45, 0.092, 0.182), ring(0.0, 0.52, 0.064, 0.100), ring(0.0, 0.55, 0.0, 0.0)];
    let plain = [chest[0], chest[1], chest[3], ring(0.0, 0.535, 0.050, 0.070), chest[5]];
    let first = mesh.vertices.len();
    loft(mesh, frame, if front { &chest } else { &plain }, round - 1, shirt);
    let upright = v(lean * 1.6, 1.0, 0.0).normalize();
    let trunk = Chart { middle: Vec3::ZERO, face: -Vec3::X, side: Vec3::Z, up: upright, wide: 0.182, low: 0.0, high: 0.56 };
    trunk.draw(mesh, first, frame, Part::Print, cloth);
    let (sin, cos) = ((loose - 0.5) * 1.1).sin_cos();
    let (face, side) = (v(-cos, 0.0, sin), v(sin, 0.0, cos));
    let slice = |ahead: f32, y: f32, deep: f32, wide: f32| Ring { centre: v(-0.015 + lean * 0.9, y, 0.0) + face * ahead, u: face * deep, v: side * wide };
    let capped = who.head == Head::Cap;
    let top = who.uv(if capped { Part::Accent } else { Part::Hair });
    let low = if capped { 0.722 } else if who.tone < 0.22 { 0.555 } else { 0.640 };
    let back = if capped { 0.0 } else { -0.030 };
    let skull = Chart { middle: v(-0.015 + lean * 0.9, 0.0, 0.0), face, side, up: Vec3::Y, wide: 0.074, low: 0.487, high: 0.783 };
    let first = mesh.vertices.len();
    if front {
        loft(mesh, frame, &[slice(0.0, 0.49, 0.0, 0.0), slice(0.0, 0.50, 0.056, 0.054), slice(0.010, 0.575, 0.052, 0.048), slice(0.028, 0.585, 0.066, 0.046), slice(0.012, 0.655, 0.094, 0.070), slice(0.002, 0.735, 0.096, 0.074), slice(0.0, 0.785, 0.0, 0.0)], round, who.uv(Part::Skin));
        loft(mesh, frame, &[slice(0.092, 0.690, 0.0, 0.0), slice(0.098, 0.665, 0.022, 0.014), slice(0.094, 0.645, 0.0, 0.0)], 3, who.uv(Part::Skin));
        skull.draw(mesh, first, frame, Part::Face, step(who.shade));
        if who.shade > 0.62 {
            loft(mesh, frame, &[slice(0.010, 0.690, 0.0, 0.0), slice(0.010, 0.690, 0.092, 0.075), slice(0.010, 0.716, 0.093, 0.076), slice(0.010, 0.717, 0.0, 0.0)], 6, who.uv(Part::Dark));
        }
        loft(mesh, frame, &[slice(back, low, 0.0, 0.0), slice(back, low + 0.002, 0.084 + back * 0.4, 0.080), slice(back * 0.4, 0.745, 0.101, 0.081), slice(-0.004, 0.796, 0.066, 0.056), slice(-0.006, 0.816, 0.0, 0.0)], round, top);
    } else {
        loft(mesh, frame, &[slice(0.0, 0.49, 0.0, 0.0), slice(0.008, 0.575, 0.052, 0.048), slice(0.016, 0.650, 0.092, 0.069), slice(0.002, 0.735, 0.090, 0.070), slice(0.0, 0.785, 0.0, 0.0)], round, who.uv(Part::Skin));
        skull.draw(mesh, first, frame, Part::Face, step(who.shade));
        loft(mesh, frame, &[slice(back, low, 0.0, 0.0), slice(back * 0.4, 0.735, 0.101, 0.081), slice(-0.004, 0.796, 0.066, 0.056), slice(-0.006, 0.816, 0.0, 0.0)], round - 1, top);
    }
    if capped {
        loft(mesh, frame, &[slice(0.090, 0.722, 0.0, 0.0), slice(0.090, 0.724, 0.078, 0.062), slice(0.090, 0.734, 0.0, 0.0)], if front { 6 } else { 3 }, top);
    }
    let bare = who.tone > 0.72;
    for side in [-1.0, 1.0] {
        let aside = side * (0.10 + 0.05 * loose);
        let (hip, knee, foot) = (v(0.05, 0.075, side * 0.085), v(-0.43, 0.085, aside), v(-0.40 - 0.10 * loose, -0.36, aside));
        if !front {
            bone(mesh, frame, &[(hip, 0.0), (hip, 0.090), (knee, 0.062), (foot, 0.0)], thin, who.uv(Part::Legs));
            let sole = |x: f32, tall: f32, wide: f32| Ring { centre: foot + v(-x, tall * 0.5 - 0.06, 0.0), u: Vec3::Y * tall * 0.5, v: Vec3::Z * wide };
            loft(mesh, frame, &[sole(-0.07, 0.0, 0.0), sole(-0.05, 0.10, 0.042), sole(0.19, 0.0, 0.0)], 3, who.uv(Part::Shoe));
        }
        if front {
            bone(mesh, frame, &[(hip, 0.0), (hip, 0.090), (hip.lerp(knee, 0.96), 0.068), (knee - Vec3::X * 0.045, 0.0)], thin, who.uv(Part::Legs));
            bone(mesh, frame, &[(knee + Vec3::Y * 0.03, 0.0), (knee, 0.058), (foot, 0.042), (foot - Vec3::Y * 0.01, 0.0)], thin, who.uv(if bare { Part::Skin } else { Part::Legs }));
            let sole = |x: f32, tall: f32, wide: f32| Ring { centre: foot + v(-x, tall * 0.5 - 0.06, 0.0), u: Vec3::Y * tall * 0.5, v: Vec3::Z * wide };
            loft(mesh, frame, &[sole(-0.07, 0.0, 0.0), sole(-0.06, 0.09, 0.036), sole(0.12, 0.07, 0.044), sole(0.19, 0.0, 0.0)], 4, who.uv(Part::Shoe));
        }
        let shoulder = v(lean * 0.70, 0.435, side * 0.165);
        let (elbow, hand) = gesture(pick, side, loose);
        let (elbow, hand) = (elbow + Vec3::X * lean * 0.5, hand + Vec3::X * lean * 0.7);
        let (first, way) = ((elbow - shoulder).normalize(), (hand - elbow).normalize());
        let cuff = elbow.lerp(hand, 0.70);
        if !front && !bare {
            bone(mesh, frame, &[(shoulder - first * 0.05, 0.0), (shoulder, 0.060), (elbow, 0.045), (cuff, 0.036), (cuff + way * 0.01, 0.0)], thin, shirt);
            bone(mesh, frame, &[(cuff, 0.0), (hand + way * 0.045, 0.045), (hand + way * 0.125, 0.0)], 3, who.uv(Part::Skin));
            continue;
        }
        bone(mesh, frame, &[(shoulder - first * 0.05, 0.0), (shoulder, 0.060), (elbow, 0.045), (elbow + first * 0.03, 0.0)], thin, shirt);
        if !bare {
            bone(mesh, frame, &[(elbow - way * 0.03, 0.0), (elbow, 0.044), (cuff, 0.036), (cuff + way * 0.01, 0.0)], thin, shirt);
        }
        let from = if bare { elbow } else { elbow.lerp(hand, 0.66) };
        bone(mesh, frame, &[(from, 0.0), (from.lerp(hand, 0.02), if bare { 0.037 } else { 0.030 }), (hand, 0.025), (hand + way * 0.055, 0.040), (hand + way * 0.125, 0.0)], thin, who.uv(Part::Skin));
    }
    let (left, right) = (gesture(pick, -1.0, loose).1, gesture(pick, 1.0, loose).1);
    match pick {
        6 => mesh_box(mesh, frame, (left + right) * 0.5 + v(-0.03 + lean * 0.7, 0.10, 0.0), v(0.008, 0.042, 0.080), who.uv(Part::Dark)),
        7 => mesh_box(mesh, frame, left + v(-0.05 + lean * 0.7, 0.07, 0.0), v(0.034, 0.055, 0.034), who.uv(Part::Accent)),
        8 => {
            let (first, middle) = (mesh.vertices.len(), (left + right) * 0.5 + v(lean * 0.7, 0.05, 0.0));
            mesh_box(mesh, frame, middle, v(0.006, 0.105, 0.40), who.uv(Part::Accent));
            let sheet = Chart { middle: middle + Vec3::X * 0.02, face: -Vec3::X, side: Vec3::Z, up: Vec3::Y, wide: 0.40, low: -0.105, high: 0.105 };
            sheet.draw(mesh, first, frame, Part::Banner, cloth);
        }
        _ => {}
    }
}

fn mesh_box(mesh: &mut Mesh, frame: Frame, middle: Vec3, half: Vec3, uv: Vec2) {
    let long = half.z >= half.y;
    let (axis, across, reach) = if long { (Vec3::Z, Vec3::Y * half.y, half.z) } else { (Vec3::Y, Vec3::Z * half.z, half.y) };
    let ring = |k: f32, size: f32| Ring { centre: middle + axis * k * reach, u: (Vec3::X * half.x + across) * size, v: (across - Vec3::X * half.x) * size };
    loft(mesh, frame, &[ring(-1.0, 0.0), ring(-1.0, 1.0), ring(1.0, 1.0), ring(1.0, 0.0)], 4, uv);
}
