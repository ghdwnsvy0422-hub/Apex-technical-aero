use apex::course::Course;
use apex::driver::{autopilot, LapTimer};
use apex::sim::{Car, TICK};
use apex::track::{Surface, Track};
use apex::world::World;
use glam::Vec2;
use serde_json::{json, Value};

fn oval(radius: f32, change: impl Fn(&mut Value)) -> Track {
    let straight = 900.0f32;
    let around = 2.0 * straight + std::f32::consts::TAU * radius;
    let count = (around / 5.0) as usize;
    let path: Vec<[f32; 3]> = (0..count)
        .map(|i| {
            let s = i as f32 / count as f32 * around;
            let bend = std::f32::consts::PI * radius;
            let (x, y) = if s < straight {
                (0.0, s)
            } else if s < straight + bend {
                let a = (s - straight) / radius;
                (radius - radius * a.cos(), straight + radius * a.sin())
            } else if s < 2.0 * straight + bend {
                (2.0 * radius, 2.0 * straight + bend - s)
            } else {
                let a = (s - 2.0 * straight - bend) / radius;
                (radius + radius * a.cos(), -radius * a.sin())
            };
            [x, y - 400.0, 10.0]
        })
        .collect();
    let mut data = json!({
        "schema_version": 1, "id": "oval", "name": "Oval", "type": "test", "width_m": 13.0, "race_laps": 5, "sector_count": 3,
        "path": path,
        "surroundings": {"kind": "countryside"},
        "pit": {"from_m": -200.0, "to_m": 420.0, "building_at_m": -40.0, "garages": 44, "lane_speed_kph": 80.0}
    });
    change(&mut data);
    Track::new(Course::parse(&data.to_string()).unwrap())
}

#[test]
fn the_pits_can_stand_on_either_side() {
    for (side, name) in [(0, "left"), (1, "right")] {
        let track = oval(120.0, |data| data["pit"]["side"] = json!(name));
        let sample = track.at(100.0);
        assert!(track.pit_share(&sample, side) > 0.9 && track.pit_share(&sample, 1 - side) == 0.0, "{name}");
        let sign = if side == 0 { -1.0 } else { 1.0 };
        assert_eq!(track.profile(&sample, sign * 20.0).1, Surface::Asphalt);
        assert!((sample.barrier[side] - track.pit_wall).abs() < 0.1);
        let world = World::build(&track);
        let garages = |sign: f32| {
            let middle = sample.pos + sample.right * sign * 32.0;
            world.props.iter().flat_map(|c| &c.vertices).filter(|v| Vec2::new(v.pos[0] - middle.x, v.pos[2] - middle.z).length() < 9.0 && v.pos[1] > middle.y + 4.0).count()
        };
        assert!(garages(sign) > 200 && garages(-sign) < 20, "{name} {} {}", garages(sign), garages(-sign));
    }
}

#[test]
fn neighbouring_straights_share_the_ground_between_them() {
    let track = oval(24.0, |data| data["pit"] = Value::Null);
    for s in [300.0, 1300.0] {
        let sample = track.at(s);
        assert!(sample.reach[1] < 24.5 && sample.barrier[1] < sample.reach[1], "{s} {:?} {:?}", sample.barrier, sample.reach);
        assert!(sample.reach[0] > 40.0, "{:?}", sample.reach);
    }
}

#[test]
fn a_banked_corner_leans_into_the_turn() {
    let track = oval(120.0, |data| data["banks"] = json!([{"from_m": 950.0, "to_m": 1220.0, "angle_deg": 15.0}]));
    let sample = track.at(1085.0);
    let (inner, outer) = (track.profile(&sample, 5.0).0, track.profile(&sample, -5.0).0);
    assert!((outer - inner - 10.0 * 15f32.to_radians().tan()).abs() < 0.4, "{inner} {outer}");
    assert!(track.at(400.0).bank.abs() < 0.01);
}

#[test]
fn a_banked_corner_is_faster_and_the_drivers_know_it() {
    let lap = |angle: f32| {
        let track = oval(90.0, |data| data["banks"] = json!([{"from_m": 905.0, "to_m": 1180.0, "angle_deg": angle}]));
        let ladder = std::sync::Arc::new(apex::rival::Ladder::new(&track));
        let told = ladder.fastest(1041.0);
        let mut rival = apex::rival::Rival::steady(std::sync::Arc::new(ladder.pace(100.0)));
        let mut car = Car::on_grid(&track, 300.0, 0.0);
        car.roll(50.0);
        let mut slowest = f32::MAX;
        for _ in 0..(30.0 / TICK) as usize {
            car.controls = rival.alone(&car, &track);
            car.step(&track);
            let place = track.locate(car.position.x, car.position.z, Some(car.track_index()));
            if (960.0..1120.0).contains(&place.s) {
                slowest = slowest.min(car.velocity.length());
                assert!(!track.is_outside(&place), "{angle} {}", place.d);
            }
            if place.s > 1200.0 && place.s < 1300.0 {
                break;
            }
        }
        (told, slowest)
    };
    let (flat, banked) = (lap(0.0), lap(18.0));
    println!("{flat:?} {banked:?}");
    assert!(banked.0 > flat.0 * 1.10 && banked.1 > flat.1 * 1.08, "{flat:?} {banked:?}");
}

#[test]
fn the_famous_banked_corners_are_banked() {
    for (name, corners) in [("zandvoort", vec![(790.0, -19.0), (3700.0, 18.0)]), ("madrid", vec![(2630.0, 13.5)]), ("jeddah", vec![(2460.0, -12.0)])] {
        let track = Track::named(name).unwrap();
        for (s, angle) in corners {
            let sample = track.at(s);
            assert!((sample.bank.to_degrees() - angle).abs() < 0.5 && sample.bank * sample.curvature > 0.0, "{name} {s} {}", sample.bank.to_degrees());
        }
        let level = track.samples.iter().filter(|sample| sample.bank == 0.0).count();
        assert!(level * 10 > track.samples.len() * 8 && track.at(0.0).bank == 0.0, "{name}");
    }
}

const REAL: [(&str, f32, f32); 23] = [
    ("melbourne", 5278.0, 1.0),
    ("shanghai", 5451.0, 1.0),
    ("suzuka", 5807.0, 0.0),
    ("bahrain", 5412.0, 1.0),
    ("jeddah", 6174.0, -1.0),
    ("miami", 5412.0, -1.0),
    ("montreal", 4361.0, 1.0),
    ("barcelona", 4657.0, 1.0),
    ("spielberg", 4326.0, 1.0),
    ("silverstone", 5891.0, 1.0),
    ("spa", 7004.0, 1.0),
    ("budapest", 4381.0, 1.0),
    ("zandvoort", 4259.0, 1.0),
    ("monza", 5793.0, 1.0),
    ("madrid", 5416.0, 1.0),
    ("baku", 6003.0, -1.0),
    ("singapore", 4927.0, -1.0),
    ("austin", 5513.0, -1.0),
    ("mexico", 4304.0, 1.0),
    ("interlagos", 4309.0, -1.0),
    ("las_vegas", 6201.0, -1.0),
    ("lusail", 5419.0, 1.0),
    ("yas_marina", 5281.0, -1.0),
];

fn turned(track: &Track) -> f32 {
    track.samples.iter().map(|s| s.curvature * track.step).sum::<f32>().to_degrees()
}

#[test]
fn every_real_circuit_has_its_real_length_and_direction() {
    for (id, official, clockwise) in REAL {
        let track = Track::named(id).unwrap_or_else(|reason| panic!("{reason}"));
        assert!((track.length / official - 1.0).abs() < 0.012, "{id} {:.0} {official}", track.length);
        let whole = 360.0 * clockwise;
        assert!((turned(&track) - whole).abs() < 12.0, "{id} {}", turned(&track));
        assert!(track.pit.is_some(), "{id}");
    }
}

#[test]
fn every_real_circuit_can_be_lapped() {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let failures = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            scope.spawn(|| {
                while let Some((id, ..)) = REAL.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let track = Track::named(id).unwrap();
                    let (lap, closest) = lap(&track);
                    println!("{id} lap {lap:?} closest {closest:?} passing {}", track.passing_places().len());
                    let pace = lap.map_or(0.0, |t| track.length / t * 3.6);
                    if !(145.0..260.0).contains(&pace) || closest.0 < 0.9 {
                        failures.lock().unwrap().push((*id, lap, closest));
                    }
                }
            });
        }
    });
    let failures = failures.into_inner().unwrap();
    assert!(failures.is_empty(), "{failures:?}");
}

fn lap(track: &Track) -> (Option<f32>, (f32, f32)) {
    let mut car = Car::on_grid(track, track.length - 12.0, 0.0);
    let mut timer = LapTimer::new(track.length - 12.0);
    let mut closest = (f32::MAX, 0.0);
    for _ in 0..(300.0 / TICK) as usize {
        car.controls = autopilot(&car, track);
        car.step(track);
        let found = track.locate(car.position.x, car.position.z, Some(car.track_index()));
        let sample = track.interpolated(found.index, found.blend);
        let gap = sample.barrier[(found.d > 0.0) as usize] - found.d.abs();
        if gap < closest.0 {
            closest = (gap, found.s);
        }
        timer.advance(found.s, track.length, TICK);
        if timer.lap == 2 {
            break;
        }
    }
    (timer.best, closest)
}
