use apex::championship::{Left, Championship, Round, Terms, LENGTHS, POINTS, SHARES};
use apex::course::BUNDLED;
use apex::game::Game;
use apex::menu::{Act, Item, Menu, Mode, Page, Press, Settings};
use apex::profile::Profile;
use apex::store::Store;
use apex::teams::Season;
use apex::track::Track;

fn field() -> Vec<usize> {
    (0..22).collect()
}

#[test]
fn a_season_visits_real_circuits_in_calendar_order() {
    for length in LENGTHS {
        let season = Championship::new(3, 1, 20, length, Terms::default());
        assert_eq!(season.circuits.len(), length as usize);
        let at: Vec<usize> = season.circuits.iter().map(|id| BUNDLED.iter().position(|(known, _)| known == id).unwrap()).collect();
        assert!(at.windows(2).all(|pair| pair[0] < pair[1]) && at[0] >= 1, "{at:?}");
    }
    assert_eq!(Championship::new(0, 0, 20, 24, Terms::default()).circuits[0], "melbourne");
    assert_eq!(Championship::new(0, 0, 20, 5, Terms::default()).circuits.last().unwrap(), "yas_marina");
}

#[test]
fn places_pay_the_real_points_and_a_car_that_is_out_gets_none() {
    let mut season = Championship::new(0, 0, 22, 5, Terms::default());
    let first = season.next().unwrap().to_string();
    assert!(season.score(&first, &field(), 9));
    let points = season.drivers();
    assert_eq!(points[0], (0, POINTS[0]));
    assert_eq!(points.iter().map(|(_, points)| points).sum::<u32>(), POINTS[..9].iter().sum::<u32>());
    assert_eq!(season.teams()[0], (0, POINTS[0] + POINTS[1]));
    assert_eq!(season.done(), 1);
}

#[test]
fn a_race_counts_once_and_only_on_its_own_circuit() {
    let mut season = Championship::new(0, 0, 22, 5, Terms::default());
    let first = season.next().unwrap().to_string();
    assert!(!season.score("aurora_speedway", &field(), 22));
    assert!(season.score(&first, &field(), 22));
    assert!(!season.score(&first, &field(), 22));
    assert_eq!(season.done(), 1);
}

#[test]
fn equal_points_are_split_by_better_places() {
    let mut season = Championship::new(0, 0, 22, 5, Terms::default());
    for order in [vec![5, 1, 2, 7, 3], vec![1, 5, 2, 7, 3], vec![2, 9, 5, 1, 3]] {
        let circuit = season.next().unwrap().to_string();
        season.score(&circuit, &order, order.len());
    }
    let order: Vec<usize> = season.drivers().iter().map(|(seat, _)| *seat).collect();
    assert_eq!(&order[..3], &[5, 1, 2], "{:?}", &season.drivers()[..4]);
}

#[test]
fn a_finished_season_has_a_champion_and_no_next_race() {
    let mut season = Championship::new(2, 0, 22, 5, Terms::default());
    assert_eq!(season.standing(), 1);
    while let Some(circuit) = season.next().map(String::from) {
        season.score(&circuit, &[4, 5, 6], 3);
    }
    assert_eq!((season.done(), season.standing()), (5, 1));
    assert_eq!(season.champion(), Some(4));
    let mut long = Championship::new(2, 0, 22, 24, Terms::default());
    assert_eq!((long.champion(), long.prize()), (None, 0));
    while let Some(circuit) = long.next().map(String::from) {
        long.score(&circuit, &[4, 5, 6], 3);
    }
    assert!(season.prize() > 0 && long.prize() > season.prize() * 4);
    assert!(season.is_over());
}

#[test]
fn a_season_is_kept_with_the_profile() {
    let folder = std::env::temp_dir().join(format!("apex_season_{}", std::process::id()));
    let store = Store::at(folder.clone());
    let mut profile = Profile::default();
    let mut season = Championship::new(3, 1, 18, 12, Terms { level: 70.0, share: 25 });
    let first = season.next().unwrap().to_string();
    season.score(&first, &field()[..18], 17);
    profile.championship = Some(season);
    profile.save(&store).unwrap();
    assert_eq!(Profile::load(&store), profile);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_stronger_cars_of_the_real_season_are_faster_in_the_game() {
    let teams = Season::load().unwrap().teams;
    let mut ranks: Vec<u32> = teams.iter().flat_map(|team| team.drivers.iter().map(|driver| driver.rank)).collect();
    ranks.sort();
    assert_eq!(ranks, (1..=22).collect::<Vec<_>>());
    let place = |code: &str| teams.iter().flat_map(|team| &team.drivers).find(|driver| driver.code == code).unwrap().rank;
    assert!(place("ANT") < place("VER") && place("VER") < place("HAD") && place("HAD") < place("BOT"));
    let mut game = Game::on(Track::aurora(), None);
    (game.team, game.driver, game.formed) = (10, 0, true);
    game.begin(22, 60.0, 5, 1, false);
    let race = game.race.as_ref().unwrap();
    let pace = |seat: (usize, usize)| (0..21).find(|k| game.seat(*k) == seat).map(|k| race.racers[k].rival.as_ref().unwrap().pace.difficulty).unwrap();
    assert!(pace((1, 1)) > pace((2, 1)) && pace((2, 0)) > pace((6, 1)), "{} {} {} {}", pace((1, 1)), pace((2, 1)), pace((2, 0)), pace((6, 1)));
}

#[test]
fn the_form_changes_a_little_from_race_to_race() {
    let leader = |seed: u32| {
        let mut game = Game::on(Track::aurora(), None);
        game.formed = true;
        (game.team, game.driver) = (10, 0);
        game.begin(22, 60.0, 5, seed, false);
        let race = game.race.as_ref().unwrap();
        let best = (0..21).max_by(|a, b| race.racers[*a].rival.as_ref().unwrap().pace.difficulty.total_cmp(&race.racers[*b].rival.as_ref().unwrap().pace.difficulty)).unwrap();
        game.seat(best)
    };
    let leaders: std::collections::HashSet<(usize, usize)> = (0..12).map(leader).collect();
    assert!((2..8).contains(&leaders.len()), "{leaders:?}");
}

#[test]
fn a_result_names_the_seats_that_finished() {
    let mut game = Game::on(Track::aurora(), None);
    (game.team, game.driver) = (3, 1);
    game.begin(6, 60.0, 4, 1, false);
    let race = game.race.as_mut().unwrap();
    let far = game.track.length * 4.0;
    race.racers.iter_mut().for_each(|racer| racer.distance = far * 0.95);
    race.racers[0].retired = true;
    race.racers[1].distance = far * 0.6;
    let (order, finished) = game.seats();
    assert_eq!((order.len(), finished), (6, 4));
    assert!(order.contains(&7) && order.iter().collect::<std::collections::HashSet<_>>().len() == 6);
}

fn to(menu: &mut Menu, item: Item) {
    for _ in 0..30 {
        if menu.item() == Some(item) {
            return;
        }
        menu.press(Press::Down);
    }
    panic!("{item:?} is not on {:?}", menu.page());
}

#[test]
fn the_menu_founds_a_season_then_leads_to_each_race() {
    let mut menu = Menu::new(Settings::default());
    to(&mut menu, Item::Season);
    assert_eq!(menu.press(Press::Accept), None);
    assert_eq!(menu.page(), Some(Page::Founding));
    let before = menu.settings.rounds;
    to(&mut menu, Item::Rounds);
    menu.press(Press::Right);
    assert_ne!(menu.settings.rounds, before);
    to(&mut menu, Item::Go);
    assert_eq!(menu.press(Press::Accept), Some(Act::Found));
    let season = Championship::new(0, 0, 8, 5, Terms::default());
    menu.follow(Some(&season));
    menu.show_season();
    assert_eq!(menu.page(), Some(Page::Season));
    assert_eq!(menu.circuit().id, season.circuits[0]);
    to(&mut menu, Item::Go);
    assert_eq!(menu.press(Press::Accept), Some(Act::Start(Mode::Season)));
    assert_eq!(menu.circuit().id, season.circuits[0]);
    menu.open(Page::Result);
    assert_eq!(menu.press(Press::Accept), Some(Act::Leave));
    assert_eq!(menu.page(), Some(Page::Season));
    menu.press(Press::Back);
    assert_eq!(menu.page(), Some(Page::Main));
    assert_eq!(menu.circuit().id, menu.settings.circuit);
}

#[test]
fn a_season_keeps_the_terms_it_was_founded_with() {
    let season = Championship::new(0, 0, 10, 5, Terms { level: 70.0, share: 50 });
    assert_eq!(season.terms.level, 70.0);
    assert_eq!(season.laps(52), 26);
    assert_eq!(Championship::new(0, 0, 10, 5, Terms { level: 70.0, share: 100 }).laps(52), 52);
    assert_eq!(Championship::new(0, 0, 10, 5, Terms { level: 70.0, share: SHARES[0] }).laps(44), 4);
    let mut menu = Menu::new(Settings::default());
    menu.follow(Some(&season));
    menu.show_season();
    for _ in 0..12 {
        assert!(!matches!(menu.item(), Some(Item::Level | Item::Laps | Item::Distance)), "{:?}", menu.item());
        menu.press(Press::Down);
    }
    menu.open(Page::Founding);
    let before = menu.settings.distance;
    to(&mut menu, Item::Distance);
    menu.press(Press::Right);
    assert_ne!(menu.settings.distance, before);
    to(&mut menu, Item::Level);
}

#[test]
fn a_season_field_is_made_of_whole_teams() {
    for cars in [4, 8, 14, 22] {
        for (team, driver) in [(0, 0), (3, 1), (10, 0)] {
            let mut game = Game::on(Track::aurora(), None);
            game.formed = true;
            (game.team, game.driver) = (team, driver);
            game.begin(cars, 60.0, 5, 1, false);
            let seats: std::collections::BTreeSet<usize> = game.seats().0.into_iter().collect();
            assert_eq!(seats.len(), cars);
            assert!(seats.contains(&(team * 2 + driver)));
            assert!(seats.iter().all(|seat| seats.contains(&(seat ^ 1))), "{cars} {seats:?}");
        }
    }
}

#[test]
fn a_round_can_be_started_again_only_twice() {
    let mut season = Championship::new(2, 1, 20, 5, Terms::default());
    assert_eq!(season.retries(), 2);
    assert!(season.retry() && season.retry());
    assert!(!season.retry());
    assert_eq!(season.retries(), 0);
    let order: Vec<usize> = (0..20).collect();
    season.forfeit(&order);
    assert_eq!((season.done(), season.place(0), season.retries()), (1, Some(20), 2));
    let scored: u32 = season.drivers().iter().map(|(_, points)| points).sum();
    assert_eq!(scored, apex::championship::POINTS.iter().sum::<u32>());
    assert_eq!(season.drivers().iter().find(|(seat, _)| *seat == season.own()).unwrap().1, 0);
    assert!(season.retry());
    let circuit = season.next().unwrap().to_string();
    assert!(season.score(&circuit, &order, 20));
    assert_eq!(season.retries(), 2);
}

#[test]
fn changing_seats_takes_the_points_along() {
    let mut season = Championship::new(2, 0, 22, 5, Terms::default());
    let first = season.next().unwrap().to_string();
    season.score(&first, &[4, 0, 5], 3);
    season.sit(0, 0);
    assert_eq!((season.team, season.driver), (0, 0));
    assert_eq!(season.drivers()[0], (0, POINTS[0]));
    assert_eq!(season.drivers()[1], (4, POINTS[1]));
}

fn ended(cars: usize, level: f32, retired: bool) -> Championship {
    let mut season = Championship::new(2, 0, cars, 5, Terms { level, share: 10 });
    let field: Vec<usize> = [4].into_iter().chain((0..22).filter(|seat| *seat != 4)).take(cars).collect();
    while let Some(circuit) = season.next().map(String::from) {
        if retired && season.done() > 0 {
            season.forfeit(&field);
        } else {
            season.score(&circuit, &field, cars);
        }
    }
    season
}

#[test]
fn a_season_pays_for_the_field_it_was_won_against() {
    let usual = ended(20, 60.0, false).prize();
    assert!(ended(2, 60.0, false).prize() * 8 < usual);
    assert!(ended(20, 100.0, false).prize() > usual && ended(20, 0.0, false).prize() < usual);
}

#[test]
fn only_the_rounds_that_were_finished_pay() {
    let mut season = ended(4, 60.0, false);
    let whole = season.prize();
    season.rounds[4].order.rotate_left(1);
    season.rounds[4].finished = 3;
    assert_eq!(season.standing(), 1);
    assert_eq!(season.prize(), (whole as f32 * 0.8).round() as u32);
}

#[test]
fn a_season_pays_once_however_its_last_round_ended() {
    let mut season = ended(20, 60.0, false);
    season.rounds.pop();
    assert_eq!(season.claim(), 0);
    let field = season.rounds[0].order.clone();
    season.forfeit(&field);
    let prize = season.prize();
    assert!(prize > 0);
    assert_eq!((season.claim(), season.claim()), (prize, 0));
}

#[test]
fn closing_the_game_in_the_middle_of_a_round_uses_up_a_try() {
    let mut season = Championship::new(2, 1, 20, 5, Terms::default());
    assert_eq!(season.resume(), None);
    let field: Vec<usize> = (0..20).collect();
    for left in [1, 0] {
        season.enter(&field);
        season = serde_json::from_str(&serde_json::to_string(&season).unwrap()).unwrap();
        assert_eq!(season.resume(), Some(Left::Tries(left)));
        assert_eq!(season.resume(), None);
    }
    season.enter(&field);
    assert_eq!(season.resume(), Some(Left::Last));
    assert_eq!((season.done(), season.place(0), season.retries()), (1, Some(20), 2));
    let circuit = season.next().unwrap().to_string();
    season.enter(&field);
    season.score(&circuit, &field, 20);
    assert_eq!(season.resume(), None);
}

#[test]
fn the_rivals_stay_the_same_when_the_player_changes_seats() {
    let mut season = Championship::new(2, 1, 6, 5, Terms::default());
    assert_eq!(season.field(), None);
    let circuit = season.next().unwrap().to_string();
    let line_up = |season: &Championship| {
        let mut game = Game::on(Track::aurora(), None);
        (game.team, game.driver, game.formed) = (season.team, season.driver, true);
        game.cast = season.field().unwrap_or_default();
        game.line_up(season.cars, 60.0, 3, 1);
        let mut seats = game.seats().0;
        seats.sort();
        seats
    };
    let first = line_up(&season);
    assert!(season.score(&circuit, &first, 6));
    season.sit(5, 0);
    let rivals = |season: &Championship| line_up(season).into_iter().filter(|seat| *seat != season.own()).collect::<Vec<_>>();
    assert_eq!(rivals(&season), first.iter().copied().filter(|seat| *seat != 5).map(|seat| if seat == 10 { 5 } else { seat }).collect::<Vec<_>>());
}

#[test]
fn a_damaged_season_is_put_aside_instead_of_stopping_the_game() {
    let good = Championship::new(3, 1, 18, 5, Terms::default());
    let damage: [fn(&mut Championship); 7] = [
        |season| season.team = 11,
        |season| season.driver = 2,
        |season| season.cars = 90,
        |season| season.circuits[0] = "somewhere".into(),
        |season| season.circuits.clear(),
        |season| season.rounds = vec![Round { order: vec![40, 7], finished: 2 }],
        |season| season.rounds = vec![Round { order: vec![7], finished: 1 }; 6],
    ];
    let load = |season: &Championship, k: usize| {
        let folder = std::env::temp_dir().join(format!("apex_hurt_{}_{k}", std::process::id()));
        let store = Store::at(folder.clone());
        Profile { championship: Some(season.clone()), races: 4, ..Default::default() }.save(&store).unwrap();
        let profile = Profile::load(&store);
        let copied = folder.join("profile.json.broken").exists();
        std::fs::remove_dir_all(folder).unwrap();
        (profile.championship, profile.races, copied)
    };
    assert_eq!(load(&good, 99), (Some(good.clone()), 4, false));
    for (k, spoil) in damage.into_iter().enumerate() {
        let mut season = good.clone();
        spoil(&mut season);
        assert_eq!(load(&season, k), (None, 4, true), "damage {k}");
    }
}

#[test]
fn a_race_that_is_already_scored_costs_the_next_one_nothing() {
    let mut season = Championship::new(2, 1, 20, 5, Terms::default());
    let order: Vec<usize> = (0..20).collect();
    let first = season.next().unwrap().to_string();
    assert!(season.is_at(&first));
    assert!(season.score(&first, &order, 20));
    assert!(!season.is_at(&first));
    assert_eq!((season.done(), season.retries()), (1, 2));
}

#[test]
fn a_running_season_is_replaced_only_after_asking() {
    let mut menu = Menu::new(Settings::default());
    menu.follow(Some(&Championship::new(0, 0, 8, 5, Terms::default())));
    menu.open(Page::Founding);
    to(&mut menu, Item::Go);
    assert_eq!(menu.press(Press::Accept), None);
    assert!(menu.said().unwrap().contains("한 번 더") && menu.page() == Some(Page::Founding));
    assert_eq!(menu.press(Press::Accept), Some(Act::Found));
}
