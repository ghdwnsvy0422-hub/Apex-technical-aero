use apex::course::BUNDLED;
use apex::game::{Game, View};
use apex::opening::{Opening, Shot, Still, SKIP};
use apex::race::Phase;
use apex::render::Camera;
use apex::sound::Tune;
use apex::track::Track;
use apex::world::World;
use std::sync::LazyLock;
use glam::{Mat4, Vec3, Vec4Swizzles};

const FRAME: f32 = 1.0 / 30.0;

fn lined_up(id: &str) -> Game {
    let mut game = Game::on(Track::named(id).unwrap(), None);
    game.line_up(8, 60.0, 5, 1);
    game
}

fn played(game: &Game) -> Vec<(f32, Still)> {
    let mut opening = Opening::new(game).unwrap();
    let mut all = Vec::new();
    let mut clock = 0.0;
    while !opening.is_over() {
        all.push((clock, opening.still(game)));
        opening.advance(FRAME);
        clock += FRAME;
        assert!(clock < 40.0);
    }
    all
}

fn seen(still: &Still, point: Vec3) -> Option<[f32; 2]> {
    projected(&still.camera, point)
}

fn projected(camera: &Camera, point: Vec3) -> Option<[f32; 2]> {
    let matrix = Mat4::perspective_infinite_reverse_rh(camera.fov, 16.0 / 9.0, 0.05) * Mat4::look_at_rh(camera.eye, camera.target, camera.up);
    let clip = matrix * point.extend(1.0);
    (clip.w > 0.0).then(|| (clip.xyz() / clip.w).truncate().to_array())
}

fn each(check: impl Fn(&str, &Game, &[(f32, Still)]) + Sync) {
    let check = &check;
    std::thread::scope(|scope| {
        for part in BUNDLED.chunks(BUNDLED.len().div_ceil(2)) {
            scope.spawn(move || {
                for (id, _) in part {
                    let game = lined_up(id);
                    check(id, &game, &played(&game));
                }
            });
        }
    });
}

#[test]
fn every_cut_falls_on_the_beat_and_ends_before_the_song_does() {
    for (id, _) in BUNDLED {
        let opening = Opening::new(&lined_up(id)).unwrap();
        let song = Tune::opening(id).unwrap();
        assert_eq!(opening.tune(), song);
        assert!(opening.seconds() < song.load().unwrap(), "{id}");
        let beats = opening.beats();
        assert!(beats.len() >= 24, "{id} {}", beats.len());
        assert!(beats.iter().all(|beat| (beat * 2.0).fract() < 1e-3), "{id} {beats:?}");
        assert!(beats.windows(2).all(|pair| pair[1] > pair[0]), "{id}");
        for drop in [8.0, 24.0, 28.0] {
            assert!(beats.contains(&drop), "{id} misses beat {drop}");
        }
    }
}

#[test]
fn the_reel_shows_places_all_round_the_circuit() {
    each(|id, game, stills| {
        let mut parts = [false; 6];
        for (_, still) in stills {
            let at = game.track.locate(still.camera.target.x, still.camera.target.z, None);
            parts[(at.s / game.track.length * 6.0) as usize % 6] = true;
        }
        assert!(parts.iter().filter(|part| **part).count() >= 5, "{id} {parts:?}");
        let words: Vec<&str> = stills.iter().filter_map(|(_, still)| still.place.as_deref()).collect();
        let mut names = words.clone();
        names.dedup();
        names.sort();
        names.dedup();
        assert!(names.len() >= 6, "{id} {names:?}");
    });
}

#[test]
fn no_camera_is_under_the_ground_or_behind_the_scenery() {
    each(|id, game, stills| {
        for (at, still) in stills {
            let eye = still.camera.eye;
            assert!(eye.is_finite() && still.camera.target.is_finite() && still.camera.fov.is_finite(), "{id} {at}");
            assert!((0.05..2.0).contains(&still.camera.fov), "{id} {at} {}", still.camera.fov);
            let (ground, _, _, place) = game.track.ground(eye.x, eye.z, None);
            assert!(eye.y > ground + 0.15, "{id} {at:.2} {:?} {} over {ground}", still.shot, eye.y);
            let wall = game.track.at(place.s).barrier[(place.d > 0.0) as usize];
            assert!(place.d.abs() < wall || eye.y > ground + 2.0 || still.indoors, "{id} {at:.2} {:?} d {} wall {wall}", still.shot, place.d);
        }
    });
}

#[test]
fn a_shot_of_a_car_has_the_car_in_the_picture() {
    each(|id, _, stills| {
        for (at, still) in stills.iter().filter(|(_, still)| still.shot.is_of_a_car() && still.swing.abs() < 0.05) {
            let hero = still.cars[0].body.transform_point3(Vec3::new(0.0, 0.45, -0.3));
            let place = seen(still, hero);
            assert!(place.is_some_and(|[x, y]| x.abs() < 1.6 && y.abs() < 1.6), "{id} {at:.2} {:?} {place:?}", still.shot);
        }
    });
}

#[test]
fn a_new_shot_is_marked_once_so_nothing_smears_across_the_cut() {
    let game = lined_up("monza");
    let opening = Opening::new(&game).unwrap();
    let stills = played(&game);
    assert!(stills[0].1.fresh);
    assert_eq!(stills.iter().filter(|(_, still)| still.fresh).count(), opening.beats().len());
    for pair in stills.windows(2).filter(|pair| !pair[1].1.fresh) {
        let step = pair[0].1.camera.eye.distance(pair[1].1.camera.eye);
        assert!(step < 6.0, "{} {:?} {step}", pair[1].0, pair[1].1.shot);
    }
}

#[test]
fn the_song_and_the_picture_hit_together() {
    let game = lined_up("monza");
    let opening = Opening::new(&game).unwrap();
    let beat = opening.seconds() / 40.0;
    let stills = played(&game);
    let around = |at: f32| stills.iter().filter(move |(clock, _)| (clock - at).abs() < 0.06).map(|(_, still)| still);
    assert!(around(7.75 * beat).all(|still| still.look.dark > 0.95));
    assert!(around(8.0 * beat).any(|still| still.look.flash > 0.7));
    assert!(stills.iter().filter(|(at, _)| *at > 8.1 * beat).all(|(_, still)| still.look.dark < 0.5));
    let speed = |from: f32, to: f32| {
        let own: Vec<Vec3> = stills.iter().filter(|(at, _)| (from * beat..to * beat).contains(at)).map(|(_, still)| still.cars[0].body.w_axis.truncate()).collect();
        own.windows(2).map(|pair| pair[0].distance(pair[1])).sum::<f32>() / (own.len() - 1) as f32 / FRAME
    };
    assert!(speed(25.0, 27.5) < 25.0, "{}", speed(25.0, 27.5));
    assert!(speed(28.1, 28.9) > 35.0, "{}", speed(28.1, 28.9));
}

#[test]
fn the_last_shot_lands_on_the_players_car_where_the_race_starts() {
    let game = lined_up("spa");
    let stills = played(&game);
    let last = &stills.last().unwrap().1;
    let race = game.camera();
    assert!(last.camera.eye.distance(race.eye) < 0.5, "{:?} {:?}", last.camera.eye, race.eye);
    assert_eq!(last.cars.len(), 8);
    assert!(last.cars[0].body.w_axis.distance(game.car_view().body.w_axis) < 1e-3);
}

#[test]
fn any_key_ends_the_opening_at_once() {
    let game = lined_up("monaco");
    let mut opening = Opening::new(&game).unwrap();
    opening.advance(3.0);
    assert!(!opening.is_over());
    opening.skip();
    assert!(opening.is_over());
}

#[test]
fn only_a_race_waiting_on_the_grid_gets_an_opening() {
    assert!(Opening::new(&Game::on(Track::named("monza").unwrap(), None)).is_none());
    let mut game = Game::on(Track::named("monza").unwrap(), None);
    game.begin(8, 60.0, 5, 1, true);
    assert!(Opening::new(&game).is_none(), "qualifying");
    game.begin(8, 60.0, 5, 1, false);
    assert_eq!(game.race.as_ref().unwrap().phase(), Phase::Grid);
    assert!(Opening::new(&game).is_some());
}

#[test]
fn every_word_in_the_opening_is_english() {
    let latin = |text: &str| !text.is_empty() && text.is_ascii();
    for (id, _) in BUNDLED {
        let game = lined_up(id);
        let mut opening = Opening::new(&game).unwrap();
        let caption = opening.caption().clone();
        assert!(latin(&caption.title) && latin(&caption.line), "{id} {caption:?}");
        assert!(caption.line.contains("KM") && caption.line.contains(&format!("   {} LAPS", game.race.as_ref().unwrap().laps)), "{id} {caption:?}");
        for beat in opening.beats() {
            let mut one = Opening::new(&game).unwrap();
            one.advance(beat * opening.seconds() / 40.0 + 0.02);
            if let Some(place) = one.still(&game).place {
                assert!(latin(&place), "{id} {place}");
            }
        }
        opening.skip();
    }
    assert!(SKIP.iter().all(|words| latin(words)));
}

#[test]
fn a_following_shot_is_sharp_on_the_car_it_follows() {
    each(|id, _, stills| {
        for (at, still) in stills.iter().filter(|(_, still)| still.shot.is_of_a_car() && still.glass.blur > 0.0) {
            let hero = still.cars[0].body.transform_point3(Vec3::new(0.0, 0.45, -0.3)).distance(still.camera.eye);
            assert!((still.glass.distance - hero).abs() < 2.8, "{id} {at:.2} {:?} sharp at {} but the car is at {hero}", still.shot, still.glass.distance);
        }
    });
}

#[test]
fn a_place_is_named_once_and_never_over_a_black_picture() {
    each(|id, _, stills| {
        let mut told: Vec<&str> = Vec::new();
        for pair in stills.windows(2) {
            let (before, now) = (pair[0].1.place.as_deref(), pair[1].1.place.as_deref());
            assert!(now.is_none() || pair[1].1.look.dark < 0.9, "{id} {:.2} {now:?} over black", pair[1].0);
            if let Some(name) = now.filter(|_| before != now || pair[1].1.fresh) {
                assert!(!told.contains(&name), "{id} {:.2} {name} again", pair[1].0);
                told.push(name);
            }
        }
    });
}

#[test]
fn the_camera_flies_round_what_stands_beside_the_grid() {
    for id in ["monaco", "monza", "singapore"] {
        let mut game = lined_up(id);
        World::build(&game.track);
        for view in [View::Chase, View::Cockpit] {
            game.view = view;
            let screens = game.track.screens.get().unwrap();
            for (at, still) in played(&game).iter().filter(|(_, still)| still.shot == Shot::Home) {
                let eye = still.camera.eye;
                let there = still.cars[0].body.transform_point3(Vec3::new(0.0, 0.7, 0.0));
                assert!(!screens.crowd(eye, 0.8) && !screens.hide(eye, there), "{id} {view:?} {at:.2} {eye}");
            }
        }
    }
}

static SPANS: LazyLock<Vec<f32>> = LazyLock::new(|| serde_json::from_str(include_str!("../data/trees.json")).unwrap());

fn blocked(world: &World, camera: &Camera) -> Option<(f32, Vec3)> {
    let reach = camera.eye.distance(camera.target) * 0.85;
    let half = (camera.fov * 0.5).tan();
    let patches = world.trees.iter().filter(|patch| camera.eye.clamp(patch.bounds.low, patch.bounds.high).distance(camera.eye) < reach);
    patches
        .flat_map(|patch| &patch.plants)
        .filter(|plant| plant.kind < 6.0)
        .filter_map(|plant| {
            let tall = SPANS[plant.kind as usize] * plant.size;
            let crown = Vec3::from(plant.pos) + Vec3::Y * tall * 0.62;
            let away = crown.distance(camera.eye);
            let [x, y] = projected(camera, crown)?;
            let wide = tall * 0.30 / (away * half);
            (away < reach && x.abs() < 0.5 + wide * 0.4 && y.abs() < 0.6 + wide * 0.6 && wide > 0.45).then_some((wide, crown))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
}

#[test]
fn no_tree_stands_in_front_of_a_sight() {
    each(|id, game, stills| {
        let world = World::build(&game.track);
        for (at, still) in stills.iter().filter(|(_, still)| still.shot == Shot::Sight) {
            if let Some((wide, crown)) = blocked(&world, &still.camera) {
                panic!("{id} {at:.2} {:?} a tree {wide:.2} wide at {crown} hides the view from {} to {}", still.place, still.camera.eye, still.camera.target);
            }
        }
    });
}
