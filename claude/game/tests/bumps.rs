use apex::setup::Setup;
use apex::sim::{steer_lock, Car, Controls, Device, TICK, WHEELBASE};
use apex::track::{Surface, Track};

struct Ride {
    shake: f32,
    lift: f32,
    lean: f32,
    kerb: f32,
    slowed: f32,
}

fn kerbed(track: &Track) -> (f32, usize) {
    let run = (40.0 / track.step) as usize;
    let count = track.samples.len();
    (0..count)
        .flat_map(|k| [(k, 0), (k, 1)])
        .filter(|(k, side)| (0..run).all(|j| track.samples[(k + j) % count].kerb[*side] > 0.9))
        .min_by(|a, b| {
            let bend = |(k, _): &(usize, usize)| (0..run).map(|j| track.samples[(k + j) % count].curvature.abs()).fold(0.0, f32::max);
            bend(a).total_cmp(&bend(b))
        })
        .map(|(k, side)| (k as f32 * track.step, side))
        .expect("a long kerb")
}

fn ride(track: &Track, suspension: usize, s: f32, d: f32, speed: f32) -> Ride {
    let mut car = Car::on_grid(track, s, d);
    car.tune = Setup { suspension, ..Default::default() }.tune();
    car.roll(speed);
    let still = car.position.y - track.at(s).pos.y;
    let slope = glam::Quat::from_rotation_arc(car.forward(), (track.at(s + 4.0).pos - track.at(s).pos).normalize());
    car.rotation = slope * car.rotation;
    car.velocity = slope * car.velocity;
    let mut ride = Ride { shake: 0.0, lift: 0.0, lean: 1.0, kerb: 0.0, slowed: 0.0 };
    let steps = (40.0 / speed / TICK) as usize;
    let settled = steps * 2 / 5;
    let mut before = car.velocity.y;
    for k in 0..steps {
        let here = track.locate(car.position.x, car.position.z, None);
        let ahead = track.at(here.s + 8.0);
        let aim = ahead.pos + ahead.right * d - car.position;
        let turn = 2.0 * aim.dot(car.forward().cross(glam::Vec3::Y)) / aim.length_squared();
        car.controls = Controls { throttle: 0.3, steer: (turn * WHEELBASE * 1.15 / steer_lock(speed)).clamp(-1.0, 1.0), device: Device::Stick, ..Default::default() };
        car.step(track);
        let jolt = (car.velocity.y - before) / TICK;
        before = car.velocity.y;
        let place = track.locate(car.position.x, car.position.z, None);
        if k >= settled {
            ride.shake += jolt * jolt;
        }
        ride.lift = ride.lift.max(car.position.y - track.at(place.s).pos.y - still);
        ride.lean = ride.lean.min(car.up().y);
        ride.kerb += car.wheels.iter().any(|wheel| wheel.surface == Surface::Kerb) as u8 as f32 / steps as f32;
    }
    ride.shake = (ride.shake / (steps - settled) as f32).sqrt();
    ride.slowed = speed - car.velocity.length();
    ride
}

fn over_kerb(track: &Track, suspension: usize) -> Ride {
    let (s, side) = kerbed(track);
    let edge = track.half_width - 0.35;
    ride(track, suspension, s, if side == 1 { edge } else { -edge }, 30.0)
}

#[test]
fn a_kerb_shakes_the_car_without_throwing_it() {
    for track in [Track::aurora(), Track::named("monza").unwrap(), Track::named("spielberg").unwrap()] {
        let kerb = over_kerb(&track, 1);
        let road = ride(&track, 1, kerbed(&track).0, 1.5, 30.0);
        assert!(kerb.kerb > 0.5, "{} {}", track.id, kerb.kerb);
        assert!(kerb.shake > road.shake * 2.0 && kerb.shake > 1.0, "{} {} {}", track.id, kerb.shake, road.shake);
        assert!(kerb.shake < 14.0 && kerb.lift < 0.10 && kerb.lean > 0.99, "{} {} {} {}", track.id, kerb.shake, kerb.lift, kerb.lean);
    }
}

#[test]
fn a_stable_suspension_rides_kerbs_more_calmly_than_an_agile_one() {
    let track = Track::aurora();
    let (agile, usual, stable) = (over_kerb(&track, 0), over_kerb(&track, 1), over_kerb(&track, 2));
    assert!(agile.shake > usual.shake * 1.04 && usual.shake > stable.shake * 1.04, "{} {} {}", agile.shake, usual.shake, stable.shake);
}

#[test]
fn a_street_is_bumpier_than_a_racing_circuit() {
    let (street, circuit) = (Track::named("monaco").unwrap(), Track::named("monza").unwrap());
    let shake = |track: &Track| {
        let straight = |s: f32| (0..45).map(|k| track.at(s + k as f32).curvature.abs()).fold(0.0, f32::max) < 0.0015;
        let mut rides: Vec<f32> = (0..200).map(|k| track.length * k as f32 / 200.0).filter(|s| straight(*s)).map(|s| ride(track, 1, s, 1.5, 50.0).shake).collect();
        rides.sort_by(f32::total_cmp);
        rides[rides.len() / 2]
    };
    let (street, circuit) = (shake(&street), shake(&circuit));
    assert!(circuit > 0.05 && street > circuit * 1.3 && street < 6.0, "{street} {circuit}");
}

#[test]
fn a_floor_pressed_onto_the_road_costs_speed() {
    let track = Track::aurora();
    let (mut free, mut pressed) = (Car::on_grid(&track, 60.0, 0.0), Car::on_grid(&track, 60.0, 0.0));
    for car in [&mut free, &mut pressed] {
        car.roll(60.0);
    }
    pressed.velocity.y = -3.5;
    let mut scraped = [0.0f32; 2];
    for _ in 0..48 {
        free.step(&track);
        pressed.step(&track);
        scraped = [scraped[0].max(free.scraped), scraped[1].max(pressed.scraped)];
    }
    assert!(scraped[0] == 0.0 && scraped[1] > 0.0, "{scraped:?}");
    assert!(pressed.velocity.length() < free.velocity.length() - 0.05, "{} {}", pressed.velocity.length(), free.velocity.length());
    assert!(pressed.up().y > 0.99);
}
