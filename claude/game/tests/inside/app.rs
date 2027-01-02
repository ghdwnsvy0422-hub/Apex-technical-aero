use super::*;
use crate::championship::Terms;
use crate::sim::Controls;

const FRAME: f32 = 1.0 / 60.0;

fn folder(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("apex_app_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn app_with(name: &str, settings: Settings, profile: Profile) -> App {
    let folder = folder(name);
    settings.save(&Store::at(folder.clone())).unwrap();
    profile.save(&Store::at(folder.clone())).unwrap();
    app_at(folder)
}

fn app_at(folder: std::path::PathBuf) -> App {
    let launch = Launch { size: (1280, 720), start: None, view: View::Chase, behind: false, grid: 1, hud: true, autopilot: false, trace: false, drop_device: None, pads: Some("/dev/null".into()), effects: Effects::without("").unwrap(), track: None, asked: Default::default(), menu: Some(Page::Main), fresh: false, proving: false, cast: Vec::new(), duel: None, growth: Default::default(), omen: None };
    make(launch, Store::at(folder)).unwrap()
}

impl App {
    fn choose(&mut self, item: Item) {
        self.menu.point(item);
        assert_eq!(self.menu.item(), Some(item), "{:?}", self.menu.page());
        self.carry(Press::Accept);
    }

    fn tick(&mut self) {
        assert!(!self.menu.is_open());
        if let Some(replay) = &mut self.replay {
            replay.advance(&self.game.tape, FRAME);
            if replay.is_over(&self.game.tape) {
                self.end_replay();
            }
            return;
        }
        self.haste.run(&mut self.game, &mut self.radio, Controls::default(), FRAME, HASTING);
        self.count(FRAME);
    }

    fn race_out(&mut self) {
        for _ in 0..60 * 60 * 60 {
            if self.menu.is_open() || self.replay.is_some() {
                return;
            }
            if self.haste.shown(&self.game).is_some() && !self.haste.is_seeking() {
                self.haste.seek(&self.game);
            } else if self.game.board().is_some_and(|board| board.waiting.is_some() || board.done) && self.summary.is_none() {
                self.go_on();
            }
            self.tick();
        }
        panic!("never over");
    }
}

fn automatic() -> Settings {
    Settings { aids: Aids { auto: true, ..Aids::default() }, qualifying: false, cars: 5, laps: 2, circuit: "spielberg".into(), ..Default::default() }
}

fn season(rounds: u32, settings: &Settings) -> Championship {
    Championship::new(settings.team, settings.driver, 5, rounds, Terms { level: 30.0, share: 10 })
}

#[test]
fn the_first_lesson_started_again_stays_dry() {
    let mut app = app_with("lesson", Settings { weather: Sky::Rain, ..Default::default() }, Profile { greeted: true, ..Default::default() });
    app.choose(Item::School);
    app.choose(Item::Lesson(0));
    app.go_to(app.menu.mode());
    println!("first: water {} rain {} tyre {:?}", app.game.water(), app.game.rain(), app.game.car.tyres.compound);
    let before = app.game.water();
    app.pause();
    app.choose(Item::Restart);
    println!("again: water {} rain {} tyre {:?}", app.game.water(), app.game.rain(), app.game.car.tyres.compound);
    assert_eq!(app.game.water(), before);
}

#[test]
fn a_new_race_after_a_restart_is_not_skipped_through() {
    let mut app = app_with("skip", automatic(), Profile { greeted: true, ..Default::default() });
    app.go_to(Mode::Race);
    app.menu.shut();
    app.go_on();
    while app.haste.shown(&app.game).is_none() {
        app.tick();
    }
    app.go_on();
    app.tick();
    assert!(app.haste.is_seeking());
    app.pause();
    app.choose(Item::Restart);
    app.go_on();
    while app.haste.shown(&app.game).is_none() {
        app.tick();
    }
    let before = app.game.race.as_ref().unwrap().clock;
    (0..10).for_each(|_| app.tick());
    let passed = app.game.race.as_ref().unwrap().clock - before;
    println!("ten frames took {passed} s of the race, seeking {}", app.haste.is_seeking());
    assert!(!app.haste.is_seeking() && passed < 0.5);
}

#[test]
fn after_the_last_round_the_race_page_shows_the_chosen_circuit() {
    let settings = automatic();
    let mut long = season(2, &settings);
    let (first, field) = (long.next().unwrap().to_string(), (0..5).collect::<Vec<_>>());
    long.score(&first, &field, 5);
    let mut app = app_with("last", settings, Profile { greeted: true, championship: Some(long), ..Default::default() });
    app.choose(Item::Season);
    println!("{:?} {:?} {}", app.menu.page(), app.menu.item(), app.menu.circuit().id);
    let act = app.menu.press(Press::Accept);
    assert_eq!(act, Some(Act::Start(Mode::Season)));
    let last = app.menu.circuit().id.clone();
    app.go_to(Mode::Season);
    let credits = app.profile.wallet.credits;
    app.race_out();
    if app.replay.is_some() {
        app.pause();
    }
    println!("{:?} credits {credits} -> {} summary {:?}", app.menu.page(), app.profile.wallet.credits, app.summary.as_ref().map(|s| s.credits));
    assert!(app.profile.championship.as_ref().unwrap().is_over());
    app.choose(Item::Season);
    println!("{:?}", app.menu.page());
    app.carry(Press::Back);
    app.choose(Item::Race);
    let shown = app.menu.circuit().id.clone();
    app.menu.point(Item::Circuit);
    app.carry(Press::Right);
    println!("last round {last}, chosen {} -> shown {shown}, after a turn chosen {} shown {}", "spielberg", app.menu.settings.circuit, app.menu.circuit().id);
    assert_eq!(app.menu.circuit().id, app.menu.settings.circuit);
}

#[test]
fn a_test_drive_on_the_result_page_does_not_use_up_the_next_rounds_tests() {
    let settings = automatic();
    let mut app = app_with("trial", settings.clone(), Profile { greeted: true, championship: Some(season(5, &settings)), ..Default::default() });
    app.choose(Item::Season);
    assert_eq!(app.menu.press(Press::Accept), Some(Act::Start(Mode::Season)));
    app.go_to(Mode::Season);
    app.race_out();
    if app.replay.is_some() {
        app.pause();
    }
    assert_eq!(app.menu.page(), Some(Page::Result));
    let left = app.profile.championship.as_ref().unwrap().tests_left();
    app.choose(Item::Garage);
    app.menu.point(Item::Wing);
    app.carry(Press::Right);
    println!("testing on {} while the next round is {:?}", app.menu.circuit().id, app.profile.championship.as_ref().unwrap().next());
    app.choose(Item::Trial);
    let now = app.profile.championship.as_ref().unwrap().tests_left();
    println!("{left} -> {now}");
    assert_eq!(left, now);
}

#[test]
fn the_rival_met_after_changing_the_circuit_still_counts() {
    let mut app = app_with("duel", automatic(), Profile { greeted: true, races: 3, ..Default::default() });
    app.go_to(Mode::Race);
    app.menu.shut();
    app.race_out();
    if app.replay.is_some() {
        app.end_replay();
    }
    println!("after one race {:?}", app.profile.duel);
    let duel = app.profile.duel.unwrap();
    app.carry(Press::Back);
    app.obey(Command::NextTrack);
    println!("now meets {:?}, the duel is with {}", app.game.foe(), duel.foe);
    assert_eq!(app.game.foe(), Some(duel.foe));
}

#[test]
fn every_stage_can_be_closed_without_losing_or_doubling() {
    let settings = automatic();
    let place = folder("close");
    settings.save(&Store::at(place.clone())).unwrap();
    Profile { greeted: true, championship: Some(season(5, &settings)), ..Default::default() }.save(&Store::at(place.clone())).unwrap();
    let mut app = app_at(place.clone());
    app.choose(Item::Season);
    app.menu.press(Press::Accept);
    app.go_to(Mode::Season);
    app.race_out();
    let (credits, races, points) = (app.profile.wallet.credits, app.profile.races, app.profile.championship.as_ref().unwrap().drivers());
    drop(app);
    let app = app_at(place.clone());
    assert_eq!((credits, races, points), (app.profile.wallet.credits, app.profile.races, app.profile.championship.as_ref().unwrap().drivers()));
    println!("{credits} {races} {:?}", app.menu.said());
}

struct Dice(u32);

impl Dice {
    fn next(&mut self, most: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((self.0 ^ self.0 >> 15).wrapping_mul(2_654_435_769) >> 8) % most
    }
}

impl App {
    fn look(&mut self) {
        let size = Vec2::new(1280.0, 720.0);
        self.canvas.begin();
        self.flow = Flow::settled();
        if let Some(summary) = self.summary.as_mut().filter(|summary| summary.testing) {
            summary.learn(&self.bench);
        }
        let standing = Standing::of(&self.game);
        let pages = Pages { size, hold: Hold::Keys, standing: Some(&standing), season: &self.season, profile: &self.profile, summary: self.summary.as_ref(), flow: &self.flow };
        if self.menu.is_open() {
            pages.draw(&mut self.canvas, &self.menu);
        } else if let Some(replay) = &mut self.replay {
            replay.still(&self.game.tape, &self.game.track).expect("a picture");
        }
        let _ = self.game.board();
    }

    fn worth(&self) -> (u32, u32, usize, Option<usize>) {
        (self.profile.wallet.credits, self.profile.races, self.profile.rating.races as usize, self.profile.championship.as_ref().map(|season| season.done()))
    }
}

fn fuzz(seed: u32) {
    let place = folder(&format!("fuzz{seed}"));
    let settings = automatic();
    settings.save(&Store::at(place.clone())).unwrap();
    Profile { greeted: true, ..Default::default() }.save(&Store::at(place.clone())).unwrap();
    let mut app = app_at(place.clone());
    let mut dice = Dice(seed);
    let mut trail: Vec<String> = Vec::new();
    let presses = [Press::Up, Press::Down, Press::Left, Press::Right, Press::Accept, Press::Accept, Press::Accept, Press::Back];
    let commands = [Command::NextView, Command::Reset, Command::Skip, Command::Skip, Command::Skip, Command::NextTime, Command::NewRace, Command::Easier, Command::Harder, Command::Pit, Command::ShiftUp, Command::ShiftDown, Command::Pause, Command::Quit, Command::Press(Press::Left), Command::Press(Press::Right), Command::NextTrack];
    let mut counted: Option<(usize, u32)> = None;
    let since = Instant::now();
    let mut k = 0;
    while since.elapsed().as_secs() < 200 {
        k += 1;
        let before = app.worth();
        let what;
        if app.menu.is_open() {
            if seed % 2 == 0 && app.menu.page() == Some(Page::Main) && dice.next(3) == 0 {
                app.menu.point([Item::Ranked, Item::Race, Item::Free, Item::School][dice.next(4) as usize]);
            }
            let press = presses[dice.next(8) as usize];
            what = format!("{:?} {:?} {press:?}", app.menu.page(), app.menu.item());
            app.carry(press);
            if app.over {
                app.over = false;
                app.wrap_up();
                app.withdraw();
                let was = app.worth();
                app = app_at(place.clone());
                assert_eq!(was, app.worth(), "closing changed something {trail:?}");
            }
        } else if dice.next(5) > 0 {
            let many = [1, 10, 100, 1500][dice.next(4) as usize];
            what = format!("{many} ticks");
            for _ in 0..many {
                if app.menu.is_open() {
                    break;
                }
                app.tick();
            }
        } else if dice.next(12) == 0 {
            let crash = dice.next(2) == 0;
            what = format!("closed, crash {crash}");
            if !crash {
                app.wrap_up();
                app.withdraw();
            }
            let was = app.worth();
            app = app_at(place.clone());
            println!("{seed} {what} {was:?} -> {:?} {:?}", app.worth(), app.menu.said());
        } else {
            let command = commands[dice.next(commands.len() as u32) as usize];
            what = format!("{command:?}");
            app.obey(command);
        }
        trail.push(what);
        let extra = trail.len().saturating_sub(40);
        trail.drain(..extra);
        app.look();
        let after = app.worth();
        if after.1 != before.1 {
            println!("{seed} {k} mode {:?} {:?} -> {after:?} by {:?} seats {:?}", app.menu.mode(), before, trail.last(), app.game.race.as_ref().map(|race| (race.kind, race.phase())));
            assert!(after.1 == before.1 + 1, "counted twice: {trail:?}");
        }
        if let Some(race) = &app.game.race {
            let _ = counted.insert((race.racers.len(), race.laps));
        }
        assert!(app.menu.is_open() || app.replay.is_some() || app.game.time.is_finite());
    }
    println!("{seed} {k} steps {:?} {:?}", app.worth(), counted);
}

#[test]
#[ignore]
fn wander_1() {
    fuzz(std::env::var("SEED").map_or(1, |seed| seed.parse().unwrap()));
}
#[test]
#[ignore]
fn wander_2() {
    fuzz(std::env::var("SEED").map_or(1, |seed| seed.parse().unwrap()) + 1000);
}

#[test]
fn only_enter_space_and_escape_end_a_replay() {
    let mut app = app_with("strike", automatic(), Profile { greeted: true, ..Default::default() });
    app.go_to(Mode::Race);
    for (code, ends) in [(KeyCode::AltLeft, false), (KeyCode::SuperLeft, false), (KeyCode::KeyP, false), (KeyCode::Space, true)] {
        app.replay = Some(Replay::default());
        app.menu.shut();
        app.strike(code);
        assert_eq!(app.replay.is_none(), ends, "{code:?}");
    }
    app.replay = Some(Replay::default());
    app.menu.shut();
    for command in [Command::Press(Press::Right), Command::Press(Press::Left), Command::Pit] {
        app.obey(command);
        assert!(app.replay.is_some(), "{command:?} only leafs or halts");
    }
    assert!(app.replay.as_ref().unwrap().is_paused());
}

#[test]
fn a_season_round_keeps_its_weather_until_it_is_driven() {
    let mut round = season(3, &automatic());
    assert_eq!((round.omen(41), round.omen(42)), (41, 41));
    let next = round.next().unwrap().to_string();
    round.score(&next, &[0, 1, 2, 3, 4], 5);
    assert_eq!(round.omen(43), 43);
}

#[test]
fn a_machine_that_stays_slow_gets_a_lighter_picture_on_the_next_circuit() {
    let mut app = app_with("spare", automatic(), Profile { greeted: true, ..Default::default() });
    app.menu.settings.quality = "high".into();
    app.quality = "high".into();
    app.menu.open(Page::Result);
    app.spare();
    assert_eq!((app.lower, app.menu.said()), (None, None), "a quick machine is left alone");
    (0..90 * 40).for_each(|_| { app.governor.watch(1.0 / 25.0); });
    app.spare();
    assert_eq!(app.lower, Some("medium"));
    assert!(app.menu.said().unwrap().contains("보통"));
    assert_eq!(app.menu.settings.quality, "high", "nothing is loaded again behind the result page");
}

#[test]
fn what_the_braking_aid_learned_is_kept_for_the_next_race() {
    let mut app = app_with("trust", Settings::default(), Profile { greeted: true, ..Default::default() });
    app.game.aids.trust = 28;
    app.count(FRAME);
    assert_eq!((app.menu.settings.aids.trust, app.kept.aids.trust), (28, 28));
    assert_eq!(Settings::load(&app.store).aids.trust, 28);
    app.tune();
    assert_eq!(app.game.aids.trust, 28);
}

#[test]
fn every_key_named_on_the_screen_ends_what_is_being_shown() {
    use crate::setup::Setup;
    use crate::testing::Day;
    let mut app = app_with("shown", automatic(), Profile { greeted: true, ..Default::default() });
    app.go_to(Mode::Race);
    for code in [KeyCode::Enter, KeyCode::Escape, KeyCode::Space, KeyCode::Backspace] {
        app.replay = Some(Replay::default());
        app.menu.shut();
        app.key(code, false);
        assert!(app.replay.is_none() && app.menu.page() == Some(Page::Result), "{code:?} ends the replay");
        app.keyboard.release_all();
        app.menu.open(Page::Garage);
        app.menu.step_aside();
        app.pair = Some((Pair::of("spielberg", [Setup { wing: 1.0, ..Default::default() }, Setup { wing: -1.0, ..Default::default() }], &Day::dry(60.0, 10), (1, 0)).unwrap(), String::new()));
        app.key(code, false);
        assert!(app.pair.is_none() && app.menu.page() == Some(Page::Garage), "{code:?} ends the comparison");
        app.keyboard.release_all();
    }
    app.replay = Some(Replay::default());
    app.menu.shut();
    let halt = app.keyboard.keys.code(Action::Pit);
    app.key(halt, false);
    assert!(app.replay.as_ref().is_some_and(Replay::is_paused));
    app.keyboard.release_all();
    app.key(KeyCode::ArrowRight, false);
    assert!(app.replay.is_some());
}

#[test]
fn the_setups_of_two_races_can_be_watched_from_the_result_page_and_again() {
    use crate::profile::Past;
    use crate::setup::Setup;
    let mut app = app_with("raced", automatic(), Profile { greeted: true, ..Default::default() });
    app.go_to(Mode::Race);
    let mut summary = Summary::of(&app.game, None, 0, false, None).unwrap();
    let now = Past { setup: Setup { wing: 1.0, ..Default::default() }, laps: 5, cars: 6, lap: 80.0, level: 60.0, ..Default::default() };
    (summary.now, summary.past) = (Some(now), Some(Past { setup: Setup { wing: -1.0, ..Default::default() }, ..now }));
    app.summary = Some(summary);
    app.menu.open(Page::Result);
    app.menu.watchable = true;
    app.menu.point(Item::Compare);
    app.key(KeyCode::Enter, false);
    assert!(app.pairing.is_some());
    let since = std::time::Instant::now();
    while app.pair.is_none() && since.elapsed().as_secs() < 90 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        app.hear_pair();
    }
    let (pair, words) = app.pair.as_mut().expect("two cars in one corner");
    assert_eq!(words, "날개 각도 -4 → +4");
    let begun = pair.places();
    (0..60).for_each(|_| pair.advance(1.0 / 60.0));
    assert!(pair.places()[0] > begun[0] + 5.0);
    app.keyboard.release_all();
    app.key(KeyCode::ArrowLeft, false);
    assert_eq!(app.pair.as_ref().unwrap().0.places(), begun);
    app.keyboard.release_all();
    app.key(KeyCode::Enter, false);
    assert!(app.pair.is_none() && app.menu.page() == Some(Page::Result) && app.menu.item() == Some(Item::Compare));
}

#[test]
fn the_rivals_follow_the_driver_in_a_race_and_in_a_season_unless_told_not_to() {
    use crate::championship::{Championship, Terms};
    let mut app = app_with("followed", automatic(), Profile { greeted: true, ..Default::default() });
    app.go_to(Mode::Race);
    let level = app.menu.settings.level;
    let last = |circuit: &str, level: f32| Outcome { circuit: circuit.into(), place: 8, from: 5, of: 8, best: None, level, laps: 5, beaten: None, pace: Some(level - 30.0), carried: false, late: false, foe: None };
    let circuit = app.game.track.id.clone();
    (app.menu.settings.level, app.game.level) = (50.0, 50.0);
    assert_eq!(app.follow(&last(&circuit, 50.0)), Some([50.0, 44.0]));
    assert_eq!(app.menu.settings.level, 44.0);
    assert_eq!(app.follow(&last(&circuit, 50.0)), None, "the level was changed by hand meanwhile");
    app.menu.settings.follow = false;
    assert_eq!(app.follow(&last(&circuit, 44.0)), None);
    app.menu.settings.follow = true;
    let season = Championship::new(0, 0, 8, 6, Terms { level: 60.0, ..Terms::default() });
    let first = season.ahead()[0].clone();
    app.profile.championship = Some(season);
    app.menu.follow(app.profile.championship.as_ref());
    app.menu.show_season();
    app.go_to(Mode::Season);
    assert_eq!(app.follow(&last(&first, 60.0)), Some([60.0, 54.0]));
    assert_eq!(app.profile.championship.as_ref().unwrap().terms.level, 54.0);
    assert!(app.menu.settings.level != 54.0, "a season has a level of its own, was {level}");
}

#[test]
fn a_race_started_again_from_the_result_page_uses_the_new_strength() {
    let settings = Settings { level: 58.0, laps: 1, ..automatic() };
    let mut app = app_with("again", settings, Profile { greeted: true, races: 5, ..Default::default() });
    app.go_to(Mode::Race);
    let mut levels = vec![app.game.level];
    for key in [false, true] {
        app.menu.shut();
        app.race_out();
        assert!(app.summary.is_some());
        app.replay = None;
        let circuit = app.game.track.id.clone();
        let last = Outcome { circuit, place: 6, from: 5, of: 6, best: None, level: app.game.level, laps: 1, beaten: None, pace: Some(app.game.level - 30.0), carried: false, late: false, foe: None };
        assert!(app.follow(&last).is_some());
        app.menu.open(Page::Result);
        if key {
            app.menu.shut();
            app.obey(Command::NewRace);
        } else {
            app.choose(Item::Again);
        }
        levels.push(app.game.level);
        assert_eq!(app.game.level, app.menu.settings.level);
    }
    assert_eq!(levels, [58.0, 52.0, 46.0]);
    app.menu.settings.level = 30.0;
    app.menu.shut();
    app.obey(Command::NewRace);
    app.obey(Command::NewRace);
    assert_eq!(app.game.level, 46.0, "a race that is not over keeps its rivals");
}

#[test]
fn giving_up_in_last_place_makes_the_rivals_a_little_easier_and_says_so() {
    let settings = Settings { level: 58.0, laps: 5, aids: Aids::default(), ..automatic() };
    let mut app = app_with("gave_up", settings, Profile { greeted: true, races: 5, ..Default::default() });
    app.go_to(Mode::Race);
    app.menu.shut();
    app.go_on();
    app.pause();
    app.choose(Item::Leave);
    assert_eq!(app.menu.settings.level, 58.0, "before the first lap nothing is known");
    let leave = |app: &mut App, last: bool| {
        app.go_to(Mode::Race);
        app.menu.shut();
        app.go_on();
        let player = app.game.race.as_ref().unwrap().player.unwrap();
        (0..60 * 8).for_each(|_| app.tick());
        let race = app.game.race.as_mut().unwrap();
        let slow = race.ladder.lap(0.7);
        race.racers.iter_mut().for_each(|racer| racer.best = Some(slow * 0.8));
        let racer = &mut race.racers[player];
        racer.best = Some(slow);
        racer.distance = if last { -500.0 } else { 90_000.0 };
        app.pause();
        app.choose(Item::Leave);
    };
    leave(&mut app, false);
    assert_eq!(app.menu.settings.level, 58.0, "leaving from the front changes nothing");
    leave(&mut app, true);
    let level = app.menu.settings.level;
    assert!((52.0..58.0).contains(&level), "{level}");
    let said = app.menu.said().unwrap();
    assert!(said.contains("58") && said.contains(&format!("{level:.0}")), "{said}");
    app.menu.settings.follow = false;
    leave(&mut app, true);
    assert_eq!(app.menu.settings.level, level);
}

#[test]
fn starting_over_in_last_place_after_a_lap_eases_the_rivals_at_once_and_says_so() {
    let settings = Settings { level: 58.0, laps: 5, aids: Aids::default(), ..automatic() };
    let mut app = app_with("over_again", settings, Profile { greeted: true, races: 5, ..Default::default() });
    for (key, turns, expected) in [(false, 0, 58.0), (true, 1, 54.0), (false, 1, 50.0)] {
        app.menu.open(Page::Race);
        app.go_to(Mode::Race);
        app.menu.shut();
        app.go_on();
        (0..60 * 8).for_each(|_| app.tick());
        let race = app.game.race.as_mut().unwrap();
        let racer = &mut race.racers[race.player.unwrap()];
        racer.distance = -500.0;
        racer.turns = vec![crate::race::Turn { time: 100.0, life: 0.8, heat: 90.0, compound: crate::tyres::Compound::Medium, stops: 0, unfit: 0.0, lost: 0.0, cause: Default::default() }; turns];
        app.notice = None;
        if key {
            app.obey(Command::NewRace);
            assert_eq!(app.game.level, 58.0, "asked first");
            app.obey(Command::NewRace);
        } else {
            app.pause();
            app.choose(Item::Restart);
        }
        assert_eq!((app.menu.settings.level, app.game.level), (expected, expected));
        assert_eq!(app.notice.as_ref().is_some_and(|(text, _)| text.contains(&format!("{expected:.0}"))), turns > 0);
    }
}

fn behind(app: &mut App, stops: u32, pace: f32) {
    app.menu.open(Page::Race);
    app.go_to(Mode::Race);
    app.menu.shut();
    app.go_on();
    (0..60 * 8).for_each(|_| app.tick());
    let race = app.game.race.as_mut().unwrap();
    let own = race.ladder.time(pace);
    for racer in &mut race.racers {
        racer.best = racer.rival.as_ref().map(|rival| race.ladder.time(rival.pace.difficulty));
    }
    let racer = &mut race.racers[race.player.unwrap()];
    (racer.best, racer.distance, racer.stops) = (Some(own), -500.0, stops);
}

#[test]
fn starting_over_costs_nothing_after_ones_own_stop_or_with_a_good_pace() {
    let settings = Settings { level: 58.0, laps: 5, aids: Aids::default(), ..automatic() };
    let mut app = app_with("own_stop", settings, Profile { greeted: true, races: 5, ..Default::default() });
    for (stops, pace, eased) in [(1, 10.0, false), (0, 70.0, false), (0, 10.0, true)] {
        behind(&mut app, stops, pace);
        app.pause();
        app.choose(Item::Restart);
        assert_eq!(app.menu.settings.level < 58.0, eased, "{stops} stops, pace {pace}: {}", app.menu.settings.level);
    }
}

#[test]
fn a_driver_far_behind_is_helped_even_after_a_stop() {
    let settings = Settings { level: 58.0, laps: 5, aids: Aids::default(), ..automatic() };
    let mut app = app_with("far_behind", settings, Profile { greeted: true, races: 5, ..Default::default() });
    behind(&mut app, 1, 10.0);
    let race = app.game.race.as_mut().unwrap();
    let player = race.player.unwrap();
    race.racers[player].distance = -6000.0;
    app.obey(Command::NextTrack);
    app.obey(Command::NextTrack);
    assert_eq!(app.menu.settings.level, 52.0);
    let (said, _) = app.notice.clone().unwrap();
    assert!(said.contains("58") && said.contains("52") && said.contains(&app.game.track.name.to_uppercase()), "{said}");
}

#[test]
fn every_way_out_of_a_race_in_last_place_gives_the_same_help() {
    let settings = Settings { level: 58.0, laps: 5, aids: Aids::default(), ..automatic() };
    let ways: [fn(&mut App); 4] = [
        |app| {
            app.pause();
            app.choose(Item::Leave);
        },
        |app| {
            app.pause();
            app.choose(Item::Change);
            app.choose(Item::Go);
        },
        |app| (0..2).for_each(|_| app.obey(Command::NextTrack)),
        |app| (0..2).for_each(|_| app.obey(Command::NewRace)),
    ];
    for (k, way) in ways.into_iter().enumerate() {
        let mut app = app_with(&format!("way_{k}"), settings.clone(), Profile { greeted: true, races: 5, ..Default::default() });
        behind(&mut app, 0, 10.0);
        way(&mut app);
        assert_eq!(app.menu.settings.level, 52.0, "way {k}");
        assert!(k == 0 || app.game.level == 52.0, "way {k} races at {}", app.game.level);
    }
}

#[test]
fn a_strength_changed_with_the_keys_is_followed_too() {
    let settings = Settings { level: 40.0, laps: 5, aids: Aids::default(), ..automatic() };
    let mut app = app_with("by_key", settings, Profile { greeted: true, races: 5, ..Default::default() });
    behind(&mut app, 0, 10.0);
    app.obey(Command::Easier);
    app.obey(Command::Harder);
    app.obey(Command::Harder);
    assert_eq!(app.game.level, 45.0);
    app.pause();
    app.choose(Item::Leave);
    assert!(app.menu.settings.level < 45.0);
}

#[test]
fn a_lesson_gives_a_strength_only_to_someone_who_never_raced() {
    for (races, follow, given) in [(0, true, true), (0, false, false), (20, true, false)] {
        let settings = Settings { level: 43.0, follow, aids: Aids { trust: 36, ..Aids::default() }, ..automatic() };
        let mut app = app_with(&format!("lesson_{races}_{follow}"), settings, Profile { greeted: true, races, ..Default::default() });
        app.choose(Item::School);
        app.choose(Item::Lesson(1));
        app.go_to(app.menu.mode());
        app.menu.shut();
        app.go_on();
        let laps = std::mem::replace(&mut app.game.race.as_mut().unwrap().laps, 0);
        while app.game.race.as_ref().unwrap().racers.iter().all(|racer| racer.finish.is_none()) {
            app.tick();
        }
        let race = app.game.race.as_mut().unwrap();
        race.laps = laps;
        for racer in &mut race.racers {
            racer.best = Some(90.0);
            racer.finish = Some(200.0);
        }
        app.tick();
        app.game.settle();
        app.tally();
        assert!(app.ended.is_some(), "counted");
        assert_eq!(app.menu.settings.level != 43.0, given, "{races} {follow}: {}", app.menu.settings.level);
        assert_eq!(app.summary.as_ref().unwrap().trusted, None, "the lesson drives with aids of its own");
        assert_eq!(app.menu.settings.aids.trust, 36);
        assert!(app.menu.notebook.is_empty(), "a lesson is no race to compare a setup with");
        assert!(app.profile.rating.value != Profile::default().rating.value);
    }
}

#[test]
fn the_result_page_keeps_telling_when_the_braking_aid_grew() {
    let mut app = app_with("grew", Settings { laps: 1, ..automatic() }, Profile { greeted: true, races: 5, ..Default::default() });
    for (trust, stages) in [(24, Some([1, 2])), (25, None), (13, Some([2, 1]))] {
        app.go_to(Mode::Race);
        app.menu.shut();
        app.game.aids.trust = trust;
        app.race_out();
        assert_eq!(app.summary.as_ref().unwrap().trusted, stages);
        app.replay = None;
    }
}

fn past(lap: f32, wing: f32) -> Past {
    Past { setup: Setup { wing, ..Default::default() }, lap, laps: 5, cars: 8, place: 3, ..Default::default() }
}

fn with_races(name: &str) -> App {
    let mut app = app_with(name, automatic(), Profile { greeted: true, races: 3, ..Default::default() });
    let circuit = app.menu.settings.circuit.clone();
    app.menu.notebook = [(circuit, vec![past(80.0, 1.0), past(81.0, -1.0), past(82.0, 0.5)])].into();
    app.menu.open(Page::Garage);
    app.menu.point(Item::Past);
    app
}

const WINDOWS: [Vec2; 2] = [Vec2::new(1920.0, 1080.0), Vec2::new(1366.0, 768.0)];

#[test]
fn the_notebook_waits_for_the_mouse_on_its_way() {
    let mut app = with_races("notebook_way");
    for size in WINDOWS {
        app.menu.point(Item::Past);
        let row = crate::pages::slots(size, &app.menu).into_iter().find(|slot| slot.item == Item::Past).unwrap().area;
        let lines: Vec<f32> = (0..3).map(|leaf| { let all: Vec<f32> = (0..size.y as usize).map(|y| y as f32).filter(|y| leaf_at(size, &app.menu, Vec2::new(size.x * 0.75, *y)) == Some(leaf)).collect(); all[all.len() / 2] }).collect();
        for share in [0.1, 0.5, 0.9] {
            for (leaf, y) in lines.iter().enumerate() {
                let (from, to) = (Vec2::new(row.x + row.w * share, row.y + row.h * 0.5), Vec2::new(size.x * 0.75, *y));
                app.perch = None;
                app.menu.point(Item::Past);
                (0..=60).for_each(|k| app.hover(size, from.lerp(to, k as f32 / 60.0)));
                assert_eq!((app.menu.item(), leaf_at(size, &app.menu, app.cursor)), (Some(Item::Past), Some(leaf)), "{size} from {share}");
            }
        }
        app.hover(size, row.middle());
        let below = crate::pages::slots(size, &app.menu).into_iter().find(|slot| slot.area.y > row.y + row.h * 0.5).unwrap();
        (0..=20).for_each(|k| app.hover(size, row.middle().lerp(below.area.middle(), k as f32 / 20.0)));
        assert_eq!(app.menu.item(), Some(below.item), "straight down is another row");
    }
}

#[test]
fn an_old_setup_clicked_in_the_notebook_is_raced_and_saved() {
    let mut app = with_races("notebook_click");
    let size = WINDOWS[0];
    let y = (0..size.y as usize).map(|y| y as f32).filter(|y| leaf_at(size, &app.menu, Vec2::new(size.x * 0.75, *y)) == Some(1)).nth(20).unwrap();
    app.cursor = Vec2::new(size.x * 0.75, y);
    app.click(size);
    app.click(size);
    let wanted = past(81.0, -1.0).setup;
    assert_eq!(*app.menu.settings.setup(), wanted);
    assert_eq!(app.game.raced_setup(), wanted, "the car has it");
    assert_eq!(*app.kept.setup(), wanted, "and so will the disk");
}

#[test]
fn a_race_is_counted_the_same_on_the_result_page_and_in_the_notebook() {
    let mut app = app_with("counted", Settings { laps: 1, ..automatic() }, Profile { greeted: true, races: 3, ..Default::default() });
    app.go_to(Mode::Race);
    let circuit = app.menu.settings.circuit.clone();
    app.menu.shut();
    app.race_out();
    app.replay = None;
    let first = app.profile.notebook()[&circuit][0];
    app.menu.open(Page::Result);
    app.choose(Item::Again);
    app.menu.shut();
    app.race_out();
    let summary = app.summary.as_ref().unwrap();
    assert_eq!(app.profile.notebook()[&circuit][summary.ago], first);
    assert_eq!(summary.past, Some(first));
}

#[test]
fn the_wins_in_a_row_are_on_the_disk_when_the_result_is_shown() {
    let settings = Settings { laps: 1, aids: Aids::default(), ..automatic() };
    let mut app = app_with("row", settings, Profile { greeted: true, races: 5, run: 5, ..Default::default() });
    app.go_to(Mode::Race);
    app.menu.shut();
    app.race_out();
    assert_ne!(app.profile.run, 5);
    assert_eq!(Profile::load(&app.store).run, app.profile.run);
}

#[test]
fn the_names_of_the_keys_follow_the_hands_and_not_the_plugs() {
    let mut app = app_with("hands", automatic(), Profile { greeted: true, ..Default::default() });
    let key = app.menu.settings.keys.name(Action::Pit);
    for (pad, typing, wanted) in [(true, false, "X"), (true, true, key), (false, false, key)] {
        app.typing = typing;
        assert_eq!(app.named(pad), wanted != key);
        assert_eq!(app.hand_of(if pad { Hold::Pad } else { Hold::Keys }), if wanted == key { Hold::Keys } else { Hold::Pad });
    }
    app.typing = false;
    app.key(KeyCode::ArrowDown, false);
    assert!(app.typing, "a key in the menu");
}
