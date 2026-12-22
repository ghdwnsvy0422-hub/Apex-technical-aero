use crate::mesh::{material as m, Frame, Mesh, Vertex};
use glam::{Vec2, Vec3};
use std::f32::consts::TAU;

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
        if self.fine { full + full / 3 } else { full * 5 / 8 }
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
            3 | 4 => Pose { hands: [v(-0.23, 1.20, 0.13), v(-0.21, 1.16, -0.12)], elbows: v(0.0, -1.0, 0.0), ..base },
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
            let slope = if slope.dot(away) < 0.0 { -slope } else { slope };
            let normal = if away.length() < 0.006 { end } else { slope }.normalize_or(Vec3::Y);
            mesh.vertices.push(Vertex { pos: frame.at(p).into(), normal: frame.turn(normal).into(), uv: uv.into(), material: m::PERSON });
        }
    }
    let flat = |ring: &Ring| ring.u.length() + ring.v.length() < 0.004;
    let at = |mesh: &Mesh, i: u32| (Vec3::from(mesh.vertices[i as usize].pos), Vec3::from(mesh.vertices[i as usize].normal));
    for i in 0..rings.len() as u32 - 1 {
        for k in 0..sides {
            let a = base + i * (sides + 1) + k;
            let up = a + sides + 1;
            for (t, empty) in [([a, a + 1, up], flat(&rings[i as usize])), ([a + 1, up + 1, up], flat(&rings[i as usize + 1]))] {
                if !empty {
                    let [p, q, r] = t.map(|i| at(mesh, i));
                    let lit = (q.0 - p.0).cross(r.0 - p.0).dot(p.1 + q.1 + r.1) >= 0.0;
                    mesh.indices.extend(if lit { t } else { [t[0], t[2], t[1]] });
                }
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
        ring(a - way * girth[0] * 0.7, 0.0),
        ring(a - way * girth[0] * 0.25, girth[0] * 0.85),
        ring(a.lerp(b, 0.30), girth[1]),
        ring(b, girth[2]),
        ring(b + way * girth[2] * 0.6, 0.0),
    ];
    loft(mesh, frame, if sides > 4 { &rings } else { &rings[1..] }, sides, uv);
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
        slab(0.40, 0.112, 0.180, 0.010),
        slab(0.475, 0.085, 0.172, 0.0),
        slab(0.525, 0.055, 0.075, -0.004),
        slab(0.54, 0.0, 0.0, 0.0),
    ];
    loft(mesh, frame, &torso, who.sides(10).max(4), who.uv(Part::Shirt));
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
        loft(mesh, frame, &[sole(-0.075, 0.06, 0.0), sole(-0.07, 0.10, 0.034), sole(0.02, 0.11, 0.042), sole(0.12, 0.068, 0.047), sole(0.19, 0.045, 0.034), sole(0.20, 0.03, 0.0)], who.sides(7).max(4), who.uv(Part::Shoe));

        let shoulder = along(0.445) + Vec3::Z * side * 0.185;
        let [elbow, wrist] = reach(shoulder, pose.hands[i], UPPER, LOWER, pose.elbows + Vec3::Z * side * 0.45);
        let bare = !crew && who.shade > 0.35;
        limb(mesh, frame, shoulder, elbow, [0.060, 0.051, 0.042], who.sides(7).max(4), who.uv(Part::Shirt));
        limb(mesh, frame, elbow, wrist, [0.042, 0.040, 0.029], who.sides(7).max(4), who.uv(if bare { Part::Skin } else { Part::Shirt }));
        let way = (wrist - elbow).normalize_or(-Vec3::Y);
        let flat = way.cross(Vec3::Z).normalize_or(Vec3::X);
        let palm = way.cross(flat);
        let hand = |k: f32, a: f32, b: f32| Ring { centre: wrist + way * k, u: flat * a, v: palm * b };
        loft(mesh, frame, &[hand(-0.01, 0.0, 0.0), hand(0.0, 0.026, 0.024), hand(0.05, 0.042, 0.021), hand(0.12, 0.032, 0.016), hand(0.17, 0.0, 0.0)], who.sides(6).max(4), who.uv(if who.head == Head::Helmet || (crew && who.tone > 0.4) { Part::Glove } else { Part::Skin }));
    }
    head(mesh, frame, who, pose, along(0.50), spine);
}

fn head(mesh: &mut Mesh, frame: Frame, who: &Who, pose: &Pose, neck: Vec3, spine: Vec3) {
    let up = (spine + Vec3::Y * 1.4).normalize();
    let (sin, cos) = pose.look.x.sin_cos();
    let (nod, level) = pose.look.y.sin_cos();
    let face = Vec3::new(-cos * level, -nod, sin * level);
    let side = face.cross(Vec3::Y).normalize_or(Vec3::Z);
    let crown = side.cross(face).normalize_or(Vec3::Y);
    limb(mesh, frame, neck - up * 0.01, neck + up * 0.10, [0.056, 0.052, 0.050], who.sides(8).max(4), who.uv(Part::Skin));
    let middle = neck + up * 0.10 + crown * 0.10 + face * 0.018;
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
    loft(mesh, frame, &skull, who.sides(10).max(4), who.uv(Part::Skin));
    if who.fine {
        let nose = [slice(-0.045, 0.094, 0.0, 0.0), slice(-0.035, 0.092, 0.024, 0.014), slice(0.0, 0.088, 0.010, 0.008), slice(0.01, 0.086, 0.0, 0.0)];
        loft(mesh, frame, &nose, who.sides(5).max(4), who.uv(Part::Skin));
    }
    if who.shade > 0.55 || who.crew.is_some() && who.tone > 0.5 {
        let glasses = [slice(0.0, 0.012, 0.0, 0.0), slice(0.0, 0.012, 0.092, 0.072), slice(0.028, 0.012, 0.093, 0.073), slice(0.029, 0.012, 0.0, 0.0)];
        loft(mesh, frame, &glasses, who.sides(10).max(4), who.uv(Part::Dark));
    }
    if who.head == Head::Cap {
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
                let (s, c) = (std::f32::consts::PI * k as f32 / steps as f32).sin_cos();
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
    let mut blob = |centre: Vec3, radius: Vec3, columns: u32, part: Part| mesh.blob(frame, centre, radius, 2, columns, who.uv(part), m::PERSON);
    let lift = if seated { -0.84 } else {
        blob(b(0.0, 0.46, 0.0), b(0.11, 0.48, 0.19), 4, Part::Legs);
        0.0
    };
    blob(b(-0.01, 1.18 + lift, 0.0), b(0.14, 0.36, 0.25), 4, Part::Shirt);
    blob(b(-0.02, 1.645 + lift, 0.0), b(0.11, 0.14, 0.10), 3, if who.head == Head::Cap { Part::Accent } else { Part::Hair });
}

pub fn fan(mesh: &mut Mesh, frame: Frame, who: &Who, pose: f32) {
    let v = Vec3::new;
    let lean = (pose - 0.4) * 0.16;
    let ring = |x: f32, y: f32, deep: f32, wide: f32| Ring { centre: v(x + lean * y * 1.6, y, 0.0), u: Vec3::X * deep, v: Vec3::Z * wide };
    loft(mesh, frame, &[ring(0.0, 0.0, 0.125, 0.175), ring(0.0, 0.32, 0.115, 0.165), ring(0.0, 0.49, 0.085, 0.205), ring(0.0, 0.57, 0.0, 0.0)], 6, who.uv(Part::Shirt));
    loft(mesh, frame, &[ring(-0.02, 0.56, 0.05, 0.045), ring(-0.03, 0.655, 0.100, 0.074), ring(-0.02, 0.74, 0.094, 0.074), ring(-0.02, 0.79, 0.0, 0.0)], 6, who.uv(Part::Skin));
    let top = if who.head == Head::Cap { Part::Accent } else { Part::Hair };
    loft(mesh, frame, &[ring(0.022, 0.67, 0.082, 0.084), ring(0.0, 0.755, 0.100, 0.080), ring(-0.01, 0.815, 0.0, 0.0)], 6, who.uv(top));
    let across = |x: f32, y: f32, tall: f32, wide: f32| Ring { centre: v(x, y, 0.0), u: Vec3::Y * tall, v: Vec3::Z * wide };
    loft(mesh, frame, &[across(0.05, 0.08, 0.09, 0.17), across(-0.44, 0.08, 0.075, 0.19), across(-0.50, 0.04, 0.0, 0.0)], 6, who.uv(Part::Legs));
    let cheers = pose > 0.84;
    for side in [-1.0, 1.0] {
        let shoulder = v(lean * 0.75, 0.46, side * 0.19);
        let (elbow, hand) = if cheers { (v(-0.12, 0.62, side * 0.32), v(-0.16, 0.94, side * 0.26)) } else { (v(0.02 + lean * 0.4, 0.22, side * 0.265), v(-0.24, 0.20, side * (0.07 + pose * 0.09))) };
        let turn = |p: Vec3, way: Vec3, r: f32| {
            let u = way.normalize().any_orthonormal_vector();
            Ring { centre: p, u: u * r, v: way.normalize().cross(u) * r }
        };
        loft(mesh, frame, &[turn(shoulder, elbow - shoulder, 0.052), turn(elbow, hand - shoulder, 0.042), turn(elbow.lerp(hand, 0.4), hand - elbow, 0.0)], 3, who.uv(Part::Shirt));
        loft(mesh, frame, &[turn(elbow, hand - elbow, 0.036), turn(hand, hand - elbow, 0.036), turn(hand + (hand - elbow) * 0.2, hand - elbow, 0.0)], 3, who.uv(Part::Skin));
    }
}
