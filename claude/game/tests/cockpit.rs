use apex::cockpit::{self, Kind, Layout, Readout, FORE_ARM, UPPER_ARM};
use apex::driver::LapTimer;
use apex::game::{Game, View};
use apex::sim::{Car, Controls, Device, MAX_RPM, MAX_STEER, TICK};
use apex::track::Track;
use glam::{Mat4, Vec3};

fn seen(game: &Game, local: Vec3) -> Option<(f32, f32)> {
    let camera = game.camera();
    let forward = (camera.target - camera.eye).normalize();
    let matrix = Mat4::perspective_infinite_reverse_rh(camera.fov, 16.0 / 9.0, 0.1) * Mat4::look_to_rh(camera.eye, forward, camera.up);
    let clip = matrix * game.car_view().body.transform_point3(local).extend(1.0);
    (clip.w > 0.1).then(|| (clip.x / clip.w, clip.y / clip.w))
}

#[test]
fn wheel_turns_the_way_the_car_steers() {
    let top = |steer: f32| cockpit::pose(cockpit::turn(steer)).wheel.transform_point3(Vec3::new(0.0, 0.06, 0.0)).x;
    assert!(top(MAX_STEER) > 0.03);
    assert!(top(-MAX_STEER) < -0.03);
    assert!(top(0.0).abs() < 1e-5);
}

#[test]
fn small_corrections_are_visible_and_never_run_backwards() {
    let turns: Vec<f32> = (-50..=50).map(|k| cockpit::turn(MAX_STEER * k as f32 / 50.0)).collect();
    assert!(turns.windows(2).all(|pair| pair[1] > pair[0]));
    assert!(cockpit::turn(MAX_STEER * 0.125) > 0.45);
}

#[test]
fn hands_and_arms_stay_joined_at_every_angle() {
    for step in -20..=20 {
        let pose = cockpit::pose(cockpit::turn(MAX_STEER * step as f32 / 20.0));
        for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
            let wrist = cockpit::wrist() * Vec3::new(side, 1.0, 1.0);
            let held = pose.wheel.transform_point3(wrist);
            let [upper, fore] = [pose.arms[k * 2], pose.arms[k * 2 + 1]];
            let elbow = upper.transform_point3(Vec3::new(0.0, 0.0, -UPPER_ARM));
            assert!(elbow.distance(fore.transform_point3(Vec3::ZERO)) < 1e-3, "elbow {step} {side}");
            assert!(held.distance(fore.transform_point3(Vec3::new(0.0, 0.0, -FORE_ARM))) < 1e-3, "wrist {step} {side}");
            assert!((upper.determinant() - 1.0).abs() < 1e-3 && (fore.determinant() - 1.0).abs() < 1e-3);
        }
    }
}

#[test]
fn elbows_fit_inside_the_cockpit() {
    let pose = cockpit::pose(0.0);
    for arm in [1, 3] {
        let elbow = pose.arms[arm].transform_point3(Vec3::ZERO);
        assert!(elbow.x.abs() < 0.23 && elbow.y > 0.27 && elbow.y < 0.50, "{elbow}");
    }
}

#[test]
fn driver_sees_the_wheel_the_mirrors_and_the_road() {
    let mut game = Game::new(Some(400.0));
    game.view = View::Cockpit;
    let wheel = cockpit::pose(0.0).wheel;
    for corner in [Vec3::new(-0.13, 0.07, 0.0), Vec3::new(0.13, 0.07, 0.0), Vec3::new(-0.05, -0.03, 0.02), Vec3::new(0.05, -0.03, 0.02)] {
        let (x, y) = seen(&game, wheel.transform_point3(corner)).expect("in front of the eye");
        assert!(x.abs() < 0.6 && y > -1.0 && y < -0.1, "{corner} at {x} {y}");
    }
    for side in [-1.0, 1.0] {
        let (x, y) = seen(&game, cockpit::MIRROR * Vec3::new(side, 1.0, 1.0)).expect("in front of the eye");
        assert!(x.abs() > 0.5 && x.abs() < 0.93 && y.abs() < 0.6, "mirror at {x} {y}");
    }
    let (_, horizon) = seen(&game, Vec3::new(0.0, 0.7, -200.0)).unwrap();
    assert!((0.0..0.45).contains(&horizon), "{horizon}");
}

#[test]
fn shown_wheel_follows_the_steering_input() {
    let mut game = Game::new(Some(400.0));
    let still = game.car_view().turn;
    for _ in 0..30 {
        game.advance(Controls { steer: 1.0, device: Device::Wheel, ..Default::default() }, TICK * 4.0);
    }
    assert!(still.abs() < 0.01);
    assert!(game.car_view().turn > 1.0, "{}", game.car_view().turn);
}

#[test]
fn screen_reads_the_real_car() {
    let track = Track::aurora();
    let mut car = Car::on_grid(&track, 400.0, 0.0);
    car.velocity = car.forward() * (284.0 / 3.6);
    car.gear = 6;
    car.rpm = 11_472.0;
    let mut timer = LapTimer::new(400.0);
    timer.lap = 3;
    timer.current = 72.345;
    timer.best = Some(80.5);
    let readout = Readout::new(&car, &timer);
    assert_eq!(readout.gear, "7");
    assert_eq!(readout.speed, "284");
    assert_eq!(readout.rpm, "11470");
    assert_eq!(readout.lap, "LAP 3");
    assert_eq!(readout.current, "1:12.345");
    assert_eq!(readout.best, "1:20.500");
    assert_eq!(readout.last, "-:--.---");
}

#[test]
fn shift_lights_fill_up_to_the_limiter() {
    assert_eq!(cockpit::lights(4000.0), 0.0);
    assert!(cockpit::lights(11_000.0) > cockpit::lights(9000.0));
    assert_eq!(cockpit::lights(MAX_RPM), 1.0);
}

#[test]
fn controls_sit_on_the_wheel_without_touching() {
    let layout = Layout::load().unwrap();
    assert!(layout.controls.len() >= 18);
    assert_eq!(layout.controls.iter().filter(|c| c.kind == Kind::Dial).count(), 3);
    for (k, a) in layout.controls.iter().enumerate() {
        assert!(a.at[0].abs() + a.size < 118.0 && a.at[1].abs() + a.size < 74.0, "{}", a.label);
        let screen = [a.at[0].abs() - layout.screen[2], (a.at[1] - layout.screen[1]).abs() - layout.screen[3]];
        assert!(screen[0].max(screen[1]) > a.size, "{} covers the screen", a.label);
        for b in &layout.controls[k + 1..] {
            let apart = (a.at[0] - b.at[0]).hypot(a.at[1] - b.at[1]);
            assert!(apart > a.size + b.size + 1.5, "{} touches {}", a.label, b.label);
        }
    }
}

#[test]
fn mirrors_show_what_is_behind_on_their_own_side() {
    let inside = |side: f32, p: Vec3| {
        let (matrix, _) = cockpit::mirror(side);
        let clip = matrix * p.extend(1.0);
        clip.w > 0.0 && clip.x.abs() < clip.w && clip.y.abs() < clip.w && clip.z < clip.w
    };
    for side in [-1.0f32, 1.0] {
        assert!(inside(side, Vec3::new(side * 5.0, 0.5, 30.0)));
        assert!(inside(side, Vec3::new(side * 0.7, 0.6, 1.6)), "own rear tyre");
        assert!(!inside(side, Vec3::new(-side * 12.0, 0.5, 30.0)));
        assert!(!inside(side, Vec3::new(side * 5.0, 0.5, -30.0)));
    }
}

#[test]
fn an_arm_never_crosses_in_front_of_the_display() {
    for steer in [-MAX_STEER, MAX_STEER] {
        let turn = cockpit::turn(steer).abs();
        assert!((1.4..1.8).contains(&turn), "{turn}");
    }
}
