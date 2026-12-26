use apex::assist::Aids;
use apex::game::Game;
use apex::profile::{Outcome, Profile, Summary};
use apex::race::{Kind, Phase};
use apex::rating::PLACEMENTS;
use apex::setup::{proven, Setup};
use apex::sim::Controls;
use apex::track::Track;
use apex::tyres::Compound;

fn run(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.advance(Controls::default(), 1.0 / 60.0);
    }
}

#[test]
fn qualifying_leads_to_the_grid_and_the_race() {
    let mut game = Game::on(Track::aurora(), None);
    game.set_setup(Setup { aero: 0, ..Setup::default() });
    game.tyre = 2;
    game.begin(4, 80.0, 3, 5, true);
    let board = game.board().unwrap();
    assert!(board.qualifying && board.waiting.is_some() && board.briefing.is_some());
    assert_eq!(game.race.as_ref().unwrap().kind, Kind::Qualifying);
    assert_eq!(game.car.tyres.compound, Compound::Soft);
    game.proceed();
    run(&mut game, 0.1);
    assert!(game.car.velocity.length() > 20.0 && game.board().unwrap().waiting.is_none());
    while game.race.as_ref().unwrap().phase() != Phase::Over {
        run(&mut game, 1.0);
        assert!(game.time < 200.0);
    }
    game.proceed();
    let race = game.race.as_ref().unwrap();
    assert!(race.kind == Kind::Race && race.laps == 3 && race.phase() == Phase::Grid);
    assert_eq!(*race.order().last().unwrap(), race.player.unwrap());
    assert_eq!(race.racers[race.player.unwrap()].car.tyres.compound, Compound::Hard);
    assert_eq!(game.car.tune, Setup { aero: 0, ..Setup::default() }.tune());
    let board = game.board().unwrap();
    assert!(board.waiting.unwrap() > 14.0 && !board.qualifying);
    assert!(board.rows.iter().all(|row| row.player == row.compound.is_some()));
    assert_eq!(game.call_pit(), Some(Compound::Soft));
    assert_eq!(game.car.tyres.compound, Compound::Soft);
    assert!(game.race.as_ref().unwrap().racers[game.race.as_ref().unwrap().player.unwrap()].call.is_none());
    game.proceed();
    assert!(game.board().unwrap().waiting.is_none());
    run(&mut game, 8.0);
    assert_eq!(game.race.as_ref().unwrap().phase(), Phase::Green);
    assert!(game.board().unwrap().rows.iter().all(|row| row.compound.is_some()));
}

#[test]
fn the_grid_comes_by_itself_after_a_while() {
    let mut game = Game::on(Track::aurora(), None);
    game.begin(2, 80.0, 3, 5, true);
    for _ in 0..200 {
        run(&mut game, 1.0);
        if game.race.as_ref().unwrap().kind == Kind::Race {
            return;
        }
    }
    panic!("still qualifying");
}

#[test]
fn sectors_are_compared_with_the_others() {
    let mut game = Game::on(Track::aurora(), None);
    game.autopilot = true;
    game.begin(4, 40.0, 3, 5, true);
    game.proceed();
    let mut seen = Vec::new();
    for _ in 0..(70 * 60) {
        game.advance(Controls::default(), 1.0 / 60.0);
        if let Some(sector) = game.board().unwrap().sector {
            if seen.last().is_none_or(|last: &(usize, usize)| last.0 != sector.number) {
                seen.push((sector.number, sector.place));
                assert!(sector.gap >= 0.0 && (sector.place == 1) == (sector.gap == 0.0));
            }
        }
    }
    println!("{seen:?}");
    assert_eq!(seen.iter().map(|(number, _)| *number).collect::<Vec<_>>(), [1, 2, 3]);
    assert!(seen.iter().all(|(_, place)| (1..=4).contains(place)));
}

fn outcome(place: usize) -> Outcome {
    Outcome { circuit: "monza".into(), place, from: 0, of: 8, best: Some(84.0 + place as f32), level: 60.0, laps: 5, beaten: None, pace: None, carried: false, late: false, foe: None }
}

#[test]
fn the_profile_counts_races_and_keeps_the_best() {
    let mut profile = Profile::default();
    let gained = profile.finish(&outcome(3), true).unwrap();
    assert!((profile.rating.value - 1000.0 - gained).abs() < 1e-3);
    profile.finish(&outcome(1), true);
    profile.finish(&Outcome { best: None, ..outcome(8) }, true);
    assert_eq!((profile.races, profile.wins, profile.podiums), (3, 1, 2));
    let monza = &profile.circuits["monza"];
    assert_eq!((monza.races, monza.place, monza.lap), (3, Some(1), Some(85.0)));
    profile.lap("spa", 101.5);
    profile.lap("spa", 103.0);
    assert_eq!(profile.circuits["spa"].lap, Some(101.5));
    assert_eq!(profile.circuits["spa"].place, None);
    assert!(PLACEMENTS > 3 && profile.rating.tier().is_none());
}

#[test]
fn the_profile_survives_a_restart_and_a_crash_while_saving() {
    let folder = std::env::temp_dir().join(format!("apex_profile_{}", std::process::id()));
    let store = apex::store::Store::at(folder.clone());
    let mut profile = Profile::default();
    profile.finish(&outcome(2), true);
    profile.save(&store).unwrap();
    std::fs::write(folder.join("profile.json.new"), "{ half").unwrap();
    assert_eq!(Profile::load(&store), profile);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_new_race_starts_with_qualifying_again() {
    let mut game = Game::on(Track::aurora(), None);
    game.begin(3, 80.0, 2, 5, true);
    game.restart();
    assert_eq!(game.race.as_ref().unwrap().kind, Kind::Qualifying);
    game.begin(3, 80.0, 2, 5, false);
    assert_eq!(game.race.as_ref().unwrap().kind, Kind::Race);
    game.restart();
    assert!(game.board().unwrap().waiting.is_some());
}

#[test]
fn a_finished_race_is_counted_once() {
    let mut game = Game::on(Track::aurora(), None);
    game.autopilot = true;
    game.begin(2, 0.0, 1, 5, false);
    game.proceed();
    let mut seen = Vec::new();
    for _ in 0..400 {
        run(&mut game, 0.5);
        seen.extend(game.outcome());
        if game.race.as_ref().unwrap().phase() == Phase::Over && game.outcome().is_none() {
            break;
        }
    }
    assert_eq!(seen.len(), 1);
    assert_eq!((seen[0].circuit.as_str(), seen[0].of, seen[0].level), ("aurora_speedway", 2, 0.0));
    assert!(seen[0].best.is_some() && (1..=2).contains(&seen[0].place));
    let summary = Summary::of(&game, None, 60, false, None).unwrap();
    assert_eq!(summary.rows.len(), 2);
    assert!(summary.rows[seen[0].place - 1].player && summary.ahead.is_some());
    assert!(summary.rows[1].time.starts_with('+'));
}

#[test]
fn only_ranked_races_change_the_rating() {
    let mut profile = Profile::default();
    assert_eq!(profile.finish(&outcome(1), false), None);
    assert_eq!((profile.rating.value, profile.rating.races, profile.wins), (1000.0, 0, 1));
    assert!(profile.finish(&outcome(1), true).unwrap() > 0.0);
}

#[test]
fn opponents_match_the_rating() {
    let mut profile = Profile::default();
    for (rating, level) in [(1000.0, 28.6), (1440.0, 60.0), (300.0, 0.0), (2600.0, 100.0)] {
        profile.rating.value = rating;
        assert!((profile.level() - level).abs() < 0.1, "{rating} {}", profile.level());
    }
}

#[test]
fn recent_circuits_come_back_less_often() {
    let mut profile = Profile::default();
    let mut counts = std::collections::BTreeMap::new();
    let mut close = 0;
    let mut last: Vec<String> = Vec::new();
    let mut seed = 7u32;
    for _ in 0..2000 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let circuit = profile.draw((seed >> 8) as f32 / (1 << 24) as f32);
        close += last.contains(&circuit) as u32;
        last.push(circuit.clone());
        last.drain(..last.len().saturating_sub(5));
        *counts.entry(circuit).or_insert(0) += 1;
    }
    assert_eq!(counts.len(), 25);
    assert!(counts.values().all(|count| (30..=140).contains(count)), "{counts:?}");
    assert!(close < 100, "{close}");
}

#[test]
fn leaving_early_counts_as_last_but_a_finished_race_keeps_its_place() {
    let mut game = Game::on(Track::aurora(), None);
    game.begin(4, 0.0, 1, 5, false);
    game.proceed();
    run(&mut game, 10.0);
    assert_eq!(game.abandoned(4).place, 4);
    let race = game.race.as_mut().unwrap();
    let player = race.player.unwrap();
    race.racers[player].finish = Some(1.0);
    assert_eq!(game.abandoned(4).place, 1);
}

#[test]
fn the_opponent_closest_in_skill_is_the_nemesis_and_beating_one_pays() {
    let mut game = Game::on(Track::aurora(), None);
    game.begin(8, 60.0, 1, 5, false);
    let race = game.race.as_ref().unwrap();
    let chosen = race.nemesis().unwrap();
    let away = |k: usize| (race.racers[k].rival.as_ref().unwrap().pace.difficulty - 60.0).abs();
    let player = race.player.unwrap();
    assert_ne!(chosen, player);
    (0..8).filter(|k| *k != player).for_each(|k| assert!(away(chosen) <= away(k)));
    let board = game.board().unwrap();
    assert_eq!(board.rows.iter().filter(|row| row.nemesis).count(), 1);
    game.proceed();
    let race = game.race.as_mut().unwrap();
    race.racers[player].finish = Some(1.0);
    assert_eq!(game.abandoned(8).beaten, Some(true));
    let paid = |beaten| Profile::reward(&Outcome { beaten, ..outcome(4) }, true);
    assert!(paid(Some(true)) > paid(Some(false)));
    assert_eq!(paid(Some(false)), paid(None));
}

#[test]
fn a_ranked_match_lasts_ten_minutes_on_average() {
    let times: Vec<(f32, u32)> = apex::course::BUNDLED
        .iter()
        .map(|(id, _)| {
            let ladder = std::sync::Arc::new(apex::rival::Ladder::new(&Track::named(id).unwrap()));
            let laps = apex::race::ranked_laps(&ladder);
            assert!((4..=5).contains(&laps), "{id} {laps}");
            let lap = ladder.pace(50.0).lap;
            let time = 10.0 + 45.0 + lap * 1.05 + 15.0 + 30.0 + lap * laps as f32;
            println!("{id} {laps} laps {time:.0} s");
            (time, laps)
        })
        .collect();
    let average = times.iter().map(|t| t.0).sum::<f32>() / times.len() as f32;
    assert!(average <= 600.0, "{average}");
    assert!(times.iter().any(|t| t.1 == 5) && times.iter().any(|t| t.1 == 4));
}

#[test]
fn a_four_lap_race_still_leaves_a_choice_about_the_stop() {
    let track = Track::named("bahrain").unwrap();
    let mut plans = std::collections::BTreeMap::new();
    for seed in 0..8 {
        for racer in &apex::race::Race::new(&track, 8, None, 60.0, 4, seed).racers {
            let (lap, next) = racer.plan[0];
            *plans.entry((racer.car.tyres.compound.index(), next.index(), lap)).or_insert(0) += 1;
        }
    }
    println!("{plans:?}");
    assert!(plans.len() >= 3 && plans.values().all(|count| *count < 40));
}

#[test]
fn walking_away_from_a_ranked_race_is_a_last_place_at_the_next_start() {
    let folder = std::env::temp_dir().join(format!("apex_stake_{}", std::process::id()));
    let store = apex::store::Store::at(folder.clone());
    let mut profile = Profile::default();
    profile.stake("monza", 60.0, 22);
    profile.save(&store).unwrap();
    let mut next = Profile::load(&store);
    let lost = next.settle().unwrap();
    assert!(lost < 0.0 && next.rating.value < 1000.0);
    assert_eq!((next.races, next.circuits["monza"].place, next.wallet.credits), (1, Some(22), profile.wallet.credits));
    assert_eq!(next.settle(), None);
    std::fs::remove_dir_all(folder).unwrap();

    profile.finish(&outcome(3), true);
    assert_eq!(profile.settle(), None);
    profile.stake("monza", 60.0, 22);
    profile.forfeit(&outcome(8));
    assert_eq!(profile.settle(), None);
}

#[test]
fn the_drawn_circuit_stays_until_it_is_raced() {
    let mut profile = Profile::default();
    let first = profile.matched(0.1);
    assert_eq!(profile.matched(0.9), first);
    profile.finish(&outcome(3), false);
    assert_eq!(profile.matched(0.5), first);
    profile.finish(&outcome(3), true);
    assert_ne!(profile.matched(0.9), first);
}

#[test]
fn longer_and_harder_races_pay_more() {
    let paid = |laps, level| Profile::reward(&Outcome { laps, level, ..outcome(1) }, false);
    assert!(paid(1, 60.0) * 3 < paid(5, 60.0), "{} {}", paid(1, 60.0), paid(5, 60.0));
    assert!(paid(10, 60.0) > paid(5, 60.0) && paid(5, 100.0) > paid(5, 60.0) && paid(5, 60.0) > paid(5, 0.0));
    let ranked = |laps| Profile::reward(&Outcome { laps, ..outcome(1) }, true);
    assert_eq!(ranked(4), ranked(5));
}

#[test]
fn crossing_the_line_ends_the_race_for_the_player() {
    let mut game = Game::on(Track::aurora(), None);
    game.begin(4, 0.0, 1, 5, false);
    game.proceed();
    run(&mut game, 9.0);
    let race = game.race.as_mut().unwrap();
    let player = race.player.unwrap();
    let length = game.track.length;
    race.racers[player].put(&game.track, length - 20.0, 0.0);
    race.racers[player].distance = length - 20.0;
    race.racers[player].s = length - 20.0;
    race.racers[player].car.roll(50.0);
    game.car = race.racers[player].car.clone();
    assert!(!game.board().unwrap().done);
    run(&mut game, 1.0);
    let board = game.board().unwrap();
    assert!(board.done && !board.over);
    let place = board.rows.iter().position(|row| row.player).unwrap();
    assert_eq!(place, 0);
    run(&mut game, 12.0);
    assert!(game.car.velocity.length() > 15.0, "{}", game.car.velocity.length());
    assert!(game.race.as_ref().unwrap().racers[player].d.abs() < game.track.half_width + 1.0);
    game.proceed();
    run(&mut game, 2.0);
    assert_eq!(game.race.as_ref().unwrap().phase(), Phase::Over);
    assert!(game.outcome().is_some());
}

#[test]
fn the_result_lists_laps_stops_tyres_and_penalties() {
    let mut game = Game::on(Track::aurora(), None);
    game.begin(4, 60.0, 2, 5, false);
    game.proceed();
    run(&mut game, 9.0);
    let race = game.race.as_mut().unwrap();
    for (k, racer) in race.racers.iter_mut().enumerate() {
        racer.finish = Some(100.0 + k as f32);
        racer.best = Some(48.0 + k as f32);
    }
    race.racers[2].stops = 1;
    race.racers[2].used = vec![Compound::Soft, Compound::Hard];
    race.racers[2].conduct.penalty = 5.0;
    let summary = Summary::of(&game, None, 0, false, None).unwrap();
    let last = &summary.rows[3];
    assert_eq!((last.stops, last.penalty, last.best, last.tyres.as_slice()), (1, 5.0, Some(50.0), &[Compound::Soft, Compound::Hard][..]));
    assert!(summary.rows[0].quickest && !last.quickest);
    assert_eq!(summary.rows[0].tyres.len(), 1);
}

#[test]
fn a_race_measures_the_pace_of_the_player_against_the_rivals() {
    let track = Track::named("monza").unwrap();
    let ladder = std::sync::Arc::new(apex::rival::Ladder::new(&track));
    let mut race = apex::race::Race::new(&track, 8, Some(3), 60.0, 5, 1);
    assert_eq!(race.measured(), None);
    for wanted in [10.0f32, 55.0, 95.0] {
        for k in 0..race.racers.len() {
            let level = race.racers[k].rival.as_ref().map_or(wanted, |rival| rival.pace.difficulty);
            race.racers[k].best = Some(ladder.pace(level).lap * 1.02);
        }
        let found = race.measured().unwrap();
        assert!((found - wanted).abs() < 4.0, "{wanted} {found}");
    }
    race.racers[3].best = None;
    assert_eq!(race.measured(), None);
}

#[test]
fn the_first_ranked_races_move_the_rating_to_the_measured_pace() {
    let mut profile = Profile::default();
    let quick = Outcome { pace: Some(95.0), ..outcome(1) };
    let gained = profile.finish(&quick, true).unwrap();
    assert!(gained > 300.0 && (profile.rating.value - 1000.0 - gained).abs() < 1e-2, "{gained}");
    assert!(profile.level() > 50.0);
}

#[test]
fn the_lessons_find_the_starting_level() {
    let mut profile = Profile::default();
    assert!(profile.taught(20.0));
    assert!((profile.level() - 20.0).abs() < 0.5, "{}", profile.level());
    profile.finish(&outcome(3), true);
    assert!(!profile.taught(80.0));
    assert!(profile.level() < 40.0);
}

#[test]
fn a_long_race_splits_the_rivals_between_one_and_two_stops() {
    for (id, laps) in [("monza", 27), ("spa", 44), ("monaco", 39)] {
        let track = Track::named(id).unwrap();
        let mut stops = [0; 3];
        for seed in 0..4 {
            for racer in &apex::race::Race::new(&track, 22, None, 60.0, laps, seed).racers {
                stops[racer.plan.len()] += 1;
                assert!(racer.plan.windows(2).all(|pair| pair[0].0 < pair[1].0) && racer.plan.iter().all(|(lap, _)| *lap < laps));
            }
        }
        println!("{id} {laps} {stops:?}");
        assert!(stops[1] > 15 && stops[2] > 15, "{id} {stops:?}");
    }
}

#[test]
fn a_setup_chosen_during_a_race_waits_for_the_next_one() {
    let mut game = Game::on(Track::aurora(), None);
    let (fitted, planned) = (Setup::default(), Setup { aero: 0, ..Setup::default() });
    game.set_setup(fitted);
    game.begin(4, 60.0, 3, 5, false);
    game.proceed();
    run(&mut game, 12.0);
    assert_eq!(game.race.as_ref().unwrap().phase(), Phase::Green);
    game.plan_setup(planned);
    let own = |game: &Game| { let race = game.race.as_ref().unwrap(); race.racers[race.player.unwrap()].car.tune };
    assert_eq!((game.car.tune, own(&game), game.raced_setup()), (fitted.tune(), fitted.tune(), fitted));
    game.reset();
    assert_eq!((game.car.tune, own(&game)), (fitted.tune(), fitted.tune()));
    game.restart();
    assert_eq!((game.car.tune, own(&game), game.raced_setup()), (planned.tune(), planned.tune(), planned));
}

#[test]
fn a_grid_place_won_by_the_car_itself_is_not_the_players() {
    let mut game = Game::on(Track::aurora(), None);
    game.begin(4, 80.0, 3, 5, true);
    game.set_aids(Aids { auto: true, ..Aids::default() });
    run(&mut game, 5.0);
    game.set_aids(Aids::default());
    assert!(game.is_carried());
    game.proceed();
    while game.race.as_ref().unwrap().kind == Kind::Qualifying {
        run(&mut game, 1.0);
        game.proceed();
        assert!(game.time < 300.0);
    }
    assert!(game.is_carried(), "the qualifying lap is forgotten");
    game.begin(4, 80.0, 3, 5, false);
    assert!(!game.is_carried());
}

#[test]
fn a_reset_after_the_flag_leaves_the_gears_to_the_car() {
    let mut game = Game::on(Track::aurora(), None);
    game.autopilot = true;
    game.set_aids(Aids { gears: false, ..Aids::default() });
    game.begin(2, 60.0, 1, 3, false);
    game.proceed();
    while !game.race.as_ref().unwrap().is_done() {
        if game.car.rpm > 11300.0 { game.shift(1) } else if game.car.rpm < 7000.0 && game.car.gear > 1 { game.shift(-1) }
        run(&mut game, 1.0 / 60.0);
        assert!(game.time < 300.0);
    }
    game.reset();
    run(&mut game, 15.0);
    assert!(!game.car.manual && game.car.gear > 2, "gear {} at {:.0} rpm", game.car.gear, game.car.rpm);
}

#[test]
fn without_qualifying_the_setup_decides_where_the_race_begins() {
    let start = |setup: Setup| {
        let mut game = Game::on(Track::named("monza").unwrap(), None);
        game.set_setup(setup);
        game.begin(10, 70.0, 5, 3, false);
        let race = game.race.as_ref().unwrap();
        let mut slots: Vec<f32> = race.racers.iter().map(|racer| racer.s).collect();
        slots.sort_by(|a, b| b.total_cmp(a));
        slots.dedup();
        assert_eq!(slots.len(), 10, "everyone has a slot of their own");
        let place = race.order().iter().position(|k| Some(*k) == race.player).unwrap() + 1;
        game.restart();
        let race = game.race.as_ref().unwrap();
        let again = race.order().iter().position(|k| Some(*k) == race.player).unwrap() + 1;
        assert!(again.abs_diff(place) <= 1, "a restart keeps it: {place} {again}");
        place
    };
    let right = proven("monza").unwrap();
    let (fitting, usual, wrong) = (start(right), start(Setup::default()), start(Setup { aero: 2, gearbox: 0, suspension: 0, wing: 1.0, ratio: -1.0, ..Setup::default() }));
    println!("{fitting} {usual} {wrong}");
    assert!((3..=6).contains(&fitting) && usual > fitting && wrong >= 9, "{fitting} {usual} {wrong}");
}
