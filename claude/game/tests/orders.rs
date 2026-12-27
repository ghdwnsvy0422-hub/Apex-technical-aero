use apex::assist::Aids;
use apex::game::Game;
use apex::hud::{Hud, Status};
use apex::race::{Order, Phase};
use apex::rival::{Ladder, Rival};
use apex::setup::{proven, Setup};
use apex::sim::Controls;
use apex::track::Track;
use std::sync::Arc;

fn driven(name: &str, cars: usize, laps: u32, seed: u32) -> Game {
    let mut game = Game::on(Track::named(name).unwrap(), None);
    game.level = 60.0;
    game.set_setup(proven(name).unwrap());
    game.set_aids(Aids { auto: true, ..Aids::default() });
    game.begin(cars, 60.0, laps, seed, false);
    game
}

fn over(game: &Game) -> bool {
    game.race.as_ref().unwrap().phase() == Phase::Over
}

fn finish(game: &mut Game) -> f32 {
    for _ in 0..(20 * 60 * 30) {
        if over(game) {
            break;
        }
        game.advance(Controls::default(), 1.0 / 30.0);
    }
    let race = game.race.as_ref().unwrap();
    race.racers[race.player.unwrap()].finish.unwrap()
}

fn order(game: &Game) -> Order {
    game.race.as_ref().unwrap().order_given()
}

#[test]
fn pushing_is_quicker_on_a_fresh_tyre_and_wears_it_out_sooner() {
    let after = |by: i32| {
        let mut game = driven("suzuka", 1, 8, 3);
        game.shift(by);
        for _ in 0..(130 * 30) {
            game.advance(Controls::default(), 1.0 / 30.0);
        }
        let race = game.race.as_ref().unwrap();
        (race.racers[0].distance, race.racers[0].car.tyres.wear())
    };
    let [saving, usual, pushing] = std::thread::scope(|scope| [-1, 0, 1].map(|by| scope.spawn(move || after(by))).map(|run| run.join().unwrap()));
    println!("saving {saving:?} usual {usual:?} pushing {pushing:?}");
    assert!(saving.0 + 20.0 < usual.0 && usual.0 + 20.0 < pushing.0);
    assert!(saving.1 * 1.15 < usual.1 && usual.1 * 1.15 < pushing.1);
}

#[test]
fn no_order_is_the_right_one_for_a_whole_race() {
    let mut wins = [0; 3];
    let results = std::thread::scope(|scope| {
        ["monza", "suzuka", "budapest"].map(|name| {
            scope.spawn(move || {
                (0..4).map(|seed| [-1, 0, 1].map(|by| {
                    let mut game = driven(name, 1, 8, seed);
                    game.shift(by);
                    finish(&mut game)
                })).collect::<Vec<_>>()
            })
        }).map(|run| run.join().unwrap())
    });
    for times in results.iter().flatten() {
        println!("{times:?}");
        wins[(0..3).min_by(|a, b| times[*a].total_cmp(&times[*b])).unwrap()] += 1;
        assert!((times[2] - times[1]).abs() < 9.0 && (times[0] - times[1]).abs() < 9.0, "{times:?}");
    }
    println!("{wins:?}");
    assert!(wins.iter().all(|wins| *wins < 12), "{wins:?}");
}

#[test]
fn the_order_only_counts_while_the_car_drives_itself() {
    let mut game = driven("monza", 4, 5, 1);
    game.shift(1);
    assert_eq!(order(&game), Order::Push);
    game.shift(1);
    assert_eq!(order(&game), Order::Push);
    game.shift(-1);
    game.shift(-1);
    assert_eq!(order(&game), Order::Save);
    game.set_aids(Aids { auto: false, ..Aids::default() });
    assert_eq!(order(&game), Order::Keep);
    game.advance(Controls::default(), 1.0 / 30.0);
    let race = game.race.as_ref().unwrap();
    assert_eq!(race.racers[race.player.unwrap()].car.haste, 1.0);
}

#[test]
fn the_screen_shows_the_order_and_its_keys() {
    let mut game = driven("monza", 4, 5, 1);
    let mut hud = Hud::new(apex::assets::glyphs().unwrap().1);
    for (by, word) in [(0, "보통"), (1, "밀어붙이기"), (-2, "아끼기")] {
        for _ in 0..i32::abs(by) {
            game.shift(by.signum());
        }
        let board = game.board().unwrap();
        let status = Status { car: &game.car, track: &game.track, timer: &game.timer, fps: None, costs: None, note: None, radio: None, prompt: None, inside: false, televised: false, slowing: 0.0, helping: false, said: Default::default(), brake_key: "S", board: Some(&board), seconds: 1.0 };
        hud.build(glam::Vec2::new(1600.0, 900.0), &status);
        assert!(hud.written.iter().any(|(_, text)| text.contains(word)), "{word}");
    }
}

#[test]
fn an_order_costs_the_same_after_a_reset() {
    let mut game = driven("suzuka", 1, 8, 3);
    game.proceed();
    game.shift(1);
    let advance = |game: &mut Game, seconds: usize| (0..seconds * 30).for_each(|_| game.advance(Controls::default(), 1.0 / 30.0));
    advance(&mut game, 20);
    let before = game.race.as_ref().unwrap().racers[0].car.haste;
    game.reset();
    advance(&mut game, 1);
    assert!(before > 1.2);
    assert_eq!(game.race.as_ref().unwrap().racers[0].car.haste, before);
}

#[test]
fn the_same_level_again_leaves_the_own_plan_alone() {
    let mut game = Game::on(Track::named("monaco").unwrap(), None);
    game.set_setup(Setup { aero: 0, ..proven("monaco").unwrap() });
    game.set_aids(Aids { auto: true, ..Aids::default() });
    game.begin(4, 60.0, 5, 3, false);
    let lap = |game: &Game| {
        let race = game.race.as_ref().unwrap();
        race.racers[race.player.unwrap()].rival.as_ref().unwrap().pace.lap
    };
    let before = lap(&game);
    game.set_level(60.0);
    assert_eq!(lap(&game), before);
}

#[test]
fn an_order_for_the_pace_moves_the_next_stop_at_once() {
    let planned = |name: &str, laps: u32, by: i32| {
        let mut game = driven(name, 1, laps, 3);
        while game.race.as_ref().unwrap().racers[0].lap(game.track.length) < 2 {
            game.advance(Controls::default(), 1.0 / 30.0);
        }
        let next = |game: &Game| game.board().unwrap().stop.unwrap();
        let usual = next(&game);
        game.shift(by);
        let ordered = next(&game);
        assert_eq!(ordered.was, Some(usual.lap));
        game.shift(-by);
        assert_eq!(next(&game), usual);
        (usual.lap, ordered.lap)
    };
    let (saving, pushing) = (planned("suzuka", 12, -1), planned("silverstone", 10, 1));
    println!("saving {saving:?} pushing {pushing:?}");
    assert!(pushing.1 < pushing.0 && saving.1 > saving.0, "saving {saving:?} pushing {pushing:?}");
}

#[test]
fn an_order_after_the_pit_entry_never_promises_a_stop_on_this_lap() {
    let (mut asked, mut soon) = (0, 0);
    for laps in [12, 20, 30] {
        let mut game = driven("spielberg", 1, laps, 3);
        game.proceed();
        let lane = game.track.lane.clone().unwrap();
        let mut last = 1;
        while !over(&game) {
            game.advance(Controls::default(), 1.0 / 30.0);
            let race = game.race.as_ref().unwrap();
            let own = &race.racers[race.player.unwrap()];
            let lap = own.lap(game.track.length);
            if lap == last || own.pitting || own.s < lane.at(-60.0) || lap + 1 >= laps { continue; }
            last = lap;
            for by in [1, 1, -1, -1, -1, 1] {
                game.shift(by);
                if let Some(stop) = game.board().unwrap().stop {
                    asked += 1;
                    soon += (stop.lap == lap + 1) as usize;
                    assert!(stop.lap > lap, "{stop:?} on lap {lap} of {laps}");
                }
            }
        }
    }
    println!("{soon} of {asked}");
    assert!(soon > 2, "{soon} of {asked}");
}

#[test]
fn automatic_driving_switched_on_after_the_pit_entry_never_promises_a_stop_on_this_lap() {
    let mut late = 0;
    for laps in [6, 8, 12] {
        let mut game = driven("spielberg", 1, laps, 3);
        game.proceed();
        let lane = game.track.lane.clone().unwrap();
        let planned = game.board().unwrap().stop.unwrap().lap;
        let mut own = true;
        while !over(&game) {
            game.advance(Controls { throttle: 0.3, ..Default::default() }, 1.0 / 30.0);
            let race = game.race.as_ref().unwrap();
            let racer = &race.racers[race.player.unwrap()];
            if racer.lap(game.track.length) != planned || racer.s < lane.at(-260.0) { continue; }
            if own {
                own = false;
                game.set_aids(Aids { auto: false, ..Aids::default() });
            } else if racer.s > lane.at(-80.0) {
                game.set_aids(Aids { auto: true, ..Aids::default() });
                let stop = game.board().unwrap().stop;
                late += 1;
                assert!(stop.is_none_or(|stop| stop.lap > planned), "{stop:?} on lap {planned} of {laps}");
                break;
            }
        }
    }
    assert_eq!(late, 3);
}

#[test]
fn automatic_driving_switched_on_in_the_last_lap_promises_no_stop() {
    let mut game = driven("spielberg", 1, 8, 3);
    game.proceed();
    let entry = game.track.lane.clone().unwrap().at(-80.0);
    let mut seen = 0;
    while !over(&game) {
        game.advance(Controls::default(), 1.0 / 30.0);
        let race = game.race.as_mut().unwrap();
        let player = race.player.unwrap();
        if race.racers[player].lap(game.track.length) < 8 {
            race.racers[player].plan.clear();
            continue;
        }
        if race.racers[player].stops == 0 && race.racers[player].s > entry && seen == 0 {
            seen += 1;
            game.set_aids(Aids { auto: false, ..Aids::default() });
            game.set_aids(Aids { auto: true, ..Aids::default() });
            assert_eq!(game.board().unwrap().stop, None);
        }
    }
    assert_eq!(seen, 1);
}

#[test]
fn a_rival_close_by_answers_a_stop_and_the_engineer_tells() {
    use apex::radio::Radio;
    let heard = std::sync::Mutex::new((0, 0, Vec::new()));
    std::thread::scope(|scope| {
        for (id, seed) in [("budapest", 1), ("budapest", 2), ("budapest", 3), ("bahrain", 1), ("bahrain", 2), ("bahrain", 3)] {
            let heard = &heard;
            scope.spawn(move || {
                let mut game = driven(id, 8, 12, seed);
                game.proceed();
                let mut radio = Radio::default();
                let mut known = 0;
                while !over(&game) {
                    game.advance(Controls::default(), 1.0 / 30.0);
                    let rung = radio.listen(&game, 1.0 / 30.0);
                    let race = game.race.as_ref().unwrap();
                    let mut heard = heard.lock().unwrap();
                    if rung && radio.message().is_some_and(|message| message.text.contains("피트로 들어갑니다") || message.text.contains("우리를 보고")) {
                        heard.2.push(radio.message().unwrap().text.clone());
                    }
                    for answer in &race.answered[std::mem::replace(&mut known, race.answered.len())..] {
                        heard.0 += 1;
                        assert!(Some(answer.by) != race.player && race.racers[answer.by].plan[0].0 == answer.lap && answer.lap < 12);
                    }
                    heard.1 += (race.answered.last().is_some_and(|answer| race.racers[answer.by].pitting && race.racers[answer.by].lap(game.track.length) == answer.lap)) as usize;
                }
            });
        }
    });
    let (answers, came, words) = heard.into_inner().unwrap();
    println!("{answers} answers, {words:?}");
    assert!(answers > 5 && came > 0 && !words.is_empty());
}

#[test]
fn the_engineer_names_every_rival_who_answered_the_stop() {
    use apex::race::Answer;
    use apex::radio::Radio;
    let mut game = driven("budapest", 6, 12, 1);
    game.proceed();
    let mut radio = Radio::default();
    while game.race.as_ref().unwrap().green() < 20.0 {
        game.advance(Controls::default(), 1.0 / 30.0);
        radio.listen(&game, 1.0 / 30.0);
    }
    let race = game.race.as_mut().unwrap();
    let player = race.player.unwrap();
    let others: Vec<usize> = race.order().into_iter().filter(|k| *k != player).take(3).collect();
    let lap = race.racers[others[0]].lap(game.track.length);
    race.answered.extend([(others[0], player), (others[1], player), (others[2], others[0])].map(|(by, to)| Answer { by, to, lap }));
    let mut words = Vec::new();
    for _ in 0..600 {
        if radio.listen(&game, 1.0 / 30.0) {
            words.push(radio.message().unwrap().text.clone());
        }
    }
    let told: Vec<&String> = words.iter().filter(|text| text.contains("우리를 보고")).collect();
    assert_eq!(told.len(), 1, "{words:?}");
    assert!([others[0], others[1]].iter().all(|k| told[0].contains(&game.code(*k))) && !told[0].contains(&game.code(others[2])), "{told:?}");
}

#[test]
fn rivals_answer_a_driver_who_steers_into_the_pits_without_help() {
    use apex::race::Race;
    use apex::sim::Car;
    let track = Track::named("budapest").unwrap();
    let lane = track.lane.clone().unwrap();
    let mut answers = 0;
    for seed in 1..=8 {
        let mut race = Race::new(&track, 6, Some(2), 60.0, 12, seed);
        let player = race.player.unwrap();
        let near = |race: &Race| race.order().into_iter().filter(|k| *k != player).find(|k| (40.0..60.0).contains(&(lane.along(race.racers[*k].s) - lane.walled.0)));
        while race.green() < 100.0 || near(&race).is_none() {
            race.step(&track, Controls::default());
        }
        let first = near(&race).unwrap();
        let lap = race.racers[first].lap(track.length);
        for k in (0..6).filter(|k| *k != player) {
            race.racers[k].plan = vec![(lap + 2, apex::tyres::Compound::Hard)];
        }
        let (s, (_, d)) = (lane.at(lane.walled.0 + 5.0), lane.stall(0));
        let behind = race.racers[first].distance - 45.0;
        let own = &mut race.racers[player];
        (own.car, own.s, own.d, own.distance) = (Car::on_grid(&track, s, d), s, d, behind);
        race.step(&track, Controls::default());
        assert!(!race.racers[player].pitting, "nobody helps this driver");
        answers += race.answered.iter().any(|answer| answer.to == player) as usize;
    }
    println!("{answers} of 8 answered");
    assert!(answers >= 2);
}

fn verdicts(id: &str, seed: u32, aided: bool) -> usize {
    use apex::radio::Radio;
    let track = Track::named(id).unwrap();
    let mut game = Game::on(track, None);
    game.set_aids(Aids { gears: true, grip: true, steer: aided, pits: aided, ..Aids::none() });
    game.begin(8, 60.0, 8, seed, false);
    game.proceed();
    let player = game.race.as_ref().unwrap().player.unwrap();
    let ladder = Arc::new(Ladder::new(&game.track));
    let mut driver = Rival::steady(Arc::new(ladder.pace(60.0)));
    let (mut radio, mut told, mut later) = (Radio::default(), 0, Vec::new());
    let lane = game.track.lane.unwrap();
    while !over(&game) && game.race.as_ref().unwrap().clock < 900.0 {
        let race = game.race.as_ref().unwrap();
        let racer = &race.racers[player];
        let wants = racer.stops == 0 && racer.distance > game.track.length * 1.8;
        if racer.stops == 0 {
            later = (0..8).filter(|k| *k != player && race.racers[*k].stops == 0).collect();
        }
        let along = lane.along(racer.s);
        let near = racer.stops > 0 && lane.holds(racer.s, racer.d) || wants && (-250.0..lane.end).contains(&along);
        let controls = if near { driver.visit(&racer.car, &game.track, &lane, racer.stall, racer.served, &[], 0) } else { driver.alone(&racer.car, &game.track) };
        game.advance(controls, 1.0 / 60.0);
        if radio.listen(&game, 1.0 / 60.0) {
            let text = &radio.message().unwrap().text;
            told += ["언더컷", "늦게 멈춘", "피트에서 자리를", "도 멈췄습니다"].iter().any(|word| text.contains(word)) as usize * later.iter().any(|k| text.contains(&game.code(*k))) as usize;
        }
    }
    assert!(told == 0 || radio.verdict.is_some(), "the result page keeps the last verdict");
    told
}

#[test]
fn a_driver_who_stops_first_without_help_hears_how_it_turned_out_too() {
    let jobs = [("silverstone", 1), ("silverstone", 2), ("barcelona", 1), ("barcelona", 2)];
    let told: Vec<usize> = std::thread::scope(|scope| jobs.map(|(id, seed)| scope.spawn(move || verdicts(id, seed, false))).map(|run| run.join().unwrap()).into());
    println!("{told:?}");
    assert!(told.iter().sum::<usize>() >= 2, "{told:?}");
}

#[test]
fn the_engineer_says_how_the_stops_against_a_rival_turned_out() {
    use apex::radio::Radio;
    let told = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for (id, seed) in [("budapest", 1), ("budapest", 2), ("bahrain", 1), ("bahrain", 3)] {
            let told = &told;
            scope.spawn(move || {
                let mut game = driven(id, 8, 12, seed);
                game.proceed();
                let mut radio = Radio::default();
                while !over(&game) {
                    game.advance(Controls::default(), 1.0 / 30.0);
                    if radio.listen(&game, 1.0 / 30.0) {
                        let text = radio.message().unwrap().text.clone();
                        let race = game.race.as_ref().unwrap();
                        let player = race.player.unwrap();
                        let named = (0..8).find(|k| *k != player && text.contains(&game.code(*k)));
                        if let Some(k) = named.filter(|_| ["언더컷", "늦게 멈춘", "피트에서 자리를", "도 멈췄습니다"].iter().any(|word| text.contains(word))) {
                            let ahead = race.racers[player].distance > race.racers[k].distance;
                            assert_eq!(race.racers[player].stops, race.racers[k].stops, "{text}");
                            told.lock().unwrap().push((text.clone(), text.ends_with("앞입니다") == ahead));
                        }
                    }
                }
            });
        }
    });
    let told = told.into_inner().unwrap();
    println!("{told:?}");
    assert!(told.len() >= 2 && told.iter().filter(|(_, right)| *right).count() * 10 >= told.len() * 8, "{told:?}");
}
