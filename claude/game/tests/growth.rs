use apex::assist::Aids;
use apex::championship::{Championship, Terms};
use apex::course::BUNDLED;
use apex::game::Game;
use apex::growth::{worth, Growth, AREAS, FIELD, KINDS, POWERS, PRICES};
use apex::menu::{Act, Item, Menu, Page, Press, Settings};
use apex::race::Race;
use apex::rival::Course;
use apex::setup::{best, proven_at, Setup, HARD};
use apex::sim::Controls;
use apex::testing::{Day, Ground};
use apex::style::Style;
use apex::track::Track;
use std::collections::BTreeMap;

const LEVEL: f32 = 60.0;
const STINT: u32 = 12;

fn full(area: usize) -> Growth {
    let mut growth = Growth::default();
    growth.levels[area] = PRICES.len();
    growth
}

fn gains(circuit: &str) -> [f32; POWERS] {
    let track = Track::named(circuit).unwrap();
    let right = proven_at(circuit, HARD).unwrap_or_else(|| best(&Course::new(&track)).0);
    let ground = Ground::new(track);
    let lap = |growth: [u32; POWERS]| ground.test(&right, &Day { growth, ..Day::dry(LEVEL, STINT) }).unwrap().race();
    let plain = lap([0; POWERS]);
    std::array::from_fn(|k| {
        let mut growth = [0; POWERS];
        growth[k] = PRICES.len() as u32 * 100;
        (plain - lap(growth)) / PRICES.len() as f32
    })
}

#[test]
#[ignore = "writes the table in data/growth.json"]
fn measure() {
    let table: BTreeMap<&str, [f32; POWERS]> = std::thread::scope(|scope| {
        let work: Vec<_> = (0..3).map(|k| scope.spawn(move || BUNDLED.iter().skip(k).step_by(3).map(|(id, _)| (*id, gains(id).map(|gain| (gain * 1000.0).round() / 1000.0))).collect::<Vec<_>>())).collect();
        work.into_iter().flat_map(|work| work.join().unwrap()).collect()
    });
    println!("TABLE {}", serde_json::to_string(&table).unwrap());
}

#[test]
fn the_table_says_what_a_driven_lap_gains() {
    std::thread::scope(|scope| {
        for circuit in ["monza", "monaco", "silverstone"] {
            scope.spawn(move || {
                let driven = gains(circuit);
                for area in 0..POWERS {
                    assert!((driven[area] - worth(circuit)[area]).abs() < 0.004, "{circuit} {area} {driven:?} {:?}", worth(circuit));
                }
            });
        }
    });
}

#[test]
fn every_area_pays_on_every_circuit_of_a_season_and_each_kind_has_its_own_circuits() {
    let mut firsts = [0; AREAS];
    let mut better = [0; POWERS];
    for (circuit, _) in BUNDLED.into_iter().skip(1) {
        let gains = worth(circuit);
        let most: [f32; AREAS] = std::array::from_fn(|area| gains[area * KINDS].max(gains[area * KINDS + 1]));
        assert!(most.iter().all(|gain| *gain > 0.0 && *gain < 0.3), "{circuit} {gains:?}");
        firsts[(0..AREAS).max_by(|a, b| most[*a].total_cmp(&most[*b])).unwrap()] += 1;
        for area in 0..AREAS {
            better[area * KINDS + (gains[area * KINDS + 1] > gains[area * KINDS]) as usize] += 1;
        }
    }
    println!("{firsts:?} {better:?}");
    assert!(firsts.iter().filter(|count| **count > 0).count() >= 2, "{firsts:?}");
    assert!(better.iter().all(|count| *count >= 4), "one kind is right nearly everywhere: {better:?}");
}

#[test]
fn a_part_is_built_for_one_thing_and_older_cars_are_even() {
    let mut season = Championship::new(0, 0, 22, 8, Terms::default());
    season.growth.points = 100;
    assert!(season.growth.order(0, false, 1) && season.growth.order(1, false, 0));
    let circuit = season.next().unwrap().to_string();
    season.score(&circuit, &(0..22).collect::<Vec<_>>(), 22);
    let powers = season.growth.powers();
    assert!(powers[0] == 0 && powers[1] >= 85 && powers[2] >= 85 && powers[3] == 0, "{powers:?}");
    assert_eq!(Growth::of(powers).powers(), powers);
    let tune = season.growth.on(Setup::default().tune());
    let even = Growth { levels: [1, 1, 0, 0], ..Growth::default() };
    assert_eq!(even.powers(), [50, 50, 50, 50, 0, 0, 0, 0]);
    let usual = even.on(Setup::default().tune());
    assert!(tune.drag < usual.drag && tune.downforce < usual.downforce && tune.thrust > usual.thrust);
    let told = serde_json::to_string(&season).unwrap();
    assert_eq!(serde_json::from_str::<Championship>(&told).unwrap(), season);
    season.growth.second[0] = Some(9999);
    assert!(!season.is_sound(11));
}

#[test]
fn a_developed_car_is_felt_in_the_next_race() {
    let lap = |growth: Growth| {
        let mut game = Game::on(Track::named("budapest").unwrap(), None);
        game.set_aids(Aids { auto: true, ..Aids::default() });
        game.growth = growth;
        game.fly(Setup::default());
        while game.timer.last.is_none() {
            game.advance(Controls::default(), 1.0 / 60.0);
        }
        game.timer.last.unwrap()
    };
    let gained = lap(Growth::default()) - lap(Growth { levels: [2; AREAS], ..Growth::default() });
    assert!((0.25..1.2).contains(&gained), "{gained}");
}

#[test]
fn a_race_starts_with_the_developed_car() {
    let mut game = Game::on(Track::named("monza").unwrap(), None);
    let plain = game.car.tune.downforce;
    game.growth = full(0);
    for qualifying in [false, true] {
        game.begin(6, LEVEL, 3, 1, qualifying);
        assert!(game.car.tune.downforce > plain * 1.02);
        game.restart();
        assert!(game.car.tune.downforce > plain * 1.02);
    }
}

#[test]
fn the_field_develops_as_well() {
    let track = Track::named("monza").unwrap();
    let mut race = Race::new(&track, 6, Some(5), LEVEL, 3, 1);
    let (before, wing) = (race.ladder.lap(1.0), race.racers[0].car.tune.downforce);
    let own = race.racers[5].car.tune;
    race.develop(&track, Growth { levels: [2; AREAS], ..Growth::default() });
    assert!(race.ladder.lap(1.0) < before - 0.2, "{} {before}", race.ladder.lap(1.0));
    assert!(race.racers[0].car.tune.downforce > wing && race.racers[5].car.tune == own);
    let after = race.ladder.lap(1.0);
    for next in [race.grid(&track, 3), race.again(&track, LEVEL)] {
        assert_eq!(next.ladder.lap(1.0), after);
    }
}

#[test]
fn points_are_earned_by_place_and_spent_step_by_step() {
    assert!(Growth::earned(0, 20) > Growth::earned(4, 20) && Growth::earned(4, 20) > Growth::earned(15, 20));
    assert_eq!(Growth::earned(3, 3), Growth::earned(19, 20), "a car that did not finish earns only for turning up");
    let mut growth = Growth { points: PRICES[0] + PRICES[1] - 1, ..Growth::default() };
    assert!(growth.raise(2) && !growth.raise(2));
    assert_eq!((growth.levels, growth.points), ([0, 0, 1, 0], PRICES[1] - 1));
    let mut rich = Growth { points: 1000, ..Growth::default() };
    while rich.raise(1) {}
    assert_eq!((rich.levels[1], rich.price(1)), (PRICES.len(), None));
}

#[test]
fn a_season_earns_points_and_the_field_grows_with_it() {
    let mut season = Championship::new(0, 0, 22, 5, Terms::default());
    assert_eq!((season.growth, season.rivals()), (Growth::default(), Growth::default()));
    let order: Vec<usize> = (0..22).collect();
    let circuit = season.next().unwrap().to_string();
    season.score(&circuit, &order, 22);
    assert_eq!(season.growth.points, Growth::earned(0, 22));
    season.score(&circuit, &order, 22);
    assert_eq!(season.growth.points, Growth::earned(0, 22), "a race that does not count pays nothing");
    assert!(season.rivals().levels.iter().sum::<usize>() >= 1);
    assert!(Growth::earned(0, 22) > FIELD);
    let told = serde_json::to_string(&season).unwrap();
    assert_eq!(serde_json::from_str::<Championship>(&told).unwrap(), season);
    season.growth.levels[0] = 99;
    assert!(!season.is_sound(11));
}

#[test]
fn the_season_page_leads_to_the_development_page() {
    let mut season = Championship::new(0, 0, 22, 5, Terms::default());
    let mut menu = Menu::new(Settings::default());
    menu.follow(Some(&season));
    menu.show_season();
    assert_eq!(menu.item(), Some(Item::Go));
    season.growth.points = PRICES[0];
    menu.follow(Some(&season));
    menu.open(Page::Result);
    menu.point(Item::Season);
    menu.press(Press::Accept);
    assert_eq!(menu.item(), Some(Item::Develop), "after a race with points to spend the page points at them");
    assert_eq!((menu.press(Press::Accept), menu.page()), (None, Some(Page::Develop)));
    menu.press(Press::Down);
    assert_eq!(menu.press(Press::Accept), Some(Act::Develop(1, false, 0)));
    menu.press(Press::Right);
    assert_eq!(menu.press(Press::Accept), Some(Act::Develop(1, false, 1)));
    assert_eq!(menu.page(), Some(Page::Develop));
    menu.press(Press::Back);
    assert_eq!((menu.page(), menu.item()), (Some(Page::Season), Some(Item::Develop)));
}

#[test]
fn a_part_takes_races_to_arrive_and_the_bold_one_is_a_gamble() {
    let arrived = |bold: bool, team: usize| {
        let mut season = Championship::new(team % 11, team / 11, 22, 8, Terms::default());
        season.growth.points = PRICES[0];
        assert!(season.growth.order(2, bold, 0) && !season.growth.order(2, bold, 0));
        let mut races = 0;
        while season.growth.coming[2].is_some() {
            assert_eq!((season.growth.levels[2], season.growth.total(2)), (0, 0));
            let circuit = season.next().unwrap().to_string();
            season.score(&circuit, &(0..22).collect::<Vec<_>>(), 22);
            races += 1;
        }
        assert_eq!((season.growth.levels[2], season.growth.fresh[2]), (1, season.growth.total(2)));
        assert!(season.growth.is_sound() && season.is_sound(11));
        let circuit = season.next().unwrap().to_string();
        season.score(&circuit, &(0..22).collect::<Vec<_>>(), 22);
        assert_eq!(season.growth.fresh[2], 0, "old news");
        (races, season.growth.total(2))
    };
    let (safe, bold): (Vec<_>, Vec<_>) = ((0..22).map(|team| arrived(false, team)).collect(), (0..22).map(|team| arrived(true, team)).collect());
    assert!(safe.iter().all(|(races, power)| *races == 1 && (85..=110).contains(power)), "{safe:?}");
    assert!(bold.iter().all(|(races, power)| *races == 2 && (40..=220).contains(power)), "{bold:?}");
    let mean = |all: &[(i32, u32)]| all.iter().map(|(_, power)| *power as f32).sum::<f32>() / all.len() as f32;
    assert!(mean(&bold) > mean(&safe) + 10.0, "{} {}", mean(&bold), mean(&safe));
    assert!(bold.iter().any(|(_, power)| *power < 80) && bold.iter().any(|(_, power)| *power > 170), "{bold:?}");
    let mut last = Championship::new(0, 0, 22, 2, Terms::default());
    assert!(last.arrives(false) && !last.arrives(true));
    let circuit = last.next().unwrap().to_string();
    last.score(&circuit, &(0..22).collect::<Vec<_>>(), 22);
    assert!(!last.arrives(false));
}

#[test]
fn an_older_season_keeps_what_was_developed() {
    let growth: Growth = serde_json::from_str(r#"{"levels":[2,0,1,0],"points":4}"#).unwrap();
    assert_eq!(growth.powers(), [100, 100, 0, 0, 50, 50, 0, 0]);
    assert!(growth.is_sound());
}

#[test]
fn rival_teams_develop_what_suits_them() {
    let field = Growth::spread(60);
    let [straights, bends] = [Style::Straights, Style::Bends].map(|style| field.styled(style));
    assert!(straights.levels[1] > bends.levels[1] && bends.levels[0] > straights.levels[0], "{straights:?} {bends:?}");
    assert_eq!(field.styled(Style::Even).levels, field.levels);
    for style in Style::ALL {
        let gain = field.styled(style).gain("barcelona") / field.gain("barcelona");
        assert!((0.75..1.3).contains(&gain), "{style:?} {gain}");
    }
}
