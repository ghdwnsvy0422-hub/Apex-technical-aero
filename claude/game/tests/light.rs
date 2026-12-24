use apex::assets::Sky;
use apex::light::{jitter, hours, Effects, Lamp, LampGrid, Time};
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
    let names: Vec<String> = hours().iter().map(|t| t.name.clone()).collect();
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

#[test]
fn the_whole_horizon_glows_at_sunset_only() {
    let warmth = |name: &str| {
        let sky = Sky::load(&Time::named(name).unwrap(), false).unwrap();
        let toward = |height: f32| {
            let d = Vec3::new(sky.sun_direction.x, 0.0, sky.sun_direction.z).normalize() * (1.0 - height * height).sqrt() + Vec3::Y * height;
            let row = (d.y.acos() / std::f32::consts::PI * sky.height as f32) as u32;
            let texels = (0..sky.width).filter(|x| {
                let angle = ((*x as f32 + 0.5) / sky.width as f32 - 0.5) * std::f32::consts::TAU - sky.turn;
                Vec3::new(angle.sin(), 0.0, -angle.cos()).dot(Vec3::new(d.x, 0.0, d.z).normalize()).abs() < 0.3
            });
            let (mut red, mut blue) = (0.0, 0.0);
            for x in texels {
                let c = sky.packed[(row * sky.width + x) as usize];
                let scale = 2f32.powi((c >> 27) as i32 - 24);
                red += (c & 511) as f32 * scale;
                blue += (c >> 18 & 511) as f32 * scale;
            }
            red / blue
        };
        [toward(0.06), toward(0.7)]
    };
    let ([low, high], day) = (warmth("sunset"), warmth("day"));
    println!("sunset {low} {high} day {day:?}");
    assert!(low > 2.4 && low > high * 2.0, "{low} {high}");
    assert!(day[0] < 1.4, "{day:?}");
}

#[test]
fn neon_signs_colour_the_road_only_where_the_town_has_them() {
    let coloured = |name: &str| {
        let track = Track::named(name).unwrap();
        let world = World::build(&track);
        let grid = LampGrid::new(&world.lamps);
        let spots: Vec<Vec3> = (0..(track.length / 10.0) as usize).flat_map(|k| [-5.0, 5.0].map(|d| on_road(&track, k as f32 * 10.0, d))).collect();
        let light = |p: &Vec3| grid.near(*p).iter().map(|k| world.lamps[*k as usize].light(*p, Vec3::Y)).sum::<Vec3>();
        let tinted = spots.iter().map(light).filter(|c| c.min_element() < c.max_element() * 0.75).count();
        let darkest = spots.iter().map(light).map(|c| c.max_element()).fold(f32::MAX, f32::min);
        (tinted as f32 / spots.len() as f32, darkest)
    };
    let (vegas, darkest) = coloured("las_vegas");
    println!("vegas {vegas} darkest {darkest} jeddah {:?}", coloured("jeddah"));
    assert!((0.25..0.85).contains(&vegas), "{vegas}");
    assert!(darkest > 0.25, "{darkest}");
    assert_eq!(coloured("jeddah").0, 0.0);
}

#[test]
fn a_neon_sign_stands_wherever_coloured_light_comes_from() {
    let world = World::build(&Track::named("las_vegas").unwrap());
    let signs: Vec<Vec3> = world.props.iter().flat_map(|chunk| &chunk.vertices).filter(|v| v.material == apex::mesh::material::NEON).map(|v| v.pos.into()).collect();
    let coloured: Vec<Vec3> = world.lamps.iter().filter(|lamp| Vec3::from(lamp.colour).min_element() < Vec3::from(lamp.colour).max_element() * 0.6).map(|lamp| lamp.pos.into()).collect();
    assert!(coloured.len() > 60, "{}", coloured.len());
    for lamp in coloured {
        assert!(signs.iter().any(|sign| sign.distance(lamp) < 3.0), "{lamp:?}");
    }
}

#[test]
fn the_sun_stands_where_it_stands_at_each_grand_prix() {
    let day = Time::named("day").unwrap();
    let mut heights = Vec::new();
    for (id, height, towards) in [("melbourne", 51.6_f32, 323.0_f32), ("shanghai", 36.4, 239.0), ("monaco", 61.8, 229.0), ("las_vegas", 30.0, 219.0), ("spa", 56.8, 215.0)] {
        let sky = Sky::load(&day.over(id), false).unwrap();
        let (up, at) = (sky.sun_direction.y.asin().to_degrees(), sky.sun_direction.x.atan2(-sky.sun_direction.z).to_degrees().rem_euclid(360.0));
        println!("{id}: {up:.1} towards {at:.1}");
        assert!((up - height).abs() < 1.5 && (at - towards).abs() < 1.5, "{id} {up} {at}");
        let light = sky.sun_colour.length() * sky.sun_direction.y;
        assert!((4.0..20.0).contains(&light), "{id} {light}");
        heights.push(up);
    }
    let plain = Sky::load(&day, false).unwrap();
    assert!((plain.sun_direction.y.asin().to_degrees() - 47.8).abs() < 0.5);
    assert_eq!(day.over("aurora_speedway"), Time { place: "aurora_speedway".into(), ..day.clone() });
    assert!(day.over("shanghai").haze > day.over("melbourne").haze * 2.0);
}

#[test]
fn every_real_circuit_has_its_own_air_and_the_sunset_stays_a_sunset() {
    for (id, _) in apex::course::BUNDLED {
        for name in ["day", "sunset", "night", "cloudy"] {
            let time = Time::named(name).unwrap();
            let over = time.over(id);
            assert_eq!(over.air.is_some(), id != "aurora_speedway", "{id}");
            assert_eq!(over.over("aurora_speedway"), time.over("aurora_speedway"));
        }
    }
    let [low, usual] = [Time::named("sunset").unwrap().over("spa"), Time::named("sunset").unwrap()].map(|time| Sky::load(&time, false).unwrap());
    assert!((low.sun_direction.y - usual.sun_direction.y).abs() < 0.01);
    assert!(low.sun_direction.distance(usual.sun_direction) > 0.3);
}

#[test]
fn lamp_masts_stand_by_day_only_where_races_are_run_at_night() {
    use apex::{mesh::material, track::Track, world::World};
    let lamps = |id: &str, after_dark: bool| {
        let world = World::build(&Track::named(id).unwrap());
        world.props.iter().filter(|chunk| chunk.after_dark == after_dark).flat_map(|chunk| &chunk.vertices).filter(|v| v.material == material::FLOODLIGHT).count()
    };
    for (id, night) in [("silverstone", false), ("austin", false), ("bahrain", true), ("singapore", true)] {
        assert_eq!([lamps(id, false) > 0, lamps(id, true) > 0], [night, !night], "{id}");
    }
}
