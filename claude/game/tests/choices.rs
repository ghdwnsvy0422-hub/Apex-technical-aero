use apex::assist::Aids;
use apex::game::Game;
use apex::menu::{Item, Menu, Page, Press, Settings};
use apex::race::Phase;
use apex::report::report;
use apex::rival::Course;
use apex::setup::{best, improve, Change, Setup};
use apex::sim::Controls;
use apex::track::Track;

fn driven(track: &str, setup: Setup, level: f32) -> Game {
    let mut game = Game::on(Track::named(track).unwrap(), None);
    game.level = level;
    game.set_setup(setup);
    game.set_aids(Aids { auto: true, ..Aids::default() });
    game.line_up(2, level, 3, 5);
    for _ in 0..30 * 600 {
        game.advance(Controls::default(), 1.0 / 30.0);
        if game.race.as_ref().unwrap().phase() == Phase::Over {
            break;
        }
    }
    game
}

#[test]
fn the_forecast_is_what_the_car_then_drives() {
    let low = Setup { aero: 0, wing: -1.0, gearbox: 2, ..Setup::default() };
    let high = Setup { aero: 2, wing: 1.0, gearbox: 0, ..Setup::default() };
    let cases = [("monza", low, 60.0), ("monza", high, 100.0), ("monaco", high, 60.0), ("suzuka", low, 100.0), ("spielberg", high, 30.0), ("bahrain", Setup::default(), 60.0)];
    std::thread::scope(|scope| {
        for (track, setup, level) in cases {
            scope.spawn(move || {
                let told = Course::new(&Track::named(track).unwrap()).forecast(&setup.tune(), level);
                let game = driven(track, setup, level);
                let race = game.race.as_ref().unwrap();
                let lap = race.racers[race.player.unwrap()].best.unwrap();
                println!("{track} {level} told {:.2} driven {lap:.2} top {:.0}", told.lap, told.top * 3.6);
                assert!((told.lap / lap - 1.0).abs() < 0.03, "{track} at {level}: told {} but drove {lap}", told.lap);
                assert!((told.bends + told.straights - told.lap).abs() < 0.01);
            });
        }
    });
}

#[test]
fn the_engineer_names_the_one_change_that_helps_most() {
    let course = Course::new(&Track::named("monza").unwrap());
    let wrong = Setup { aero: 2, ..best(&course).0 };
    let (change, gain) = improve(&course, &wrong, 60.0).unwrap();
    assert!(matches!(change, Change::Part(0, _)), "{change:?}");
    let after = change.on(wrong);
    assert_eq!(gain, course.forecast(&wrong.tune(), 60.0).lap - course.forecast(&after.tune(), 60.0).lap);
    assert!(gain > 0.05, "{gain}");
    assert_eq!(improve(&course, &best(&course).0, 60.0), None);
}

#[test]
fn every_click_in_the_garage_tells_what_it_changes() {
    let mut menu = Menu::new(Settings { circuit: "monza".into(), slot: 0, ..Settings::default() });
    menu.settings.kit.setups[0] = Setup::default();
    menu.open(Page::Garage);
    let (before, right) = menu.outlook().unwrap();
    assert!(right.lap < before.lap);
    menu.point(Item::Aero);
    menu.press(Press::Right);
    let (after, _) = menu.outlook().unwrap();
    assert!(after.lap > before.lap && after.top < before.top);
    let said = menu.said().unwrap();
    assert!(said.contains(&format!("{:.2}초 느려집니다", after.lap - before.lap)), "{said}");
    menu.point(Item::Wing);
    menu.press(Press::Left);
    assert!(menu.outlook().unwrap().0.lap < after.lap);
    assert!(menu.said().unwrap().contains("빨라집니다"));
}

#[test]
fn the_report_measures_where_the_time_went() {
    let slow = Setup { aero: 2, wing: 1.0, gearbox: 0, ..Setup::default() };
    let game = driven("monza", slow, 60.0);
    let race = game.race.as_ref().unwrap();
    let report = report(race).unwrap();
    let (own, other) = (report.own.unwrap(), report.other.unwrap());
    println!("{own:?} {other:?} best {:?}", report.best);
    assert!(own.top + 1.0 < other.top);
    let mean = own.bends + own.straights;
    assert!(mean > report.best.unwrap() * 0.99 && mean < report.best.unwrap() * 1.15);
    assert!(own.straights > other.straights);
}

#[test]
fn the_flaps_stand_where_the_setup_puts_them() {
    let mut game = Game::on(Track::named("monza").unwrap(), None);
    let mut lift = |setup: Setup| {
        game.set_setup(setup);
        game.car_view().wing
    };
    let flat = lift(Setup { aero: 0, wing: -1.0, ..Setup::default() });
    let usual = lift(Setup::default());
    let steep = lift(Setup { aero: 2, wing: 1.0, ..Setup::default() });
    assert_eq!(usual, 0.0);
    assert!(flat > 0.3 && steep < -0.3, "{flat} {steep}");
}
