use apex::assist::Aids;
use apex::game::Game;
use apex::limbs::{half, halved, Rig};
use apex::people::Cast;
use apex::race::Phase;
use apex::sim::{Controls, Device};
use apex::track::Track;
use apex::tyres::Compound;
use glam::Vec3;
use std::collections::BTreeMap;

const HELD: Controls = Controls { throttle: 1.0, brake: 0.0, steer: 0.0, boost: false, back: false, device: Device::Keys, held: 0.0, idle: 0.0, typed: false };

fn stopped(id: &str, mut watch: impl FnMut(&Game, f32)) {
    let mut game = Game::on(Track::named(id).unwrap(), None);
    game.set_aids(Aids::default());
    game.tyre = Compound::Medium.index();
    game.line_up(3, 60.0, 5, 1);
    while game.race.as_ref().unwrap().phase() == Phase::Grid {
        game.advance(Controls::default(), 0.1);
    }
    game.approach_the_pits();
    game.call_pit();
    let player = game.race.as_ref().unwrap().player.unwrap();
    for _ in 0..60 * 60 {
        game.advance(HELD, 1.0 / 60.0);
        let racer = &game.race.as_ref().unwrap().racers[player];
        watch(&game, racer.crewed);
        if racer.gone > 7.0 {
            return;
        }
    }
    panic!("{id} was never served");
}

#[test]
fn small_numbers_survive_the_way_to_the_graphics_card() {
    for value in [0.0f32, 1.0, -1.0, 0.333, -0.0625, 1.794, 17.5, 0.0009] {
        assert!((half(halved(value)) - value).abs() <= value.abs() * 0.0006 + 1e-4, "{value} became {}", half(halved(value)));
    }
}

#[test]
fn the_crews_hands_are_on_what_they_work_with() {
    let rigs = Rig::all(&Cast::load().unwrap(), "suit");
    let mut worst: BTreeMap<(usize, usize), (f32, f32)> = BTreeMap::new();
    stopped("monza", |game, clock| {
        let works = game.works(game.shown().w_axis.truncate());
        assert_eq!(works.people.len(), works.motions.len());
        for (k, (person, motion)) in works.people.iter().zip(&works.motions).enumerate().take(17) {
            let posed = rigs[person.figure()].as_ref().expect("the crew wears suits").pose(person, motion);
            assert!(posed.palette.iter().flatten().all(|cell| cell.is_finite() && cell.abs() < 8.0), "person {k} at {clock:.2}");
            for side in 0..2 {
                if let Some(hold) = motion.hands[side].filter(|hold| hold.share > 0.999) {
                    let miss = posed.hands[side].distance(hold.at);
                    let known = worst.entry((k, side)).or_default();
                    if miss > known.0 {
                        *known = (miss, clock);
                    }
                }
            }
        }
    });
    for ((k, side), (miss, clock)) in &worst {
        println!("person {k:2} hand {side}: {miss:.3} m at {clock:.2} s");
    }
    assert!(worst.len() >= 30);
    assert!(worst.values().all(|(miss, _)| *miss < 0.06), "{worst:?}");
}

#[test]
fn nobody_in_the_crew_jumps_or_slides() {
    let rigs = Rig::all(&Cast::load().unwrap(), "suit");
    let mut before: Vec<(Vec3, [Vec3; 2], [Vec3; 2])> = Vec::new();
    let (mut leap, mut jerk, mut slide) = ((0.0f32, 0, 0.0f32), (0.0f32, 0, 0.0f32), (0.0f32, 0, 0.0f32));
    stopped("monza", |game, clock| {
        let works = game.works(game.shown().w_axis.truncate());
        let now: Vec<_> = works.people.iter().zip(&works.motions).take(17).map(|(person, motion)| {
            let posed = rigs[person.figure()].as_ref().unwrap().pose(person, motion);
            (person.spot(), posed.hands, posed.feet)
        }).collect();
        for (k, (a, b)) in before.iter().zip(&now).enumerate() {
            let keep = |most: &mut (f32, usize, f32), moved: f32| if moved > most.0 { *most = (moved, k, clock) };
            keep(&mut leap, a.0.distance(b.0));
            (0..2).for_each(|side| keep(&mut jerk, a.1[side].distance(b.1[side])));
            let ground = |foot: &Vec3| foot.y - b.0.y < 0.106;
            for side in 0..2 {
                if ground(&a.2[side]) && ground(&b.2[side]) {
                    keep(&mut slide, a.2[side].distance(b.2[side]));
                }
            }
        }
        before = now;
    });
    println!("leap {leap:?} jerk {jerk:?} slide {slide:?}");
    assert!(leap.0 < 0.13, "{leap:?}");
    assert!(jerk.0 < 0.22, "{jerk:?}");
    assert!(slide.0 < 0.03, "{slide:?}");
}
