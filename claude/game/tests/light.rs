use apex::light::{jitter, times, Effects, Lamp, LampGrid, Time};
use apex::track::Track;
use apex::world::World;
use glam::{Vec2, Vec3};
use std::sync::OnceLock;

fn world() -> &'static (Track, World) {
    static WORLD: OnceLock<(Track, World)> = OnceLock::new();
    WORLD.get_or_init(|| {
        let track = Track::aurora();
        let world = World::build(&track);
        (track, world)
    })
}

fn on_road(track: &Track, s: f32, d: f32) -> Vec3 {
    let sample = track.at(s);
    let (height, _) = track.profile(&sample, d);
    (sample.pos + sample.right * d).with_y(height)
}

#[test]
fn day_sunset_and_night_can_be_chosen_by_name() {
    for name in ["day", "sunset", "night"] {
        assert_eq!(Time::named(name).unwrap().name, name);
    }
    let error = Time::named("noon").err().unwrap();
    assert!(error.contains("noon") && error.contains("sunset"), "{error}");
}

#[test]
fn choosing_the_next_time_goes_round() {
    let names: Vec<String> = times().iter().map(|t| t.name.clone()).collect();
    let mut time = Time::named(&names[0]).unwrap();
    for name in names.iter().cycle().skip(1).take(names.len()) {
        time = time.next();
        assert_eq!(&time.name, name);
    }
}

#[test]
fn lamps_are_lit_only_when_it_is_dark() {
    assert_eq!(Time::named("day").unwrap().lamps, 0.0);
    assert!(Time::named("night").unwrap().lamps > Time::named("sunset").unwrap().lamps);
}

#[test]
fn floodlights_cover_the_whole_road_evenly() {
    let (track, world) = world();
    let mut lowest = (f32::MAX, 0.0, 0.0);
    let (mut total, mut count) = (0.0, 0);
    let mut s = 0.0;
    while s < track.length {
        for d in [-7.0, -3.5, 0.0, 3.5, 7.0] {
            let light: f32 = world.lamps.iter().map(|lamp| lamp.light(on_road(track, s, d), Vec3::Y).element_sum() / 3.0).sum();
            if light < lowest.0 {
                lowest = (light, s, d);
            }
            total += light;
            count += 1;
        }
        s += 5.0;
    }
    let mean = total / count as f32;
    assert!(lowest.0 > mean * 0.4, "{lowest:?} of {mean}");
    assert!((0.8..1.25).contains(&mean), "{mean}");
}

#[test]
fn floodlights_stand_behind_the_barrier() {
    let (track, world) = world();
    assert!(world.lamps.len() > 60);
    for lamp in &world.lamps {
        let located = track.locate(lamp.pos[0], lamp.pos[2], None);
        let sample = track.interpolated(located.index, located.blend);
        let side = (located.d > 0.0) as usize;
        assert!(located.d.abs() > sample.barrier[side] + 0.3, "{:?} at {:.0} m", lamp.pos, located.s);
        assert!(lamp.pos[1] - sample.pos.y > 8.0, "{:?} at {:.0} m", lamp.pos, located.s);
    }
}

#[test]
fn the_grid_finds_every_lamp_that_matters() {
    let (track, world) = world();
    let grid = LampGrid::new(&world.lamps);
    let sum = |lamps: &mut dyn Iterator<Item = &Lamp>, p: Vec3| -> f32 { lamps.map(|lamp| lamp.light(p, Vec3::Y).x).sum() };
    for step in 0..2000 {
        let p = on_road(track, step as f32 * 2.7, (step % 17) as f32 * 1.5 - 12.0);
        let all = sum(&mut world.lamps.iter(), p);
        let near = sum(&mut grid.near(p).iter().map(|k| &world.lamps[*k as usize]), p);
        assert!(near <= all + 1e-4 && near > all * 0.93, "{near} of {all} at {p}");
    }
    assert!(grid.near(Vec3::new(1e6, 0.0, -1e6)).is_empty());
}

#[test]
fn the_picture_is_nudged_evenly_within_a_pixel() {
    let steps: Vec<Vec2> = (0..8).map(jitter).collect();
    assert!(steps.iter().all(|j| j.abs().max_element() <= 0.5));
    let mean = steps.iter().sum::<Vec2>() / 8.0;
    assert!(mean.abs().max_element() < 0.1, "{mean}");
    let distinct = (0..8).all(|a| (0..a).all(|b| steps[a].distance(steps[b]) > 0.1));
    assert!(distinct);
    assert_eq!(jitter(8), jitter(0));
}

#[test]
fn each_effect_can_be_switched_off_by_name() {
    let all = Effects::default();
    for name in Effects::NAMES {
        let some = Effects::without(name).unwrap();
        assert_eq!((all.bits() ^ some.bits()).count_ones(), 1, "{name}");
    }
    let none = Effects::without(&Effects::NAMES.join(",")).unwrap();
    assert_eq!(none.bits(), 0);
    assert!(Effects::without("bloom,glitter").err().unwrap().contains("glitter"));
}

#[test]
fn the_t_key_moves_the_time_on() {
    use apex::input::{Command, Keyboard};
    use winit::keyboard::KeyCode;
    assert_eq!(Keyboard::default().press(KeyCode::KeyT), Some(Command::NextTime));
}

#[test]
fn a_roofed_stand_is_lit_at_night() {
    let track = Track::named("bahrain").unwrap();
    let world = World::build(&track);
    for stand in track.surroundings.stands.iter().filter(|stand| !stand.open) {
        let s = stand.at_m + stand.length_m * 0.5;
        let sample = track.at(s);
        let sign = if stand.side.index() == 0 { -1.0 } else { 1.0 };
        let row = stand.rows as f32 * 0.6;
        let reach = apex::props::stand_reach(&track, stand.at_m, stand.length_m, stand.side.index(), stand.gap_m);
        let spot = (sample.pos + sample.right * sign * (reach + row * 0.82)).with_y(track.profile(&sample, sign * reach).0 + 3.0 + row * 0.44);
        let light: f32 = world.lamps.iter().map(|lamp| lamp.light(spot, Vec3::Y).x).sum();
        assert!(light > 0.12, "stand at {}: {light}", stand.at_m);
    }
}
