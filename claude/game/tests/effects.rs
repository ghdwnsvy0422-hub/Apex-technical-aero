use apex::game::Game;
use apex::mesh::{update_particles, Particle};
use apex::sim::{Controls, Wheel};
use apex::skids::{print, Print, Skids, CAPACITY};
use apex::spray::{scrape, thrown, Kind};
use apex::track::Surface;
use glam::Vec3;

fn wheel(surface: Surface, sliding: f32, at: Vec3) -> Wheel {
    Wheel { grounded: true, surface, sliding, contact: at, load: 3000.0, ..Default::default() }
}

fn roll(skids: &mut Skids, surface: Surface, sliding: f32, from: f32, to: f32) {
    let mut z = from;
    while z < to {
        let wheels = [-0.8, 0.8, -0.76, 0.76].map(|x| wheel(surface, sliding, Vec3::new(x, 0.0, z)));
        skids.record(0, &wheels, Vec3::X, Vec3::Z * 50.0);
        z += 0.2;
    }
}

#[test]
fn a_gripping_tyre_leaves_no_mark_on_the_road() {
    assert!(print(Surface::Road, 0.5, 60.0, 0.0).is_none());
    let mut skids = Skids::default();
    roll(&mut skids, Surface::Road, 0.5, 0.0, 30.0);
    assert_eq!(skids.total(), 0);
}

#[test]
fn a_harder_slide_leaves_a_darker_mark() {
    let strength = |sliding| print(Surface::Road, sliding, 50.0, 0.0).map_or(0.0, |(_, strength)| strength);
    assert!(strength(16.0) > strength(8.0) + 0.1);
    assert!(strength(8.0) > 0.0);
    assert_eq!(strength(4.0), 0.0);
    assert!(strength(500.0) <= 1.0);
}

#[test]
fn every_surface_is_marked_in_its_own_way() {
    assert_eq!(print(Surface::Road, 9.0, 40.0, 0.0).unwrap().0, Print::Rubber);
    assert_eq!(print(Surface::Kerb, 9.0, 40.0, 0.0).unwrap().0, Print::Rubber);
    assert_eq!(print(Surface::Gravel, 0.0, 40.0, 0.0).unwrap().0, Print::Furrow);
    let (rolled, light) = print(Surface::Grass, 0.0, 40.0, 0.0).unwrap();
    let (torn, heavy) = print(Surface::Grass, 12.0, 40.0, 0.0).unwrap();
    assert_eq!((rolled, torn), (Print::Turf, Print::Turf));
    assert!(heavy > light + 0.3);
}

#[test]
fn a_dirty_tyre_soils_the_road_until_it_is_clean() {
    let mut skids = Skids::default();
    roll(&mut skids, Surface::Gravel, 1.0, 0.0, 30.0);
    let start = skids.total();
    roll(&mut skids, Surface::Road, 0.2, 30.0, 200.0);
    let soil: Vec<_> = skids.marks().iter().skip(start as usize).collect();
    assert!(soil.iter().all(|mark| mark.kind == Print::Soil as u32 as f32));
    assert!(soil.first().unwrap().strengths[1] > soil.last().unwrap().strengths[1] + 0.2);
    let done = skids.total();
    roll(&mut skids, Surface::Road, 0.2, 200.0, 260.0);
    assert_eq!(skids.total(), done);
}

#[test]
fn a_trail_is_unbroken_until_the_wheel_leaves_the_ground() {
    let mut skids = Skids::default();
    roll(&mut skids, Surface::Road, 10.0, 0.0, 12.0);
    let left: Vec<_> = skids.marks().iter().step_by(4).copied().collect();
    assert!(left.len() > 20);
    for pair in left.windows(2) {
        assert!(Vec3::from(pair[0].to).distance(Vec3::from(pair[1].from)) < 1e-4);
        assert_eq!(pair[0].strengths[1], pair[1].strengths[0]);
    }
    let before = skids.total();
    let air = [Wheel { grounded: false, ..Default::default() }; 4];
    skids.record(0, &air, Vec3::X, Vec3::Z * 50.0);
    roll(&mut skids, Surface::Road, 10.0, 40.0, 41.0);
    let jump = skids.marks().iter().skip(before as usize).map(|m| Vec3::from(m.from).distance(Vec3::from(m.to))).fold(0.0, f32::max);
    assert!(jump < 1.0, "{jump}");
}

#[test]
fn old_marks_make_room_for_new_ones() {
    let mut skids = Skids::default();
    roll(&mut skids, Surface::Road, 10.0, 0.0, CAPACITY as f32 * 0.12);
    assert!(skids.total() > CAPACITY as u64);
    assert_eq!(skids.marks().len(), CAPACITY);
}

#[test]
fn each_surface_throws_up_its_own_matter() {
    let kinds = |surface, sliding| thrown(surface, sliding, 40.0).iter().map(|(kind, _)| *kind).collect::<Vec<_>>();
    assert_eq!(kinds(Surface::Road, 20.0), [Kind::Smoke]);
    assert!(kinds(Surface::Road, 1.0).is_empty());
    assert_eq!(kinds(Surface::Gravel, 0.0), [Kind::Dust, Kind::Stone]);
    assert_eq!(kinds(Surface::Grass, 0.0), [Kind::Dust, Kind::Turf]);
    assert!(thrown(Surface::Gravel, 0.0, 2.0).is_empty());
}

#[test]
fn the_floor_only_scrapes_when_it_is_low_and_fast() {
    assert_eq!(scrape(0.015, 90.0), 0.0);
    assert_eq!(scrape(0.060, 20.0), 0.0);
    assert!(scrape(0.052, 85.0) > scrape(0.044, 85.0));
}

#[test]
fn sparks_bounce_on_the_ground_they_were_born_on() {
    let spark = Particle { pos: [0.0, 50.4, 0.0], velocity: [0.0, -4.0, 0.0], life: 3.0, kind: Kind::Spark as u32 as f32, alpha: 50.0, ..Default::default() };
    let mut sparks = vec![spark];
    for _ in 0..200 {
        update_particles(&mut sparks, Vec3::ZERO, 0.01);
        assert!(sparks[0].pos[1] > 49.9, "{}", sparks[0].pos[1]);
    }
}

#[test]
fn a_standing_start_smokes_and_marks_the_grid() {
    let mut game = Game::new(None);
    for _ in 0..240 {
        game.advance(Controls { throttle: 1.0, ..Default::default() }, 1.0 / 60.0);
    }
    assert!(game.skids.total() > 20, "{}", game.skids.total());
}

#[test]
fn a_clean_lap_leaves_only_a_few_marks() {
    let mut game = Game::new(Some(0.0));
    game.autopilot = true;
    for _ in 0..60 * 90 {
        game.advance(Controls::default(), 1.0 / 60.0);
    }
    let total = game.skids.total();
    assert!((40..CAPACITY as u64 / 4).contains(&total), "{total}");
}

#[test]
fn the_drawn_ground_matches_the_ground_the_tyres_feel() {
    let track = apex::track::Track::aurora();
    let world = apex::world::World::build(&track);
    let mut worst = (0.0f32, Vec3::ZERO, 0.0);
    for chunk in &world.ground {
        for t in chunk.indices.chunks(3) {
            let corner = [0, 1, 2].map(|k| &chunk.vertices[t[k] as usize]);
            if corner.iter().any(|v| v.path[0].abs() > 14.0) {
                continue;
            }
            let middle = corner.iter().map(|v| Vec3::from(v.pos)).sum::<Vec3>() / 3.0;
            let (height, _, _, located) = track.ground(middle.x, middle.z, None);
            let gap = (middle.y - height - 0.02).abs();
            if gap > worst.0 {
                worst = (gap, middle, located.d);
            }
        }
    }
    assert!(worst.0 < 0.02, "{worst:?}");
}

#[test]
fn a_fast_straight_strikes_sparks_for_part_of_a_lap() {
    let mut game = Game::new(Some(0.0));
    game.autopilot = true;
    let mut sparking = 0;
    for _ in 0..60 * 80 {
        game.advance(Controls::default(), 1.0 / 60.0);
        sparking += game.particles.iter().any(|p| p.kind as u32 == Kind::Spark as u32) as u32;
    }
    let share = sparking as f32 / 4800.0;
    assert!((0.05..0.5).contains(&share), "{share}");
}
