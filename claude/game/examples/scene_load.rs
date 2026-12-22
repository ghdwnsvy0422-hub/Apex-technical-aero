use apex::course::BUNDLED;
use apex::track::Track;
use apex::world::World;
use glam::Vec3;
use std::time::Instant;

fn main() {
    let farthest = std::env::args().nth(1).and_then(|value| value.parse().ok()).unwrap_or(2500.0f32);
    for (id, _) in BUNDLED {
        let track = Track::named(id).unwrap();
        let clock = Instant::now();
        let world = World::build(&track);
        let took = clock.elapsed().as_secs_f32();
        let whole: usize = world.props.iter().map(|c| c.indices.len() / 3).sum();
        let mut seen: Vec<(usize, i32)> = (0..track.samples.len())
            .step_by(40)
            .map(|i| {
                let sample = &track.samples[i];
                let eye = sample.pos + Vec3::Y * 1.2;
                let count = world
                    .props
                    .iter()
                    .filter(|c| {
                        let near = eye.clamp(c.bounds.low, c.bounds.high);
                        let ahead = [c.bounds.low, c.bounds.high, c.bounds.low.with_x(c.bounds.high.x), c.bounds.low.with_z(c.bounds.high.z)].iter().any(|p| (*p - eye).normalize().dot(sample.tangent) > 0.6);
                        (c.from..farthest.min(c.reach)).contains(&near.distance(eye)) && (ahead || near.distance(eye) < 30.0)
                    })
                    .map(|c| c.indices.len() / 3)
                    .sum();
                (count, (i as f32 * track.step) as i32)
            })
            .collect();
        seen.sort();
        println!("{id:16} build {took:4.1}s props {:5.2}M seen mean {:5.2}M worst {:5.2}M at {}", whole as f32 / 1e6, seen.iter().map(|s| s.0).sum::<usize>() as f32 / seen.len() as f32 / 1e6, seen[seen.len() - 1].0 as f32 / 1e6, seen[seen.len() - 1].1);
    }
}
