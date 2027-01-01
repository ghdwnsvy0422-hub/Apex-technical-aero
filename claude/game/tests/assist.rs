use apex::assist::{guide, help, help_beside, slowing, trusted, Aids, GUIDES};
use apex::skids::Mark;
use apex::driver::{held, LapTimer};
use apex::rival::Ladder;
use apex::setup::{proven, Setup};
use apex::sim::{Car, Controls, Device, TICK};
use apex::track::Track;

struct Run {
    lap: Option<f32>,
    outside: f32,
    hardest: f32,
}

fn beginner(name: &str, aids: Aids) -> Run {
    flat_out(name, aids, None)
}

fn flat_out(name: &str, aids: Aids, boosted: Option<Setup>) -> Run {
    let track = Track::named(name).unwrap();
    let ladder = Ladder::new(&track);
    let start = track.length - 200.0;
    let mut car = Car::on_grid(&track, start, 0.0);
    car.aided = aids.grip;
    car.tune = boosted.unwrap_or_default().tune();
    let mut timer = LapTimer::new(start);
    let mut run = Run { lap: None, outside: 0.0, hardest: 0.0 };
    let (mut steer, mut pressed) = (0.0f32, 0.0f32);
    let mut late = std::collections::VecDeque::from(vec![0.0f32; 48]);
    for _ in 0..(320.0 / TICK) as usize {
        let place = track.locate(car.position.x, car.position.z, Some(car.track_index()));
        let ahead = track.at(place.s + 8.0 + car.velocity.length() * 0.45);
        let to = ahead.pos - car.position;
        let side = to.dot(car.rotation * glam::Vec3::X) / to.length();
        late.push_back(side);
        let seen = late.pop_front().unwrap();
        let key = if seen.abs() < 0.015 { 0.0 } else { seen.signum() };
        steer += (key - steer).clamp(-3.0 * TICK, 3.0 * TICK);
        pressed = held(pressed, key, TICK);
        car.boost = if boosted.is_some() { 1.0 } else { car.boost };
        let wanted = Controls { throttle: 1.0, steer, held: pressed, boost: boosted.is_some(), device: Device::Stick, ..Default::default() };
        car.controls = help(&car, &track, &ladder, &aids, wanted, None);
        car.step(&track);
        run.hardest = run.hardest.max(car.impact);
        run.outside += if track.is_outside(&place) { TICK } else { 0.0 };
        timer.advance(track.locate(car.position.x, car.position.z, Some(car.track_index())).s, track.length, TICK);
        if timer.lap == 2 {
            run.lap = timer.last;
            break;
        }
    }
    run
}

#[test]
fn a_beginner_gets_around_with_the_aids_and_not_without() {
    std::thread::scope(|scope| {
        for name in ["monza", "spielberg", "monaco"] {
            scope.spawn(move || {
                let helped = beginner(name, Aids::all());
                let alone = beginner(name, Aids::none());
                let quick = Ladder::new(&Track::named(name).unwrap()).lap(1.0);
                println!("{name} helped {:?} outside {:.1} hardest {:.1} | alone {:?} outside {:.1} hardest {:.1} | quick {quick:.1}", helped.lap, helped.outside, helped.hardest, alone.lap, alone.outside, alone.hardest);
                let lap = helped.lap.expect("a lap with the aids");
                assert!(helped.hardest < 3.0 && helped.outside < 2.0);
                let ladder = std::sync::Arc::new(Ladder::new(&Track::named(name).unwrap()));
                let (easiest, easy) = (ladder.pace(0.0).lap, ladder.pace(12.0).lap);
                println!("{name} aided {lap:.1} level 0 {easiest:.1} level 12 {easy:.1}");
                assert!(lap > easy && lap < easiest, "{lap} {easy} {easiest}");
                assert!(alone.hardest > 8.0 || alone.outside > 5.0 || alone.lap.is_none());
            });
        }
    });
}

#[test]
fn without_aids_the_controls_pass_through() {
    let track = Track::aurora();
    let ladder = Ladder::new(&track);
    let car = Car::on_grid(&track, 100.0, 0.0);
    let wanted = Controls { throttle: 0.7, brake: 0.2, steer: -0.4, boost: true, ..Default::default() };
    let given = help(&car, &track, &ladder, &Aids::none(), wanted, None);
    assert_eq!((given.throttle, given.brake, given.steer, given.boost), (0.7, 0.2, -0.4, true));
}

#[test]
fn the_brake_aid_never_brakes_less_than_the_driver() {
    let track = Track::named("monza").unwrap();
    let ladder = Ladder::new(&track);
    let mut car = Car::on_grid(&track, 300.0, 0.0);
    car.roll(40.0);
    let given = help(&car, &track, &ladder, &Aids::all(), Controls { brake: 0.6, ..Default::default() }, None);
    assert!(given.brake >= 0.6);
}

#[test]
fn the_grip_aid_stops_wheelspin_on_a_pad() {
    let track = Track::named("monza").unwrap();
    let spin = |aided: bool| {
        let mut car = Car::on_grid(&track, 300.0, 0.0);
        car.aided = aided;
        let mut most = 0.0f32;
        for _ in 0..480 {
            car.controls = Controls { throttle: 1.0, device: Device::Stick, ..Default::default() };
            car.step(&track);
            most = most.max(car.wheels[2].slip_ratio);
        }
        most
    };
    let (without, with) = (spin(false), spin(true));
    println!("{without} {with}");
    assert!(with < without * 0.6);
}

#[test]
fn the_game_brakes_for_a_driver_who_never_does() {
    let mut game = apex::game::Game::on(Track::named("monza").unwrap(), Some(200.0));
    game.set_aids(Aids::all());
    let mut hardest = 0.0f32;
    for _ in 0..(60 * 60) {
        game.advance(Controls { throttle: 1.0, device: Device::Stick, ..Default::default() }, 1.0 / 60.0);
        hardest = hardest.max(game.car.impact);
    }
    assert!(hardest < 1.0 && game.car.aided, "{hardest}");
    assert!(game.track.locate(game.car.position.x, game.car.position.z, None).s > 2000.0);
}

#[test]
fn the_driving_line_warns_before_a_corner_only_when_too_fast() {
    let track = Track::named("monza").unwrap();
    let ladder = Ladder::new(&track);
    let slow = (0..track.length as usize).min_by(|a, b| ladder.fastest(*a as f32).total_cmp(&ladder.fastest(*b as f32))).unwrap() as f32;
    let from = slow - 150.0;
    let fast = guide(&track, &ladder, from, 75.0, 0.7, |_| f32::MAX);
    let calm = guide(&track, &ladder, from, 12.0, 0.7, |_| f32::MAX);
    assert!(fast.len() > 20 && fast.len() <= GUIDES);
    let near = |marks: &[Mark]| marks.iter().map(|m| m.along).fold(0.0, f32::max);
    assert!(near(&fast) > 0.95 && near(&calm) < 0.05, "{} {}", near(&fast), near(&calm));
    for mark in fast.iter().chain(&calm) {
        let place = track.locate(mark.from[0], mark.from[2], None);
        assert!((place.d - track.at(place.s).line).abs() < 0.3, "{place:?}");
        let (height, ..) = track.ground(mark.from[0], mark.from[2], None);
        assert!((mark.from[1] - height).abs() < 0.03, "{} {height}", mark.from[1]);
    }
}

#[test]
fn the_dashes_stay_where_they_are_on_the_road() {
    let track = Track::aurora();
    let ladder = Ladder::new(&track);
    let first = guide(&track, &ladder, 100.0, 40.0, 0.7, |_| f32::MAX);
    let next = guide(&track, &ladder, 101.0, 40.0, 0.7, |_| f32::MAX);
    assert!(next.iter().filter(|m| first.iter().any(|old| old.from == m.from)).count() > next.len() - 3);
}

#[test]
fn full_aids_keep_a_driver_who_only_holds_the_throttle_inside_the_track_limits() {
    std::thread::scope(|scope| {
        for name in ["monaco", "singapore", "spielberg"] {
            scope.spawn(move || {
                let mut game = apex::game::Game::on(Track::named(name).unwrap(), None);
                game.set_aids(Aids::all());
                game.line_up(1, 60.0, 3, 5);
                let mut told = String::new();
                for _ in 0..60 * 420 {
                    game.advance(Controls { throttle: 1.0, device: Device::Keys, ..Default::default() }, 1.0 / 60.0);
                    let race = game.race.as_ref().unwrap();
                    let own = &race.racers[0];
                    let note = format!("{} {} {:.0?}", own.conduct.warnings, own.rescues, own.conduct.penalty);
                    if note != told {
                        println!("{name} lap {} s {:.0} d {:.1} speed {:.0}: {note}", game.timer.lap, own.s, own.d, own.car.velocity.length());
                        told = note;
                    }
                    if race.phase() == apex::race::Phase::Over {
                        break;
                    }
                }
                let own = &game.race.as_ref().unwrap().racers[0];
                assert!(own.finish.is_some(), "{name} never finished");
                assert_eq!((own.conduct.warnings, own.rescues, own.conduct.penalty), (0, 0, 0.0), "{name}");
            });
        }
    });
}

#[test]
fn full_aids_take_the_car_through_the_pit_stop_the_rules_ask_for() {
    std::thread::scope(|scope| {
        for name in ["monaco", "spielberg"] {
            scope.spawn(move || {
                let mut game = apex::game::Game::on(Track::named(name).unwrap(), None);
                game.set_aids(Aids::all());
                game.line_up(6, 60.0, 5, 5);
                for _ in 0..60 * 700 {
                    game.advance(Controls { throttle: 1.0, device: Device::Keys, ..Default::default() }, 1.0 / 60.0);
                    if game.race.as_ref().unwrap().phase() == apex::race::Phase::Over {
                        break;
                    }
                }
                let race = game.race.as_ref().unwrap();
                let own = &race.racers[race.player.unwrap()];
                println!("{name} stops {} used {:?} finish {:?} {:?} rescues {}", own.stops, own.used, own.finish, own.conduct, own.rescues);
                assert!(own.finish.is_some(), "{name} never finished");
                assert_eq!((own.stops, own.conduct.penalty), (1, 0.0), "{name}");
                assert_ne!(own.used[0], own.used[1], "{name}");
            });
        }
    });
}

#[test]
fn the_screen_calls_for_the_brake_before_the_game_has_to_step_in() {
    let mut game = apex::game::Game::on(Track::named("monza").unwrap(), Some(200.0));
    game.set_aids(Aids::default());
    let flat = Controls { throttle: 1.0, device: Device::Stick, ..Default::default() };
    let (mut called, mut helped) = (None, None);
    for frame in 0..60 * 30 {
        game.advance(flat, 1.0 / 60.0);
        let now = frame as f32 / 60.0;
        if called.is_none() && game.slowing() > 0.0 {
            called = Some(now);
        }
        if game.car.controls.brake > 0.1 {
            helped = Some(now);
            break;
        }
        assert!(called.is_some() || game.slowing() == 0.0);
        assert!(!game.is_helping());
    }
    let (called, helped) = (called.expect("a call"), helped.expect("help"));
    println!("called {called:.2} helped {helped:.2}");
    game.advance(flat, 1.0 / 60.0);
    assert!(game.is_helping());
    assert!(called > 3.0 && (0.4..1.2).contains(&(helped - called)), "{called} {helped}");
    game.set_aids(Aids { line: false, ..Aids::default() });
    assert_eq!(game.slowing(), 0.0);
    game.set_aids(Aids { auto: true, ..Aids::default() });
    game.advance(flat, 1.0 / 60.0);
    assert_eq!(game.slowing(), 0.0);
}

fn longest_straight(track: &Track) -> f32 {
    let bent: Vec<f32> = (0..track.length as usize).map(|s| s as f32).filter(|s| track.at(*s).curvature.abs() > 0.002).collect();
    let gap = |k: usize| (bent[(k + 1) % bent.len()] - bent[k]).rem_euclid(track.length);
    bent[(0..bent.len()).max_by(|a, b| gap(*a).total_cmp(&gap(*b))).unwrap()]
}

#[test]
fn the_brake_aid_leaves_the_boost_alone_on_a_straight() {
    for name in ["monza", "mexico", "baku"] {
        let track = Track::named(name).unwrap();
        let ladder = Ladder::new(&track);
        let from = longest_straight(&track) + 100.0;
        let run = |aids: Aids| {
            let mut car = Car::on_grid(&track, from, track.at(from).line);
            (car.tune, car.aided) = (proven(name).unwrap().tune(), true);
            car.roll(88.0);
            for _ in 0..(4.5 / TICK) as usize {
                let place = track.locate(car.position.x, car.position.z, Some(car.track_index()));
                (car.boost, car.tow) = (1.0, 0.6);
                let wanted = Controls { throttle: 1.0, boost: true, device: Device::Stick, ..apex::driver::steer_along(&car, &track, &place, 0.0) };
                car.controls = help(&car, &track, &ladder, &aids, wanted, None);
                assert!(!aids.brake || slowing(&car, &ladder, &track, place.s, trusted(&car, &ladder, &aids), |_| f32::MAX) == 0.0, "{name} calls for the brake on the straight");
                car.step(&track);
            }
            car.speed_kph()
        };
        let (aided, alone) = (run(Aids::default()), run(Aids::none()));
        println!("{name} aided {aided:.1} alone {alone:.1}");
        assert!(aided > alone - 2.0, "{name} {aided} {alone}");
    }
}

#[test]
fn the_brake_aid_still_stops_a_quicker_car_for_every_corner() {
    std::thread::scope(|scope| {
        for name in ["monza", "mexico", "baku", "spielberg"] {
            scope.spawn(move || {
                let run = flat_out(name, Aids::all(), Some(proven(name).unwrap()));
                println!("{name} {:?} outside {:.1} hardest {:.1}", run.lap, run.outside, run.hardest);
                assert!(run.lap.is_some() && run.hardest < 3.0 && run.outside < 2.0, "{name} {:?} {} {}", run.lap, run.outside, run.hardest);
            });
        }
    });
}

#[test]
fn the_screen_calls_for_the_brake_under_the_slow_speed_and_never_for_a_corner_behind() {
    use apex::race::Phase;
    let mut game = apex::game::Game::on(Track::named("monza").unwrap(), None);
    game.line_up(4, 60.0, 5, 3);
    game.set_aids(Aids { brake: false, ..Aids::default() });
    let flat = Controls { throttle: 1.0, device: Device::Stick, ..Default::default() };
    while game.race.as_ref().unwrap().phase() == Phase::Grid {
        game.advance(Controls::default(), 0.1);
    }
    let length = game.track.length;
    let put = |game: &mut apex::game::Game, s: f32, speed: f32, back: bool| {
        let track = game.track.clone();
        let race = game.race.as_mut().unwrap();
        let player = race.player.unwrap();
        let racer = &mut race.racers[player];
        racer.put(&track, s, track.at(s).line);
        if back {
            racer.car.rotation = glam::Quat::from_rotation_y(std::f32::consts::PI) * racer.car.rotation;
        }
        racer.car.roll(speed);
        (racer.s, racer.distance) = (s, length + s);
        game.advance(flat, 1.0 / 60.0);
    };
    put(&mut game, 100.0, 60.0, false);
    assert_eq!(game.slowing(), 0.0, "a free straight");
    let hazard = length + 1500.0;
    game.race.as_mut().unwrap().break_down(2, 0.0);
    for _ in 0..60 * 20 {
        game.advance(flat, 1.0 / 60.0);
        if game.race.as_ref().unwrap().neutral().is_some_and(|left| left < 30.0) {
            break;
        }
    }
    assert!(game.race.as_ref().unwrap().neutral().is_some(), "{hazard}");
    put(&mut game, 100.0, 75.0, false);
    assert!(game.race.as_ref().unwrap().allowed(100.0).unwrap() < 65.0);
    assert!(game.slowing() > 0.9, "{}", game.slowing());
    while game.race.as_ref().unwrap().neutral().is_some() {
        put(&mut game, 100.0, 40.0, false);
    }
    let corner = (0..length as usize / 10).map(|k| k as f32 * 10.0).find(|s| { put(&mut game, *s, 60.0, false); game.slowing() > 0.5 }).unwrap();
    put(&mut game, corner, 60.0, true);
    assert_eq!(game.slowing(), 0.0, "the wrong way round");
}

#[test]
fn the_steering_aid_goes_back_to_the_line_from_the_pit_exit_without_a_swerve() {
    for id in ["bahrain", "monza", "austin", "monaco", "baku"] {
        for side in [-1.0f32, 1.0] {
            let track = Track::named(id).unwrap();
            let ladder = Ladder::new(&track);
            let from = longest_straight(&track) + 60.0;
            let line = track.at(from).line;
            let most = track.half_width - 1.3;
            let d = if side * most - line > 5.0 || line - side * most > 5.0 { side * most } else { continue };
            let mut car = Car::on_grid(&track, from, d);
            car.roll(50.0);
            let (mut across, mut nearest) = (0.0f32, f32::MAX);
            for _ in 0..(3.4 / TICK) as usize {
                let wanted = Controls { throttle: 0.4, ..Controls::default() };
                car.controls = help(&car, &track, &ladder, &Aids::all(), wanted, None);
                car.step(&track);
                let place = track.locate(car.position.x, car.position.z, Some(car.track_index()));
                if track.at(place.s).curvature.abs() > 0.002 {
                    break;
                }
                across = across.max(car.velocity.dot(track.at(place.s).right).abs());
                nearest = nearest.min((place.d - track.at(place.s).line).abs());
            }
            println!("{id} {side} from {d:.1} to {line:.1}: {across:.1} m/s across, {nearest:.1} m left");
            assert!(across < 7.0, "{id} {side} {across}");
            assert!(nearest < 2.5, "{id} {side} {nearest}");
        }
    }
}

#[test]
fn the_steering_aid_leaves_room_to_a_car_alongside() {
    let track = Track::named("bahrain").unwrap();
    let ladder = Ladder::new(&track);
    let from = longest_straight(&track) + 60.0;
    let line = track.at(from).line;
    let kept = line + 4.0;
    let mut car = Car::on_grid(&track, from, line + 7.0);
    car.roll(50.0);
    let mut nearest = f32::MAX;
    for _ in 0..(3.4 / TICK) as usize {
        let wanted = Controls { throttle: 0.4, ..Controls::default() };
        car.controls = help_beside(&car, &track, &ladder, &Aids::all(), wanted, None, (kept, f32::MAX));
        car.step(&track);
        let place = track.locate(car.position.x, car.position.z, Some(car.track_index()));
        nearest = nearest.min(place.d - kept);
    }
    println!("{nearest:.2} m to the room asked for");
    assert!(nearest.abs() < 0.5, "{nearest}");
}

fn pushed(name: &str, s: f32, device: Device, side: f32) -> (Vec<f32>, f32) {
    let track = Track::named(name).unwrap();
    let ladder = Ladder::new(&track);
    let mut car = Car::on_grid(&track, s, track.at(s).line);
    car.aided = true;
    car.roll(55.0);
    let mut hands = apex::driver::Smoother::default();
    let (mut moved, mut widest) = (Vec::new(), 0.0f32);
    for tick in 0..(6.0 / TICK) as usize {
        let steer = if (tick as f32) < 2.0 / TICK { side } else { 0.0 };
        let wanted = hands.advance(Controls { throttle: 1.0, steer, device, ..Default::default() }, TICK);
        car.controls = help(&car, &track, &ladder, &Aids::all(), wanted, None);
        car.step(&track);
        let place = track.locate(car.position.x, car.position.z, Some(car.track_index()));
        widest = widest.max(place.d.abs());
        if tick % 120 == 119 {
            moved.push((place.d - track.at(place.s).line) * side);
        }
    }
    (moved, widest)
}

#[test]
fn the_steering_aid_lets_the_driver_choose_a_side_of_the_road() {
    for name in ["monza", "bahrain", "baku"] {
        let s = longest_straight(&Track::named(name).unwrap()) + 100.0;
        for device in [Device::Keys, Device::Stick] {
            for side in [-1.0, 1.0] {
                let track = Track::named(name).unwrap();
                let (moved, widest) = pushed(name, s, device, side);
                let start = track.at(s).line * side;
                let room = track.half_width - 1.0 - start;
                if room < 2.0 {
                    continue;
                }
                println!("{name} {device:?} {side} room {room:.1} widest {widest:.1} moved {moved:.1?}");
                assert!(moved[1] > (room * 0.5).min(3.5), "{name} {device:?} {side} {moved:?}");
                assert!(moved[3] > room * 0.6, "{name} {device:?} {side} {moved:?} {room}");
                assert!(widest < track.half_width + 0.3, "{name} {device:?} {side} {widest}");
                assert!(moved.last().unwrap().abs() < 2.0, "{name} {device:?} {side} {moved:?}");
            }
        }
    }
}

#[test]
fn the_braking_aid_brakes_later_for_a_driver_who_keeps_to_the_road() {
    let mut game = apex::game::Game::on(Track::named("spielberg").unwrap(), None);
    game.set_aids(Aids::all());
    let (mut seen, mut laps) = (vec![game.aids.trust], Vec::new());
    for _ in 0..60 * 600 {
        let lap = game.timer.lap;
        game.advance(Controls { throttle: 1.0, device: Device::Keys, ..Default::default() }, 1.0 / 60.0);
        if game.timer.lap != lap {
            seen.push(game.aids.trust);
            laps.push(game.timer.last);
        }
        if game.timer.lap == 6 {
            break;
        }
    }
    println!("{seen:?} {laps:?}");
    assert_eq!(seen[1], seen[0], "the way to the line teaches nothing");
    assert!(seen.windows(2).all(|pair| pair[1] >= pair[0]) && seen.last().unwrap() >= &(seen[0] + 12), "{seen:?}");
    assert!(laps.last().unwrap().unwrap() < laps[1].unwrap() - 0.8, "{laps:?}");
}

#[test]
fn the_braking_aid_comes_earlier_again_for_a_driver_who_leaves_the_road() {
    let mut aids = Aids { trust: 40, ..Aids::default() };
    aids.learn(10.0, Some(80.0), 80.0);
    assert_eq!(aids.trust, 32);
    aids.learn(1.5, Some(80.0), 80.0);
    assert_eq!(aids.trust, 32, "a wheel over the edge now and then changes nothing");
    aids.learn(0.0, Some(100.0), 80.0);
    assert_eq!(aids.trust, 32, "a slow lap proves nothing");
    aids.learn(0.0, Some(80.0), 80.0);
    assert_eq!(aids.trust, 36);
    (0..20).for_each(|_| aids.learn(0.0, Some(80.0), 80.0));
    assert_eq!((aids.trust, aids.stage()), (60, apex::assist::STAGES));
    (0..20).for_each(|_| aids.learn(10.0, Some(80.0), 80.0));
    assert_eq!((aids.trust, aids.stage()), (12, 1));
    assert!(Aids { trust: 40, auto: true, ..Aids::all() }.is_like(&Aids::all()) && !Aids::all().is_like(&Aids::none()));
}

#[test]
fn the_braking_aid_gets_careful_again_although_no_lap_was_clean() {
    let mut aids = Aids { trust: 36, ..Aids::default() };
    (0..3).for_each(|_| aids.learn(4.5, None, 80.0));
    assert_eq!(aids.trust, 12);
    aids.learn(0.0, None, 80.0);
    assert_eq!(aids.trust, 12, "a lap that does not count proves nothing");
}

#[test]
fn a_lap_off_the_road_does_not_count_as_the_last_clean_one() {
    let mut timer = apex::driver::LapTimer::new(0.0);
    let lap = |timer: &mut apex::driver::LapTimer, clean: bool| {
        for k in 1..=100 {
            timer.advance((k * 10 % 1000) as f32, 1000.0, 0.5);
            timer.valid &= clean || k == 100;
        }
    };
    lap(&mut timer, true);
    lap(&mut timer, true);
    assert!(timer.clean.is_some_and(|time| (time - 50.0).abs() < 1.0), "{:?}", timer.clean);
    lap(&mut timer, false);
    assert!(timer.last.is_some() && timer.clean.is_none(), "{:?}", timer.clean);
}

#[test]
fn a_better_setup_is_faster_with_the_braking_aid_too() {
    let circuits = ["budapest", "monaco", "barcelona", "silverstone", "spielberg"];
    std::thread::scope(|scope| {
        for name in circuits {
            scope.spawn(move || {
                let track = Track::named(name).unwrap();
                let course = apex::rival::Course::new(&track);
                let right = proven(name).unwrap();
                let setups = [right, Setup { aero: 0, wing: -1.0, ..right }, apex::setup::Kit::default().setups[0], Setup { gearbox: (right.gearbox + 1) % 3, ratio: 1.0, ..right }];
                let told = setups.map(|setup| course.forecast(&setup.tune(), 15.0).lap);
                let driven = setups.map(|setup| {
                    let mut game = apex::game::Game::on(track.clone(), None);
                    game.set_setup(setup);
                    game.set_aids(Aids::default());
                    while game.timer.lap < 3 {
                        let place = track.locate(game.car.position.x, game.car.position.z, Some(game.car.track_index()));
                        game.advance(Controls { throttle: 1.0, device: Device::Stick, ..apex::driver::steer_along(&game.car, &track, &place, 0.0) }, 1.0 / 60.0);
                        assert!(game.time < 400.0, "{name}");
                    }
                    game.timer.last.unwrap()
                });
                println!("{name} told {told:.2?} driven {driven:.2?}");
                for a in 0..setups.len() {
                    for b in 0..setups.len() {
                        assert!(told[b] - told[a] < 0.8 || driven[b] > driven[a] + 0.2, "{name}: setup {b} should be {:.2} s slower than {a} and is {:.2}", told[b] - told[a], driven[b] - driven[a]);
                    }
                }
            });
        }
    });
}

#[test]
fn a_driver_who_does_what_the_brake_call_says_loses_little_and_brakes_once_or_twice_a_corner() {
    use apex::assist::Said;
    use apex::driver::autopilot;
    let lap = |name: &str, brake: bool| {
        let mut game = apex::game::Game::on(Track::named(name).unwrap(), None);
        game.set_aids(Aids { brake, ..Aids::default() });
        let mut late = std::collections::VecDeque::from(vec![false; 12]);
        let (mut presses, mut was, mut outside) = (0, false, 0.0);
        for _ in 0..60 * 260 {
            late.push_back(!brake && matches!(game.cue.said, Said::Press | Said::Hold));
            let foot = late.pop_front().unwrap();
            presses += (foot && !was && game.timer.lap == 2) as usize;
            was = foot;
            let steer = autopilot(&game.car, &game.track).steer;
            game.advance(Controls { throttle: !foot as u8 as f32, brake: foot as u8 as f32, steer, device: Device::Wheel, ..Default::default() }, 1.0 / 60.0);
            let place = game.track.locate(game.car.position.x, game.car.position.z, Some(game.car.track_index()));
            outside += game.track.is_outside(&place) as u8 as f32 / 60.0;
            if game.timer.lap > 2 {
                break;
            }
        }
        (game.timer.last.unwrap_or(f32::MAX), presses, outside)
    };
    std::thread::scope(|scope| {
        for (name, corners) in [("monza", 11), ("silverstone", 18), ("budapest", 14), ("spa", 19)] {
            scope.spawn(move || {
                let ((aided, _, _), (obeyed, presses, outside)) = (lap(name, true), lap(name, false));
                println!("{name} aided {aided:.1} obeyed {obeyed:.1} presses {presses} outside {outside:.1}");
                assert!(obeyed < aided + 2.0 && presses <= corners * 2 && outside < 0.5, "{name} {aided} {obeyed} {presses} {outside}");
            });
        }
    });
}

#[test]
fn the_steering_aid_keeps_the_side_a_short_press_has_chosen() {
    for name in ["monza", "baku"] {
        let track = Track::named(name).unwrap();
        let s = longest_straight(&track) + 100.0;
        let line = track.at(s).line;
        let side = -line.signum();
        for device in [Device::Keys, Device::Stick] {
            for press in [0.1, 0.2, 0.4] {
                let mut game = apex::game::Game::on(track.clone(), None);
                game.set_aids(Aids::all());
                game.car = game.car.placed(&track, s, line + side * 2.0);
                game.car.roll(55.0);
                let moved: Vec<f32> = (0..150).map(|frame| {
                    let steer = if (frame as f32) < press * 60.0 { side } else { 0.0 };
                    game.advance(Controls { throttle: 1.0, steer, device, ..Default::default() }, 1.0 / 60.0);
                    let place = track.locate(game.car.position.x, game.car.position.z, Some(game.car.track_index()));
                    (place.d - track.at(place.s).line) * side - 2.0
                }).collect();
                let (least, last) = (moved.iter().copied().fold(f32::MAX, f32::min), moved[149]);
                println!("{name} {device:?} {press} least {least:.2} last {last:.2}");
                assert!(least > -0.2 && last > -0.2, "{name} {device:?} {press} s: {least} then {last}");
            }
        }
    }
}

#[test]
fn the_word_about_automatic_braking_stays_until_the_braking_begins() {
    use apex::assist::Said;
    use apex::driver::steer_along;
    let mut game = apex::game::Game::on(Track::named("silverstone").unwrap(), None);
    game.set_aids(Aids::default());
    let (mut soon, mut empty, mut gaps, mut stops) = (false, 0, 0, 0);
    while game.timer.lap < 2 && game.time < 200.0 {
        let place = game.track.locate(game.car.position.x, game.car.position.z, Some(game.car.track_index()));
        game.advance(Controls { throttle: 1.0, device: Device::Stick, ..steer_along(&game.car, &game.track, &place, 0.0) }, 1.0 / 60.0);
        if game.is_helping() {
            stops += (soon || empty > 0) as usize;
            gaps += (0 < empty && empty < 15) as usize;
        }
        empty = if game.is_helping() || game.cue.said == Said::Soon { 0 } else if soon { 1 } else if empty > 0 { empty + 1 } else { 0 };
        soon = game.cue.said == Said::Soon && !game.is_helping();
    }
    println!("{stops} announced, {gaps} with a gap");
    assert!(stops > 6 && gaps == 0, "{gaps} of {stops}");
}

#[test]
fn braking_with_a_key_does_not_cook_the_front_tyres() {
    use apex::assist::Said;
    use apex::driver::autopilot;
    let fourth = |name: &str, brake: bool| {
        let mut game = apex::game::Game::on(Track::named(name).unwrap(), None);
        game.set_aids(Aids { brake, ..Aids::default() });
        let mut late = std::collections::VecDeque::from(vec![false; 14]);
        while game.timer.lap < 5 && game.time < 600.0 {
            late.push_back(!brake && matches!(game.cue.said, Said::Press | Said::Hold));
            let foot = late.pop_front().unwrap();
            let steer = autopilot(&game.car, &game.track).steer;
            game.advance(Controls { throttle: !foot as u8 as f32, brake: foot as u8 as f32, steer, device: Device::Keys, ..Default::default() }, 1.0 / 60.0);
        }
        (game.timer.last.unwrap_or(f32::MAX), game.car.tyres.heat[0].max(game.car.tyres.heat[1]))
    };
    std::thread::scope(|scope| {
        for name in ["shanghai", "madrid"] {
            scope.spawn(move || {
                let ((aided, _), (obeyed, heat)) = (fourth(name, true), fourth(name, false));
                println!("{name} aided {aided:.1} obeyed {obeyed:.1} front {heat:.0}");
                assert!(obeyed < aided + 2.0 && heat < 116.0, "{name} {aided} {obeyed} {heat}");
            });
        }
    });
}

#[test]
fn a_stick_pushed_all_the_way_still_turns_the_car_fully_on_hot_rear_tyres() {
    let track = Track::named("monza").unwrap();
    let ladder = Ladder::new(&track);
    let wanted = Controls { throttle: 0.5, steer: 1.0, device: Device::Stick, ..Default::default() };
    for speed in [35.0, 50.0, 65.0] {
        let given = |heat: f32, turning: f32| {
            let mut car = Car::on_grid(&track, 200.0, 0.0);
            car.roll(speed);
            car.spin.y = -turning;
            car.tyres.heat = [90.0, 90.0, heat, heat];
            help_beside(&car, &track, &ladder, &Aids { brake: false, ..Aids::default() }, wanted, None, apex::assist::FREE).steer
        };
        let turning = apex::driver::bend_for(1.0, speed) * speed;
        let (cool, hot) = (given(90.0, turning), given(135.0, turning));
        println!("{speed} m/s turning {turning:.2}: cool {cool:.3} hot {hot:.3}");
        assert!(hot > cool * 0.95, "{speed} m/s: {hot} on hot tyres, {cool} on cool ones");
    }
}
