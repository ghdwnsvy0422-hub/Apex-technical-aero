use apex::assist::Aids;
use apex::game::{standing, Game};
use apex::podium;
use apex::race::Phase;
use apex::replay::{Angle, drone, Play, Replay, Tape};
use apex::sim::Controls;
use apex::track::Track;
use apex::weather::{Sky, Weather};
use glam::{Mat4, Vec3};

fn raced(cars: usize, laps: u32) -> Game {
    raced_out(cars, laps, false)
}

fn raced_with(cars: usize, wing: f32) -> Game {
    let mut game = Game::on(Track::named("spielberg").unwrap(), None);
    game.set_aids(Aids { auto: true, ..Aids::default() });
    game.set_setup(apex::setup::Setup { wing, ..Default::default() });
    game.begin(cars, 70.0, 1, 5, false);
    while game.race.as_ref().unwrap().phase() != Phase::Over {
        game.advance(Controls::default(), 1.0 / 60.0);
    }
    game.tape.close();
    game
}

fn raced_out(cars: usize, laps: u32, skip: bool) -> Game {
    let mut game = Game::on(Track::named("spielberg").unwrap(), None);
    game.set_aids(Aids { auto: true, ..Aids::default() });
    game.begin(cars, 70.0, laps, 5, false);
    while game.race.as_ref().unwrap().phase() != Phase::Over {
        game.advance(Controls::default(), 1.0 / 60.0);
        if skip && game.race.as_ref().unwrap().is_done() {
            game.proceed();
        }
    }
    game.tape.close();
    game
}

#[test]
fn a_race_leaves_its_start_its_passes_and_its_finish() {
    let game = raced(12, 3);
    let plays = game.tape.plays();
    println!("{plays:?}");
    assert_eq!(plays[0], Play::Start);
    let player = game.race.as_ref().unwrap().player.unwrap();
    let order = game.race.as_ref().unwrap().order();
    assert!(plays.iter().any(|play| matches!(play, Play::Finish { of, .. } if *of == player)), "{plays:?}");
    assert!(plays.iter().any(|play| matches!(play, Play::Finish { place: 1, .. })), "{plays:?} {order:?}");
    let passes = plays.iter().filter(|play| matches!(play, Play::Pass { .. })).count();
    assert!((1..=5).contains(&passes), "{plays:?}");
}

#[test]
fn the_replay_moves_smoothly_and_keeps_its_car_in_the_picture() {
    let game = raced(8, 2);
    let mut replay = Replay::default();
    let mut last: Option<(usize, Vec3, f32)> = None;
    let (mut frames, mut shown) = (0, 0);
    while let Some(still) = replay.still(&game.tape, &game.track) {
        let place = still.cars[0].body.w_axis.truncate();
        assert!(place.is_finite() && still.camera.eye.is_finite() && still.camera.fov.is_finite());
        let (_, look) = (still.camera.eye, (still.camera.target - still.camera.eye).normalize());
        let off = look.angle_between(place - still.camera.eye);
        let aboard = matches!(replay.angle(&game.tape), Some(Angle::Onboard(_) | Angle::Rear(_)));
        if !matches!(replay.play(&game.tape), Some(Play::Start)) && !aboard {
            assert!(off < still.camera.fov * 0.5, "{off} {} {:?}", still.camera.fov, replay.play(&game.tape));
        }
        if let Some((_, before, since)) = last.filter(|(_, _, since)| replay.since() > *since) {
            let speed = place.distance(before) / (replay.since() - since);
            assert!(speed < 115.0, "{speed} m/s at {:?}", replay.play(&game.tape));
            shown += (speed > 5.0) as usize;
        }
        last = Some((0, place, replay.since()));
        assert!(replay.words(&game.tape, |k| game.code(k)).is_some_and(|(_, title, line)| !title.is_empty() && !line.is_empty()));
        replay.advance(&game.tape, 1.0 / 60.0);
        frames += 1;
        assert!(frames < 20_000);
    }
    assert!(replay.is_over(&game.tape) && frames > 600 && shown > 400, "{frames} {shown}");
}

#[test]
fn a_new_race_forgets_the_old_one() {
    let mut game = raced(4, 1);
    assert!(!game.tape.is_empty());
    game.restart();
    assert!(game.tape.is_empty());
    assert!(Replay::default().is_over(&Tape::default()));
}

#[test]
fn the_first_three_stand_on_the_podium_at_the_end() {
    let mut game = raced(6, 1);
    let mut replay = Replay::of(&game);
    while !replay.is_on_podium(&game.tape) {
        replay.advance(&game.tape, 1.0 / 60.0);
        assert!(!replay.is_over(&game.tape));
    }
    let order = game.race.as_ref().unwrap().order();
    let (first, title, line) = replay.words(&game.tape, |k| game.code(k)).unwrap();
    assert_eq!(first, order[0]);
    assert!(title.contains(&game.code(order[0])) && line.contains(&game.code(order[1])) && line.contains(&game.code(order[2])), "{title} {line}");
    let mut views = 0;
    while !replay.is_over(&game.tape) {
        let still = replay.still(&game.tape, &game.track).unwrap();
        views += still.fresh as usize;
        assert_eq!(still.works.people.len(), 3);
        for (k, person) in still.works.people.iter().enumerate() {
            assert_eq!(person.team(), Some(game.seat(order[k]).0 as f32));
            assert!(person.spot().distance(still.works.people[0].spot()) < 3.0);
        }
        let heights: Vec<f32> = still.works.people.iter().map(|person| person.spot().y).collect();
        assert!(heights[0] > heights[1] && heights[1] > heights[2], "{heights:?}");
        assert!(still.cars.iter().all(|car| car.body.w_axis.truncate().distance(still.works.people[0].spot()) < 9.0));
        let floor = game.track.ground(still.camera.eye.x, still.camera.eye.z, None).0;
        assert!(still.camera.eye.y > floor + 0.4);
        replay.advance(&game.tape, 1.0 / 60.0);
    }
    assert_eq!(views, 3);
    game.restart();
    assert!(Replay::of(&game).is_over(&game.tape));
    let two = raced(2, 1);
    assert!(!Replay::of(&two).is_on_podium(&Tape::default()));
}

#[test]
fn the_podium_fits_between_the_walls_of_every_circuit() {
    let mut wrong = Vec::new();
    for (name, _) in apex::course::BUNDLED {
        let game = Game::on(Track::named(name).unwrap(), None);
        let car = standing(&game.car, (0, 0), 0);
        let inside = |spot: Vec3, spare: f32| {
            let near = game.track.locate(spot.x, spot.z, None);
            let walls = game.track.at(near.s).barrier;
            let side = (near.d > 0.0) as usize;
            walls[side] - near.d.abs() - spare
        };
        let at = podium::place(&game.track);
        if let Some(pit) = &game.track.pit {
            let along = (game.track.locate(at.w_axis.x, at.w_axis.z, None).s - pit.building_at_m).rem_euclid(game.track.length);
            if !(8.0..pit.garages as f32 * pit.bay_m - 8.0).contains(&along) {
                wrong.push(format!("{name}: the podium stands away from the pit building, {along:.0} m along"));
            }
        }
        for x in [-4.3, 4.3] {
            let left = inside(at.transform_point3(Vec3::new(x, 0.0, -1.9)), 0.0);
            if left < 0.0 {
                wrong.push(format!("{name}: the board stands {left:.2} m behind the wall"));
            }
        }
        for step in 0..130 {
            let still = podium::still(&game.track, &[car; 3], step as f32 * 0.1);
            let left = inside(still.camera.eye, 0.3);
            if left < 0.0 {
                wrong.push(format!("{name}: the camera is {left:.2} m behind the wall at {step}"));
                break;
            }
            for car in &still.cars {
                for z in [-2.7, 2.4] {
                    let left = inside(car.body.transform_point3(Vec3::new(0.0, 0.0, z)), 0.2);
                    if left < 0.0 && step == 0 {
                        wrong.push(format!("{name}: a car is {left:.2} m into the wall"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_player_on_the_podium_is_honoured_at_once_and_others_are_not() {
    let mut met = [false; 2];
    for (cars, wing) in [(3, 0.0), (20, 1.0)] {
        let game = raced_with(cars, wing);
        let race = game.race.as_ref().unwrap();
        let place = race.order().iter().position(|k| Some(*k) == race.player).unwrap();
        let ceremony = Replay::ceremony(&game);
        assert_eq!(ceremony.is_some(), place < 3, "{place}");
        met[(place < 3) as usize] = true;
        let Some(mut ceremony) = ceremony else { continue };
        assert!(ceremony.is_on_podium(&game.tape) && ceremony.is_first());
        assert!(ceremony.still(&game.tape, &game.track).is_some());
        for _ in 0..(podium::SECONDS * 60.0) as usize + 2 {
            ceremony.advance(&game.tape, 1.0 / 60.0);
        }
        assert!(ceremony.is_over(&game.tape));
    }
    assert_eq!(met, [true; 2]);
}

#[test]
fn skipping_after_the_flag_keeps_the_finish_in_the_replay() {
    let (watched, skipped) = (raced_out(12, 3, false).tape.plays(), raced_out(12, 3, true).tape.plays());
    let own = |plays: &[Play]| plays.iter().any(|play| matches!(play, Play::Finish { of: 11, .. }));
    assert!(own(&watched));
    assert!(own(&skipped), "{skipped:?}");
}

#[test]
fn the_replay_shows_the_lights_and_the_weather_of_the_moment() {
    let mut game = Game::on(Track::named("spielberg").unwrap(), None);
    game.set_aids(Aids { auto: true, ..Aids::default() });
    game.begin(4, 70.0, 3, 5, false);
    let mut weather = Weather::new(Sky::Changing, 240.0, 1);
    for seed in 1..200 {
        weather = Weather::new(Sky::Changing, 240.0, seed);
        if weather.water(5.0) < 0.01 && weather.water(210.0) > 0.3 {
            break;
        }
    }
    game.endure(weather);
    while game.race.as_ref().unwrap().phase() != Phase::Over {
        game.advance(Controls::default(), 1.0 / 60.0);
    }
    let mut replay = Replay::default();
    let (mut lit, mut dry, mut soaked) = (0.0f32, true, 0.0f32);
    while let Some(still) = replay.still(&game.tape, &game.track) {
        let air = still.air.unwrap();
        match replay.play(&game.tape) {
            Some(Play::Start) => {
                lit = lit.max(air.lights);
                dry &= air.wet.water < 0.02;
                assert!(replay.since() < 3.0 || air.lights == 0.0);
            }
            Some(Play::Finish { .. }) => {
                soaked = soaked.max(air.wet.water);
                assert!(still.particles.len() > 20, "{} puffs of spray", still.particles.len());
            }
            _ => {}
        }
        replay.advance(&game.tape, 1.0 / 30.0);
    }
    assert!(lit == 5.0 && dry && soaked > 0.2, "lights {lit} dry {dry} water {soaked}");
}

#[test]
fn a_replay_is_heard_and_flies_ahead_of_a_pass() {
    use apex::sound::{Seat, Stage};
    let game = raced(12, 3);
    let mut replay = Replay::of(&game);
    let mut stage = Stage::default();
    let (mut close, mut loud, mut cheered) = (0, 0, 0.0_f32);
    while let Some(still) = replay.still(&game.tape, &game.track) {
        let scene = stage.replay(&game.track, &replay.heard(&game.tape).unwrap(), 0.02);
        assert_eq!(scene.seat, Seat::Trackside);
        if replay.is_on_podium(&game.tape) {
            assert!(scene.sources.iter().all(|source| source.car.is_none()));
            cheered = cheered.max(scene.crowd.thrill);
            replay.advance(&game.tape, 0.05);
            continue;
        }
        let names: Vec<usize> = scene.sources.iter().filter_map(|source| source.car).collect();
        assert!(!names.is_empty() && (1..names.len()).all(|k| !names[..k].contains(&names[k])), "{names:?}");
        loud += scene.sources.iter().any(|source| source.rpm > 8000.0) as usize;
        let own = still.cars[0].body.w_axis.truncate().distance(still.camera.eye);
        let pass = matches!(replay.play(&game.tape), Some(Play::Pass { .. }));
        close += (pass && own < 14.0) as usize;
        let aboard = match replay.angle(&game.tape) {
            Some(Angle::Onboard(k) | Angle::Rear(k)) => Some(game.seat(k)),
            _ => None,
        };
        let clear = still.cars.iter().filter(|car| Some((car.team, car.driver)) != aboard).map(|car| car.body.w_axis.truncate().distance(still.camera.eye)).fold(f32::MAX, f32::min);
        assert!(clear > 1.2, "a car {clear} m from the lens");
        replay.advance(&game.tape, 0.02);
    }
    assert!(close > 60 && loud > 100 && cheered > 0.9, "{close} {loud} {cheered}");
}

#[test]
fn the_flying_camera_stays_on_its_own_road_where_the_circuit_crosses_itself() {
    let track = Track::named("suzuka").unwrap();
    let game = Game::on(Track::named("suzuka").unwrap(), None);
    let mut last: Option<Vec3> = None;
    for k in 0..track.length as usize {
        let sample = track.at(k as f32);
        let mut car = game.views()[0];
        car.body = Mat4::from_translation(sample.pos);
        let eye = drone(&track, &[car], 0, (k as f32 / track.step) as usize % track.samples.len());
        if let Some(before) = last {
            assert!(eye.distance(before) < 3.0, "{} m at {k}", eye.distance(before));
        }
        last = Some(eye);
    }
}

#[test]
fn a_car_that_was_taken_away_is_neither_seen_nor_heard_in_a_replay() {
    let mut game = Game::on(Track::named("spielberg").unwrap(), None);
    game.set_aids(Aids { auto: true, ..Aids::default() });
    game.begin(6, 40.0, 4, 5, false);
    let lost = (game.race.as_ref().unwrap().player.unwrap() + 1) % 6;
    let length = game.track.length;
    game.race.as_mut().unwrap().break_down(lost, length * 1.2);
    while game.race.as_ref().unwrap().phase() != Phase::Over {
        game.advance(Controls::default(), 1.0 / 60.0);
    }
    assert!(game.race.as_ref().unwrap().racers[lost].retired);
    game.tape.close();
    let mut replay = Replay::of(&game);
    let mut seen = Vec::new();
    while !replay.is_over(&game.tape) && !replay.is_on_podium(&game.tape) {
        let still = replay.still(&game.tape, &game.track).unwrap();
        match replay.play(&game.tape) {
            Some(Play::Finish { .. }) => {
                seen.push(5);
                assert_eq!((still.cars.len(), replay.heard(&game.tape).unwrap().cars.len()), (5, 5));
            }
            Some(Play::Start) => assert_eq!(still.cars.len(), 6),
            _ => {}
        }
        replay.advance(&game.tape, 0.05);
    }
    assert!(!seen.is_empty());
}

#[test]
fn the_finish_of_the_last_car_home_is_shown_beyond_the_line_and_with_its_final_place() {
    let mut game = Game::on(Track::named("spielberg").unwrap(), None);
    game.set_aids(Aids { auto: true, ..Aids::default() });
    game.set_setup(apex::setup::Setup { aero: 0, wing: -1.0, ..Default::default() });
    game.begin(3, 70.0, 4, 5, false);
    let over = |game: &Game| game.race.as_ref().unwrap().phase() == Phase::Over;
    while !over(&game) {
        game.advance(Controls::default(), 1.0 / 60.0);
    }
    let player = game.race.as_ref().unwrap().player.unwrap();
    assert_eq!(game.race.as_ref().unwrap().order()[2], player, "the player comes home last here");
    (0..150).for_each(|_| game.advance(Controls::default(), 1.0 / 60.0));
    let winner = game.race.as_ref().unwrap().order()[0];
    game.race.as_mut().unwrap().racers[winner].conduct.penalty += 500.0;
    let order = game.race.as_ref().unwrap().order();
    let mut replay = Replay::of(&game);
    let (mut longest, mut said) = (0.0f32, Vec::new());
    while !replay.is_over(&game.tape) && !replay.is_on_podium(&game.tape) {
        if let Some(Play::Finish { of, .. }) = replay.play(&game.tape) {
            longest = if of == player { longest.max(replay.since()) } else { longest };
            said.push((of, replay.words(&game.tape, |k| k.to_string()).unwrap().2));
        }
        replay.advance(&game.tape, 1.0 / 60.0);
    }
    assert!(longest > 5.5, "{longest}");
    for (of, words) in said {
        assert_eq!(words, format!("{}위", order.iter().position(|k| *k == of).unwrap() + 1));
    }
}

#[test]
fn the_replay_shows_the_stop_and_the_fastest_lap_and_changes_its_angle() {
    let game = raced(12, 8);
    let plays = game.tape.plays();
    println!("{plays:?}");
    let race = game.race.as_ref().unwrap();
    let player = race.player.unwrap();
    let count = |kind: fn(&Play) -> bool| plays.iter().filter(|play| kind(play)).count();
    assert_eq!((count(|play| matches!(play, Play::Stop { .. })), count(|play| matches!(play, Play::Fastest { .. }))), (1, 1));
    assert!(count(|play| matches!(play, Play::Crash { .. })) <= 2);
    let quickest = race.racers.iter().filter_map(|racer| racer.best).fold(f32::MAX, f32::min);
    assert!(plays.iter().any(|play| matches!(play, Play::Fastest { millis, .. } if (*millis as f32 / 1000.0 - quickest).abs() < 0.01)));
    assert!(race.racers[player].stops == 0 || plays.iter().any(|play| matches!(play, Play::Stop { of, .. } if *of == player)));
    let mut replay = Replay::of(&game);
    let (mut angles, mut works, mut pulled, mut chased, mut met) = (Vec::new(), 0, false, 0, 0);
    while !replay.is_on_podium(&game.tape) {
        let still = replay.still(&game.tape, &game.track).unwrap();
        let angle = replay.angle(&game.tape).unwrap();
        let kind = std::mem::discriminant(&angle);
        angles.extend((!angles.contains(&kind)).then_some(kind));
        if let Some(Play::Stop { .. }) = replay.play(&game.tape) {
            works = works.max(still.works.people.len());
            let car = &still.cars[0];
            pulled |= (0..4).any(|k| car.wheels[k].w_axis.truncate().distance(car.body.w_axis.truncate()) > 2.4);
        }
        if let (Some(Play::Pass { by, of, .. }), Angle::Onboard(_) | Angle::Rear(_)) = (replay.play(&game.tape), angle) {
            if replay.since() > 2.5 && replay.since() < 3.6 {
                let other = if angle == Angle::Onboard(by) { of } else { by };
                let seat = game.seat(other);
                let place = still.cars.iter().find(|car| (car.team, car.driver) == seat).unwrap().body.w_axis.truncate();
                let look = (still.camera.target - still.camera.eye).normalize();
                chased += 1;
                met += (look.angle_between(place - still.camera.eye) < still.camera.fov) as usize;
            }
        }
        replay.advance(&game.tape, 1.0 / 60.0);
    }
    assert!(angles.len() >= 4, "only {} kinds of picture", angles.len());
    assert!(works >= 18 && pulled, "{works} people, a wheel off: {pulled}");
    assert!(chased > 0 && met * 10 > chased * 8, "the other car is seen in {met} of {chased}");
}

#[test]
fn the_replay_can_be_halted_and_leafed_through() {
    let game = raced(6, 2);
    let count = game.tape.plays().len();
    let mut replay = Replay::of(&game);
    replay.seek(&game.tape, 1.0);
    replay.pause();
    let since = replay.since();
    replay.advance(&game.tape, 0.05);
    assert_eq!(replay.since(), since);
    assert!(replay.is_paused() && replay.still(&game.tape, &game.track).is_some());
    assert!(replay.heard(&game.tape).is_some_and(|heard| heard.cars.is_empty()));
    replay.pause();
    replay.turn(&game.tape, 1);
    assert_eq!((replay.count(&game.tape), replay.since()), (Some((2, count)), 0.0));
    replay.seek(&game.tape, 2.5);
    replay.turn(&game.tape, -1);
    assert_eq!((replay.count(&game.tape), replay.since()), (Some((2, count)), 0.0), "the first press goes back to the start of the scene");
    replay.turn(&game.tape, -1);
    assert_eq!(replay.count(&game.tape), Some((1, count)));
    (0..count + 5).for_each(|_| { replay.turn(&game.tape, 1); });
    assert!(replay.is_on_podium(&game.tape), "leafing on stops at the last scene");
}

#[test]
fn the_own_crash_is_kept_when_another_car_hit_something_just_before() {
    let mut game = Game::on(Track::named("spielberg").unwrap(), None);
    game.set_aids(Aids { auto: true, ..Aids::default() });
    game.begin(6, 60.0, 8, 3, false);
    game.proceed();
    while game.race.as_ref().unwrap().green() < 40.0 {
        game.advance(Controls::default(), 1.0 / 60.0);
    }
    let player = game.race.as_ref().unwrap().player.unwrap();
    let other = (0..6).find(|k| *k != player).unwrap();
    let crashes = |game: &Game| game.tape.plays().into_iter().filter_map(|play| match play { Play::Crash { of, .. } => Some(of), _ => None }).collect::<Vec<usize>>();
    let before = crashes(&game);
    for struck in [other, player] {
        game.race.as_mut().unwrap().racers[struck].car.impact = 30.0;
        (0..30).for_each(|_| game.advance(Controls::default(), 1.0 / 60.0));
    }
    (0..60 * 12).for_each(|_| game.advance(Controls::default(), 1.0 / 60.0));
    let crashed = crashes(&game);
    println!("{before:?} {crashed:?}");
    assert_eq!(crashed, [before, vec![player]].concat());
}

#[test]
fn the_camera_rises_until_the_crashed_car_is_not_behind_another() {
    let (eye, car) = (Vec3::new(0.0, 3.0, 0.0), Vec3::new(0.0, 0.5, -30.0));
    let hides = |eye: Vec3, other: Vec3| {
        let (way, there) = (car - eye, other - eye);
        let along = there.dot(way) / way.length_squared();
        (0.0..1.0).contains(&along) && (there - way * along).length() < 1.0
    };
    let beside = Vec3::new(4.0, 0.5, -30.0);
    assert_eq!(apex::replay::risen(eye, car, &[beside]), eye);
    let before = Vec3::new(0.3, 0.5, -27.0);
    assert!(hides(eye, before));
    let up = apex::replay::risen(eye, car, &[beside, before]);
    assert!(up.y > eye.y && up.y < 20.0 && !hides(up, before), "{up}");
    assert_eq!((up.x, up.z), (eye.x, eye.z));
}
