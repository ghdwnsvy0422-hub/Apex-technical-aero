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
    assert!((behind.pace + behind.pits + behind.rest - behind.gap).abs() < 1e-3);
    assert!(behind.pace > 0.0 && behind.pace <= behind.gap.max(0.0) + behind.pits.abs() + 1e-3, "{behind:?}");
}
