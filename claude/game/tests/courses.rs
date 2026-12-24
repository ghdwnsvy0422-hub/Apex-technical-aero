use apex::course::{Course, BUNDLED};
use apex::driver::{autopilot, LapTimer};
use apex::sim::{Car, TICK};
use apex::track::Track;
use serde_json::{json, Value};

fn harbor() -> Value {
    let text = include_str!("tracks/harbor_circuit.json");
    serde_json::from_str(text).unwrap()
}

fn complaint(change: impl Fn(&mut Value)) -> String {
    let mut data = harbor();
    change(&mut data);
    Course::parse(&data.to_string()).err().unwrap_or_else(|| "accepted".into())
}

#[test]
fn every_bundled_track_is_valid_and_goes_by_its_own_id() {
    for (id, text) in BUNDLED {
        let course = Course::parse(text).unwrap_or_else(|reason| panic!("{id}: {reason}"));
        assert_eq!(course.id, id);
        assert!(Track::named(id).is_ok());
    }
    assert!(Track::named("nowhere").err().unwrap().contains("monaco"));
}

#[test]
fn a_bad_track_is_refused_with_the_place_and_the_reason() {
    let cases: Vec<(&str, Box<dyn Fn(&mut Value)>)> = vec![
        ("schema_version", Box::new(|d| d["schema_version"] = json!(9))),
        ("width_m", Box::new(|d| d["width_m"] = json!(3.0))),
        ("2번째 구간의 radius_m", Box::new(|d| d["segments"][1]["radius_m"] = json!(5.0))),
        ("2번째 구간의 angle_deg", Box::new(|d| d["segments"][1]["angle_deg"] = json!(0.0))),
        ("1번째 구간의 length_m", Box::new(|d| d["segments"][0]["length_m"] = json!(-40.0))),
        ("spiral", Box::new(|d| d["segments"][3]["kind"] = json!("spiral"))),
        ("radius_mm", Box::new(|d| d["segments"][1]["radius_mm"] = json!(20.0))),
        ("360", Box::new(|d| d["segments"][1]["angle_deg"] = json!(60.0))),
        ("이어지지 않습니다", Box::new(|d| d["segments"][0]["length_m"] = json!(400.0))),
        ("높이", Box::new(|d| d["segments"][0]["elevation_m"] = json!(6.0))),
        ("1번째 구간이 너무 가파릅니다", Box::new(|d| d["segments"][0]["elevation_m"] = json!(60.0))),
        ("stands", Box::new(|d| d["surroundings"]["stands"][0]["at_m"] = json!(90_000.0))),
        ("rows", Box::new(|d| d["surroundings"]["stands"][0]["rows"] = json!(0))),
        ("pit", Box::new(|d| d["pit"]["to_m"] = json!(900.0))),
        ("garages", Box::new(|d| d["pit"]["garages"] = json!(5))),
        ("tunnel", Box::new(|d| d["surroundings"]["tunnel"]["to_m"] = json!(1700.0))),
        ("shore", Box::new(|d| d["surroundings"]["shore"]["inside"] = json!([[500, 20], [100, 20]]))),
    ];
    for (expected, change) in cases {
        let reason = complaint(change);
        assert!(reason.contains(expected), "expected {expected} in: {reason}");
    }
    let reason = Course::parse("{ \"id\": ").err().unwrap();
    assert!(reason.contains("1번째 줄"), "{reason}");
}

#[test]
fn a_track_that_runs_into_itself_is_refused() {
    let lengths = [400.0, 100.0, 300.0, 20.0, 300.0, 150.0, 404.1, 297.2];
    let turns = [90.0, 90.0, -95.0, -95.0, 100.0, 90.0, 90.0, 90.0];
    let mut segments = Vec::new();
    for (length, turn) in lengths.iter().zip(turns) {
        segments.push(json!({ "kind": "straight", "length_m": length }));
        segments.push(json!({ "kind": "corner", "angle_deg": turn, "radius_m": 20.0 }));
    }
    let reason = complaint(|d| d["segments"] = json!(segments));
    assert!(reason.contains("4번째 구간과 10번째 구간이 너무 가깝습니다"), "{reason}");
}

#[test]
fn every_problem_is_reported_at_once() {
    let reason = complaint(|d| {
        d["width_m"] = json!(3.0);
        d["segments"][1]["radius_m"] = json!(5.0);
    });
    assert!(reason.contains("width_m") && reason.contains("radius_m"), "{reason}");
}

#[test]
fn harbor_is_a_short_lap_with_two_places_to_pass() {
    let track = Track::named("tests/tracks/harbor_circuit.json").unwrap();
    let mut car = Car::on_grid(&track, track.length - 12.0, 0.0);
    let mut timer = LapTimer::new(track.length - 12.0);
    let (mut slowest, mut fastest, mut closest) = (f32::MAX, 0.0f32, f32::MAX);
    for _ in 0..(200.0 / TICK) as usize {
        car.controls = autopilot(&car, &track);
        car.step(&track);
        let found = track.locate(car.position.x, car.position.z, Some(car.track_index()));
        let sample = track.interpolated(found.index, found.blend);
        closest = closest.min(sample.barrier[(found.d > 0.0) as usize] - found.d.abs());
        fastest = fastest.max(car.speed_kph());
        if timer.lap >= 1 {
            slowest = slowest.min(car.speed_kph());
        }
        timer.advance(found.s, track.length, TICK);
        if timer.lap == 3 {
            break;
        }
    }
    let lap = timer.best.expect("no completed lap");
    println!("length {:.0} lap {lap:.2} slowest {slowest:.0} fastest {fastest:.0} closest {closest:.2} passing {:?}", track.length, track.passing_places());
    assert!((58.0..70.0).contains(&lap), "{lap}");
    assert!(closest > 1.15, "{closest}");
    assert!(slowest < 75.0 && fastest > 230.0, "{slowest} {fastest}");
    assert!(track.passing_places().len() >= 2);
}

fn ring(points: usize, radius: f32) -> Value {
    let mut data = harbor();
    let path: Vec<[f32; 3]> = (0..points)
        .map(|i| {
            let (sin, cos) = (i as f32 / points as f32 * std::f32::consts::TAU).sin_cos();
            [radius * cos, radius * sin, 4.0 * sin]
        })
        .collect();
    data["segments"] = json!([]);
    data["path"] = json!(path);
    data["surroundings"] = json!({ "kind": "street" });
    data["pit"] = Value::Null;
    data
}

#[test]
fn a_surveyed_path_becomes_a_track_of_the_same_length() {
    let track = Track::new(Course::parse(&ring(200, 320.0).to_string()).unwrap());
    let around = 320.0 * std::f32::consts::TAU;
    assert!((track.length - around).abs() < 6.0, "{}", track.length);
    let high = track.samples.iter().map(|s| s.pos.y).fold(f32::MIN, f32::max);
    assert!((3.6..4.1).contains(&high), "{high}");
    assert!(track.samples.iter().all(|s| s.pit == 0.0));
}

#[test]
fn a_broken_path_is_refused_with_the_place() {
    let mut open = ring(200, 320.0);
    open["path"].as_array_mut().unwrap().truncate(150);
    let reason = Course::parse(&open.to_string()).err().unwrap();
    assert!(reason.contains("path의 끝"), "{reason}");
    let mut jump = ring(200, 320.0);
    jump["path"][40] = json!([900.0, 900.0, 0.0]);
    let reason = Course::parse(&jump.to_string()).err().unwrap();
    assert!(reason.contains("path의 41번째 점"), "{reason}");
}

#[test]
fn monaco_follows_the_real_circuit() {
    let track = Track::named("monaco").unwrap();
    assert!((3270.0..3345.0).contains(&track.length), "{}", track.length);
    let low = track.samples.iter().map(|s| s.pos.y).fold(f32::MAX, f32::min);
    let high = track.samples.iter().map(|s| s.pos.y).fold(f32::MIN, f32::max);
    assert!((36.0..46.0).contains(&(high - low)), "{low} {high}");
    let turned: f32 = track.samples.iter().map(|s| s.curvature * track.step).sum();
    assert!((turned.to_degrees() - 360.0).abs() < 8.0, "{}", turned.to_degrees());
    let mut car = Car::on_grid(&track, track.length - 12.0, 0.0);
    let mut timer = LapTimer::new(track.length - 12.0);
    let (mut slowest, mut fastest, mut closest) = (f32::MAX, 0.0f32, (f32::MAX, 0.0));
    for _ in 0..(330.0 / TICK) as usize {
        car.controls = autopilot(&car, &track);
        car.step(&track);
        let found = track.locate(car.position.x, car.position.z, Some(car.track_index()));
        let sample = track.interpolated(found.index, found.blend);
        let gap = sample.barrier[(found.d > 0.0) as usize] - found.d.abs();
        if gap < closest.0 {
            closest = (gap, found.s);
        }
        fastest = fastest.max(car.speed_kph());
        if timer.lap >= 1 {
            slowest = slowest.min(car.speed_kph());
        }
        timer.advance(found.s, track.length, TICK);
        if timer.lap == 3 {
            break;
        }
    }
    println!("monaco {:.0} m lap {:?} slowest {slowest:.0} fastest {fastest:.0} closest {closest:?}", track.length, timer.best);
    let lap = timer.best.expect("no completed lap");
    assert!((80.0..106.0).contains(&lap), "{lap}");
    assert!(closest.0 > 0.95, "{closest:?}");
}

#[test]
fn a_lap_survives_a_twitch_but_not_driving_backwards() {
    let run = |retreat: f32| {
        let mut timer = LapTimer::new(990.0);
        timer.advance(5.0, 1000.0, 0.1);
        for i in 1..=99 {
            timer.advance(5.0 + i as f32 * 10.0, 1000.0, 0.1);
            if i == 50 {
                timer.advance(505.0 - retreat, 1000.0, 0.1);
            }
        }
        timer.advance(4.0, 1000.0, 0.1);
        timer.best
    };
    assert!(run(0.4).is_some());
    assert!(run(6.0).is_none());
}

#[test]
fn every_circuit_has_seats_at_the_start_and_around_the_lap() {
    for (id, _) in apex::course::BUNDLED {
        let track = Track::named(id).unwrap();
        if !track.surveyed {
            continue;
        }
        let stands = &track.surroundings.stands;
        let seats: f32 = stands.iter().map(|stand| stand.length_m).sum();
        assert!(stands.len() >= 4 && seats >= 450.0, "{id}: {} stands, {seats} m", stands.len());
        let at_start = |stand: &apex::course::Stand| {
            let first = if stand.at_m > track.length * 0.5 { stand.at_m - track.length } else { stand.at_m };
            first < 330.0 && first + stand.length_m > -330.0
        };
        assert!(stands.iter().any(at_start), "{id} has nobody at the start");
        let places = stands.iter().map(|stand| (stand.at_m.rem_euclid(track.length) / track.length * 6.0) as usize).collect::<std::collections::BTreeSet<_>>();
        assert!(places.len() >= 2, "{id} has its seats in one place");
    }
}

fn seats(track: &Track, stand: &apex::course::Stand) -> Vec<glam::Vec2> {
    let side = stand.side.index();
    let sign = if side == 0 { -1.0 } else { 1.0 };
    let wall = (0..=40).map(|k| track.at(stand.at_m + stand.length_m * k as f32 / 40.0).barrier[side]).fold(0.0, f32::max);
    let deep = stand.rows as f32 * 0.82;
    (0..=(stand.length_m / 3.0) as usize)
        .flat_map(|k| (0..=(deep / 3.0) as usize).map(move |r| (stand.at_m + k as f32 * 3.0, wall + stand.gap_m + r as f32 * 3.0)))
        .map(|(s, d)| {
            let sample = track.at(s);
            let p = sample.pos + sample.right * sign * d;
            glam::Vec2::new(p.x, p.z)
        })
        .collect()
}

#[test]
fn no_grandstand_cuts_into_another_or_into_the_road() {
    let mut wrong = Vec::new();
    for (id, _) in BUNDLED {
        let track = Track::named(id).unwrap();
        let stands: Vec<_> = track.surroundings.stands.iter().map(|stand| (stand, seats(&track, stand))).collect();
        for (i, (stand, places)) in stands.iter().enumerate() {
            for (other, theirs) in &stands[..i] {
                let clash = places.iter().filter(|p| theirs.iter().any(|q| q.distance_squared(**p) < 4.0)).count();
                if clash > 0 {
                    wrong.push(format!("{id} {} {} {} {} {clash}", other.at_m, other.side.index(), stand.at_m, stand.side.index()));
                }
            }
            let blocked = places.iter().filter(|p| {
                let found = track.locate(p.x, p.y, None);
                found.d.abs() < track.at(found.s).barrier[(found.d > 0.0) as usize]
            });
            if blocked.count() > 0 {
                wrong.push(format!("{id} {} {} road", stand.at_m, stand.side.index()));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn no_barrier_is_buried_by_the_road_next_to_it() {
    let mut wrong = Vec::new();
    for (id, _) in BUNDLED {
        let track = Track::named(id).unwrap();
        let n = track.samples.len();
        let (mut buried, mut deepest, mut place) = (0, 0.0f32, 0.0);
        for i in (0..n).step_by(3) {
            let sample = &track.samples[i];
            for side in 0..2 {
                let sign = if side == 0 { -1.0 } else { 1.0 };
                let d = sign * (sample.barrier[side] + 0.2);
                let foot = track.verge(sample, d);
                let p = sample.pos + sample.right * d;
                for (k, other) in track.samples.iter().enumerate() {
                    let along = (k + n - i) % n;
                    if along.min(n - along) as f32 * track.step < 45.0 || track.near_crossing(p.x, p.z, 120.0) {
                        continue;
                    }
                    let away = p - other.pos;
                    let across = away.dot(other.right);
                    if away.dot(other.tangent).abs() > track.step * 0.6 || across.abs() > other.reach[(across > 0.0) as usize] {
                        continue;
                    }
                    let over = track.verge(other, across) - foot;
                    if over > 0.35 {
                        buried += 1;
                        if over > deepest {
                            (deepest, place) = (over, i as f32 * track.step);
                        }
                    }
                }
            }
        }
        if buried > 0 {
            wrong.push(format!("{id}: {buried} places, {deepest:.1} m deep at {place:.0}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn an_official_length_far_from_the_path_is_refused() {
    let mut circuit = ring(200, 320.0);
    circuit["official_m"] = json!(9000.0);
    let reason = Course::parse(&circuit.to_string()).err().unwrap();
    assert!(reason.contains("official_m 9000"), "{reason}");
}

#[test]
fn the_racing_line_never_turns_tighter_than_a_car_can() {
    let turning = apex::sim::WHEELBASE / apex::sim::MAX_STEER.tan();
    for (name, _) in apex::course::BUNDLED {
        let track = apex::track::Track::named(name).unwrap();
        let count = track.samples.len();
        let reach = (6.0 / track.step).round() as usize;
        let place = |i: usize| track.samples[i % count].line_pos;
        let tightest = (0..count)
            .map(|i| {
                let (a, b, c) = (place(i + count - reach), place(i), place(i + reach));
                let (u, v) = (b - a, c - b);
                (u.length() * v.length() * (c - a).length() / (2.0 * (u.x * v.z - u.z * v.x).abs()).max(1e-3), i)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap();
        println!("{name} {:.1} at {:.0}", tightest.0, tightest.1 as f32 * track.step);
        assert!(tightest.0 > turning * 1.1, "{name} {tightest:?}");
    }
}
