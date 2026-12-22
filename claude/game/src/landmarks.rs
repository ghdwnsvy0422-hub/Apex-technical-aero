use crate::city::{triangulate, City, Landmark, Shape};
use crate::mesh::{material as m, Bounds, Frame, Mesh, Vertex};
use crate::street::{flat, up};
use crate::track::{mix, smoothstep, Track};
use crate::world::Chunk;
use glam::{Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const STOREY: f32 = 3.1;
const BAY: f32 = 3.3;
const FLAMING: f32 = 2.0;
const TOWER_GAP: f32 = 62.0;

pub fn build(track: &Track, city: &City) -> Vec<Chunk<Vertex>> {
    city.landmarks
        .iter()
        .flat_map(|mark| {
            let ground = track.terrain_height(mark.at.x, mark.at.y).0;
            let ahead = Vec2::new(mark.turn.sin(), -mark.turn.cos());
            let frame = Frame { origin: up(mark.at, ground), right: up(ahead.perp(), 0.0), back: up(-ahead, 0.0) };
            match mark.kind {
                Shape::Sphere => vec![globe(frame, mark)],
                Shape::Wheel => vec![wheel(frame, mark)],
                Shape::Lattice => vec![lattice(frame, mark)],
                Shape::Deck => vec![deck(ground, mark)],
                Shape::Leaning => vec![leaning(frame, mark)],
                Shape::Flame => vec![flame(ground, mark)],
                Shape::Stadium => vec![stadium(frame, mark)],
                Shape::Keep => vec![keep(frame, mark.size, mark.tall)],
                Shape::Rampart => rampart(track, mark),
            }
        })
        .filter(|mesh| !mesh.indices.is_empty())
        .map(|mesh| Chunk { from: 0.0, reach: f32::MAX, bounds: Bounds::around(mesh.vertices.iter().map(|v| &v.pos)), vertices: mesh.vertices, indices: mesh.indices })
        .collect()
}

fn globe(frame: Frame, mark: &Landmark) -> Mesh {
    let mut mesh = Mesh::default();
    let middle = mark.tall - mark.size;
    let (rows, columns) = (44, 88);
    let lowest = (-middle / mark.size).clamp(-1.0, 1.0).asin();
    let spot = |i: usize, k: usize| {
        let (lift, turn) = (mix(lowest, FRAC_PI_2, i as f32 / rows as f32), k as f32 / columns as f32 * TAU);
        let out = Vec3::new(lift.cos() * turn.cos(), lift.sin(), lift.cos() * turn.sin());
        (frame.at(out * mark.size + Vec3::Y * middle), frame.turn(out), Vec2::new(k as f32 / columns as f32, lift / FRAC_PI_2))
    };
    for i in 0..rows {
        for k in 0..columns {
            let corners = [spot(i, k + 1), spot(i, k), spot(i + 1, k), spot(i + 1, k + 1)];
            let first = mesh.vertices.len();
            mesh.quad(corners.map(|c| c.0), corners.map(|c| c.2), m::GLOBE);
            for (vertex, corner) in mesh.vertices[first..].iter_mut().zip(corners) {
                vertex.normal = corner.1.into();
            }
        }
    }
    mesh.drum(frame.at(Vec3::Y * -3.0), frame.at(Vec3::Y * 9.0), mark.size * 0.86, 64, m::CLADDING);
    mesh
}

fn wheel(frame: Frame, mark: &Landmark) -> Mesh {
    let mut mesh = Mesh::default();
    let (radius, high) = (mark.size, mark.tall - mark.size - 2.0);
    let at = |angle: f32, r: f32, x: f32| frame.at(Vec3::new(x, high + angle.sin() * r, angle.cos() * r));
    let steps = 84;
    for i in 0..steps {
        let (a, b) = (i as f32 / steps as f32 * TAU, (i + 1) as f32 / steps as f32 * TAU);
        for x in [-2.4, 2.4] {
            mesh.rod(at(a, radius, x), at(b, radius, x), 0.55, 8, m::WHITE);
            mesh.rod(at(a, radius - 3.0, x * 0.4), at(b, radius, x), 0.16, 5, m::WHITE);
        }
        mesh.rod(at(a, radius - 3.0, 0.0), at(b, radius - 3.0, 0.0), 0.35, 6, m::WHITE);
        mesh.rod(at(a, radius, -2.4), at(a, radius, 2.4), 0.20, 6, m::WHITE);
        if i % 3 == 0 {
            for x in [-7.0, 7.0] {
                mesh.rod(at(a, radius - 3.0, 0.0), at(a + 0.05, 1.8, x), 0.09, 4, m::STEEL);
            }
        }
        if i % 3 == 1 {
            let pod = Frame { origin: at(a, radius + 3.4, 0.0), ..frame };
            mesh.blob(pod, Vec3::ZERO, Vec3::new(3.4, 1.9, 1.9), 8, 14, Vec2::ZERO, m::GLASS);
            mesh.block(pod, Vec3::new(-2.6, -1.75, -0.9), Vec3::new(2.6, -1.35, 0.9), m::WHITE);
        }
    }
    mesh.drum(frame.at(Vec3::new(-9.0, high, 0.0)), frame.at(Vec3::new(9.0, high, 0.0)), 2.1, 20, m::WHITE);
    for x in [-1.0, 1.0] {
        for z in [-1.0, 1.0] {
            mesh.rod(frame.at(Vec3::new(x * 24.0, -1.0, z * 26.0)), frame.at(Vec3::new(x * 8.6, high, z * 0.8)), 1.35, 12, m::WHITE);
        }
    }
    mesh.block(frame, Vec3::new(-20.0, -1.0, -38.0), Vec3::new(20.0, 7.0, 38.0), m::CLADDING);
    mesh.block(frame, Vec3::new(-21.5, 7.0, -40.0), Vec3::new(21.5, 7.8, 40.0), m::WHITE);
    mesh
}

fn lattice(frame: Frame, mark: &Landmark) -> Mesh {
    let mut mesh = Mesh::default();
    let whole = mark.tall / 330.0;
    let profile = [(0.0, 62.5, 26.0), (57.0, 34.0, 15.0), (115.0, 19.0, 9.5), (180.0, 10.0, 9.9), (276.0, 5.2, 5.2), (300.0, 2.4, 2.4)];
    let wide = |h: f32| {
        let k = profile.windows(2).position(|p| h <= p[1].0).unwrap_or(profile.len() - 2);
        let ((h0, o0, l0), (h1, o1, l1)) = (profile[k], profile[k + 1]);
        let t = ((h - h0) / (h1 - h0)).clamp(0.0, 1.0);
        (mix(o0, o1, t), mix(l0, l1, t).min(mix(o0, o1, t)))
    };
    let point = |x: f32, h: f32, z: f32| frame.at(Vec3::new(x, h, z) * whole);
    let levels: Vec<f32> = (0..=38).map(|k| 300.0 * (k as f32 / 38.0).powf(1.15)).collect();
    for pair in levels.windows(2) {
        let (low, high) = (pair[0], pair[1]);
        let ((outer0, leg0), (outer1, leg1)) = (wide(low), wide(high));
        for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let corner = |k: usize, outer: f32, leg: f32, h: f32| {
                let (x, z) = [(outer, outer), (outer - leg, outer), (outer - leg, outer - leg), (outer, outer - leg)][k % 4];
                point(x * sx, h, z * sz)
            };
            for k in 0..4 {
                let (a, b) = (corner(k, outer0, leg0, low), corner(k + 1, outer0, leg0, low));
                let (c, d) = (corner(k, outer1, leg1, high), corner(k + 1, outer1, leg1, high));
                mesh.rod(a, c, 0.42, 5, m::GALVANISED);
                mesh.rod(a, d, 0.17, 4, m::GALVANISED);
                mesh.rod(b, c, 0.17, 4, m::GALVANISED);
                mesh.rod(c, d, 0.20, 4, m::GALVANISED);
            }
        }
    }
    for (h, wide, tall) in [(57.0, 38.0, 5.0), (115.0, 22.0, 4.0), (276.0, 8.5, 4.0)] {
        mesh.block(frame, Vec3::new(-wide, h, -wide) * whole, Vec3::new(wide, h + tall, wide) * whole, m::CLADDING);
        mesh.block(frame, Vec3::new(-wide - 1.5, h + tall, -wide - 1.5) * whole, Vec3::new(wide + 1.5, h + tall + 0.8, wide + 1.5) * whole, m::GALVANISED);
    }
    for side in 0..4 {
        let arch = |t: f32, r: f32| {
            let angle = t * PI;
            let (x, h) = (angle.cos() * r, 4.0 + angle.sin() * r * 1.08);
            let z = wide(h).0;
            let (x, z) = [(x, z), (z, -x), (-x, -z), (-z, x)][side];
            point(x, h, z)
        };
        for k in 0..18 {
            let (a, b) = (k as f32 / 18.0, (k + 1) as f32 / 18.0);
            mesh.rod(arch(a, 37.0), arch(b, 37.0), 0.36, 5, m::GALVANISED);
            mesh.rod(arch(a, 41.0), arch(b, 41.0), 0.30, 5, m::GALVANISED);
            mesh.rod(arch(a, 37.0), arch(b, 41.0), 0.13, 4, m::GALVANISED);
        }
    }
    mesh.rod(point(0.0, 298.0, 0.0), point(0.0, 330.0, 0.0), 0.5, 8, m::GALVANISED);
    mesh
}

fn glazed(mesh: &mut Mesh, corners: [Vec3; 4], bays: f32, levels: [f32; 2], floors: f32, tone: f32) {
    let code = (tone * 4.0 + 2.0) * 64.0;
    let rise = |level: f32| floors * 128.0 + 8.0 + level;
    let uv = [Vec2::new(code + bays, rise(levels[0])), Vec2::new(code, rise(levels[0])), Vec2::new(code, rise(levels[1])), Vec2::new(code + bays, rise(levels[1]))];
    mesh.quad(corners, uv, m::FACADE);
}

fn leaning(frame: Frame, mark: &Landmark) -> Mesh {
    let mut mesh = Mesh::default();
    let half = mark.size;
    let floors = (mark.tall / STOREY).round();
    let steps = 14;
    let thick = 11.5;
    let lean = |t: f32| 30.0 * (1.0 - smoothstep(0.0, 0.62, t)) * (1.0 - t * 0.4);
    for (sign, offset) in [(1.0, 0.0), (-1.0, 1.0)] {
        let inner = |t: f32| sign * (0.3 + offset * lean(t) + (1.0 - offset) * 6.0 * (1.0 - t));
        for k in 0..steps {
            let (t0, t1) = (k as f32 / steps as f32, (k + 1) as f32 / steps as f32);
            let wide = |t: f32| half * (1.0 - 0.06 * t);
            let p = |t: f32, out: f32, z: f32| frame.at(Vec3::new(inner(t) + sign * out, t * mark.tall - 1.0, z));
            let levels = [t0 * floors, t1 * floors];
            let bays = (half * 2.0 / BAY).round();
            for (out, flip) in [(thick, sign > 0.0), (0.0, sign < 0.0)] {
                let (a, b) = if flip { (-1.0, 1.0) } else { (1.0, -1.0) };
                glazed(&mut mesh, [p(t0, out, a * wide(t0)), p(t0, out, b * wide(t0)), p(t1, out, b * wide(t1)), p(t1, out, a * wide(t1))], bays, levels, floors, 41.0);
            }
            for z in [-1.0, 1.0] {
                mesh.panel([p(t0, 0.0, z * wide(t0)), p(t0, thick, z * wide(t0)), p(t1, thick, z * wide(t1)), p(t1, 0.0, z * wide(t1))], m::CLADDING);
            }
        }
    }
    mesh
}

fn deck(ground: f32, mark: &Landmark) -> Mesh {
    let mut mesh = Mesh::default();
    let ring = &mark.ring;
    let n = ring.len();
    let across = |i: usize| {
        let e = (ring[(i + 1) % n] - ring[(i + n - 1) % n]).normalize_or(Vec2::X);
        Vec2::new(-e.y, e.x)
    };
    let layer = |i: usize, inward: f32, y: f32| up(ring[i % n] + across(i % n) * inward, ground + y);
    let shape = [(9.0, 193.5), (5.0, 195.5), (1.5, 199.0), (0.0, 203.0), (0.0, mark.tall)];
    for i in 0..n {
        for pair in shape.windows(2) {
            let ((in0, y0), (in1, y1)) = (pair[0], pair[1]);
            mesh.panel([layer(i + 1, in0, y0), layer(i, in0, y0), layer(i, in1, y1), layer(i + 1, in1, y1)], m::CLADDING);
        }
    }
    for (inward, y) in [(9.0, 193.5), (0.0, mark.tall - 1.2)] {
        for t in triangulate(ring) {
            let c = t.map(|i| layer(i, inward, y));
            mesh.quad([c[0], c[1], c[2], c[2]], [Vec2::ZERO; 4], m::CLADDING);
        }
    }
    mesh
}

fn flame(ground: f32, mark: &Landmark) -> Mesh {
    let mut mesh = Mesh::default();
    let ring = &mark.ring;
    let n = ring.len();
    let middle = ring.iter().sum::<Vec2>() / n as f32;
    let reach = ring.iter().map(|p| p.distance(middle)).fold(0.0, f32::max);
    let tip = ring.iter().copied().max_by(|a, b| a.distance(middle).total_cmp(&b.distance(middle))).unwrap_or(middle);
    let lean = (tip - middle) * 0.45;
    let steps = 26;
    let spot = |i: usize, t: f32| {
        let bulge = 1.0 + 0.10 * (t * PI * 1.1).sin().max(0.0);
        let share = bulge * (1.0 - t.powf(2.6)).max(0.0).powf(0.72);
        up(middle + lean * t * t + (ring[i % n] - middle) * share, ground + mark.tall * t)
    };
    let along: Vec<f32> = (0..=n).scan(0.0, |sum, i| { let at = *sum; *sum += ring[i % n].distance(ring[(i + 1) % n]); Some(at) }).collect();
    let round = along[n].max(reach);
    for k in 0..steps {
        let (t0, t1) = (k as f32 / steps as f32, (k + 1) as f32 / steps as f32);
        for i in 0..n {
            let uv = |i: usize, t: f32| Vec2::new(FLAMING + along[i] / round, t);
            let c = [spot(i + 1, t0), spot(i, t0), spot(i, t1), spot(i + 1, t1)];
            mesh.quad(c, [uv(i + 1, t0), uv(i, t0), uv(i, t1), uv(i + 1, t1)], m::GLOBE);
        }
    }
    mesh
}

fn stadium(frame: Frame, mark: &Landmark) -> Mesh {
    let mut mesh = Mesh::default();
    let (long, wide) = (mark.size, mark.size * 0.86);
    let steps = 72;
    let spot = |k: usize, share: f32, y: f32, power: f32| {
        let (sin, cos) = (k as f32 / steps as f32 * TAU).sin_cos();
        let round = |v: f32| v.signum() * v.abs().powf(2.0 / power);
        frame.at(Vec3::new(round(cos) * wide * share, y, round(sin) * long * share))
    };
    let rings = [(0.86, -1.0, m::CONCRETE), (0.86, 7.0, m::GLASS), (0.92, 12.0, m::WHITE), (0.94, 16.0, m::GLASS), (0.98, 24.0, m::WHITE), (1.0, 30.0, m::CLADDING), (1.02, 38.0, m::WHITE)];
    for k in 0..steps {
        for pair in rings.windows(2) {
            let ((s0, y0, material), (s1, y1, _)) = (pair[0], pair[1]);
            mesh.panel([spot(k + 1, s0, y0, 3.2), spot(k, s0, y0, 3.2), spot(k, s1, y1, 3.2), spot(k + 1, s1, y1, 3.2)], material);
        }
        if k % 2 == 0 {
            mesh.rod(spot(k, 0.89, 0.0, 3.2), spot(k, 1.045, mark.tall - 1.0, 3.2), 0.55, 6, m::WHITE);
        }
        for (low, high) in [(0.0, 0.0), (1.6, 1.6)] {
            let (inner, outer) = ((0.50, mark.tall - 5.0 + low), (1.09, mark.tall - 1.6 + high));
            let c = [spot(k, inner.0, inner.1, 5.0), spot(k + 1, inner.0, inner.1, 5.0), spot(k + 1, outer.0, outer.1, 3.6), spot(k, outer.0, outer.1, 3.6)];
            mesh.panel(c, m::WHITE);
        }
        for (share, y, power) in [(0.50, mark.tall - 5.0, 5.0), (1.09, mark.tall - 1.6, 3.6)] {
            mesh.panel([spot(k + 1, share, y, power), spot(k, share, y, power), spot(k, share, y + 1.6, power), spot(k + 1, share, y + 1.6, power)], m::CLADDING);
        }
    }
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let foot = Vec3::new(sx * wide * 0.93, 0.0, sz * long * 0.93);
        let top = foot * 1.03 + Vec3::Y * 104.0;
        for spread in [-3.0, 0.0, 3.0] {
            mesh.rod(frame.at(foot + Vec3::new(spread, 0.0, -spread * sx * sz)), frame.at(top), 0.8, 8, m::WHITE);
        }
        for t in 0..5 {
            let share = t as f32 / 4.0;
            let edge = Vec3::new(sx * wide * mix(0.12, 0.50, share), mark.tall - 3.4, sz * long * mix(0.50, 0.14, share));
            mesh.rod(frame.at(top), frame.at(edge), 0.14, 5, m::STEEL);
        }
    }
    mesh
}

fn masonry(mesh: &mut Mesh, corners: [Vec3; 4], along: [f32; 2], levels: [f32; 2]) {
    let uv = [Vec2::new(along[0], levels[0]), Vec2::new(along[1], levels[0]), Vec2::new(along[1], levels[1]), Vec2::new(along[0], levels[1])];
    mesh.quad(corners, uv.map(|v| v * Vec2::new(1.0, 0.6)), m::QUAY);
}

fn keep(frame: Frame, radius: f32, tall: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let steps = 32;
    let spot = |k: usize, r: f32, y: f32| {
        let (sin, cos) = (k as f32 / steps as f32 * TAU).sin_cos();
        frame.at(Vec3::new(cos * r, y, sin * r))
    };
    let girth = TAU * radius / steps as f32;
    for k in 0..steps {
        let along = [(k + 1) as f32 * girth, k as f32 * girth];
        let merlon = if k % 2 == 0 { tall } else { tall - 0.9 };
        let layers = [(1.05, -3.0), (1.0, tall * 0.4), (0.98, tall - 1.6), (1.02, tall - 1.5), (1.02, merlon)];
        for pair in layers.windows(2) {
            let ((r0, y0), (r1, y1)) = (pair[0], pair[1]);
            masonry(&mut mesh, [spot(k + 1, r0 * radius, y0), spot(k, r0 * radius, y0), spot(k, r1 * radius, y1), spot(k + 1, r1 * radius, y1)], along, [y0, y1]);
        }
        masonry(&mut mesh, [spot(k, radius * 0.9, tall - 1.8), spot(k + 1, radius * 0.9, tall - 1.8), spot(k + 1, radius * 0.9, merlon), spot(k, radius * 0.9, merlon)], [along[1], along[0]], [0.0, 1.8]);
        masonry(&mut mesh, [spot(k + 1, radius * 1.02, merlon), spot(k, radius * 1.02, merlon), spot(k, radius * 0.9, merlon), spot(k + 1, radius * 0.9, merlon)], along, [0.0, 0.8]);
        masonry(&mut mesh, [spot(k + 1, radius * 0.9, tall - 1.8), spot(k, radius * 0.9, tall - 1.8), spot(0, 0.0, tall - 1.8), spot(0, 0.0, tall - 1.8)], along, [0.0, 6.0]);
    }
    mesh
}

fn rampart(track: &Track, mark: &Landmark) -> Vec<Mesh> {
    let sign = if mark.side == 0 { -1.0 } else { 1.0 };
    let gap = 1.2;
    let steps = ((mark.to_m - mark.from_m) / gap) as usize;
    let line: Vec<Option<(Vec2, f32)>> = (0..=steps)
        .map(|k| {
            let s = mark.from_m + k as f32 * gap;
            let widest = (-6..=6).map(|j| track.at(s + j as f32 * 1.5).barrier[mark.side]).fold(0.0, f32::max);
            let sample = track.at(s);
            let out = flat(sample.right) * sign;
            let p = flat(sample.pos) + out * (widest + 3.4);
            let (back, city) = (p + out * 1.8, track.city.as_deref()?);
            (city.clear(p, 0.4) && city.clear(back, 0.4) && !crate::props::in_front_of_stand(track, s, mark.side)).then(|| (p, track.terrain_height(p.x, p.y).0))
        })
        .collect();
    let mut found = Vec::new();
    for (part, run) in line.chunks(80).enumerate() {
        let mut mesh = Mesh::default();
        let last = line.get((part + 1) * 80).copied();
        let run: Vec<_> = run.iter().copied().chain(last).collect();
        for (k, pair) in run.windows(2).enumerate() {
            let (Some((a, ya)), Some((b, yb))) = (pair[0], pair[1]) else { continue };
            let ahead = (b - a).normalize_or(Vec2::X);
            let inward = ahead.perp() * if ahead.perp().dot(flat(track.at(mark.from_m + ((part * 80 + k) as f32) * gap).right)) * sign > 0.0 { 1.0 } else { -1.0 };
            let raised = if (part * 80 + k) % 2 == 0 { 0.9 } else { 0.0 };
            let along = [(part * 80 + k) as f32 * gap, (part * 80 + k + 1) as f32 * gap];
            let (ta, tb) = (ya + mark.tall, yb + mark.tall);
            let front = |p: Vec2, y: f32| up(p, y);
            let rear = |p: Vec2, y: f32| up(p + inward * 1.8, y);
            masonry(&mut mesh, [front(a, ya - 1.5), front(b, yb - 1.5), front(b, tb + raised), front(a, ta + raised)], along, [0.0, mark.tall + raised]);
            masonry(&mut mesh, [front(a, ta + raised), front(b, tb + raised), up(b + inward * 0.5, tb + raised), up(a + inward * 0.5, ta + raised)], along, [0.0, 0.5]);
            masonry(&mut mesh, [up(a + inward * 0.5, ta), up(b + inward * 0.5, tb), rear(b, tb), rear(a, ta)], along, [0.0, 1.3]);
            masonry(&mut mesh, [up(b + inward * 0.5, tb + raised), up(a + inward * 0.5, ta + raised), up(a + inward * 0.5, ta), up(b + inward * 0.5, tb)], along, [0.9, 0.0]);
            masonry(&mut mesh, [rear(b, yb - 1.5), rear(a, ya - 1.5), rear(a, ta), rear(b, tb)], along, [0.0, mark.tall]);
        }
        found.push(mesh);
    }
    let every = (TOWER_GAP / gap) as usize;
    for (p, y) in line.iter().skip(every / 2).step_by(every).flatten() {
        let located = track.locate(p.x, p.y, None);
        let out = flat(track.at(located.s).right) * sign;
        let frame = Frame { origin: up(*p + out * 2.2, *y), right: Vec3::X, back: Vec3::Z };
        found.push(keep(frame, 3.6, mark.tall + 2.6));
    }
    found
}
