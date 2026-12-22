use apex::teams::Season;
use apex::mesh::Mesh;
use apex::sim::{Car, Controls, TICK};
use glam::Vec3;
use apex::track::Track;

const REAR_FLAPS: f32 = 10.0;
const FRONT_FLAPS: f32 = 11.0;

fn drive(car: &mut Car, track: &Track, seconds: f32, controls: Controls) {
    for _ in 0..(seconds / TICK) as usize {
        car.controls = controls;
        car.step(track);
    }
}

#[test]
fn the_head_goes_on_when_the_car_slows_and_turns() {
    let track = Track::named("aurora_speedway").unwrap();
    let mut car = Car::on_grid(&track, 100.0, 0.0);
    drive(&mut car, &track, 1.0, Controls::default());
    assert!(car.lean().length() < 0.5, "{}", car.lean());
    car.roll(70.0);
    drive(&mut car, &track, 0.5, Controls { brake: 0.8, ..Controls::default() });
    println!("braking {}", car.lean());
    assert!(car.lean().z < -15.0);
    let mut car = Car::on_grid(&track, 100.0, 0.0);
    car.roll(50.0);
    drive(&mut car, &track, 0.5, Controls { steer: 0.25, ..Controls::default() });
    println!("turning {}", car.lean());
    assert!(car.lean().x * car.spin.y.signum() > 6.0, "{} {}", car.lean(), car.spin);
}

#[test]
fn the_head_moves_smoothly_over_kerbs() {
    let track = Track::named("aurora_speedway").unwrap();
    let mut car = Car::on_grid(&track, 100.0, 0.0);
    car.roll(60.0);
    let mut jump = 0.0f32;
    for _ in 0..480 {
        let before = car.lean();
        car.step(&track);
        jump = jump.max((car.lean() - before).length());
    }
    println!("{jump}");
    assert!(jump < 3.0);
}

#[test]
fn only_the_flaps_are_marked_to_move() {
    let body = Mesh::car_body(&Season::load().unwrap().teams[0].shape, 0.05);
    let marked = |mark: f32| body.vertices.iter().filter(move |v| v.uv[0] == mark).map(|v| v.pos).collect::<Vec<_>>();
    let (rear, front) = (marked(REAR_FLAPS), marked(FRONT_FLAPS));
    assert!(rear.len() > 1000 && front.len() > 1000, "{} {}", rear.len(), front.len());
    assert!(rear.iter().all(|p| p[2] > 2.0 && p[1] > 0.8 && p[0].abs() < 0.57));
    assert!(front.iter().all(|p| p[2] < -2.3 && p[2] > -2.9 && p[1] < 0.4 && p[0].abs() < 0.63 && p[0].abs() > 0.08));
}

#[test]
fn the_outside_tyres_are_pressed_flatter_and_pushed_sideways_in_a_corner() {
    let track = Track::named("aurora_speedway").unwrap();
    let mut car = Car::on_grid(&track, 100.0, 0.0);
    drive(&mut car, &track, 1.0, Controls::default());
    let still = std::array::from_fn::<f32, 4, _>(|k| car.wheels[k].squash());
    assert!(still.iter().all(|d| (0.004..0.016).contains(d)), "{still:?}");
    assert!(car.wheels.iter().all(|wheel| wheel.shear().abs() < 0.002));
    car.roll(50.0);
    drive(&mut car, &track, 0.5, Controls { steer: 0.25, ..Controls::default() });
    let right = car.rotation * Vec3::X;
    let pushed = (car.acceleration.dot(right)).signum();
    let (inside, outside) = if pushed > 0.0 { (1, 0) } else { (0, 1) };
    println!("{:?}", std::array::from_fn::<_, 4, _>(|k| (car.wheels[k].squash(), car.wheels[k].shear())));
    for axle in [0, 2] {
        assert!(car.wheels[axle + outside].squash() > car.wheels[axle + inside].squash() + 0.002);
        assert!(car.wheels[axle + outside].shear() * pushed > 0.003);
    }
    assert!(car.wheels.iter().all(|wheel| wheel.squash() <= 0.024 && wheel.shear().abs() <= 0.022));
}
