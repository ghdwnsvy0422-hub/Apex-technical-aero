use apex::assist::Aids;
use apex::crew::{Works, EACH, MOST, SEEN};
use apex::game::Game;
use apex::pits::TOLERANCE;
use apex::race::Phase;
use apex::sim::{Controls, Device};
use apex::track::Track;
use apex::tyres::Compound;
use glam::Vec3;

const HELD: Controls = Controls { throttle: 1.0, brake: 0.0, steer: 0.0, boost: false, back: false, device: Device::Keys, held: 0.0, idle: 0.0, typed: false };

fn called(id: &str, aids: Aids) -> Game {
    let mut game = Game::on(Track::named(id).unwrap(), None);
    game.set_aids(aids);
    game.tyre = Compound::Medium.index();
    game.line_up(3, 60.0, 5, 1);
    while game.race.as_ref().unwrap().phase() == Phase::Grid {
        game.advance(Controls::default(), 0.1);
    }
    game.approach_the_pits();
    game
}

fn drive(game: &mut Game, seconds: f32, mut watch: impl FnMut(&Game) -> bool) -> bool {
    (0..(seconds * 60.0) as usize).any(|_| {
        game.advance(HELD, 1.0 / 60.0);
        watch(game)
    })
}

#[test]
fn the_usual_aids_drive_a_called_stop_from_entry_to_exit() {
    for id in ["monza", "monaco", "singapore"] {
        let mut game = called(id, Aids::default());
        let lane = game.track.lane.unwrap();
        let player = game.race.as_ref().unwrap().player.unwrap();
        assert!(game.race.as_ref().unwrap().racers[player].plan.is_empty(), "{id} planned a stop nobody asked for");
        assert!(game.call_pit().is_some());
        let (mut longest, mut hits, mut miss) = (0.0f32, 0.0f32, f32::MAX);
        let back = drive(&mut game, 90.0, |game| {
            let racer = &game.race.as_ref().unwrap().racers[player];
            hits = hits.max(racer.car.impact);
            if let Some(left) = racer.service {
                longest = longest.max(left);
                miss = (lane.along(racer.s) - lane.stall(racer.stall).0).abs();
            }
            racer.stops == 1 && !racer.pitting && !lane.holds(racer.s, racer.d)
        });
        assert!(back, "{id} never came back to the road");
        assert!(miss < TOLERANCE, "{id} stopped {miss} m away");
        assert!(longest < 2.4 && hits < 0.5, "{id} {longest} {hits}");
        assert_eq!(game.race.as_ref().unwrap().racers[player].rescues, 0, "{id}");
        assert!(!drive(&mut game, 20.0, |game| game.race.as_ref().unwrap().racers[player].stops > 1), "{id} stopped again");
    }
}

#[test]
fn a_driver_who_wants_no_help_keeps_the_wheel_in_the_pits() {
    let mut game = called("monza", Aids::none());
    let player = game.race.as_ref().unwrap().player.unwrap();
    assert!(game.call_pit().is_some());
    assert!(!drive(&mut game, 6.0, |game| game.race.as_ref().unwrap().racers[player].pitting));
}

fn served(id: &str, mut watch: impl FnMut(&Game, &Works, f32)) {
    let mut game = called(id, Aids::default());
    game.call_pit();
    let player = game.race.as_ref().unwrap().player.unwrap();
    let mut since = None;
    drive(&mut game, 60.0, |game| {
        let racer = &game.race.as_ref().unwrap().racers[player];
        since = match (since, racer.service) {
            (None, Some(_)) => Some(0.0),
            (Some(t), _) => Some(t + 1.0 / 60.0),
            _ => None,
        };
        let works = game.works(game.shown().w_axis.truncate());
        watch(game, &works, since.unwrap_or(-1.0));
        since.is_some_and(|t: f32| t > 5.0)
    });
    assert!(since.is_some(), "{id} was never served");
}

#[test]
fn the_crew_lifts_the_car_and_changes_all_four_wheels() {
    let mut highest = 0.0f32;
    let mut farthest = [0.0f32; 4];
    let mut seen = Vec::new();
    let mut last = [0.0f32; 4];
    served("monza", |game, _, t| {
        if t < 0.0 {
            return;
        }
        let view = game.car_view();
        highest = highest.max(view.body.w_axis.y - game.shown().w_axis.y);
        for k in 0..4 {
            let home = game.race.as_ref().map(|_| game.wheel(k)).unwrap();
            last[k] = view.wheels[k].w_axis.distance(home.w_axis);
            farthest[k] = farthest[k].max(last[k]);
        }
        if seen.last() != Some(&view.compound) {
            seen.push(view.compound);
        }
    });
    assert!(highest > 0.05 && highest < 0.12, "{highest}");
    assert!(farthest.iter().all(|far| *far > 0.6), "{farthest:?}");
    assert!(last.iter().all(|far| *far < 0.01), "{last:?}");
    assert_eq!((seen.len(), seen[0]), (2, Compound::Medium.index() as f32), "{seen:?}");
}

#[test]
fn the_crew_waits_at_the_box_and_nobody_is_driven_over() {
    for id in ["monza", "monaco", "zandvoort", "baku"] {
        let (mut most, mut before, mut nearest) = (0, 0, f32::MAX);
        let mut culprit = String::new();
        served(id, |game, works, t| {
            let body = game.shown();
            let close = works.people.iter().filter(|person| person.spot().distance(body.w_axis.truncate()) < 8.0).count();
            most = most.max(close);
            if t < 0.0 {
                before = before.max(works.people.len());
            }
            assert!(works.people.len() <= MOST * EACH);
            for person in &works.people {
                let at = body.inverse().transform_point3(person.spot());
                let gap = Vec3::new((at.x.abs() - 1.0).max(0.0), 0.0, (at.z - 2.5).max(-2.95 - at.z).max(0.0)).length();
                if gap < nearest {
                    nearest = gap;
                    culprit = format!("{t:.2} s, x {:.2} z {:.2}, person {}", at.x, at.z, works.people.iter().position(|other| other.spot() == person.spot()).unwrap());
                }
            }
        });
        println!("{id}: {most} around the car, {before} waiting, nearest {nearest:.2} m ({culprit})");
        assert!(most >= 15 && before >= 15, "{id} {most} {before}");
        assert!(nearest > 0.22, "{id} {nearest} at {culprit}");
    }
}

#[test]
fn nobody_stands_in_the_lane_when_no_car_is_coming() {
    let mut game = called("monza", Aids::default());
    let player = game.race.as_ref().unwrap().player.unwrap();
    let lane = game.track.lane.unwrap();
    assert!(!drive(&mut game, 8.0, |game| {
        let eye = game.track.at(lane.at(lane.stall(game.race.as_ref().unwrap().racers[player].stall).0)).pos;
        !game.works(eye).people.is_empty()
    }));
}

#[test]
fn nobody_from_the_garage_stands_where_the_crew_works() {
    for id in ["monza", "monaco"] {
        let track = Track::named(id).unwrap();
        let lane = track.lane.unwrap();
        let people = apex::world::World::build(&track).people;
        for stall in 0..apex::pits::STALLS {
            let (along, d) = lane.stall(stall);
            let sample = track.at(lane.at(along));
            let middle = sample.pos + sample.right * d;
            for person in people.iter().filter(|person| (person.spot().y - middle.y).abs() < 1.5) {
                let away = person.spot() - middle;
                let (x, z) = (away.dot(sample.right) * lane.sign(), away.dot(sample.tangent));
                assert!(x > 2.7 || x < -3.5 || z.abs() > 5.4, "{id} stall {stall}: {x:.2} {z:.2}");
            }
        }
    }
}

#[test]
fn the_chase_view_looks_over_the_crew() {
    let mut game = called("monza", Aids::default());
    game.call_pit();
    let player = game.race.as_ref().unwrap().player.unwrap();
    let mut stopped = 0;
    drive(&mut game, 60.0, |game| {
        stopped += game.race.as_ref().unwrap().racers[player].service.is_some() as u32;
        stopped > 45
    });
    let eye = game.camera().eye;
    let car = game.shown().transform_point3(Vec3::Y * 0.9);
    let hidden: Vec<f32> = game.works(eye).people.iter().map(|person| {
        let chest = person.spot() + Vec3::Y * 0.9;
        let along = (car - eye).normalize();
        let t = (chest - eye).dot(along).clamp(0.0, eye.distance(car));
        let gap = (eye + along * t) - chest;
        (gap.with_y(0.0).length() - 0.35).max(gap.y.abs() - 1.0)
    }).collect();
    assert!(hidden.iter().all(|gap| *gap > 0.0), "{hidden:?}");
}

#[test]
fn switching_the_automatic_stop_off_at_the_entry_gives_the_car_back() {
    let mut game = called("monza", Aids::default());
    let player = game.race.as_ref().unwrap().player.unwrap();
    assert!(game.call_pit().is_some());
    assert!(drive(&mut game, 60.0, |game| game.race.as_ref().unwrap().racers[player].pitting));
    let lane = game.track.lane.unwrap();
    let racer = &game.race.as_ref().unwrap().racers[player];
    assert!(!lane.holds(racer.s, racer.d));
    game.set_aids(Aids { pits: false, ..Aids::default() });
    game.advance(HELD, 1.0 / 60.0);
    assert!(!game.race.as_ref().unwrap().racers[player].pitting);
}

#[test]
fn the_second_stop_takes_away_the_tyres_the_car_came_in_on() {
    let mut game = called("monza", Aids::default());
    let player = game.race.as_ref().unwrap().player.unwrap();
    for (now, next) in [(Compound::Medium, Compound::Soft), (Compound::Soft, Compound::Hard)] {
        assert_eq!(game.race.as_ref().unwrap().racers[player].car.tyres.compound, now);
        game.race.as_mut().unwrap().call(Some(next));
        let mut wrong = Vec::new();
        let done = drive(&mut game, 90.0, |game| {
            let racer = &game.race.as_ref().unwrap().racers[player];
            if racer.service.is_some_and(|left| left > 0.3) {
                let works = game.works(game.shown().w_axis.truncate());
                wrong.extend(works.wheels.iter().map(|wheel| wheel.2).filter(|shown| ![now, next].iter().any(|compound| compound.index() as f32 == *shown)));
            }
            racer.stops > 0 && racer.service.is_none() && racer.car.tyres.compound == next
        });
        assert!(done && wrong.is_empty(), "{now:?} to {next:?} showed {wrong:?}");
        let track = game.track.clone();
        let race = game.race.as_mut().unwrap();
        let racer = &mut race.racers[player];
        racer.put(&track, 1500.0, 0.0);
        (racer.s, racer.d, racer.served, racer.pitting) = (1500.0, 0.0, false, false);
        racer.distance = track.length + 1500.0;
        game.advance(HELD, 1.0 / 60.0);
        game.approach_the_pits();
    }
}

#[test]
fn a_car_on_its_jacks_gets_a_crew_before_an_empty_box_does() {
    let track = Track::named("monza").unwrap();
    let mut game = Game::on(track.clone(), None);
    game.line_up(20, 60.0, 5, 1);
    while game.race.as_ref().unwrap().phase() == Phase::Grid {
        game.advance(Controls::default(), 0.1);
    }
    let race = game.race.as_mut().unwrap();
    for racer in race.racers.iter_mut() {
        racer.plan = vec![(1, Compound::Hard)];
    }
    let (mut frames, mut alone, mut spare) = (0, 0, 0);
    let lane = track.lane.unwrap();
    let eye = track.at(lane.at(lane.stall(5).0)).pos + Vec3::Y * 3.0;
    for _ in 0..60 * 160 {
        game.advance(HELD, 1.0 / 60.0);
        let race = game.race.as_ref().unwrap();
        let on_jacks: Vec<Vec3> = race.racers.iter().filter(|racer| racer.service.is_some()).map(|racer| {
            let (along, d) = lane.stall(racer.stall);
            let sample = track.at(lane.at(along));
            sample.pos + sample.right * d
        }).filter(|place| place.distance(eye) < SEEN - 5.0).collect();
        if on_jacks.is_empty() {
            continue;
        }
        let works = game.works(eye);
        let manned = on_jacks.iter().filter(|box_at| works.people.iter().filter(|person| person.spot().distance(**box_at) < 13.0).count() >= 10).count();
        frames += on_jacks.len();
        spare += on_jacks.len().saturating_sub(MOST);
        alone += on_jacks.len().min(MOST) - manned.min(MOST);
    }
    println!("{frames} cars on jacks, {alone} without a crew, {spare} more than there are crews");
    assert!(frames > 500 && alone == 0, "{alone} of {frames}");
}
