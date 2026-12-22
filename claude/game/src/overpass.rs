use crate::mesh::{material as m, Mesh};
use crate::track::{mix, smoothstep, Located, Sample, Track, KERB_WIDTH, STRIP};
use glam::{Vec2, Vec3};

const HIGHER: f32 = 4.0;
const PASS: f32 = 240.0;
const SHAPED: (f32, f32) = (110.0, 170.0);
pub const BANKED: f32 = 45.0;
const BACK: f32 = 0.4;
const SILL: f32 = 0.11;
const OVERLAP: f32 = 1.5;
const TUCK: f32 = 0.12;
const CORNER: f32 = 3.0;
const BANK: f32 = 1.6;
const LOWER_ROOM: f32 = 10.0;
const OPENING: f32 = 0.3;
const QUIET: f32 = 70.0;
const DECK: f32 = 0.9;
const WALL: f32 = 0.7;
const COPING: f32 = 0.3;

#[derive(Clone, Copy, Debug)]
pub struct Crossing {
    pub lower: usize,
    pub upper: usize,
    pub middle: Vec2,
    pub sine: f32,
    pub cosine: f32,
}

struct Footing {
    past: f32,
    height: f32,
    lip: f32,
}

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

pub fn find(samples: &[Sample], step: f32) -> Vec<Crossing> {
    let n = samples.len();
    let apart = (PASS / step) as usize;
    let mut found: Vec<(f32, Crossing)> = Vec::new();
    for i in 0..n {
        for k in i + apart..n.min(n + i - apart) {
            let gap = flat(samples[i].pos).distance(flat(samples[k].pos));
            if gap > step || (samples[i].pos.y - samples[k].pos.y).abs() < HIGHER {
                continue;
            }
            let (lower, upper) = if samples[i].pos.y < samples[k].pos.y { (i, k) } else { (k, i) };
            let cosine = samples[i].tangent.dot(samples[k].tangent).abs();
            let crossing = Crossing { lower, upper, middle: flat(samples[lower].pos), sine: (1.0 - cosine * cosine).sqrt().max(0.2), cosine };
            match found.iter_mut().find(|(_, other)| other.middle.distance(crossing.middle) < PASS) {
                Some(known) if known.0 > gap => *known = (gap, crossing),
                Some(_) => {}
                None => found.push((gap, crossing)),
            }
        }
    }
    found.into_iter().map(|(_, crossing)| crossing).collect()
}

impl Track {
    fn along(&self, s: f32, middle: usize) -> f32 {
        let from = s - middle as f32 * self.step;
        (from + self.length * 0.5).rem_euclid(self.length) - self.length * 0.5
    }

    fn least_room(&self) -> f32 {
        self.half_width + KERB_WIDTH + 0.25
    }

    fn opening(&self, crossing: &Crossing, over: bool) -> f32 {
        let (upper, lower) = (self.least_room() + BACK, LOWER_ROOM + BACK);
        let (own, other) = if over { (upper, lower) } else { (lower, upper) };
        (other + crossing.cosine * own) / crossing.sine + 4.0
    }

    fn passes(&self) -> impl Iterator<Item = (&Crossing, usize, bool)> {
        self.crossings.iter().flat_map(|crossing| [(crossing, crossing.lower, false), (crossing, crossing.upper, true)])
    }

    pub fn bridge_share(&self, s: f32) -> f32 {
        self.passes()
            .map(|(crossing, middle, over)| {
                let clear = self.opening(crossing, over);
                1.0 - smoothstep(clear, clear + 25.0, self.along(s, middle).abs())
            })
            .fold(0.0, f32::max)
    }

    pub fn on_bridge(&self, s: f32) -> bool {
        self.passes().any(|(crossing, middle, over)| over && self.along(s, middle).abs() < self.opening(crossing, true) + 8.0)
    }

    pub fn quiet_at(&self, s: f32) -> bool {
        self.passes().any(|(_, middle, _)| self.along(s, middle).abs() < QUIET)
    }

    pub fn bridge_room(&self, s: f32) -> f32 {
        self.passes()
            .map(|(crossing, middle, over)| {
                let least = if over { self.least_room() } else { LOWER_ROOM };
                least + (self.along(s, middle).abs() - self.opening(crossing, over)).max(0.0) * OPENING
            })
            .fold(f32::MAX, f32::min)
    }

    pub fn cross_over(&self, a: usize, b: usize) -> bool {
        let near = |k: usize, middle: usize| self.along(k as f32 * self.step, middle).abs() < PASS;
        self.crossings.iter().any(|c| near(a, c.lower) && near(b, c.upper) || near(b, c.lower) && near(a, c.upper))
    }

    fn footing(&self, middle: usize, p: Vec2) -> Footing {
        let Located { index, blend, d, .. } = self.seek(p.x, p.y, middle, (PASS / self.step) as usize);
        let sample = self.interpolated(index, blend);
        let sign = if d >= 0.0 { 1.0 } else { -1.0 };
        let away = flat(sample.pos).distance(p);
        let edge = sample.barrier[(d >= 0.0) as usize] + BACK;
        Footing { past: away - edge, height: self.profile(&sample, sign * away).0, lip: self.profile(&sample, sign * edge).0 }
    }

    fn crossing_ground(&self, crossing: &Crossing, p: Vec2) -> f32 {
        let (low, high) = (self.footing(crossing.lower, p), self.footing(crossing.upper, p));
        if low.past <= SILL {
            return low.height;
        }
        if high.past <= SILL {
            return high.height - TUCK;
        }
        let shared = mix(low.height, high.height, smoothstep(0.0, 1.0, low.past / (low.past + high.past)));
        shared.max(high.lip - high.past / BANK)
    }

    pub fn shaped_ground(&self, x: f32, z: f32, natural: f32) -> f32 {
        let p = Vec2::new(x, z);
        self.crossings.iter().fold(natural, |height, crossing| {
            let away = crossing.middle.distance(p);
            if away >= SHAPED.1 {
                return height;
            }
            mix(self.crossing_ground(crossing, p), height, smoothstep(SHAPED.0, SHAPED.1, away))
        })
    }

    pub fn verge(&self, sample: &Sample, d: f32) -> f32 {
        let (height, _) = self.profile(sample, d);
        if self.crossings.is_empty() || d.abs() <= sample.barrier[(d > 0.0) as usize] + BACK + SILL {
            return height;
        }
        let p = sample.pos + sample.right * d;
        self.shaped_ground(p.x, p.z, height)
    }

    pub fn crossing_distance(&self, x: f32, z: f32) -> Option<f32> {
        self.crossings.iter().map(|crossing| crossing.middle.distance(Vec2::new(x, z))).min_by(f32::total_cmp)
    }

    pub fn near_crossing(&self, x: f32, z: f32, reach: f32) -> bool {
        self.crossings.iter().any(|crossing| crossing.middle.distance(Vec2::new(x, z)) < reach)
    }

    pub fn lap_over(&self, sample: &Sample) -> f32 {
        let near = |reach| self.near_crossing(sample.pos.x, sample.pos.z, reach);
        if near(SHAPED.0) && !near(BANKED) { OVERLAP } else { 0.0 }
    }

    pub fn creased(&self, x: f32, z: f32) -> bool {
        const AROUND: f32 = 1.2;
        let ground = |x: f32, z: f32| self.shaped_ground(x, z, 0.0);
        let here = ground(x, z);
        [(AROUND, 0.0), (0.0, AROUND), (AROUND, AROUND), (AROUND, -AROUND)]
            .into_iter()
            .any(|(a, b)| ((ground(x + a, z + b) + ground(x - a, z - b)) * 0.5 - here).abs() > 0.2)
    }

    pub fn roads_block(&self, x: f32, z: f32, room: f32) -> bool {
        let p = Vec2::new(x, z);
        self.crossings.iter().filter(|crossing| crossing.middle.distance(p) < SHAPED.1).any(|crossing| {
            [crossing.lower, crossing.upper].into_iter().any(|middle| self.footing(middle, p).past + BACK < room)
        })
    }

    pub fn divide(&self, i: usize, sign: f32) -> f32 {
        let s = i as f32 * self.step;
        let sample = &self.samples[i];
        let own = sample.barrier[(sign > 0.0) as usize] + BACK;
        self.crossings.iter().fold(f32::MAX, |reach, crossing| {
            let other = if self.along(s, crossing.lower).abs() < SHAPED.1 {
                crossing.upper
            } else if self.along(s, crossing.upper).abs() < SHAPED.1 {
                crossing.lower
            } else {
                return reach;
            };
            let past = |d: f32| self.footing(other, flat(sample.pos + sample.right * sign * d)).past;
            if other == crossing.upper && (-CORNER..SILL).contains(&past(own)) {
                return reach.min(own + 1.2);
            }
            let steps = |from: f32, to: f32| (0..=((to - from) / 0.25).max(0.0) as usize).map(move |k| from + k as f32 * 0.25);
            let Some(met) = steps(own, STRIP).find(|d| past(*d) < d - own + 0.01) else { return reach };
            reach.min(steps(met, met + OVERLAP).take_while(|d| past(*d) > SILL + 0.04).last().unwrap_or(own))
        })
    }

    pub fn trim_flaps(&self, side: usize, reach: &mut [f32]) {
        let n = reach.len();
        let sign = if side == 0 { -1.0 } else { 1.0 };
        for crossing in &self.crossings {
            let rows = (self.opening(crossing, true) / self.step) as usize + 10;
            let own = |i: usize| self.samples[i].barrier[side] + BACK;
            let outer = |i: usize, d: f32| flat(self.samples[i].pos + self.samples[i].right * sign * d);
            for i in (0..2 * rows).map(|k| (crossing.upper + n + k - rows) % n) {
                let j = (i + 1) % n;
                let hangs = |reach: &[f32]| {
                    (1..20).map(|k| outer(i, reach[i]).lerp(outer(j, reach[j]), k as f32 / 20.0)).any(|p| {
                        self.footing(crossing.lower, p).past < SILL && self.footing(crossing.upper, p).past > SILL
                    })
                };
                while hangs(reach) {
                    let far = if reach[i] - own(i) > reach[j] - own(j) { i } else { j };
                    if reach[far] <= own(far) {
                        break;
                    }
                    reach[far] = (reach[far] - 0.2).max(own(far));
                }
            }
        }
    }

    pub fn bank_normal(&self, sample: &Sample, d: f32) -> Vec3 {
        const GAP: f32 = 0.3;
        if d.abs() <= sample.barrier[(d > 0.0) as usize] + BACK + SILL {
            return Vec3::Y;
        }
        let p = sample.pos + sample.right * d;
        let here = self.verge(sample, d);
        let ground = |x: f32, z: f32| self.shaped_ground(p.x + x, p.z + z, here);
        let gentler = |ahead: f32, behind: f32| {
            let (up, down) = ((ahead - here) / GAP, (here - behind) / GAP);
            if up.abs() < down.abs() { up } else { down }
        };
        let east = gentler(ground(GAP, 0.0), ground(-GAP, 0.0));
        let south = gentler(ground(0.0, GAP), ground(0.0, -GAP));
        Vec3::new(-east, 1.0, -south).normalize()
    }

    pub fn wall_stations(&self, i: usize, side: usize, first: f32, count: usize) -> Option<Vec<f32>> {
        let sample = &self.samples[i];
        if !self.near_crossing(sample.pos.x, sample.pos.z, SHAPED.0) {
            return None;
        }
        let edge = sample.barrier[side] + BACK;
        let reach = sample.reach[side].max(edge + 0.1);
        let after = count - 3;
        let inner = (1..=3).map(|k| mix(first, edge, k as f32 / 3.0));
        let outer = (0..after).map(|k| mix(edge + (reach - edge).min(SILL + 0.02), reach, k as f32 / (after - 1) as f32));
        Some(inner.chain(outer).collect())
    }

    fn soffit(&self, crossing: &Crossing, p: Vec2) -> f32 {
        let found = self.seek(p.x, p.y, crossing.upper, (PASS / self.step) as usize);
        self.interpolated(found.index, found.blend).pos.y - DECK
    }
}

fn band(mesh: &mut Mesh, a: [Vec3; 2], b: [Vec3; 2], u: [f32; 2]) {
    let tall = a[0].distance(a[1]).max(b[0].distance(b[1]));
    mesh.quad([a[0], b[0], b[1], a[1]], [Vec2::new(u[0], 1.0), Vec2::new(u[1], 1.0), Vec2::new(u[1], 1.0 + tall), Vec2::new(u[0], 1.0 + tall)], m::CONCRETE);
}

fn deck(track: &Track, crossing: &Crossing, mesh: &mut Mesh) {
    let half = track.opening(crossing, true);
    let rows = (2.0 * half / 2.0).ceil() as usize;
    let middle = crossing.upper as f32 * track.step;
    let ring = |k: usize| {
        let s = middle - half + 2.0 * half * k as f32 / rows as f32;
        let sample = track.at(s);
        let under = sample.pos.y - DECK;
        let edge = |side: usize| {
            let sign = if side == 0 { -1.0 } else { 1.0 };
            let d = sample.barrier[side] + BACK;
            let top = track.profile(&sample, sign * d).0 + 0.06;
            let place = |d: f32, y: f32| (sample.pos + sample.right * sign * d).with_y(y);
            [place(d + 0.13, under), place(d + 0.13, top), place(d - 0.03, top)]
        };
        (s, edge(0), edge(1))
    };
    let rings: Vec<_> = (0..=rows).map(ring).collect();
    for pair in rings.windows(2) {
        let ((s0, left0, right0), (s1, left1, right1)) = (pair[0], pair[1]);
        band(mesh, [right0[0], right0[1]], [right1[0], right1[1]], [s0, s1]);
        band(mesh, [right0[1], right0[2]], [right1[1], right1[2]], [s0, s1]);
        band(mesh, [left1[0], left1[1]], [left0[0], left0[1]], [s1, s0]);
        band(mesh, [left1[1], left1[2]], [left0[1], left0[2]], [s1, s0]);
        band(mesh, [left0[0], right0[0]], [left1[0], right1[0]], [s0, s1]);
    }
}

fn walls(track: &Track, crossing: &Crossing, mesh: &mut Mesh) {
    let middle = crossing.lower as f32 * track.step;
    let half = track.opening(crossing, false) + 40.0;
    let count = (2.0 * half) as usize;
    for side in 0..2 {
        let sign = if side == 0 { -1.0 } else { 1.0 };
        let post = |k: usize| {
            let s = middle - half + k as f32;
            let sample = track.at(s);
            let near = sample.barrier[side] + BACK + 0.02;
            let base = track.profile(&sample, sign * near).0;
            let foot = |d: f32| sample.pos + sample.right * sign * d;
            let bank = track.crossing_ground(crossing, flat(foot(near + WALL))).max(base) + COPING;
            let place = |d: f32| {
                let p = flat(foot(d));
                let over = track.footing(crossing.upper, p);
                let top = if over.past < -1.0 {
                    track.soffit(crossing, p) + 0.05
                } else if over.past <= SILL {
                    over.lip - 0.08
                } else {
                    bank
                };
                [foot(d).with_y(base - 0.6), foot(d).with_y(top)]
            };
            let (front, back) = (place(near), place(near + WALL));
            (s, front, back, front[1].y.max(back[1].y) - base > COPING + 0.35)
        };
        let posts: Vec<_> = (0..=count).map(post).collect();
        for (k, pair) in posts.windows(2).enumerate() {
            let ((s0, front0, back0, tall0), (s1, front1, back1, tall1)) = (pair[0], pair[1]);
            if !(tall0 && tall1) {
                continue;
            }
            let mut face = |a: [Vec3; 2], b: [Vec3; 2], u: [f32; 2]| if side == 1 { band(mesh, b, a, [u[1], u[0]]) } else { band(mesh, a, b, u) };
            face(front0, front1, [s0, s1]);
            face([front0[1], back0[1]], [front1[1], back1[1]], [s0, s1]);
            face(back1, back0, [s1, s0]);
            if k == 0 || !posts[k - 1].3 {
                face(back0, front0, [0.0, WALL]);
            }
            if k + 2 == posts.len() || !posts[k + 2].3 {
                face(front1, back1, [0.0, WALL]);
            }
        }
    }
}

pub fn build(track: &Track) -> Vec<Mesh> {
    track
        .crossings
        .iter()
        .map(|crossing| {
            let mut mesh = Mesh::default();
            deck(track, crossing, &mut mesh);
            walls(track, crossing, &mut mesh);
            mesh
        })
        .collect()
}
