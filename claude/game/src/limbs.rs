use crate::people::{clips_for, table, Cast, Person, FRAMES, SLOTS};
use crate::track::{mix, smoothstep};
use glam::{DMat3, DVec3, Mat3, Mat4, Quat, Vec3};

const BONES: usize = 28;
const PARENT: [usize; BONES] = [0, 0, 1, 2, 3, 4, 4, 6, 7, 8, 9, 9, 11, 4, 13, 14, 15, 16, 16, 18, 0, 20, 21, 22, 0, 24, 25, 26];
const LEGS: [[usize; 3]; 2] = [[20, 21, 22], [24, 25, 26]];
const ARMS: [[usize; 3]; 2] = [[7, 8, 9], [14, 15, 16]];
const ABOVE: std::ops::Range<usize> = 1..20;
const HEAD: usize = 5;
const HAT: usize = 28;
const GRIPS: [usize; 2] = [29, 30];
const UNHAT: usize = 31;
const AHEAD: Vec3 = Vec3::NEG_X;
const PULLED: f64 = 1e-5;
const WIDEST_LOOK: f32 = 1.1;
const STRETCHES: usize = 6;
const FARTHEST: Vec3 = Vec3::new(0.38, 0.30, 0.22);

pub const SPAN: f32 = 0.11;

pub type Palette = [[f32; 4]; SLOTS * 3];

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Foot {
    pub at: Vec3,
    pub pitch: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hold {
    pub at: Vec3,
    pub along: Vec3,
    pub palm: Vec3,
    pub share: f32,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Motion {
    pub clock: f32,
    pub stoop: f32,
    pub lean: f32,
    pub turn: f32,
    pub sink: f32,
    pub swing: f32,
    pub feet: [Foot; 2],
    pub hands: [Option<Hold>; 2],
    pub look: Option<Vec3>,
}

#[derive(Clone, Copy)]
struct Bent {
    turns: [Quat; BONES],
    hips: Vec3,
}

#[derive(Clone)]
pub struct Rig {
    joints: [Vec3; BONES],
    hat: Mat4,
    grips: [Mat4; 2],
    unhat: Mat4,
    upright: Vec<Bent>,
    crouched: Vec<Bent>,
}

pub struct Posed {
    pub palette: Palette,
    pub hands: [Vec3; 2],
    pub feet: [Vec3; 2],
}

pub fn half(bits: u16) -> f32 {
    let (sign, power, rest) = (if bits >> 15 == 1 { -1.0 } else { 1.0 }, (bits >> 10 & 31) as i32, (bits & 1023) as f32);
    sign * if power == 0 { rest * 2f32.powi(-24) } else { (1.0 + rest / 1024.0) * 2f32.powi(power - 15) }
}

pub fn halved(value: f32) -> u16 {
    let bits = value.to_bits();
    let (sign, power) = ((bits >> 16 & 0x8000) as u16, (bits >> 23 & 255) as i32 - 112);
    if power <= 0 {
        return sign;
    }
    let whole = (power.min(30) as u32) << 23 | bits & 0x7f_ffff;
    sign | ((whole + 0x1000) >> 13) as u16
}

fn matrix(cells: &[u16]) -> Mat4 {
    let c = |k: usize| half(cells[k]);
    Mat4::from_cols_array_2d(&[[c(0), c(4), c(8), 0.0], [c(1), c(5), c(9), 0.0], [c(2), c(6), c(10), 0.0], [c(3), c(7), c(11), 1.0]])
}

fn turned(from: Vec3, to: Vec3) -> Quat {
    match (from.try_normalize(), to.try_normalize()) {
        (Some(from), Some(to)) => Quat::from_rotation_arc(from, to),
        _ => Quat::IDENTITY,
    }
}

fn twist(turn: Quat, axis: Vec3) -> Quat {
    let along = axis * turn.xyz().dot(axis);
    let whole = Quat::from_xyzw(along.x, along.y, along.z, turn.w);
    if whole.length_squared() < 1e-9 { Quat::IDENTITY } else { whole.normalize() }
}

fn folded(root: Vec3, goal: Vec3, upper: f32, lower: f32, hint: Vec3) -> (Vec3, Vec3) {
    let way = (goal - root).try_normalize().unwrap_or(Vec3::NEG_Y);
    let far = (goal - root).length().clamp((upper - lower).abs() + 0.01, (upper + lower) * 0.9995);
    let along = (upper * upper - lower * lower + far * far) / (2.0 * far);
    let out = (hint - way * hint.dot(way)).try_normalize().unwrap_or(Vec3::ZERO);
    (root + way * along + out * (upper * upper - along * along).max(0.0).sqrt(), root + way * far)
}

impl Bent {
    fn towards(&self, other: &Bent, share: f32) -> Bent {
        Bent { turns: std::array::from_fn(|k| self.turns[k].lerp(other.turns[k], share)), hips: self.hips.lerp(other.hips, share) }
    }
}

fn sampled(frames: &[Bent], at: f32) -> Bent {
    let at = at.rem_euclid(1.0) * FRAMES as f32;
    frames[at as usize % FRAMES].towards(&frames[(at as usize + 1) % FRAMES], at.fract())
}

impl Rig {
    pub fn all(cast: &Cast, kind: &str) -> Vec<Option<Rig>> {
        table().figures.iter().zip(&cast.figures).enumerate().map(|(k, (dress, figure))| (dress.kind == kind).then(|| Rig::new(k, &figure.moves))).collect()
    }

    fn new(figure: usize, moves: &[u16]) -> Rig {
        let frames: Vec<[Mat4; SLOTS]> = moves.chunks_exact(SLOTS * 12).map(|cells| std::array::from_fn(|slot| matrix(&cells[slot * 12..]))).collect();
        let mut joints = [Vec3::ZERO; BONES];
        for k in 1..BONES {
            let (mut square, mut side) = (DMat3::ZERO, DVec3::ZERO);
            for frame in &frames {
                let apart = frame[k] - frame[PARENT[k]];
                let turn = Mat3::from_mat4(apart).as_dmat3();
                square += turn.transpose() * turn;
                side -= turn.transpose() * apart.w_axis.truncate().as_dvec3();
            }
            let prior = joints[PARENT[k]].as_dvec3();
            let pull = PULLED * frames.len() as f64;
            joints[k] = ((square + DMat3::from_diagonal(DVec3::splat(pull))).inverse() * (side + prior * pull)).as_vec3();
        }
        joints[0] = (joints[LEGS[0][0]] + joints[LEGS[1][0]]) * 0.5;
        let clip = |name: &str| {
            let at = clips_for(&table().figures[figure]).position(|clip| clip.name == name).expect("the crew knows how to stand and crouch");
            let bent = |frame: &[Mat4; SLOTS]| {
                let first = Quat::from_mat4(&frame[0]).normalize();
                Bent {
                    turns: std::array::from_fn(|k| {
                        let turn = Quat::from_mat4(&frame[k]).normalize();
                        if turn.dot(first) < 0.0 { -turn } else { turn }
                    }),
                    hips: frame[0].transform_point3(joints[0]),
                }
            };
            frames[at * FRAMES..(at + 1) * FRAMES].iter().map(bent).collect::<Vec<_>>()
        };
        let still = &frames[0];
        let fixed = |bone: usize, slot: usize| still[bone].inverse() * still[slot];
        Rig { joints, hat: fixed(HEAD, HAT), grips: [fixed(ARMS[0][2], GRIPS[0]), fixed(ARMS[1][2], GRIPS[1])], unhat: still[UNHAT], upright: clip("stand"), crouched: clip("crouch_work") }
    }

    fn strung(&self, turns: &[Quat; BONES], hips: Vec3) -> [Vec3; BONES] {
        let mut spots = [hips; BONES];
        for k in 1..BONES {
            spots[k] = spots[PARENT[k]] + turns[PARENT[k]] * (self.joints[k] - self.joints[PARENT[k]]);
        }
        spots
    }

    fn long(&self, a: usize, b: usize) -> f32 {
        self.joints[a].distance(self.joints[b])
    }

    fn wrist(&self, within: &Mat4, side: usize, hold: &Hold) -> (Quat, Vec3) {
        let (along, palm) = (within.transform_vector3(hold.along).normalize(), within.transform_vector3(hold.palm));
        let palm = (palm - along * palm.dot(along)).normalize();
        let held = Quat::from_mat3(&(Mat3::from_cols(along, palm.cross(along), palm) * Mat3::from_mat4(self.grips[side]).transpose())).normalize();
        (held, within.transform_point3(hold.at) - held * (self.grips[side].w_axis.truncate() - self.joints[ARMS[side][2]]))
    }

    fn stretch(&self, within: &Mat4, reached: &[Vec3; BONES], hips: Vec3, motion: &Motion) -> Vec3 {
        let mut shift = Vec3::ZERO;
        for _ in 0..STRETCHES {
            let mut asked = Vec3::ZERO;
            for (side, &[shoulder, elbow, wrist]) in ARMS.iter().enumerate() {
                let Some(hold) = motion.hands[side].filter(|hold| hold.share > 0.0) else { continue };
                let way = self.wrist(within, side, &hold).1 - (hips + shift + reached[shoulder]);
                let whole = (self.long(shoulder, elbow) + self.long(elbow, wrist)) * 0.98;
                asked += way.normalize_or_zero() * (way.length() - whole).max(0.0) * smoothstep(0.0, 1.0, hold.share);
            }
            shift = (shift + asked * 0.7).clamp(-FARTHEST, FARTHEST);
        }
        shift
    }

    pub fn pose(&self, person: &Person, motion: &Motion) -> Posed {
        let place = person.stance();
        let within = place.inverse();
        let crouched = sampled(&self.crouched, motion.clock * 0.125);
        let low = self.strung(&crouched.turns, crouched.hips);
        let bent = sampled(&self.upright, motion.clock * 0.125).towards(&crouched, motion.stoop);
        let (mut turns, mut hips) = (bent.turns, bent.hips);
        for k in ABOVE {
            let share = match k {
                1 => 0.35,
                2 => 0.7,
                HEAD => 0.3,
                _ => 1.0,
            };
            turns[k] = Quat::from_rotation_y(motion.turn * share) * Quat::from_rotation_z(motion.lean * share) * turns[k];
        }
        hips += Vec3::new(motion.lean.sin() * 0.14, -motion.sink, 0.0);
        let reached = self.strung(&turns, Vec3::ZERO);
        hips += self.stretch(&within, &reached, hips, motion);
        let goals: [Vec3; 2] = std::array::from_fn(|side| {
            let ankle = LEGS[side][2];
            let usual = Vec3::new(0.0, self.joints[ankle].y, if side == 0 { SPAN } else { -SPAN });
            within.transform_point3(motion.feet[side].at) + usual.with_z(0.0) + (low[ankle] - usual) * motion.stoop
        });
        let mut spots = self.strung(&turns, hips);
        let drop = LEGS.iter().zip(&goals).map(|(&[hip, knee, ankle], goal)| {
            let whole = (self.long(hip, knee) + self.long(knee, ankle)) * 0.995;
            let across = (spots[hip] - *goal).with_y(0.0).length().min(whole * 0.9);
            goal.y + (whole * whole - across * across).sqrt() - spots[hip].y
        });
        hips.y += drop.fold(0.0, f32::min);
        spots = self.strung(&turns, hips);
        for (side, (&[hip, knee, ankle], goal)) in LEGS.iter().zip(&goals).enumerate() {
            let hint = (spots[knee] - spots[hip].lerp(spots[ankle], 0.5)) + AHEAD * mix(0.12, 0.02, motion.stoop);
            let (bend, end) = folded(spots[hip], *goal, self.long(hip, knee), self.long(knee, ankle), hint);
            turns[hip] = turned(spots[knee] - spots[hip], bend - spots[hip]) * turns[hip];
            turns[knee] = turned(spots[ankle] - spots[knee], end - bend) * turns[knee];
            let pitch = Quat::from_rotation_z(motion.feet[side].pitch);
            (turns[ankle], turns[ankle + 1]) = (pitch * turns[ankle], pitch * turns[ankle + 1]);
        }
        for (side, &[shoulder, elbow, wrist]) in ARMS.iter().enumerate() {
            let outward = if side == 0 { 1.0 } else { -1.0 };
            let swing = Quat::from_rotation_z(motion.swing * outward);
            (shoulder..shoulder + 6).for_each(|k| turns[k] = swing * turns[k]);
            turns[elbow] = Quat::from_rotation_z(-motion.swing.abs() * 0.6) * turns[elbow];
            let Some(hold) = motion.hands[side].filter(|hold| hold.share > 0.0) else { continue };
            let spots = self.strung(&turns, hips);
            let (held, goal) = self.wrist(&within, side, &hold);
            let free = turns[wrist];
            let (held, goal) = (free.slerp(held, hold.share), spots[wrist].lerp(goal, hold.share));
            let hint = Vec3::new(0.25, -1.0, 0.55 * outward);
            let (bend, end) = folded(spots[shoulder], goal, self.long(shoulder, elbow), self.long(elbow, wrist), hint);
            turns[shoulder] = turned(spots[elbow] - spots[shoulder], bend - spots[shoulder]) * turns[shoulder];
            let fore = turned(spots[wrist] - spots[elbow], end - bend) * turns[elbow];
            let follow = held * (fore * turns[elbow].inverse() * free).inverse();
            turns[elbow] = Quat::IDENTITY.slerp(twist(follow, (end - bend).normalize()), 0.5) * fore;
            for finger in wrist + 1..wrist + 4 {
                turns[finger] = held * (free.inverse() * turns[finger]);
            }
            turns[wrist] = held;
        }
        let mut spots = self.strung(&turns, hips);
        if let Some(target) = motion.look {
            let from = turns[HEAD] * AHEAD;
            let turn = turned(from, within.transform_point3(target) - spots[HEAD]);
            let (axis, angle) = turn.to_axis_angle();
            turns[HEAD] = Quat::from_axis_angle(axis, angle.min(WIDEST_LOOK) * 0.8) * turns[HEAD];
            spots = self.strung(&turns, hips);
        }
        let moved = |k: usize| Mat4::from_rotation_translation(turns[k], spots[k] - turns[k] * self.joints[k]);
        let mut palette = [[0.0; 4]; SLOTS * 3];
        let mut put = |slot: usize, matrix: Mat4| (0..3).for_each(|row| palette[slot * 3 + row] = matrix.row(row).into());
        (0..BONES).for_each(|k| put(k, moved(k)));
        put(HAT, moved(HEAD) * self.hat);
        let grips: [Mat4; 2] = std::array::from_fn(|side| moved(ARMS[side][2]) * self.grips[side]);
        grips.iter().zip(GRIPS).for_each(|(grip, slot)| put(slot, *grip));
        put(UNHAT, self.unhat);
        let world = |spot: Vec3| place.transform_point3(spot);
        Posed { palette, hands: grips.map(|grip| world(grip.w_axis.truncate())), feet: LEGS.map(|leg| world(spots[leg[2]])) }
    }
}
