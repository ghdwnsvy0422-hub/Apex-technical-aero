use apex::course::BUNDLED;
use apex::game::Game;
use apex::radio::Radio;
use apex::menu::Settings;
use apex::light::{hours, Time};
use apex::race::{Phase, Race};
use apex::sim::{Controls, TICK};
use apex::track::Track;
use apex::tyres::Compound;
use apex::weather::{chance, Sky, Weather};

fn quickest(water: f32) -> Compound {
    Compound::EVERY.into_iter().max_by(|a, b| a.hold(water).total_cmp(&b.hold(water))).unwrap()
}

#[test]
fn each_tyre_has_its_own_weather() {
    assert!(!quickest(0.0).is_grooved());
    assert_eq!(quickest(0.35), Compound::Intermediate);
    assert_eq!(quickest(0.95), Compound::Wet);
    for compound in Compound::EVERY {
        let holds: Vec<f32> = (0..=20).map(|k| compound.hold(k as f32 / 20.0)).collect();
        assert!(holds.windows(2).all(|pair| pair[1] < pair[0]), "{compound:?} {holds:?}");
        assert!(holds[20] > 0.4, "{compound:?} {holds:?}");
    }
}

#[test]
fn a_forecast_keeps_its_promise() {
    assert!(Weather::new(Sky::Dry, 600.0, 3).is_dry());
    let (mut drying, mut wetting) = (0, 0);
    for seed in 0..60 {
        for seconds in [170.0, 900.0, 5400.0] {
            let rainy = Weather::new(Sky::Rain, seconds, seed);
            assert!((0..100).all(|k| quickest(rainy.water(k as f32 * 0.01 * seconds)).is_grooved()), "{seed} {seconds}");
            let changing = Weather::new(Sky::Changing, seconds, seed);
            let grooved: Vec<bool> = (0..100).map(|k| quickest(changing.water(k as f32 * 0.01 * seconds)).is_grooved()).collect();
            assert!(grooved.iter().any(|g| *g) && grooved.iter().any(|g| !*g), "{seed} {seconds}");
            drying += grooved[0] as u32;
            wetting += !grooved[0] as u32;
            assert!((0..200).all(|k| (0.0..=1.0).contains(&changing.water(k as f32 * 0.01 * seconds)) && (0.0..=1.0).contains(&changing.rain(k as f32 * 0.01 * seconds))));
        }
    }
    assert!(drying > 20 && wetting > 20, "{drying} {wetting}");
}

#[test]
fn rain_falls_where_it_really_rains() {
    let falls = |id: &str| (0..400).filter(|seed| Sky::Forecast.over(id, *seed) != Sky::Dry).count() as f32 / 400.0;
    for (id, _) in BUNDLED {
        assert!((falls(id) - chance(id)).abs() < 0.08, "{id} {} {}", falls(id), chance(id));
    }
    assert!(falls("spa") > falls("bahrain") + 0.3);
}

fn run(race: &mut Race, track: &Track, until: impl Fn(&Race) -> bool) {
    while !until(race) && race.phase() != Phase::Over && race.clock < 2400.0 {
        race.step(track, Controls::default());
    }
}

fn lap_in(sky: Sky, water: f32) -> f32 {
    let track = Track::named("spielberg").unwrap();
    let mut race = Race::new(&track, 1, None, 80.0, 3, 5);
    if sky != Sky::Dry {
        race.expect(Weather::steady(water, water));
    }
    run(&mut race, &track, |race| race.racers[0].finish.is_some());
    race.racers[0].best.unwrap()
}

#[test]
fn a_wet_lap_is_slower_but_driven() {
    let (dry, damp, soaked) = (lap_in(Sky::Dry, 0.0), lap_in(Sky::Rain, 0.35), lap_in(Sky::Rain, 0.95));
    assert!((1.04..1.16).contains(&(damp / dry)), "{dry} {damp}");
    assert!((1.10..1.30).contains(&(soaked / dry)) && soaked > damp, "{dry} {damp} {soaked}");
}

#[test]
fn everyone_changes_tyres_when_the_rain_comes() {
    let track = Track::named("spielberg").unwrap();
    let mut race = Race::new(&track, 10, None, 80.0, 12, 4);
    let seconds = race.ladder.lap(1.0) * 12.0;
    let seed = (0..99).find(|seed| { let sky = Weather::new(Sky::Changing, seconds, *seed); sky.water(0.0) == 0.0 && sky.water(seconds * 0.95) > 0.5 && sky.starts(0.0).unwrap() < seconds * 0.35 }).unwrap();
    race.expect(Weather::new(Sky::Changing, seconds, seed));
    assert!(race.racers.iter().all(|racer| !racer.car.tyres.compound.is_grooved()), "it is dry at the start");
    let rain = race.weather.starts(0.0).unwrap();
    run(&mut race, &track, |race| race.green() > rain + 230.0);
    let changed = race.racers.iter().filter(|racer| racer.retired || racer.car.tyres.compound.is_grooved()).count();
    assert!(changed >= 9, "{changed}");
    run(&mut race, &track, |_| false);
    assert!(race.racers.iter().filter(|racer| racer.finish.is_some()).count() >= 8);
    assert!(race.racers.iter().all(|racer| racer.conduct.penalty < 30.0), "the two tyre rule rests in the rain");
    let rescues: usize = race.racers.iter().map(|racer| racer.rescues).sum();
    assert!(rescues <= 3, "{rescues} rescues");
}

#[test]
fn a_wet_start_is_made_on_wet_tyres() {
    let track = Track::named("spielberg").unwrap();
    let mut race = Race::new(&track, 10, None, 80.0, 6, 4);
    race.expect(Weather::steady(0.5, 0.45));
    assert!(race.racers.iter().all(|racer| racer.car.tyres.compound == Compound::Intermediate));
    for _ in 0..(8.0 / TICK) as usize {
        race.step(&track, Controls::default());
    }
    assert!((race.racers[0].car.water - 0.45).abs() < 0.05);
}

fn wet_game(sky: Sky, water: f32) -> Game {
    let mut game = Game::on(Track::named("spielberg").unwrap(), None);
    game.sky = sky;
    game.line_up(6, 60.0, 8, 3);
    if water > 0.0 {
        game.endure(Weather::steady(water, water));
    }
    game
}

#[test]
fn a_rainy_race_is_never_begun_on_slicks() {
    let mut game = wet_game(Sky::Rain, 0.0);
    assert!(!game.is_fair() && game.rain() > 0.05);
    assert!(game.car.tyres.compound.is_grooved());
    game.restart();
    assert!(!game.is_fair() && game.car.tyres.compound.is_grooved(), "starting again keeps the weather");
    assert!(wet_game(Sky::Dry, 0.0).is_fair());
}

#[test]
fn qualifying_in_the_rain_is_wet_too() {
    let mut game = Game::on(Track::named("spielberg").unwrap(), None);
    game.sky = Sky::Rain;
    game.begin(6, 60.0, 5, 3, true);
    let race = game.race.as_ref().unwrap();
    assert!(race.racers.iter().all(|racer| racer.car.tyres.compound.is_grooved()));
}

#[test]
fn the_pit_wall_offers_every_tyre_only_in_mixed_weather() {
    let offered = |mut game: Game| {
        while game.race.as_ref().unwrap().phase() == Phase::Grid {
            game.advance(Controls::default(), 1.0 / 60.0);
        }
        let mut all = Vec::new();
        while let Some(compound) = game.call_pit() {
            all.push(compound);
        }
        all
    };
    assert_eq!(offered(wet_game(Sky::Dry, 0.0)).len(), 3);
    assert_eq!(offered(wet_game(Sky::Dry, 0.5)).len(), 5);
}

#[test]
fn driving_alone_can_be_wet() {
    let mut game = Game::on(Track::named("spielberg").unwrap(), None);
    game.venture(Sky::Rain, 1200.0, 4);
    assert!(game.water() > 0.12 && game.car.tyres.compound.is_grooved());
    for _ in 0..60 {
        game.advance(Controls::default(), 1.0 / 60.0);
    }
    assert!(game.car.water > 0.12);
    game.reset();
    assert!(game.car.tyres.compound.is_grooved(), "coming back to the track keeps the tyres");
}

#[test]
fn the_engineer_warns_of_the_rain_and_of_wrong_tyres() {
    let mut game = Game::on(Track::named("spielberg").unwrap(), None);
    game.set_aids(apex::assist::Aids { auto: true, ..Default::default() });
    game.line_up(2, 60.0, 9, 3);
    let seconds = game.race.as_ref().unwrap().ladder.lap(1.0) * 9.0;
    let sky = (0..99).map(|seed| Weather::new(Sky::Changing, seconds, seed)).find(|sky| sky.water(0.0) == 0.0 && sky.starts(0.0).is_some_and(|start| start > 160.0 && start < 330.0) && sky.water(seconds * 0.8) > 0.4).unwrap();
    game.endure(sky);
    let mut radio = Radio::default();
    let mut heard = Vec::new();
    while game.race.as_ref().unwrap().green() < seconds * 0.8 {
        game.advance(Controls::default(), 1.0 / 60.0);
        if radio.listen(&game, 1.0 / 60.0) {
            heard.push(radio.message().unwrap().text.clone());
        }
    }
    let at = |word: &str| heard.iter().position(|text| text.contains(word));
    let (rain, wet) = (at("비가 옵니다"), at("노면"));
    assert!(rain.is_some() && wet.is_some() && rain < wet, "{heard:?}");
    assert!(game.car.tyres.compound.is_grooved(), "the chauffeur changes tyres: {heard:?}");
}

#[test]
fn rain_brings_clouds_that_nobody_can_choose() {
    assert_eq!(Time::under("day", false), "cloudy");
    assert_eq!(Time::under("night", false), "night");
    assert_eq!(Time::under("sunset", true), "sunset");
    assert!(Time::named("cloudy").is_ok() && hours().iter().all(|time| time.name != "cloudy"));
    let kept = serde_json::json!({ "time": "cloudy", "weather": "changing", "tyre": 4 });
    let read = Settings::read(&kept);
    assert_eq!((read.time.as_str(), read.weather, read.tyre), ("day", Sky::Changing, 4));
}

#[test]
fn a_changing_sky_leaves_nobody_standing_on_the_wrong_tyres() {
    let track = Track::named("aurora_speedway").unwrap();
    let rescued = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for seed in [1, 2, 3, 9] {
            let (track, rescued) = (&track, &rescued);
            scope.spawn(move || {
                let mut race = Race::new(track, 20, None, 70.0, 5, seed);
                let seconds = race.ladder.lap(1.0) * 5.0;
                race.expect(Weather::new(Sky::Changing, seconds, seed));
                run(&mut race, track, |_| false);
                rescued.lock().unwrap().push((seed, race.racers.iter().map(|racer| racer.rescues).sum::<usize>()));
            });
        }
    });
    let rescued = rescued.into_inner().unwrap();
    println!("{rescued:?}");
    assert!(rescued.iter().all(|(_, count)| *count <= 1), "{rescued:?}");
}

#[test]
fn nobody_comes_in_again_and_again_while_the_track_dries() {
    let track = Track::named("spielberg").unwrap();
    std::thread::scope(|scope| {
        for seed in [1, 2] {
            let track = &track;
            scope.spawn(move || {
                let mut race = Race::new(track, 5, None, 70.0, 20, seed);
                let seconds = race.ladder.lap(1.0) * 20.0;
                race.expect(Weather::new(Sky::Changing, seconds, seed));
                run(&mut race, track, |_| false);
                for racer in &race.racers {
                    let same = racer.used.windows(2).filter(|pair| pair[0] == pair[1]).count();
                    assert!(same <= 1 && racer.stops <= 4, "{seed} {:?}", racer.used);
                }
            });
        }
    });
}

#[test]
fn worn_out_slicks_are_changed_once_the_rain_is_over() {
    let track = Track::named("spielberg").unwrap();
    let mut race = Race::new(&track, 2, None, 70.0, 40, 2);
    race.expect(Weather::new(Sky::Changing, race.ladder.lap(1.0) * 40.0, 2));
    let mut dead = [0; 2];
    let mut laps = [0; 2];
    while race.phase() != Phase::Over && race.clock < 4500.0 {
        race.step(&track, Controls::default());
        for (k, racer) in race.racers.iter().enumerate() {
            let lap = racer.lap(track.length);
            if lap > laps[k] {
                laps[k] = lap;
                dead[k] += (racer.car.tyres.wear() >= 0.99 && racer.finish.is_none()) as u32;
            }
        }
    }
    println!("dead {dead:?} used {:?}", race.racers.iter().map(|racer| racer.used.clone()).collect::<Vec<_>>());
    assert!(dead.iter().all(|laps| *laps <= 3), "{dead:?}");
}

#[test]
fn a_rival_forgets_a_wet_stop_when_the_rain_does_not_come() {
    let track = Track::aurora();
    let mut race = Race::new(&track, 6, None, 60.0, 6, 3);
    let weather = (0..200).map(|seed| Weather::new(Sky::Changing, 3000.0, seed)).find(|weather| !weather.is_dry() && (0..45).all(|t| weather.water(t as f32 * 20.0) < 0.01)).unwrap();
    race.expect(weather);
    while race.green() < 25.0 {
        race.step(&track, Controls::default());
    }
    let lap = race.racers[2].lap(track.length);
    race.racers[2].plan = vec![(lap, Compound::Wet)];
    while race.green() < 28.0 {
        race.step(&track, Controls::default());
    }
    assert!(!race.racers[2].pitting && race.racers[2].plan.is_empty(), "{:?}", race.racers[2].plan);
}

#[test]
fn nobody_changes_wet_tyres_for_wet_tyres_in_a_short_race() {
    let mean = |seed: u32, allowed: bool| {
        let track = Track::named("aurora_speedway").unwrap();
        let mut race = Race::new(&track, 8, None, 60.0, 5, seed);
        race.expect(Weather::new(Sky::Rain, race.ladder.lap(1.0) * 5.0, seed));
        while race.phase() != Phase::Over && race.clock < 1300.0 {
            race.step(&track, Controls::default());
            for racer in race.racers.iter_mut().filter(|racer| !allowed && !racer.car.damage.is_serious()) {
                racer.plan.clear();
                racer.pitting = false;
            }
        }
        race.racers.iter().map(|racer| racer.finish.unwrap()).sum::<f32>() / 8.0
    };
    std::thread::scope(|scope| {
        for seed in 1..=3 {
            scope.spawn(move || {
                let (free, kept) = (mean(seed, true), mean(seed, false));
                assert!(free < kept + 3.0, "{seed}: stopping costs {:.1} s a car", free - kept);
            });
        }
    });
}

#[test]
fn practice_shows_what_the_tyre_is_worth_without_wearing_it_out() {
    let lap = |tyre: usize| {
        let mut game = Game::on(Track::named("spielberg").unwrap(), None);
        game.tyre = tyre;
        game.set_aids(apex::assist::Aids { auto: true, ..Default::default() });
        game.venture(Sky::Dry, 1200.0, 4);
        game.fly(Default::default());
        assert_eq!(game.car.tyres.compound.index(), tyre);
        let mut laps = Vec::new();
        for _ in 0..60 * 280 {
            game.advance(Controls::default(), 1.0 / 60.0);
            if let Some(last) = game.timer.last.filter(|last| laps.last() != Some(last)) {
                laps.push(last);
            }
            if laps.len() == 3 {
                break;
            }
        }
        assert_eq!(laps.len(), 3, "three laps are driven on tyre {tyre}");
        assert!((laps[1] - laps[2]).abs() < 0.3 && game.car.tyres.wear() == 0.0, "practice tyres do not fade: {laps:?}");
        game.reset();
        assert_eq!(game.car.tyres.compound.index(), tyre);
        laps[2]
    };
    let times: Vec<f32> = std::thread::scope(|scope| (0..3).map(|tyre| scope.spawn(move || lap(tyre))).collect::<Vec<_>>().into_iter().map(|run| run.join().unwrap()).collect());
    assert!(times[0] + 0.25 < times[1] && times[1] + 0.1 < times[2] && times[2] < times[0] + 3.0, "soft, medium and hard in order: {times:?}");
}

#[test]
fn a_restart_keeps_the_weather_of_the_day() {
    let mut game = Game::on(Track::named("spa").unwrap(), None);
    game.sky = Sky::Forecast;
    for seed in 0..12 {
        game.begin(4, 60.0, 10, seed, seed % 2 == 0);
        let (before, order) = (game.weather.clone(), game.race.as_ref().unwrap().racers.len());
        game.restart();
        game.restart();
        assert_eq!((game.weather.clone(), game.race.as_ref().unwrap().racers.len()), (before, order), "{seed}");
    }
}

#[test]
fn skipping_the_qualifying_keeps_the_weather_of_the_day() {
    let mut game = Game::on(Track::named("spa").unwrap(), None);
    game.sky = Sky::Forecast;
    for seed in 0..12 {
        game.foretell(seed + 100);
        game.begin(4, 60.0, 10, seed, true);
        let sky = |game: &Game| (0..40).map(|k| game.weather.water(k as f32 * 20.0) > 0.0).collect::<Vec<_>>();
        let before = sky(&game);
        assert!(game.call_pit().is_none() && game.race.as_ref().unwrap().kind == apex::race::Kind::Race);
        assert_eq!(sky(&game).contains(&true), before.contains(&true), "{seed}");
    }
}

#[test]
fn a_new_race_after_the_finish_draws_new_weather_but_a_season_round_keeps_its_own() {
    use apex::assist::Aids;
    use apex::game::Game;
    use apex::race::Phase;
    for formed in [false, true] {
        let mut game = Game::on(Track::named("spielberg").unwrap(), None);
        game.sky = Sky::Changing;
        game.formed = formed;
        game.set_aids(Aids { auto: true, ..Aids::default() });
        game.foretell(77);
        game.begin(2, 40.0, 1, 5, false);
        let first = game.weather.clone();
        game.proceed();
        while game.race.as_ref().unwrap().phase() != Phase::Over && !game.race.as_ref().unwrap().is_done() {
            game.advance(Default::default(), 1.0 / 30.0);
        }
        game.restart();
        assert_eq!(game.weather == first, formed);
    }
}

#[test]
fn the_stop_for_the_rain_is_foreseen_and_named_with_its_lap() {
    use apex::assist::Aids;
    let mut told = Vec::new();
    for seed in 0..40 {
        let seconds = 12.0 * 75.0;
        let sky = Weather::new(Sky::Changing, seconds, seed);
        if sky.water(0.0) > 0.0 || sky.water(seconds * 0.7) < 0.5 || told.len() == 3 {
            continue;
        }
        let mut game = Game::on(Track::named("spielberg").unwrap(), None);
        game.set_aids(Aids { auto: true, ..Aids::default() });
        game.line_up(6, 60.0, 12, 4);
        game.endure(sky);
        game.proceed();
        let mut first = None;
        loop {
            game.advance(Controls::default(), 1.0 / 30.0);
            let race = game.race.as_ref().unwrap();
            let own = &race.racers[race.player.unwrap()];
            if first.is_none() && race.green() > 5.0 {
                first = Some(race.next_stop().expect("a stop is foreseen"));
            }
            if own.service.is_some() || own.finish.is_some() || race.clock > seconds {
                told.push((first.unwrap(), own.lap(game.track.length), own.coming));
                break;
            }
        }
    }
    println!("{told:?}");
    assert_eq!(told.len(), 3);
    for (stop, lap, compound) in told {
        assert!(stop.compound.is_grooved() && compound.is_some_and(|compound| compound.is_grooved()));
        assert!(stop.lap.abs_diff(lap) <= 1, "foreseen in lap {} and made in lap {lap}", stop.lap);
    }
}

#[test]
fn nobody_puts_on_rain_tyres_long_before_the_rain() {
    let track = Track::named("spielberg").unwrap();
    let seconds = Race::new(&track, 6, None, 70.0, 12, 1).ladder.lap(1.0) * 12.0;
    let skies = (1..200).map(|seed| (seed, Weather::new(Sky::Changing, seconds, seed))).filter(|(_, sky)| sky.water(0.0) == 0.0 && sky.water(seconds * 0.7) > 0.4 && sky.starts(0.0).is_some_and(|start| start > 230.0)).take(4);
    let early = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for (seed, sky) in skies {
            let (track, early) = (&track, &early);
            scope.spawn(move || {
                let mut race = Race::new(track, 6, None, 70.0, 12, seed);
                race.expect(sky);
                let rain = race.weather.starts(0.0).unwrap();
                let mut stops = vec![None; 6];
                while race.phase() != Phase::Over && race.clock < 2400.0 {
                    race.step(track, Controls::default());
                    for k in (0..6).filter(|k| race.racers[*k].car.tyres.compound.is_grooved()) {
                        stops[k].get_or_insert(race.green() - rain);
                    }
                }
                early.lock().unwrap().push((seed, stops));
            });
        }
    });
    let early = early.into_inner().unwrap();
    println!("{early:?}");
    assert_eq!(early.len(), 4);
    assert!(early.iter().flat_map(|(_, stops)| stops).flatten().all(|since| *since > -90.0), "{early:?}");
}

#[test]
fn the_pit_key_the_card_and_the_radio_name_the_same_tyre() {
    let mut due = 0;
    for circuit in ["montreal", "spa"] {
        let track = Track::named(circuit).unwrap();
        for seed in 1..6 {
            let mut game = Game::on(track.clone(), None);
            game.sky = Sky::Changing;
            game.set_aids(apex::assist::Aids { auto: true, ..Default::default() });
            game.begin(4, 40.0, 7, seed, false);
            let mut radio = Radio::default();
            for _ in 0..(900.0 / 0.05) as usize {
                let race = game.race.as_ref().unwrap();
                if race.waiting().is_some() {
                    game.proceed();
                    continue;
                }
                let own = &race.racers[race.player.unwrap()];
                if own.stops > 0 || own.pitting || race.is_done() {
                    break;
                }
                let stop = race.next_stop().filter(|stop| race.phase() == Phase::Green && stop.lap <= own.lap(track.length));
                let water = game.water();
                if radio.listen(&game, 0.05) {
                    let said = radio.message().unwrap().text.clone();
                    if said.contains("바꾸세요") && said.contains("노면") {
                        let wanted = stop.map(|stop| stop.compound).unwrap_or_else(|| panic!("{circuit} {seed}: no stop is planned but: {said}"));
                        let named = if said.contains("인터미디어트") { Compound::Intermediate } else if said.contains("웨트") { Compound::Wet } else { Compound::Medium };
                        assert_eq!((named.is_grooved(), named == Compound::Wet), (wanted.is_grooved(), wanted == Compound::Wet), "{circuit} {seed}: {said}");
                        assert!(water > 0.03 || !said.contains("젖었습니다"), "{circuit} {seed}, water {water}: {said}");
                        if radio.message().unwrap().age == 0.0 {
                            due += 1;
                            assert_eq!(game.call_pit(), Some(wanted), "{circuit} {seed}");
                            break;
                        }
                    }
                }
                if let Some(stop) = game.race.as_ref().unwrap().next_stop().filter(|now| Some(*now) == stop) {
                    assert_eq!(game.race.as_ref().unwrap().advised(game.race.as_ref().unwrap().player.unwrap()), stop.compound, "{circuit} {seed}");
                }
                game.advance(Controls::default(), 0.05);
            }
        }
    }
    assert!(due >= 5, "{due} calls");
}

#[test]
fn a_tyre_ordered_with_one_press_follows_the_weather_and_a_chosen_one_stays() {
    let track = Track::named("spa").unwrap();
    let ordered = |presses: usize| {
        let mut game = Game::on(track.clone(), None);
        game.sky = Sky::Rain;
        game.begin(2, 40.0, 7, 3, false);
        game.race.as_mut().unwrap().expect(Weather::steady(0.45, 0.45));
        while game.race.as_ref().unwrap().phase() == Phase::Grid {
            game.advance(Controls::default(), 0.1);
        }
        let first = game.call_pit();
        assert_eq!(first, Some(Compound::Intermediate));
        let chosen = (1..presses).fold(first, |_, _| game.call_pit());
        game.race.as_mut().unwrap().weather = Weather::steady(1.0, 1.0);
        (0..200).for_each(|_| game.advance(Controls::default(), 0.1));
        let race = game.race.as_ref().unwrap();
        (chosen, race.racers[race.player.unwrap()].call)
    };
    assert_eq!(ordered(1).1, Some(Compound::Wet));
    let (chosen, kept) = ordered(2);
    assert!(chosen.is_some() && chosen != Some(Compound::Wet) && kept == chosen, "{chosen:?} {kept:?}");
}

#[test]
fn a_trusted_tyre_is_changed_at_most_once_before_the_stop() {
    let mut ordered = 0;
    std::thread::scope(|scope| {
        let jobs: Vec<_> = ["spa", "suzuka", "spielberg"].map(|circuit| scope.spawn(move || {
            let mut counted = 0;
            for seed in 1..9 {
                let mut game = Game::on(Track::named(circuit).unwrap(), None);
                game.autopilot = true;
                game.sky = Sky::Changing;
                game.begin(2, 40.0, 7, seed, false);
                let (mut last, mut changes, mut clock) = (None, 0, 0.0);
                while clock < 420.0 {
                    if game.race.as_ref().unwrap().waiting().is_some() {
                        game.proceed();
                    }
                    game.advance(Controls::default(), 0.1);
                    clock += 0.1;
                    let race = game.race.as_ref().unwrap();
                    let own = &race.racers[race.player.unwrap()];
                    if own.service.is_some() || own.stops > 0 || race.is_done() {
                        break;
                    }
                    if race.phase() == Phase::Green && race.green() > 12.0 && own.call.is_none() && last.is_none() {
                        last = game.call_pit();
                        counted += 1;
                    } else if own.call.is_some() && own.call != last {
                        (last, changes) = (own.call, changes + 1);
                    }
                }
                println!("{circuit} {seed}: {changes} changes, {last:?} after {clock:.0} s");
                assert!(changes <= 1, "{circuit} {seed}: {changes} changes");
            }
            counted
        })).into_iter().collect();
        for job in jobs {
            ordered += job.join().unwrap();
        }
    });
    assert!(ordered > 12, "{ordered}");
}

#[test]
fn a_change_of_weather_is_only_foretold_when_it_comes() {
    let mut told = 0;
    for seed in 0..120 {
        let sky = Weather::new(Sky::Changing, 1500.0, seed);
        for now in (0..3000).map(|k| k as f32 * 0.5) {
            for (found, raining) in [(sky.starts(now), true), (sky.stops(now), false)] {
                let Some(wait) = found else { continue };
                told += 1;
                assert_eq!(sky.rain(now + wait + 0.01) > 0.05, raining, "seed {seed} at {now}: a change in {wait} s");
            }
        }
    }
    assert!(told > 1000);
}
