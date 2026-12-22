use apex::track::Track;
use apex::world::World;
use glam::{Vec2, Vec3};

fn main() {
    let track = Track::named("monaco").unwrap();
    let world = World::build(&track);
    let mut shown: Vec<_> = world.berths.iter().collect();
    shown.sort_by(|a, b| b.length.total_cmp(&a.length));
    for berth in shown.iter().step_by(6) {
        let located = track.locate(berth.centre.x, berth.centre.y, None);
        let sample = &track.samples[located.index];
        let away = Vec3::new(berth.centre.x, 0.0, berth.centre.y) - sample.pos;
        let turn = Vec2::new(berth.ahead.x, berth.ahead.y);
        println!("{:.0} m at s {:.0} right {:.1} ahead {:.1} y {:.1} heading {:.2} {:.2}", berth.length, located.index as f32 * track.step, away.dot(sample.right), away.dot(sample.tangent), away.y, turn.dot(Vec2::new(sample.right.x, sample.right.z)), turn.dot(Vec2::new(sample.tangent.x, sample.tangent.z)));
    }
}
