use apex::game::Game;
use apex::radio::Radio;
use apex::track::Track;
use apex::tyres::Compound;

const FRAME: f32 = 1.0 / 60.0;

fn racing() -> (Game, usize) {
    racing_on(Track::aurora())
}

fn racing_on(track: Track) -> (Game, usize) {
    let mut game = Game::on(track, None);
    game.autopilot = true;
    game.begin(6, 40.0, 5, 3, false);
    game.proceed();
    (0..900).for_each(|_| game.advance(Default::default(), FRAME));
    let player = game.race.as_ref().unwrap().player.unwrap();
    (game, player)
}

fn heard(radio: &mut Radio, game: &Game, seconds: f32) -> Vec<String> {
    (0..(seconds / FRAME) as usize).filter_map(|_| radio.listen(game, FRAME).then(|| radio.message().unwrap().text.clone())).collect()
}

fn spread(game: &mut Game) {
    let length = game.track.length;
    let race = game.race.as_mut().unwrap();
    race.racers.iter_mut().enumerate().for_each(|(k, racer)| racer.distance = length * 1.5 + k as f32 * 500.0);
}

#[test]
fn the_engineer_speaks_once_about_each_problem() {
    let (mut game, player) = racing();
    spread(&mut game);
    let mut radio = Radio::default();
    assert_eq!(heard(&mut radio, &game, 20.0), Vec::<String>::new());
    game.race.as_mut().unwrap().racers[player].car.charge = 0.05;
    let words = heard(&mut radio, &game, 30.0);
    assert_eq!(words.len(), 1, "{words:?}");
    assert!(words[0].contains("배터리"));
    game.race.as_mut().unwrap().racers[player].car.charge = 0.8;
    assert!(heard(&mut radio, &game, 5.0).is_empty());
    game.race.as_mut().unwrap().racers[player].car.charge = 0.05;
    assert!(heard(&mut radio, &game, 30.0).is_empty());
    let length = game.track.length;
    game.race.as_mut().unwrap().racers.iter_mut().for_each(|racer| racer.distance += length);
    game.race.as_mut().unwrap().racers[player].car.charge = 0.8;
    heard(&mut radio, &game, 1.0);
    game.race.as_mut().unwrap().racers[player].car.charge = 0.05;
    assert_eq!(heard(&mut radio, &game, 30.0).len(), 1);
}

#[test]
fn an_urgent_call_cuts_in_and_an_old_one_is_not_read_out() {
    let (mut game, player) = racing();
    spread(&mut game);
    let mut radio = Radio::default();
    heard(&mut radio, &game, 1.0);
    let length = game.track.length;
    let race = game.race.as_mut().unwrap();
    race.racers[player].car.damage.wing = 2;
    race.racers[(player + 1) % 6].distance = race.racers[player].distance - 20.0;
    assert_eq!(heard(&mut radio, &game, 1.0).len(), 1);
    game.race.as_mut().unwrap().racers[(player + 1) % 6].distance = length;
    let later = heard(&mut radio, &game, 20.0);
    assert!(later.iter().all(|words| !words.contains("뒤차")), "{later:?}");
    game.race.as_mut().unwrap().racers[player].car.charge = 0.05;
    assert_eq!(heard(&mut radio, &game, 1.0).len(), 1);
    let race = game.race.as_mut().unwrap();
    race.break_down((player + 2) % 6, 0.0);
    while race.neutral().is_none() {
        race.step(&game.track, Default::default());
    }
    let words = heard(&mut radio, &game, 0.5);
    assert!(words.len() == 1 && words[0].contains("세이프티카"), "{words:?}");
}

#[test]
fn damage_comes_before_everything_else_and_messages_do_not_overlap() {
    let (mut game, player) = racing();
    spread(&mut game);
    let mut radio = Radio::default();
    heard(&mut radio, &game, 1.0);
    let racer = &mut game.race.as_mut().unwrap().racers[player];
    racer.car.charge = 0.05;
    racer.car.damage.wing = 2;
    assert!(radio.listen(&game, FRAME));
    assert!(radio.message().unwrap().text.contains("파손"));
    assert!(heard(&mut radio, &game, 5.0).is_empty());
    let next = heard(&mut radio, &game, 10.0);
    assert!(next.len() == 1 && next[0].contains("배터리"), "{next:?}");
}

#[test]
fn a_close_car_is_named_and_places_are_reported() {
    let (mut game, player) = racing();
    spread(&mut game);
    let mut radio = Radio::default();
    heard(&mut radio, &game, 1.0);
    let length = game.track.length;
    let race = game.race.as_mut().unwrap();
    race.racers[player].distance = length * 1.5 + 990.0;
    let words = heard(&mut radio, &game, 40.0);
    assert!(words.iter().any(|text| text.contains("앞차")), "{words:?}");
    assert!(words.iter().any(|text| text.contains("밀렸습니다")), "{words:?}");
}

#[test]
fn nobody_speaks_without_a_race() {
    let game = Game::new(None);
    let mut radio = Radio::default();
    assert!(heard(&mut radio, &game, 10.0).is_empty());
}

#[test]
fn the_engineer_gives_the_result_at_the_flag() {
    let (mut game, player) = racing();
    spread(&mut game);
    let mut radio = Radio::default();
    heard(&mut radio, &game, 1.0);
    game.race.as_mut().unwrap().racers[player].finish = Some(300.0);
    let words = heard(&mut radio, &game, 20.0);
    assert_eq!(words, ["완주했습니다. P1, 수고했습니다"]);
}

#[test]
fn the_engineer_reminds_about_the_second_compound() {
    let (mut game, player) = racing_on(Track::named("spielberg").unwrap());
    spread(&mut game);
    let mut radio = Radio::default();
    let length = game.track.length;
    game.race.as_mut().unwrap().racers[player].distance = length * 1.2;
    heard(&mut radio, &game, 1.0);
    game.race.as_mut().unwrap().racers[player].distance = length * 2.5;
    let words = heard(&mut radio, &game, 30.0);
    assert!(words.iter().any(|text| text.contains("다른 종류")), "{words:?}");
    let race = game.race.as_mut().unwrap();
    let same = race.racers[player].used[0];
    race.racers[player].used = vec![same, apex::tyres::Compound::nth((same.index() + 1) % 3)];
    let mut radio = Radio::default();
    heard(&mut radio, &game, 1.0);
    let race = game.race.as_mut().unwrap();
    race.racers[player].used = vec![same];
    race.racers[player].call = Some(same);
    let words = heard(&mut radio, &game, 30.0);
    assert!(words.iter().any(|text| text.contains("다른 종류")), "{words:?}");
}

#[test]
fn a_driver_who_is_stuck_hears_how_to_get_back() {
    let (mut game, player) = racing();
    spread(&mut game);
    game.reset_key = "F5";
    let mut radio = Radio::default();
    assert!(heard(&mut radio, &game, 5.0).is_empty());
    game.race.as_mut().unwrap().racers[player].car.velocity = glam::Vec3::ZERO;
    assert!(heard(&mut radio, &game, 2.0).is_empty());
    let words = heard(&mut radio, &game, 2.0);
    assert!(words.len() == 1 && words[0].contains("F5"), "{words:?}");
}

#[test]
fn the_engineer_announces_a_neutral_race_and_its_end() {
    let (mut game, player) = racing_on(Track::named("bahrain").unwrap());
    let length = game.track.length;
    game.race.as_mut().unwrap().break_down((player + 1) % 6, length * 0.2);
    let mut radio = Radio::default();
    let mut words = Vec::new();
    for _ in 0..(110.0 / FRAME) as usize {
        game.advance(Default::default(), FRAME);
        if radio.listen(&game, FRAME) {
            words.push(radio.message().unwrap().text.clone());
        }
    }
    let at = |part: &str| words.iter().position(|word| word.contains(part)).unwrap_or_else(|| panic!("no {part} in {words:?}"));
    assert!(at("세이프티카") < at("재개"));
}

#[test]
fn the_engineer_leaves_the_fight_alone_during_a_pit_stop_and_sums_it_up_afterwards() {
    let (mut game, player) = racing_on(Track::named("monza").unwrap());
    let lane = game.track.lane.unwrap();
    let mut radio = Radio::default();
    let place = |game: &mut Game, along: f32, others: &[f32]| {
        let (s, d) = (lane.at(along), lane.path(along, 0.0, game.track.half_width, None));
        let length = game.track.length;
        let race = game.race.as_mut().unwrap();
        let own = length * 2.0 + s;
        let racer = &mut race.racers[player];
        (racer.s, racer.d, racer.distance) = (s, d, own);
        racer.car.charge = 0.8;
        racer.used = vec![Compound::Medium, Compound::Hard];
        let mut gaps = others.iter();
        for (k, racer) in race.racers.iter_mut().enumerate().filter(|(k, _)| *k != player) {
            racer.distance = own + gaps.next().unwrap();
            assert!(k != player);
        }
    };
    let clear = [900.0, 600.0, -300.0, -600.0, -900.0];
    place(&mut game, -900.0, &clear);
    heard(&mut radio, &game, 12.0);
    let inside = (lane.limited.0 + lane.limited.1) * 0.5;
    place(&mut game, inside, &[900.0, 600.0, 12.0, -12.0, -600.0]);
    let words = heard(&mut radio, &game, 15.0);
    assert!(words.is_empty(), "{words:?}");
    place(&mut game, lane.end + 250.0, &[900.0, 600.0, 400.0, -300.0, -600.0]);
    let words = heard(&mut radio, &game, 3.0);
    assert!(words.is_empty(), "{words:?}");
    let words = heard(&mut radio, &game, 15.0);
    assert!(words.len() == 1 && words[0].contains("P4") && words[0].contains("복귀"), "{words:?}");
}

#[test]
fn the_engineer_tells_where_the_setup_wins_and_loses_against_the_next_car() {
    use apex::radio::compared;
    use apex::report::Measured;
    let lap = |straights: f32, bends: f32| Measured { top: 80.0, straights, bends };
    let said = |a: Measured, b: Measured| compared(&a, &b).unwrap();
    assert_eq!(said(lap(30.0, 50.0), lap(30.2, 49.7)), "직선은 0.2초 빠르고, 코너는 0.3초 느립니다");
    assert_eq!(said(lap(30.0, 50.0), lap(29.8, 49.6)), "직선 0.2초, 코너 0.4초 모두 느립니다");
    assert_eq!(said(lap(30.0, 50.0), lap(30.5, 50.03)), "직선이 0.5초 빠르고, 코너는 비슷합니다");
    assert_eq!(compared(&lap(30.0, 50.0), &lap(30.05, 50.03)), None);
    assert_eq!(compared(&lap(30.0, 50.0), &lap(30.0, 70.0)), None);
    let mut game = Game::on(Track::named("monza").unwrap(), None);
    game.set_setup(apex::setup::Setup { aero: 2, wing: 1.0, ..Default::default() });
    game.set_aids(apex::assist::Aids { auto: true, ..Default::default() });
    game.begin(6, 60.0, 8, 3, false);
    game.proceed();
    let (mut radio, mut words) = (Radio::default(), Vec::new());
    for _ in 0..20 * 60 * 30 {
        game.advance(Default::default(), 1.0 / 30.0);
        if radio.listen(&game, 1.0 / 30.0) {
            words.push(radio.message().unwrap().text.clone());
        }
        if game.race.as_ref().unwrap().phase() == apex::race::Phase::Over { break; }
    }
    let told: Vec<&String> = words.iter().filter(|words| words.contains("보다")).collect();
    println!("{words:#?}");
    assert!(!told.is_empty() && told.len() <= 4, "{words:?}");
    assert!(told.iter().all(|words| !words.contains("직선은 0") || words.contains("느리고")), "{told:?}");
}

#[test]
fn a_leader_is_compared_with_the_same_lap_of_the_car_behind() {
    let mut game = Game::on(Track::named("spielberg").unwrap(), None);
    game.set_aids(apex::assist::Aids { auto: true, ..Default::default() });
    game.begin(2, 0.0, 9, 3, false);
    game.proceed();
    let player = game.race.as_ref().unwrap().player.unwrap();
    let mut radio = Radio::default();
    let (mut told, mut led, mut plates) = (0, 0, 0);
    for _ in 0..20 * 60 * 30 {
        game.advance(Default::default(), 1.0 / 30.0);
        let race = game.race.as_ref().unwrap();
        if race.phase() == apex::race::Phase::Over { break; }
        if let Some((rival, ahead, gaps)) = race.duel() {
            plates += 1;
            assert_eq!((rival, ahead), (1 - player, race.order()[1] == player));
            assert!(gaps.iter().all(|gap| gap.abs() < 3.0), "{gaps:?}");
        }
        if radio.listen(&game, 1.0 / 30.0) && radio.message().unwrap().text.contains("보다 ") {
            let race = game.race.as_ref().unwrap();
            told += 1;
            if race.order()[0] == player {
                led += 1;
                assert_eq!(race.racers[1 - player].trace.laps(), race.racers[player].trace.laps(), "{:?}", radio.message());
            }
        }
    }
    println!("{told} {led}");
    assert!(led > 0 && plates > 100, "{told} {led} {plates}");
}

#[test]
fn the_engineer_says_when_the_braking_aid_changes() {
    let (mut game, _) = racing();
    let mut radio = Radio::default();
    heard(&mut radio, &game, 30.0);
    game.aids.trust = 24;
    let told = heard(&mut radio, &game, 30.0);
    assert_eq!(told.iter().filter(|text| text.contains("늦추겠습니다")).count(), 1, "{told:?}");
    game.aids.trust = 20;
    let told = heard(&mut radio, &game, 30.0);
    assert_eq!(told.iter().filter(|text| text.contains("앞당기겠습니다")).count(), 1, "{told:?}");
}

fn told_at(laps: u32, lap: u32, sky: apex::weather::Sky, harm: impl Fn(&mut apex::race::Racer)) -> Vec<String> {
    let mut game = Game::on(Track::named("spielberg").unwrap(), None);
    game.sky = sky;
    game.autopilot = true;
    game.begin(4, 40.0, laps, 3, false);
    game.proceed();
    (0..900).for_each(|_| game.advance(Default::default(), FRAME));
    let (length, player) = (game.track.length, game.race.as_ref().unwrap().player.unwrap());
    let mut radio = Radio::default();
    heard(&mut radio, &game, 1.0);
    let race = game.race.as_mut().unwrap();
    race.racers.iter_mut().enumerate().for_each(|(k, racer)| racer.distance = length * (lap as f32 - 0.5) - k as f32 * 400.0);
    race.racers[player].plan.retain(|(at, _)| *at >= lap);
    harm(&mut race.racers[player]);
    heard(&mut radio, &game, 12.0)
}

fn orders_a_stop(words: &[String]) -> bool {
    words.iter().any(|words| words.contains("들어오세요") || words.contains("고치세요"))
}

#[test]
fn the_engineer_orders_a_stop_only_when_it_pays_back() {
    use apex::weather::Sky;
    let worn = |used: f32| move |racer: &mut apex::race::Racer| racer.car.tyres.used = [used; 4];
    let bent = |racer: &mut apex::race::Racer| racer.car.damage.wing = 2;
    let short = told_at(3, 2, Sky::Dry, |racer| {
        while racer.car.tyres.life() > 0.2 {
            racer.car.tyres.used.iter_mut().for_each(|used| *used += 0.1);
        }
    });
    assert!(short.iter().any(|words| words.contains("닳")) && !orders_a_stop(&short), "three laps: {short:?}");
    let late = told_at(10, 9, Sky::Rain, worn(30.0));
    assert!(late.iter().any(|words| words.contains("닳")) && !orders_a_stop(&late), "a lap from the end in the rain: {late:?}");
    let nearly = told_at(5, 4, Sky::Rain, bent);
    assert!(nearly.iter().any(|words| words.contains("파손")) && !orders_a_stop(&nearly), "a broken wing near the end: {nearly:?}");
    let last = told_at(5, 5, Sky::Dry, bent);
    assert!(!orders_a_stop(&last), "a broken wing on the last lap: {last:?}");
    let long = told_at(40, 12, Sky::Rain, worn(60.0));
    assert!(orders_a_stop(&long), "many laps to go in the rain: {long:?}");
    let broken = told_at(40, 6, Sky::Rain, bent);
    assert!(orders_a_stop(&broken), "a broken wing with a long way to go: {broken:?}");
}

#[test]
fn a_planned_stop_is_still_called_for_on_worn_tyres() {
    let words = told_at(5, 2, apex::weather::Sky::Dry, |racer| {
        while racer.car.tyres.life() > 0.2 {
            racer.car.tyres.used.iter_mut().for_each(|used| *used += 0.1);
        }
    });
    assert!(orders_a_stop(&words), "{words:?}");
}

#[test]
fn the_brake_sign_sees_a_slower_car_ahead() {
    use apex::assist::{Aids, Said};
    use apex::sim::Controls;
    let shown = |slow: bool| {
        let mut game = Game::on(Track::named("monza").unwrap(), None);
        game.set_aids(Aids { brake: false, ..Aids::default() });
        game.begin(2, 40.0, 5, 3, false);
        game.proceed();
        while game.race.as_ref().unwrap().green() < 12.0 {
            game.advance(Default::default(), FRAME);
        }
        let track = Track::named("monza").unwrap();
        let race = game.race.as_mut().unwrap();
        let player = race.player.unwrap();
        for (k, s, speed) in [(player, 250.0, 70.0), (1 - player, 330.0, if slow { 25.0 } else { 80.0 })] {
            race.racers[k].put(&track, s, 0.0);
            race.racers[k].car.velocity = track.at(s).tangent * speed;
            race.racers[k].distance = s;
        }
        game.car = race.racers[player].car.clone();
        (0..20).any(|_| {
            game.advance(Controls { throttle: 1.0, ..Default::default() }, FRAME);
            game.cue.said == Said::Press
        })
    };
    assert_eq!((shown(true), shown(false)), (true, false));
}
