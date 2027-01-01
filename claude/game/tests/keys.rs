use apex::assist::{help, Aids};
use apex::driver::{steer_for, LapTimer, Smoother};
use apex::rival::Ladder;
use apex::sim::{Car, Controls, Device, TICK};
use apex::track::Track;
use std::collections::VecDeque;

const LATE: usize = 48;

struct Run {
    lap: Option<f32>,
    outside: f32,
    hardest: f32,
    weave: f32,
    spun: bool,
}

fn typist(name: &str, aids: Aids, sight: Option<f32>) -> Run {
    human(name, aids, sight, LATE, None)
}

fn human(name: &str, aids: Aids, sight: Option<f32>, late: usize, thumb: Option<[f32; 2]>) -> Run {
    let track = Track::named(name).unwrap();
    let ladder = Ladder::new(&track);
    let start = track.length - 200.0;
    let mut car = Car::on_grid(&track, start, 0.0);
    car.aided = aids.grip;
    let (mut timer, mut smoother) = (LapTimer::new(start), Smoother::default());
    let mut run = Run { lap: None, outside: 0.0, hardest: 0.0, weave: 0.0, spun: false };
    let mut late = VecDeque::from(vec![[0.0f32; 3]; late]);
    let (mut straight, mut swing) = (0.0f32, 0.0f32);
    for tick in 0..(240.0 / TICK) as usize {
        let place = track.locate(car.position.x, car.position.z, Some(car.track_index()));
        let speed = car.velocity.length();
        let ahead = track.at(place.s + 8.0 + speed * 0.45);
        let to = ahead.pos + ahead.right * ahead.line - car.position;
        let side = to.dot(car.rotation * glam::Vec3::X) / to.length();
        let safe = match sight {
            Some(sight) => {
                let bend = (0..=(sight * 10.0) as usize).map(|k| track.at(place.s + speed * 0.1 * k as f32).curvature.abs()).fold(0.0, f32::max);
                if bend > 0.004 { (22.0 / bend).sqrt() } else { f32::MAX }
            }
            None => [0.3, 0.6].map(|away| ladder.speed(place.s + speed * away, 0.86)).into_iter().fold(f32::MAX, f32::min),
        };
        late.push_back([side, (speed < safe) as u8 as f32, (speed > safe + 3.0) as u8 as f32]);
        let [side, throttle, brake] = late.pop_front().unwrap();
        let key = if side.abs() < 0.03 { 0.0 } else { side.signum() };
        let shake = (tick as f32 * TICK * 5.3).sin() * 0.5 + (tick as f32 * TICK * 8.9 + 1.0).sin() * 0.5;
        let (steer, device) = match thumb {
            Some([gain, jerk]) => ((steer_for(2.0 * side / (8.0 + speed * 0.45), speed) * gain + shake * jerk).clamp(-1.0, 1.0), Device::Stick),
            None => (key, Device::Keys),
        };
        run.spun |= car.forward().dot(track.at(place.s).tangent) < 0.2;
        let wanted = smoother.advance(Controls { throttle, brake, steer, device, ..Default::default() }, TICK);
        car.controls = help(&car, &track, &ladder, &aids, wanted, None);
        car.step(&track);
        run.hardest = run.hardest.max(car.impact);
        run.outside += if track.is_outside(&place) { TICK } else { 0.0 };
        if track.at(place.s).curvature.abs() < 0.0008 && speed > 40.0 {
            straight += TICK;
            swing += (car.spin.y).abs() * TICK;
        }
        timer.advance(track.locate(car.position.x, car.position.z, Some(car.track_index())).s, track.length, TICK);
        if timer.lap == 2 {
            run.lap = timer.last;
            break;
        }
    }
    run.weave = swing / straight.max(1.0);
    run
}

#[test]
fn a_newcomer_who_sees_the_corner_too_late_stays_off_the_walls_as_the_game_is_set_up() {
    let names = ["monza", "spielberg", "monaco", "singapore"];
    let runs: Vec<_> = std::thread::scope(|scope| {
        let jobs: Vec<_> = names.iter().map(|name| scope.spawn(move || typist(name, Aids::default(), Some(0.6)))).collect();
        jobs.into_iter().map(|job| job.join().unwrap()).collect()
    });
    for (name, run) in names.iter().zip(&runs) {
        println!("{name} {:?} outside {:.1} hardest {:.1}", run.lap, run.outside, run.hardest);
    }
    for (name, run) in names.iter().zip(&runs) {
        assert!(run.lap.is_some() && run.hardest < 1.0 && run.outside < 1.0, "{name} outside {:.1} hardest {:.1}", run.outside, run.hardest);
    }
}

#[test]
fn the_keyboard_aid_keeps_a_late_typist_on_the_road() {
    let names = ["monza", "spielberg", "silverstone"];
    let runs: Vec<_> = std::thread::scope(|scope| {
        let jobs: Vec<_> = names.iter().map(|name| scope.spawn(move || [true, false].map(|keys| typist(name, Aids { keys, brake: false, ..Aids::default() }, None)))).collect();
        jobs.into_iter().map(|job| job.join().unwrap()).collect()
    });
    for (name, [helped, alone]) in names.iter().zip(&runs) {
        for (label, run) in [("helped", helped), ("alone", alone)] {
            println!("{name} {label} {:?} outside {:.1} hardest {:.1} weave {:.3}", run.lap, run.outside, run.hardest, run.weave);
        }
    }
    for (name, [helped, alone]) in names.iter().zip(&runs) {
        assert!(helped.lap.is_some() && helped.hardest < 3.0, "{name} did not get around");
        assert!(helped.outside < alone.outside * 0.4 + 0.5, "{name} outside {:.1} against {:.1}", helped.outside, alone.outside);
        assert!(helped.weave < 0.12, "{name} weaves {:.3}", helped.weave);
        assert!(alone.weave == 0.0 || helped.weave < alone.weave * 0.6, "{name} weaves {:.3} against {:.3}", helped.weave, alone.weave);
    }
}

#[test]
fn a_held_key_moves_the_car_across_and_letting_go_straightens_it() {
    let track = Track::named("monza").unwrap();
    let ladder = Ladder::new(&track);
    for speed in [25.0, 50.0, 80.0] {
        for key in [-1.0, 1.0] {
            let mut car = Car::on_grid(&track, 150.0, 0.0);
            car.aided = true;
            car.velocity = car.forward() * speed;
            let mut smoother = Smoother::default();
            let at = |car: &Car| track.locate(car.position.x, car.position.z, Some(car.track_index()));
            let before = at(&car).d;
            let mut drive = |car: &mut Car, steer: f32, seconds: f32| {
                for _ in 0..(seconds / TICK) as usize {
                    let wanted = smoother.advance(Controls { throttle: 0.5, steer, ..Default::default() }, TICK);
                    car.controls = help(car, &track, &ladder, &Aids::default(), wanted, None);
                    car.step(&track);
                }
            };
            drive(&mut car, key, 1.0);
            let moved = (at(&car).d - before) * key;
            drive(&mut car, 0.0, 0.8);
            let (rest, heading) = (at(&car), car.forward().dot(track.at(at(&car).s).right));
            println!("{speed} m/s key {key}: {moved:.2} m across, heading {heading:.3} after, {:.2} m in all", (rest.d - before) * key);
            assert!(moved > 1.2, "{moved}");
            assert!(heading.abs() < 0.03, "{heading}");
        }
    }
}

#[test]
fn the_steering_correction_leaves_wheels_alone_and_can_be_switched_off() {
    let track = Track::named("monza").unwrap();
    let ladder = Ladder::new(&track);
    let mut car = Car::on_grid(&track, 300.0, 1.0);
    car.velocity = car.forward() * 60.0;
    for (device, keys) in [(Device::Stick, false), (Device::Wheel, true), (Device::Wheel, false)] {
        let wanted = Controls { steer: 0.4, throttle: 1.0, device, ..Default::default() };
        assert_eq!(help(&car, &track, &ladder, &Aids { keys, ..Aids::default() }, wanted, None).steer, 0.4);
    }
}

#[test]
fn the_keyboard_aid_catches_a_tail_that_steps_out_however_late_the_hands_are() {
    std::thread::scope(|scope| {
        for name in ["monza", "spielberg"] {
            for late in [45, 48, 51, 54] {
                scope.spawn(move || {
                    let run = human(name, Aids { keys: true, brake: false, ..Aids::default() }, None, late, None);
                    assert!(run.lap.is_some() && run.hardest < 3.0, "{name} {late} {:?} hardest {:.1}", run.lap, run.hardest);
                });
            }
        }
    });
}

#[test]
fn a_pad_in_slow_and_shaky_hands_stays_on_the_road_as_the_game_is_set_up() {
    std::thread::scope(|scope| {
        for name in ["monza", "spielberg", "spa", "suzuka"] {
            for thumb in [[0.6, 0.08], [0.8, 0.2], [1.0, 0.08]] {
                scope.spawn(move || {
                    let run = human(name, Aids::default(), None, LATE, Some(thumb));
                    println!("{name} {thumb:?} {:?} outside {:.1} hardest {:.1} weave {:.3}", run.lap, run.outside, run.hardest, run.weave);
                    assert!(run.lap.is_some() && !run.spun && run.hardest < 3.0 && run.outside < 4.0, "{name} {thumb:?} {:?} outside {:.1} hardest {:.1}", run.lap, run.outside, run.hardest);
                });
            }
        }
    });
}

#[test]
fn a_full_stick_still_turns_as_hard_as_the_tyres_allow() {
    let track = Track::named("bahrain").unwrap();
    let ladder = Ladder::new(&track);
    for speed in [20.0, 45.0, 75.0] {
        let turned = [true, false].map(|keys| {
            let mut car = Car::on_grid(&track, 200.0, 0.0);
            car.aided = true;
            car.velocity = car.forward() * speed;
            let before = car.velocity.normalize();
            for _ in 0..(0.7 / TICK) as usize {
                let wanted = Controls { throttle: 0.3, steer: 1.0, device: Device::Stick, ..Default::default() };
                car.controls = help(&car, &track, &ladder, &Aids { keys, brake: false, ..Aids::default() }, wanted, None);
                car.step(&track);
            }
            car.velocity.normalize().angle_between(before).to_degrees()
        });
        println!("{speed} m/s: {turned:?} degrees in 0.7 s");
        assert!(turned[0] > turned[1] * 0.9, "{turned:?}");
    }
}

#[test]
fn a_car_hardly_drifts_on_after_the_key_is_let_go() {
    let track = Track::named("monza").unwrap();
    let ladder = Ladder::new(&track);
    for speed in [25.0, 50.0, 80.0] {
        for held in [0.1, 0.15, 0.3, 0.6, 1.0] {
            let mut car = Car::on_grid(&track, 150.0, 0.0);
            car.aided = true;
            car.velocity = car.forward() * speed;
            let mut smoother = Smoother::default();
            let at = |car: &Car| track.locate(car.position.x, car.position.z, Some(car.track_index())).d;
            let before = at(&car);
            let mut drive = |car: &mut Car, steer: f32, seconds: f32| {
                for _ in 0..(seconds / TICK) as usize {
                    let wanted = smoother.advance(Controls { throttle: 0.5, steer, ..Default::default() }, TICK);
                    car.controls = help(car, &track, &ladder, &Aids::default(), wanted, None);
                    car.step(&track);
                }
            };
            drive(&mut car, 1.0, held);
            let released = at(&car) - before;
            drive(&mut car, 0.0, 1.5);
            let whole = at(&car) - before;
            println!("{speed} m/s, {held} s: {released:.2} m and {:.2} m more", whole - released);
            assert!(whole > held && whole - released < 1.0, "{speed} m/s, {held} s: {released:.2} m and {:.2} m more", whole - released);
        }
    }
}

#[test]
fn a_held_key_leaves_the_car_at_the_edge_of_the_road() {
    let track = Track::named("monza").unwrap();
    let ladder = Ladder::new(&track);
    for key in [-1.0, 1.0] {
        let mut car = Car::on_grid(&track, 150.0, 0.0);
        car.aided = true;
        car.velocity = car.forward() * 60.0;
        let mut smoother = Smoother::default();
        for _ in 0..(5.0 / TICK) as usize {
            let wanted = smoother.advance(Controls { throttle: 0.4, steer: key, ..Default::default() }, TICK);
            car.controls = help(&car, &track, &ladder, &Aids::default(), wanted, None);
            car.step(&track);
            let place = track.locate(car.position.x, car.position.z, Some(car.track_index()));
            assert!(!track.is_outside(&place), "{key}: {:.1} m at {:.0} m", place.d, place.s);
        }
        let place = track.locate(car.position.x, car.position.z, Some(car.track_index()));
        assert!(place.d * key > track.half_width - 1.5, "{key}: {:.1}", place.d);
    }
}

#[test]
fn a_slow_typist_keeps_every_circuit_clean_as_the_game_is_set_up() {
    let names = ["monaco", "suzuka", "spa", "austin", "silverstone", "barcelona", "singapore", "monza"];
    let runs: Vec<_> = std::thread::scope(|scope| {
        let jobs: Vec<_> = names.iter().map(|name| scope.spawn(move || typist(name, Aids::default(), None))).collect();
        jobs.into_iter().map(|job| job.join().unwrap()).collect()
    });
    for (name, run) in names.iter().zip(&runs) {
        println!("{name} {:?} outside {:.1} hardest {:.1}", run.lap, run.outside, run.hardest);
    }
    for (name, run) in names.iter().zip(&runs) {
        assert!(run.lap.is_some() && run.hardest < 1.0 && run.outside < 0.1, "{name} outside {:.1} hardest {:.1}", run.outside, run.hardest);
    }
}

#[test]
fn a_keyboard_car_needs_its_driver_in_the_corners_unless_asked_to_steer_itself() {
    let gone = |name: &str, lead: u32| {
        let mut game = apex::game::Game::on(Track::named(name).unwrap(), None);
        game.set_aids(Aids { lead, ..Aids::default() });
        (0..60 * 100).any(|_| {
            game.advance(Controls { throttle: 1.0, ..Default::default() }, 1.0 / 60.0);
            let place = game.track.locate(game.car.position.x, game.car.position.z, Some(game.car.track_index()));
            game.track.is_outside(&place)
        })
    };
    std::thread::scope(|scope| {
        for name in ["monza", "silverstone", "spa", "suzuka", "zandvoort", "melbourne"] {
            scope.spawn(move || {
                assert!(gone(name, 0) && gone(name, 1), "{name} drives itself");
                assert!(!gone(name, 2), "{name} leaves the road although asked to follow it");
            });
        }
    });
}

#[test]
fn the_pits_can_be_entered_with_the_keys_alone() {
    std::thread::scope(|scope| {
        for name in ["monza", "budapest", "suzuka", "melbourne", "austin", "interlagos"] {
            scope.spawn(move || {
                let mut game = apex::game::Game::on(Track::named(name).unwrap(), None);
                game.set_aids(Aids { pits: false, ..Aids::default() });
                game.begin(2, 15.0, 10, 5, false);
                while game.race.as_ref().unwrap().phase() != apex::race::Phase::Green {
                    if game.race.as_ref().unwrap().waiting().is_some() {
                        game.proceed();
                    }
                    game.advance(Controls { throttle: 1.0, ..Default::default() }, 1.0 / 60.0);
                }
                let lane = game.track.lane.unwrap();
                let from = lane.at(-200.0);
                game.put(from, game.track.at(from).line, 45.0);
                let entered = (0..60 * 30).any(|_| {
                    let place = game.track.locate(game.car.position.x, game.car.position.z, Some(game.car.track_index()));
                    let (along, speed) = (lane.along(place.s), game.car.velocity.length());
                    let wanted = if along > -150.0 { lane.speed(along, None) } else { 60.0 };
                    let steer = if along > -120.0 { lane.sign() } else { 0.0 };
                    game.advance(Controls { throttle: (speed < wanted) as u8 as f32, brake: (speed > wanted + 0.5) as u8 as f32, steer, ..Default::default() }, 1.0 / 60.0);
                    lane.encloses(place.s, place.d)
                });
                assert!(entered, "{name} cannot be entered");
            });
        }
    });
}

#[test]
fn a_pad_in_slow_hands_is_held_at_the_edge_at_speed_but_does_not_steer_itself() {
    let track = Track::named("spa").unwrap();
    let ladder = Ladder::new(&track);
    let widest = |keys: bool| {
        let mut car = Car::on_grid(&track, 1500.0, 0.0);
        car.aided = true;
        car.roll(80.0);
        let mut widest = 0.0f32;
        for tick in 0..(3.0 / TICK) as usize {
            let steer = if (tick as f32) * TICK < 0.35 { 0.25 } else { 0.0 };
            let wanted = Controls { throttle: 0.6, steer, device: Device::Stick, ..Default::default() };
            car.controls = help(&car, &track, &ladder, &Aids { keys, ..Aids::default() }, wanted, None);
            car.step(&track);
            widest = widest.max(track.locate(car.position.x, car.position.z, Some(car.track_index())).d.abs());
        }
        widest
    };
    let (helped, alone) = (widest(true), widest(false));
    println!("helped {helped:.1} alone {alone:.1} of {:.1}", track.half_width);
    assert!(helped < track.half_width + 0.9 && alone > track.half_width + 1.5, "{helped} against {alone}");
    let mut game = apex::game::Game::on(Track::named("monza").unwrap(), None);
    assert!((0..60 * 60).any(|_| {
        game.advance(Controls { throttle: 1.0, device: Device::Stick, ..Default::default() }, 1.0 / 60.0);
        let place = game.track.locate(game.car.position.x, game.car.position.z, Some(game.car.track_index()));
        game.track.is_outside(&place)
    }), "nobody steered");
}

#[test]
fn tapping_keys_in_the_rain_neither_cooks_the_rear_tyres_nor_spins_the_car() {
    use apex::driver::steer_along;
    use apex::weather::Sky;
    std::thread::scope(|scope| {
        for name in ["monza", "spa", "lusail"] {
            scope.spawn(move || {
                let mut game = apex::game::Game::on(Track::named(name).unwrap(), None);
                game.set_aids(Aids { trust: 36, ..Aids::default() });
                game.sky = Sky::Rain;
                game.begin(2, 0.0, 7, 5, false);
                let mut late = std::collections::VecDeque::from(vec![0.0f32; 16]);
                let (mut hottest, mut spins, mut key) = (0.0f32, 0, 0.0);
                while game.time < 1500.0 {
                    let race = game.race.as_ref().unwrap();
                    let own = &race.racers[race.player.unwrap()];
                    if own.finish.is_some() {
                        break;
                    }
                    let green = race.phase() == apex::race::Phase::Green;
                    if race.waiting().is_some() {
                        game.proceed();
                    }
                    let place = game.track.locate(game.car.position.x, game.car.position.z, Some(game.car.track_index()));
                    let wanted = steer_along(&game.car, &game.track, &place, 1.2 * (game.time * 1.3).sin()).steer;
                    late.push_back(if wanted.abs() > if key == 0.0 { 0.05 } else { 0.015 } { wanted.signum() } else { 0.0 });
                    key = late.pop_front().unwrap();
                    game.advance(Controls { throttle: 1.0, steer: key, device: Device::Keys, ..Default::default() }, 1.0 / 60.0);
                    if !green {
                        continue;
                    }
                    hottest = hottest.max(game.car.tyres.heat[2]).max(game.car.tyres.heat[3]);
                    spins += (game.car.forward().dot(game.track.at(place.s).tangent) < 0.3) as usize;
                }
                println!("{name} rear {hottest:.0} spinning {spins} life {:.2}", game.car.tyres.life());
                assert!(hottest < 135.0 && spins == 0, "{name}: rear {hottest}, {spins} frames sideways");
            });
        }
    });
}

#[test]
fn a_long_dry_race_on_keys_or_a_pad_does_not_end_in_spins_on_overheated_rear_tyres() {
    use apex::driver::steer_along;
    use apex::weather::Sky;
    std::thread::scope(|scope| {
        for (name, device, seed, delay) in [("austin", Device::Keys, 5, 16), ("lusail", Device::Keys, 5, 16), ("lusail", Device::Stick, 6, 10)] {
            scope.spawn(move || {
                let mut game = apex::game::Game::on(Track::named(name).unwrap(), None);
                game.set_aids(Aids { trust: 36, ..Aids::default() });
                game.sky = Sky::Dry;
                game.begin(2, 0.0, 14, seed, false);
                let mut late = std::collections::VecDeque::from(vec![0.0f32; delay]);
                let (mut hottest, mut spins, mut key) = (0.0f32, 0, 0.0);
                while game.time < 2600.0 {
                    let race = game.race.as_ref().unwrap();
                    let own = &race.racers[race.player.unwrap()];
                    if own.finish.is_some() {
                        break;
                    }
                    let green = race.phase() == apex::race::Phase::Green;
                    let due = own.lap(game.track.length) == 6 && own.stops == 0 && own.call.is_none() && !own.pitting && own.service.is_none();
                    if race.waiting().is_some() {
                        game.proceed();
                    }
                    if due {
                        game.call_pit();
                    }
                    let place = game.track.locate(game.car.position.x, game.car.position.z, Some(game.car.track_index()));
                    let wanted = steer_along(&game.car, &game.track, &place, 1.2 * ((game.time + seed as f32) * 1.3).sin()).steer;
                    let pressed = if device == Device::Stick {
                        (wanted * 1.5).clamp(-1.0, 1.0)
                    } else if wanted.abs() > if key == 0.0 { 0.05 } else { 0.015 } {
                        wanted.signum()
                    } else {
                        0.0
                    };
                    late.push_back(pressed);
                    key = late.pop_front().unwrap();
                    game.advance(Controls { throttle: 1.0, steer: key, device, ..Default::default() }, 1.0 / 60.0);
                    if !green {
                        continue;
                    }
                    hottest = hottest.max(game.car.tyres.heat[2]).max(game.car.tyres.heat[3]);
                    spins += (game.car.forward().dot(game.track.at(place.s).tangent) < 0.3) as usize;
                }
                let race = game.race.as_ref().unwrap();
                let own = &race.racers[race.player.unwrap()];
                println!("{name} {device:?} rear {hottest:.0} sideways {spins} stops {} finish {:?}", own.stops, own.finish);
                assert!(own.finish.is_some() && own.stops > 0, "{name}: finish {:?} stops {}", own.finish, own.stops);
                assert!(hottest < 145.0 && spins == 0, "{name}: rear {hottest}, {spins} frames sideways");
            });
        }
    });
}
