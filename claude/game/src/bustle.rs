use crate::mesh::{material as m, Frame, Mesh};
use crate::props::{person, toned, turned};
use crate::street::{flat, up, Builder};
use crate::track::{value_noise, Sample};
use crate::world::Random;
use glam::{Vec2, Vec3};

const TREAD: f32 = 0.80;
const RISE: f32 = 0.42;
const LOWEST: f32 = 1.15;
const CROWDED: f32 = 3400.0;
const FIRST_FLAG: f32 = 16.0;
const SEAT_GAP: f32 = 0.52;

fn fan(mesh: &mut Mesh, frame: Frame, tone: f32, shade: f32) {
    let uv = Vec2::new(tone, shade);
    mesh.blob(frame, Vec3::new(0.0, 0.32, 0.0), Vec3::new(0.14, 0.36, 0.22), 3, 5, uv, m::PERSON);
    mesh.blob(frame, Vec3::new(-0.02, 0.76, 0.0), Vec3::new(0.10, 0.13, 0.09), 3, 6, uv + Vec2::X * 2.0, m::PERSON);
    let knee = |x: f32, y: f32, z: f32| frame.at(Vec3::new(x, y, z));
    let lap = [knee(-0.44, 0.12, 0.16), knee(0.0, 0.14, 0.16), knee(0.0, 0.14, -0.16), knee(-0.44, 0.12, -0.16)];
    mesh.quad(lap, [uv + Vec2::X * 4.0; 4], m::PERSON);
    mesh.quad([knee(-0.44, -0.34, 0.16), knee(-0.44, 0.12, 0.16), knee(-0.44, 0.12, -0.16), knee(-0.44, -0.34, -0.16)], [uv + Vec2::X * 4.0; 4], m::PERSON);
}

impl Builder<'_> {
    pub(crate) fn bustle(&mut self) {
        self.terraces_of_fans();
        self.cafes();
        self.roadside();
        self.crowds();
        self.parked();
    }

    fn vacant(&self, p: Vec2, room: f32) -> bool {
        self.free(p, room) && self.level(p, room) && self.taken.iter().all(|(q, r)| q.distance(p) > r + room)
    }

    fn level(&self, p: Vec2, room: f32) -> bool {
        let height = |q: Vec2| self.track.terrain_height(q.x, q.y).0;
        let here = height(p);
        [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y].iter().all(|d| (height(p + *d * room.max(0.6)) - here).abs() < 0.22 * room.max(0.6))
    }

    fn standing(&self, p: Vec2, back: Vec2) -> Frame {
        let back = back.normalize_or(Vec2::Y);
        Frame { origin: up(p, self.track.terrain_height(p.x, p.y).0), right: up(back, 0.0), back: up(back.perp(), 0.0) }
    }

    fn beside_road(&self, s: f32, side: usize, extra: f32) -> (Vec2, Sample, Vec2) {
        let sample = self.track.at(s);
        let sign = if side == 0 { -1.0 } else { 1.0 };
        let out = flat(sample.right * sign);
        (flat(sample.pos) + out * (sample.barrier[side] + extra), sample, out)
    }

    fn terraces_of_fans(&mut self) {
        let (track, city) = (self.track, self.city);
        for stand in track.surroundings.stands.iter().filter(|stand| stand.open) {
            let side = stand.side.index();
            let sign = if side == 0 { -1.0 } else { 1.0 };
            let bays = (stand.length_m / 6.0) as usize;
            let bay = stand.length_m / bays as f32;
            let point = |s: f32, x: f32, y: f32| {
                let sample = track.at(s);
                let d = sign * (sample.barrier[side] + stand.gap_m);
                let p = sample.pos + sample.right * (d + sign * x);
                Vec3::new(p.x, track.profile(&sample, d).0 + y, p.z)
            };
            let place = |s: f32, x: f32, y: f32| {
                let k = ((s - stand.at_m) / bay + 1e-3).floor().clamp(0.0, bays as f32 - 1.0);
                let from = stand.at_m + k * bay;
                point(from, x, y).lerp(point(from + bay, x, y), (s - from) / bay)
            };
            let room = |s: f32| {
                (0..stand.rows + 1)
                    .take_while(|row| {
                        let p = place(s, *row as f32 * TREAD + 0.4, 0.0);
                        let ground = track.terrain_height(p.x, p.z).0 - p.y;
                        let spread = point(s - 1.0, *row as f32 * TREAD, 0.0).distance(point(s + 1.0, *row as f32 * TREAD, 0.0));
                        !self.in_pits(flat(p)) && spread > 1.5 && city.clear(flat(p), 0.7) && city.sea(p.x, p.z) < -0.8 && ground < LOWEST + *row as f32 * RISE - 0.6 && ground > -3.0
                    })
                    .count()
                    .saturating_sub(1)
            };
            let rows: Vec<usize> = (0..bays).map(|i| (0..=4).map(|k| room(stand.at_m + (i as f32 + k as f32 * 0.25) * bay)).min().unwrap()).collect();
            for (i, rows) in rows.into_iter().enumerate().filter(|(_, rows)| *rows >= 3) {
                let (s, e) = (stand.at_m + i as f32 * bay, stand.at_m + (i as f32 + 0.999) * bay);
                let sample = track.at((s + e) * 0.5);
                let spots: Vec<[f32; 3]> = (0..rows * 11).map(|_| [self.random.next(), self.random.next(), self.random.next()]).collect();
                let here = flat(place((s + e) * 0.5, 2.0, 0.0));
                let slab = |mesh: &mut Mesh, x: [f32; 2], y: [f32; 2], z: [f32; 2], material: u32| {
                    let c = |k: usize, j: usize, i: usize| place(z[k], x[j], y[i]);
                    let near = [c(1, 0, 0), c(1, 1, 0), c(1, 1, 1), c(1, 0, 1)];
                    let far = [c(0, 0, 0), c(0, 1, 0), c(0, 1, 1), c(0, 0, 1)];
                    if side == 1 {
                        mesh.solid([near[0], near[1], near[2], near[3], far[0], far[1], far[2], far[3]], material);
                    } else {
                        mesh.solid([far[0], far[1], far[2], far[3], near[0], near[1], near[2], near[3]], material);
                    }
                };
                let mesh = self.mesh(here);
                slab(mesh, [-0.30, -0.26], [0.15, LOWEST + 0.85], [s + 0.02, e - 0.02], m::WHITE);
                for row in 0..rows {
                    let (x, y) = (row as f32 * TREAD, LOWEST + row as f32 * RISE);
                    slab(mesh, [x, x + TREAD], [y - 0.07, y], [s, e], m::GALVANISED);
                    slab(mesh, [x + TREAD - 0.03, x + TREAD], [y, y + RISE - 0.07], [s, e], m::DARK);
                    for (z0, z1) in [(0.10, 2.70), (3.35, bay - 0.10)] {
                        slab(mesh, [x + 0.36, x + 0.74], [y + 0.36, y + 0.41], [s + z0, s + z1], m::SEAT);
                        slab(mesh, [x + 0.72, x + 0.76], [y + 0.41, y + 0.70], [s + z0, s + z1], m::SEAT);
                    }
                }
                let (back, top) = (rows as f32 * TREAD, LOWEST + rows as f32 * RISE);
                for k in 0..=(rows / 2) {
                    let (x, y) = (k as f32 * 2.0 * TREAD, LOWEST + k as f32 * 2.0 * RISE - 0.08);
                    let foot = |q: Vec3| q.with_y(track.terrain_height(q.x, q.z).0.min(q.y - 0.1) - 0.1);
                    mesh.rod(foot(place(s + 0.05, x, y)), place(s + 0.05, x, y), 0.035, 6, m::STEEL);
                    mesh.rod(foot(place(s + 0.05, x, y)), place(e - 0.05, x, y), 0.025, 5, m::STEEL);
                }
                for z in [s + 0.05, (s + e) * 0.5] {
                    mesh.rod(place(z, back, top - 0.6), place(z, back, top + 1.15), 0.03, 6, m::STEEL);
                }
                for y in [0.35, 0.75, 1.15] {
                    mesh.rod(place(s, back, top + y), place(e, back, top + y), 0.022, 5, m::STEEL);
                }
                let fine = self.fine(here);
                for (k, [there, tone, shade]) in spots.into_iter().enumerate() {
                    let (row, seat) = (k / 11, k % 11);
                    if there > 0.90 || seat == 5 {
                        continue;
                    }
                    let at = place(s + 0.35 + seat as f32 * SEAT_GAP, row as f32 * TREAD + 0.55, LOWEST + row as f32 * RISE + 0.42);
                    fan(fine, Frame { origin: at, right: sample.right * sign, back: -sample.tangent }, tone, shade);
                }
            }
        }
    }

    fn cafes(&mut self) {
        for (a, e, out, length) in std::mem::take(&mut self.fronts) {
            for k in 0..(length / 3.4) as usize {
                let p = a + e * (1.7 + k as f32 * 3.4) + out * 3.1;
                let [what, tone, turn] = [self.random.next(), self.random.next(), self.random.next()];
                if what > 0.62 || !self.vacant(p, 1.35) {
                    continue;
                }
                self.taken.push((p, 1.4));
                let frame = turned(self.standing(p, out), Vec3::ZERO, turn);
                let b = Vec3::new;
                if what > 0.46 {
                    self.planter(p, frame, 0.7);
                    continue;
                }
                let guests: Vec<[f32; 3]> = (0..4).map(|_| [self.random.next(), self.random.next(), self.random.next()]).collect();
                let mesh = self.fine(p);
                mesh.drum(frame.at(b(0.0, 0.70, 0.0)), frame.at(b(0.0, 0.74, 0.0)), 0.42, 12, m::WHITE);
                mesh.rod(frame.at(b(0.0, 0.0, 0.0)), frame.at(b(0.0, 2.65, 0.0)), 0.03, 6, m::STEEL);
                mesh.drum(frame.at(b(0.0, 0.0, 0.0)), frame.at(b(0.0, 0.07, 0.0)), 0.30, 10, m::DARK);
                let dye = ((tone * 4.0).floor() + 4.0) * 8.0;
                for i in 0..8 {
                    let rim = |i: usize, y: f32| {
                        let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                        frame.at(b(cos * 1.45, y, sin * 1.45))
                    };
                    let peak = frame.at(b(0.0, 2.72, 0.0));
                    let uv = [Vec2::new(dye + 0.1, 0.0), Vec2::new(dye + 0.1, 0.5), Vec2::new(dye + 0.1, 0.5), Vec2::new(dye + 0.1, 0.0)];
                    mesh.quad([rim(i + 1, 2.25), rim(i, 2.25), peak, peak], uv, m::AWNING);
                    mesh.quad([rim(i + 1, 2.08), rim(i, 2.08), rim(i, 2.25), rim(i + 1, 2.25)], uv, m::AWNING);
                }
                for (i, [there, tone, shade]) in guests.into_iter().enumerate() {
                    let seat = turned(frame, Vec3::ZERO, i as f32 * std::f32::consts::FRAC_PI_2 + 0.4);
                    mesh.block(seat, b(0.62, 0.40, -0.21), b(1.02, 0.45, 0.21), m::DARK);
                    mesh.block(seat, b(1.00, 0.0, -0.21), b(1.04, 0.90, 0.21), m::DARK);
                    if there < 0.6 {
                        fan(mesh, Frame { origin: seat.at(b(0.86, 0.45, 0.0)), ..seat }, tone, shade);
                    }
                }
            }
        }
    }

    fn planter(&mut self, p: Vec2, frame: Frame, long: f32) {
        let b = Vec3::new;
        let grown: Vec<f32> = (0..5).map(|_| self.random.next()).collect();
        let mesh = self.fine(p);
        let first = mesh.vertices.len();
        mesh.block(frame, b(-0.32, -0.1, -long), b(0.32, 0.52, long), m::STUCCO);
        mesh.block(frame, b(-0.36, 0.52, -long - 0.04), b(0.36, 0.60, long + 0.04), m::STUCCO);
        toned(mesh, first, [3.5, 2.0]);
        for (i, size) in grown.into_iter().enumerate() {
            let z = (i as f32 / 4.0 - 0.5) * long * 1.7;
            let first = mesh.vertices.len();
            mesh.blob(frame, b(size * 0.1 - 0.05, 0.72, z), b(0.30, 0.22 + size * 0.22, 0.27), 4, 7, Vec2::ZERO, m::STUCCO);
            toned(mesh, first, [3.5, if size > 0.55 { 11.0 } else { 7.0 }]);
        }
    }

    fn roadside(&mut self) {
        let length = self.track.length;
        for i in 0..(length / 27.0) as usize {
            let s = i as f32 * 27.0;
            for side in 0..2 {
                let (p, _, out) = self.beside_road(s + side as f32 * 13.0, side, 3.6);
                if self.vacant(p, 0.5) {
                    self.taken.push((p, 0.5));
                    self.lantern(p, out);
                }
            }
        }
        for i in 0..(length / 7.0) as usize {
            for side in 0..2 {
                let [what, extra, turn] = [self.random.next(), self.random.next(), self.random.next()];
                let (p, sample, out) = self.beside_road(i as f32 * 7.0, side, 4.2 + extra * 3.0);
                let radius = if what < 0.80 { 1.0 } else { 2.6 };
                if !self.vacant(p, radius) {
                    continue;
                }
                let frame = self.standing(p, out);
                let b = Vec3::new;
                if what < 0.34 {
                    self.planter(p, frame, 0.95);
                } else if what < 0.52 {
                    let mesh = self.fine(p);
                    for x in [-0.16, 0.0, 0.16] {
                        mesh.block(frame, b(x - 0.06, 0.42, -0.9), b(x + 0.06, 0.46, 0.9), m::CLADDING);
                    }
                    mesh.block(frame, b(0.26, 0.55, -0.9), b(0.30, 0.86, 0.9), m::CLADDING);
                    for z in [-0.75, 0.75] {
                        mesh.block(frame, b(-0.2, 0.0, z - 0.04), b(0.30, 0.42, z + 0.04), m::DARK);
                    }
                } else if what < 0.62 {
                    let mesh = self.fine(p);
                    mesh.drum(frame.at(b(0.0, 0.0, 0.0)), frame.at(b(0.0, 0.85, 0.0)), 0.24, 12, m::DARK);
                    mesh.drum(frame.at(b(0.0, 0.85, 0.0)), frame.at(b(0.0, 0.93, 0.0)), 0.27, 12, m::STEEL);
                } else if what < 0.80 {
                    self.flags(p, flat(sample.tangent), turn);
                } else {
                    self.scooters(p, flat(sample.tangent), out);
                }
                self.taken.push((p, radius));
            }
        }
    }

    fn lantern(&mut self, p: Vec2, out: Vec2) {
        let frame = self.standing(p, out);
        let b = Vec3::new;
        let mesh = self.mesh(p);
        mesh.drum(frame.at(b(0.0, -0.2, 0.0)), frame.at(b(0.0, 0.5, 0.0)), 0.17, 10, m::DARK);
        mesh.rod(frame.at(b(0.0, 0.5, 0.0)), frame.at(b(0.0, 5.0, 0.0)), 0.065, 8, m::DARK);
        for z in [-0.55, 0.55] {
            mesh.rod(frame.at(b(0.0, 4.55, 0.0)), frame.at(b(0.0, 4.85, z)), 0.035, 6, m::DARK);
            let first = mesh.vertices.len();
            mesh.blob(frame, b(0.0, 5.10, z), b(0.20, 0.23, 0.20), 6, 10, Vec2::ZERO, m::STUCCO);
            toned(mesh, first, [0.5, 9.0]);
            mesh.drum(frame.at(b(0.0, 5.30, z)), frame.at(b(0.0, 5.38, z)), 0.16, 10, m::DARK);
        }
    }

    fn flags(&mut self, p: Vec2, along: Vec2, turn: f32) {
        let cloth = (FIRST_FLAG + self.city.flag as usize as f32) * 8.0;
        for k in 0..3 {
            let foot = p + along * (k as f32 - 1.0) * 2.4;
            let frame = self.standing(foot, along);
            let mesh = self.mesh(p);
            let at = |x: f32, y: f32| frame.at(Vec3::new(x, y, (x * 2.6 + turn * 6.0 + k as f32).sin() * 0.16 * x.min(1.0)));
            mesh.rod(at(0.0, -0.2), at(0.0, 8.2), 0.045, 8, m::WHITE);
            for i in 0..6 {
                let (x0, x1) = (0.05 + i as f32 * 0.32, 0.05 + (i + 1) as f32 * 0.32);
                let sag = |x: f32| x * x * 0.05;
                let uv = [(x0, 0.0), (x1, 0.0), (x1, 1.0), (x0, 1.0)].map(|(x, v)| Vec2::new(cloth + 0.5 + x * 2.0, v));
                mesh.quad([at(x0, 6.8 - sag(x0)), at(x1, 6.8 - sag(x1)), at(x1, 8.1 - sag(x1)), at(x0, 8.1 - sag(x0))], uv, m::AWNING);
            }
        }
    }

    fn scooters(&mut self, p: Vec2, along: Vec2, out: Vec2) {
        for k in 0..6 {
            let foot = p + along * (k as f32 - 2.5) * 0.82;
            let [tone, lean, there] = [self.random.next(), self.random.range(-0.12, 0.12), self.random.next()];
            if there > 0.85 {
                continue;
            }
            let frame = turned(self.standing(foot, out), Vec3::ZERO, lean);
            let b = Vec3::new;
            let mesh = self.fine(p);
            for x in [-0.62, 0.62] {
                mesh.drum(frame.at(b(x, 0.24, -0.06)), frame.at(b(x, 0.24, 0.06)), 0.24, 12, m::DARK);
            }
            let first = mesh.vertices.len();
            mesh.blob(frame, b(0.48, 0.52, 0.0), b(0.44, 0.25, 0.17), 5, 8, Vec2::ZERO, m::STUCCO);
            mesh.blob(frame, b(-0.44, 0.66, 0.0), b(0.12, 0.42, 0.20), 5, 8, Vec2::ZERO, m::STUCCO);
            mesh.block(frame, b(-0.45, 0.26, -0.15), b(0.30, 0.34, 0.15), m::STUCCO);
            toned(mesh, first, [(tone * 8.0).floor() + 0.5, 8.0]);
            mesh.blob(frame, b(0.36, 0.78, 0.0), b(0.42, 0.08, 0.15), 3, 8, Vec2::ZERO, m::DARK);
            mesh.rod(frame.at(b(-0.40, 1.02, -0.32)), frame.at(b(-0.40, 1.02, 0.32)), 0.025, 6, m::DARK);
            mesh.rod(frame.at(b(-0.60, 0.25, 0.0)), frame.at(b(-0.40, 1.02, 0.0)), 0.03, 6, m::DARK);
        }
    }

    fn crowds(&mut self) {
        let count = (self.track.length / 4.0) as usize;
        let share = (CROWDED / self.track.length).min(1.0);
        for i in 0..count {
            for side in 0..2 {
                let s = i as f32 * 4.0;
                let dense = (value_noise(s * 0.024, side as f32 * 9.0 + 2.0) - 0.30).max(0.0) * 11.0 * share;
                for _ in 0..dense as usize {
                    let [along, extra, turn, tone, shade] = [0; 5].map(|_| self.random.next());
                    let (p, _, out) = self.beside_road(s + along * 4.0, side, 2.7 + extra * extra * 6.0);
                    if !self.vacant(p, 0.28) {
                        continue;
                    }
                    self.taken.push((p, 0.28));
                    let frame = turned(self.standing(p, out), Vec3::ZERO, (turn - 0.5) * 1.8);
                    person(self.fine(p), frame, Vec2::new(tone, shade), (turn - 0.5).abs());
                }
            }
        }
    }

    fn parked(&mut self) {
        let city = self.city;
        for (index, road) in city.roads.iter().enumerate().filter(|(_, road)| road.wide > 4.5) {
            let mut pick = Random::new(index as u64 * 31 + 7);
            for pair in crate::shore::pieces(&road.line, 5.7).windows(2) {
                let ahead = (pair[1] - pair[0]).normalize_or(Vec2::X);
                for sign in [-1.0, 1.0] {
                    let [there, tone] = [pick.next(), pick.next()];
                    let p = (pair[0] + pair[1]) * 0.5 + ahead.perp() * sign * (road.wide * 0.5 - 1.05);
                    if there > 0.58 || pair[0].distance(pair[1]) < 5.2 || self.away(p) > 230.0 {
                        continue;
                    }
                    let corners = [-2.0, 0.0, 2.0].iter().all(|z| self.vacant(p + ahead * *z, 1.0) && self.level(p + ahead * *z, 1.0));
                    if !corners {
                        continue;
                    }
                    self.taken.push((p, 2.3));
                    self.car(p, ahead * if pick.next() < 0.8 { sign } else { -sign }, tone);
                }
            }
        }
    }

    fn car(&mut self, p: Vec2, ahead: Vec2, tone: f32) {
        let ground = |q: Vec2| up(q, self.track.terrain_height(q.x, q.y).0 + 0.05);
        let (nose, tail) = (ground(p + ahead * 1.3), ground(p - ahead * 1.3));
        let back = (tail - nose).normalize();
        let right = back.cross(Vec3::Y).normalize() * -1.0;
        let frame = Frame { origin: (nose + tail) * 0.5, right, back };
        let tall = 0.94 + (tone * 7.0).fract() * 0.16;
        let stations = [
            [-2.08, 0.50, 0.50, 0.74], [-1.95, 0.68, 0.68, 0.84], [-1.05, 0.84, 0.84, 0.89], [-0.35, 0.90, 1.38, 0.90],
            [0.25, 0.91, 1.45, 0.90], [0.95, 0.92, 1.42, 0.90], [1.55, 0.94, 1.12, 0.88], [1.95, 0.92, 0.93, 0.84], [2.05, 0.60, 0.60, 0.80],
        ];
        let at = |x: f32, y: f32, z: f32| frame.at(Vec3::new(x, y * tall, z));
        let paint = [(tone * 8.0).floor() + 0.5, 8.0];
        let mesh = self.fine(p);
        for (i, pair) in stations.windows(2).enumerate() {
            let ([z0, b0, r0, w0], [z1, b1, r1, w1]) = (pair[0], pair[1]);
            let slim = |belt: f32, roof: f32, wide: f32| wide - (roof - belt) * 0.42;
            let (t0, t1) = (slim(b0, r0, w0), slim(b1, r1, w1));
            let first = mesh.vertices.len();
            for s in [-1.0, 1.0] {
                mesh.quad([at(s * w0 * 0.94, 0.22, z0), at(s * w1 * 0.94, 0.22, z1), at(s * w1, 0.55f32.min(b1), z1), at(s * w0, 0.55f32.min(b0), z0)], [Vec2::ZERO; 4], m::STUCCO);
                mesh.quad([at(s * w0, 0.55f32.min(b0), z0), at(s * w1, 0.55f32.min(b1), z1), at(s * w1 * 0.97, b1, z1), at(s * w0 * 0.97, b0, z0)], [Vec2::ZERO; 4], m::STUCCO);
            }
            let cap = [at(-t0, r0, z0), at(t0, r0, z0), at(t1, r1, z1), at(-t1, r1, z1)];
            mesh.quad(cap, [Vec2::ZERO; 4], m::STUCCO);
            toned(mesh, first, paint);
            if i == 2 || i == 5 || i == 6 {
                let first = mesh.vertices.len() - 4;
                toned(mesh, first, [0.5, 12.0]);
            }
            if r0 > b0 + 0.02 || r1 > b1 + 0.02 {
                let first = mesh.vertices.len();
                for s in [-1.0, 1.0] {
                    mesh.quad([at(s * w0 * 0.97, b0, z0), at(s * w1 * 0.97, b1, z1), at(s * t1, r1, z1), at(s * t0, r0, z0)], [Vec2::ZERO; 4], m::STUCCO);
                }
                toned(mesh, first, [0.5, 12.0]);
            }
        }
        for z in [-1.30, 1.28] {
            for (x0, x1) in [(-0.915, -0.70), (0.70, 0.915)] {
                mesh.drum(frame.at(Vec3::new(x0, 0.31, z)), frame.at(Vec3::new(x1, 0.31, z)), 0.31, 14, m::DARK);
                let (rim, hub) = if x0 < 0.0 { (x0 - 0.008, x0 + 0.02) } else { (x1 + 0.008, x1 - 0.02) };
                mesh.drum(frame.at(Vec3::new(hub, 0.31, z)), frame.at(Vec3::new(rim, 0.31, z)), 0.20, 10, m::STEEL);
            }
        }
        for x in [-0.58, 0.58] {
            mesh.block(frame, Vec3::new(x - 0.17, 0.56 * tall, -2.06), Vec3::new(x + 0.17, 0.66 * tall, -1.92), m::WHITE);
            mesh.block(frame, Vec3::new(x - 0.17, 0.70 * tall, 1.95), Vec3::new(x + 0.17, 0.84 * tall, 2.04), m::RED);
        }
        mesh.block(frame, Vec3::new(-0.74, 0.18, -1.98), Vec3::new(0.74, 0.24, 1.98), m::DARK);
    }
}
