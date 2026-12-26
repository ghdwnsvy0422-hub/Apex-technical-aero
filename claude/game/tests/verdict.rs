use apex::assist::Aids;
use apex::game::Game;
use apex::pages::hint;
use apex::race::Phase;
use apex::report::report;
use apex::setup::{Change, Setup, Step};
use apex::sim::Controls;
use apex::track::Track;

fn step(change: Change, gain: f32, bends: f32, straights: f32) -> Step {
    Step { change, gain, bends, straights, tyres: 0.0 }
}

#[test]
fn the_engineer_says_where_time_is_won_without_giving_the_figures() {
    let own = Setup::default();
    let [title, said] = hint(&step(Change::Part(0, 2), 0.80, 1.13, -0.33), &own);
    assert_eq!(title, "공력을 다시 골라 보세요");
    assert_eq!(said, "한 바퀴에 0.5~1.1초쯤 빨라질 듯합니다. 코너에서 벌고 직선에서 잃습니다.");
}

#[test]
fn the_report_splits_the_time_to_the_car_ahead_it_is_compared_with() {
    let mut game = Game::on(Track::named("budapest").unwrap(), None);
    game.set_aids(Aids { auto: true, ..Aids::default() });
    game.set_setup(Setup { aero: 0, wing: -1.0, ..Setup::default() });
    game.begin(6, 60.0, 8, 3, false);
    game.proceed();
    let race = |game: &Game| game.race.as_ref().unwrap().phase();
    let mut steps = 0;
    while race(&game) != Phase::Over && steps < 40_000 {
        game.advance(Controls::default(), 1.0 / 30.0);
        steps += 1;
    }
    let race = game.race.as_ref().unwrap();
    let told = report(race).unwrap();
    let player = race.player.unwrap();
    let front = race.racers.iter().filter(|racer| racer.slot() > race.racers[player].slot()).count();
    assert_eq!(told.from, front + 1);
    assert!(told.place > 1, "a poor setup does not win");
    let behind = told.behind.unwrap();
    let time = |k: usize| race.racers[k].finish.unwrap() + race.racers[k].conduct.penalty;
    assert_eq!((behind.ahead, told.against), (race.order()[told.place - 2], Some(behind.ahead)));
    assert!((behind.gap - (time(player) - time(behind.ahead))).abs() < 1e-3);
    println!("{behind:?}");
    assert!((behind.start + behind.traffic + behind.pits + behind.mishap + behind.neutral + behind.tyres + behind.choice + behind.pace - behind.gap).abs() < 1e-3);
    let turns = |k: usize| &race.racers[k].turns;
    let early = race.racers[player].finish.unwrap() - turns(player).iter().map(|turn| turn.time).sum::<f32>();
    assert!((0.0..15.0).contains(&early), "the laps add up to the race but for the way to the line: {early}");
    assert!(behind.clear > 2 && behind.start.abs() < 12.0, "{behind:?}");
}

#[test]
fn the_advice_after_a_race_aims_at_where_time_was_lost() {
    use apex::setup::Lost;
    use apex::testing::chosen;
    let straight = step(Change::Part(3, 0), 0.20, -0.10, 0.30);
    let bend = step(Change::Wing(0.5), 0.14, 0.24, -0.10);
    let weak = step(Change::Height(0.5), 0.06, 0.10, -0.04);
    let lost = Lost::between(0.36, 0.01);
    assert_eq!(lost, Some(Lost::Bends));
    assert_eq!(chosen(vec![straight, bend, weak], lost), Some(bend));
    assert_eq!(chosen(vec![straight, weak], lost), Some(straight), "a far bigger gain elsewhere comes first");
    assert_eq!(chosen(vec![straight, bend], None), Some(straight));
    assert_eq!(chosen(Vec::new(), lost), None);
    assert_eq!(Lost::between(-0.2, 0.01), None);
}

#[test]
fn a_faster_car_that_lost_its_time_at_the_start_is_not_told_that_its_setup_was_slow() {
    use apex::race::Cause;
    use apex::report::{Behind, Spent};
    let lap = |time: f32| Spent { time, ..Spent::default() };
    let own = [lap(74.0), lap(70.0), lap(70.0), lap(70.0)];
    let first = [lap(72.0), lap(70.3), lap(70.3), lap(70.3)];
    let told = Behind::split(1, 1.6, 0.0, &own, &first);
    assert!(told.pace < 0.0 && (told.pace + 0.9).abs() < 1e-3 && (told.start - 2.5).abs() < 1e-3, "{told:?}");
    let own = [lap(72.0), Spent { cause: Cause::Stop, ..lap(92.0) }, Spent { held: 60.0, ..lap(71.0) }, Spent { tyres: 0.8, ..lap(71.0) }];
    let first = [lap(72.0), lap(70.0), lap(70.0), Spent { tyres: 0.3, ..lap(70.0) }];
    let told = Behind::split(1, 29.0, 5.0, &own, &first);
    let near = |value: f32, wanted: f32| (value - wanted).abs() < 1e-3;
    assert!(near(told.pits, 27.0) && near(told.traffic, 1.0) && near(told.tyres, 0.5) && near(told.pace, 0.5) && near(told.start, 0.0), "{told:?}");
    assert_eq!(told.clear, 1);
    let own = [lap(72.0), Spent { cause: Cause::Mishap, ..lap(85.0) }, Spent { cause: Cause::Neutral, ..lap(95.0) }, lap(70.0)];
    let first = [lap(72.0), lap(70.0), Spent { cause: Cause::Neutral, ..lap(94.0) }, lap(70.0)];
    let told = Behind::split(1, 16.0, 0.0, &own, &first);
    assert!(near(told.mishap, 15.0) && near(told.neutral, 1.0) && near(told.pits, 0.0) && near(told.pace, 0.0) && near(told.start, 0.0), "{told:?}");
}

#[test]
fn a_race_lost_on_the_wrong_kind_of_tyre_says_so() {
    use apex::report::{Behind, Spent};
    let lap = |time: f32, choice: f32| Spent { time, choice, ..Spent::default() };
    let told = Behind::split(1, 9.0, 0.0, &[lap(80.0, 4.0), lap(80.0, 4.5), lap(80.0, 4.5)], &[lap(75.5, 0.0), lap(75.0, 0.5), lap(76.0, 0.5)]);
    assert!((told.choice - 8.0).abs() < 1e-3 && (told.pace - 1.0).abs() < 1e-3 && told.start.abs() < 1e-3, "{told:?}");
}

#[test]
fn the_time_a_wrong_tyre_costs_is_counted_lap_by_lap() {
    use apex::race::Race;
    use apex::tyres::Compound;
    use apex::weather::Weather;
    let track = Track::named("spielberg").unwrap();
    let mut race = Race::new(&track, 2, None, 60.0, 3, 5);
    race.expect(Weather::steady(0.4, 0.4));
    race.fit(0, Compound::Medium);
    while race.racers.iter().any(|racer| racer.turns.is_empty()) && race.clock < 300.0 {
        race.step(&track, Controls::default());
    }
    let [wrong, right] = [0, 1].map(|k| race.racers[k].turns[0]);
    assert!(wrong.unfit > 1.0 && wrong.unfit < wrong.time * 0.3, "{wrong:?}");
    assert!(right.unfit < 0.1, "{right:?}");
    let mut dry = Race::new(&track, 1, None, 60.0, 3, 5);
    while dry.racers[0].turns.is_empty() && dry.clock < 300.0 {
        dry.step(&track, Controls::default());
    }
    assert_eq!(dry.racers[0].turns[0].unfit, 0.0);
}
