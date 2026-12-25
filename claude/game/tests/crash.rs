use apex::game::Game;
use apex::sim::{Car, Controls, Device, TICK};
use apex::track::Track;
use glam::{Quat, Vec3};

fn struck(track: &Track, s: f32, side: f32, speed: f32, angle: f32) -> (f32, f32, f32) {
    let place = track.at(s);
    let edge = place.barrier[(side > 0.0) as usize] * side;
    let mut car = Car::on_grid(track, s, edge - side * 4.0);
    car.rotation = Quat::from_rotation_y(-angle * side) * car.rotation;
    car.roll(speed);
    let (mut spin, mut fastest, mut highest) = (0.0f32, 0.0f32, 0.0f32);
    let start = car.position.y;
    for _ in 0..(3.0 / TICK) as usize {
        car.controls = Controls { brake: 1.0, ..Default::default() };
        car.step(track);
        spin = spin.max(car.spin.length());
        fastest = fastest.max(car.velocity.length());
        highest = highest.max(car.position.y - start);
        assert!(car.position.is_finite() && car.velocity.is_finite() && car.spin.is_finite());
    }
    (spin, fastest, highest)
}

#[test]
fn a_car_that_hits_a_wall_does_not_spin_like_a_top() {
    std::thread::scope(|scope| {
        for id in ["monza", "monaco", "spa", "aurora_speedway"] {
            scope.spawn(move || {
                let track = Track::named(id).unwrap();
                let mut worst = (0.0f32, String::new());
                for k in 0..24 {
                    for (speed, angle) in [(45.0, 0.35), (43.0, 0.9), (70.0, 0.25), (25.0, 1.3)] {
                        let s = track.length * (k as f32 + 0.5) / 24.0;
                        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                        let (spin, fastest, highest) = struck(&track, s, side, speed, angle);
                        assert!(fastest < speed + 6.0, "{id} {s} {speed} {angle}: {fastest}");
                        assert!(highest < 14.0, "{id} {s} {highest}");
                        if spin > worst.0 {
                            worst = (spin, format!("{id} s{s:.0} speed {speed} angle {angle}"));
                        }
                    }
                }
                println!("{worst:?}");
                assert!(worst.0 < 9.0, "{worst:?}");
            });
        }
    });
}

#[test]
fn a_wall_that_closes_in_stops_a_car_instead_of_launching_it() {
    let track = Track::named("spielberg").unwrap();
    let narrowing = |s: f32, side: usize| track.at(s).barrier[side] - track.at(s + 6.0).barrier[side];
    let steps = (track.length / 2.0) as usize;
    let mut seen = 0;
    for side in 0..2 {
        for k in (0..steps).filter(|k| narrowing(*k as f32 * 2.0, side) > 8.0) {
            let s = k as f32 * 2.0;
            let sign = if side == 1 { 1.0 } else { -1.0 };
            let mut car = Car::on_grid(&track, s - 30.0, sign * (track.at(s + 6.0).barrier[side] + 4.0).min(track.at(s - 30.0).barrier[side] - 2.0));
            car.roll(50.0);
            let from = car.position.y;
            let (mut fastest, mut highest) = (0.0f32, 0.0f32);
            for _ in 0..(2.0 / TICK) as usize {
                car.step(&track);
                fastest = fastest.max(car.velocity.length());
                highest = highest.max(car.position.y - from);
            }
            println!("side {side} s {s} fastest {fastest:.1} highest {highest:.1}");
            assert!(fastest < 58.0 && highest < 6.0, "side {side} s {s}: {fastest} {highest}");
            seen += 1;
        }
    }
    assert!(seen > 0);
}

#[test]
fn holding_the_brake_at_a_standstill_backs_the_car_up() {
    let mut game = Game::on(Track::aurora(), Some(100.0));
    let forward = game.car.forward();
    let from = game.car.position;
    let run = |game: &mut Game, controls: Controls, seconds: f32| {
        for _ in 0..(seconds * 60.0) as usize {
            game.advance(controls, 1.0 / 60.0);
        }
        (game.car.position - from).dot(forward)
    };
    let brake = Controls { brake: 1.0, ..Default::default() };
    assert!(run(&mut game, brake, 0.3).abs() < 0.2);
    let back = run(&mut game, brake, 4.0);
    let speed = game.car.velocity.dot(forward);
    println!("{back} {speed}");
    assert!(back < -5.0 && speed < -2.0 && speed > -8.0);
    assert!(game.car.backing());
    run(&mut game, Controls { throttle: 1.0, ..Default::default() }, 3.0);
    assert!(game.car.velocity.dot(forward) > 5.0 && !game.car.backing());
}

#[test]
fn braking_hard_from_speed_never_selects_reverse_at_once() {
    let mut game = Game::on(Track::aurora(), Some(100.0));
    game.car.roll(20.0);
    let forward = game.car.forward();
    let mut slowest = 20.0f32;
    for _ in 0..90 {
        game.advance(Controls { brake: 1.0, ..Default::default() }, 1.0 / 60.0);
        slowest = slowest.min(game.car.velocity.dot(forward));
    }
    assert!(slowest > -0.5, "{slowest}");
}

#[test]
fn nothing_becomes_infinite_when_a_car_is_never_rescued() {
    std::thread::scope(|scope| {
        for id in ["spa", "interlagos", "austin", "spielberg"] {
            scope.spawn(move || {
                let track = Track::named(id).unwrap();
                let mut car = Car::on_grid(&track, 50.0, 0.0);
                let mut random = 7u32;
                let mut held = Controls::default();
                for tick in 0..(150.0 / TICK) as usize {
                    if tick % 120 == 0 {
                        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        let steer = (random >> 20) as f32 / 2048.0 - 1.0;
                        held = Controls { throttle: 1.0, steer: steer * 0.6, boost: true, ..Default::default() };
                    }
                    car.controls = held;
                    car.step(&track);
                    assert!(car.position.is_finite() && car.velocity.length() < 130.0, "{id} {:?} {:?}", car.position, car.velocity);
                }
                assert_ne!(car.position, Vec3::ZERO);
            });
        }
    });
}

fn slid(track: &Track, s: f32, d: f32, turn: f32, speed: f32) -> (f32, bool) {
    let mut car = Car::on_grid(track, s, d);
    car.aided = true;
    car.roll(speed);
    let turned = Quat::from_axis_angle(car.up(), turn);
    car.rotation = (turned * car.rotation).normalize();
    car.velocity = turned * car.velocity;
    let mut moved = 0.0f32;
    for tick in 0..(4.0 / TICK) as usize {
        car.controls = Controls { throttle: if tick < 480 { 0.6 } else { 0.0 }, brake: if tick > 480 { 1.0 } else { 0.0 }, device: Device::Stick, ..Default::default() };
        let (before, speed) = (car.position, car.velocity.length());
        car.step(track);
        let extra = before.distance(car.position) - speed.max(car.velocity.length()) * TICK;
        moved += if extra > 0.3 { extra } else { 0.0 };
        if car.needs_rescue() {
            return (moved, true);
        }
    }
    (moved, false)
}

#[test]
fn a_car_in_the_run_off_is_never_thrown_across_it() {
    std::thread::scope(|scope| {
        for id in ["singapore", "austin", "spielberg", "baku"] {
            scope.spawn(move || {
                let track = Track::named(id).unwrap();
                let (mut thrown, mut tipped) = (Vec::new(), 0);
                for k in 0..(track.length / 15.0) as usize {
                    for d in [-0.6, 0.6] {
                        for turn in [-0.9, -0.5, -0.25, 0.25, 0.5, 0.9] {
                            for speed in [30.0, 55.0] {
                                let (moved, rescued) = slid(&track, k as f32 * 15.0, d * track.half_width, turn, speed);
                                tipped += rescued as usize;
                                if moved > 2.0 {
                                    thrown.push((k * 15, moved));
                                }
                            }
                        }
                    }
                }
                println!("{id} thrown {} {:?} tipped {tipped}", thrown.len(), &thrown[..thrown.len().min(5)]);
                assert!(thrown.is_empty() && tipped == 0, "{id} {} {tipped}", thrown.len());
            });
        }
    });
}

#[test]
fn the_wall_of_a_banked_corner_does_not_launch_a_car() {
    std::thread::scope(|scope| {
        for (id, spots) in [("jeddah", [2364.0, 2388.0]), ("zandvoort", [732.0, 768.0]), ("madrid", [2454.0, 2490.0])] {
            scope.spawn(move || {
                let track = Track::named(id).unwrap();
                let mut tipped = 0;
                for s in spots {
                    let (low, high) = track.bounds(s, 0.0);
                    for turn in [0.1, 0.3, 0.6, 0.9, 1.2f32].into_iter().flat_map(|turn| [turn, -turn]) {
                        for share in [0.1, 0.5, 0.9] {
                            for speed in [15.0, 25.0, 50.0, 65.0] {
                                tipped += slid(&track, s, low + 1.4 + (high - low - 2.8) * share, turn, speed).1 as usize;
                            }
                        }
                    }
                }
                assert_eq!(tipped, 0, "{id}");
            });
        }
    });
}
