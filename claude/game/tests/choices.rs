use apex::assist::Aids;
use apex::game::Game;
use apex::menu::{Act, Item, Menu, Page, Press, Settings};
use apex::championship::Championship;
use apex::pages::{counsel, effect};
use apex::profile::{Past, Profile, Summary};
use apex::race::Phase;
use apex::report::report;
use apex::rival::Course;
use apex::setup::{best, changes, improve, proven, Change, Lost, Setup};
use apex::sim::Controls;
use apex::testing::{chosen, Bench, Ground};
use apex::track::Track;
use apex::weather::Sky;

fn driven(track: &str, setup: Setup, level: f32) -> Game {
    driven_against(track, setup, level, level)
}

fn driven_against(track: &str, setup: Setup, level: f32, other: f32) -> Game {
    let mut game = Game::on(Track::named(track).unwrap(), None);
    game.level = level;
    game.set_setup(setup);
    game.set_aids(Aids { auto: true, ..Aids::default() });
    game.line_up(2, level, 5, 5);
    if other != level {
        let race = game.race.as_mut().unwrap();
        let rival = 1 - race.player.unwrap();
        race.racers[rival].rival.as_mut().unwrap().aim_for(other);
    }
    for _ in 0..30 * 900 {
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
                let game = driven_against(track, setup, level, (level - 40.0).max(0.0));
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
fn every_test_drive_tells_what_the_change_was_worth() {
    let mut menu = Menu::new(Settings { circuit: "monza".into(), slot: 0, ..Settings::default() });
    menu.settings.kit.setups[0] = Setup::default();
    menu.open(Page::Garage);
    let (before, right) = menu.outlook().unwrap();
    assert!(right.lap < before.lap);
    let drive = |menu: &mut Menu| {
        menu.point(Item::Trial);
        assert_eq!(menu.press(Press::Accept), None);
    };
    drive(&mut menu);
    assert!(menu.said().unwrap().contains("첫 시험 주행"));
    menu.point(Item::Aero);
    menu.press(Press::Right);
    assert!(menu.said().is_none(), "a change told its result before anyone drove it");
    drive(&mut menu);
    let (after, _) = menu.outlook().unwrap();
    assert!(after.lap > before.lap && after.top < before.top);
    let said = menu.said().unwrap();
    assert!(said.contains(&format!("{:.2}초 느려졌습니다", after.lap - before.lap)), "{said}");
    menu.point(Item::Wing);
    menu.press(Press::Left);
    drive(&mut menu);
    assert!(menu.outlook().unwrap().0.lap < after.lap);
    assert!(menu.said().unwrap().contains("빨라졌습니다"));
    drive(&mut menu);
    assert!(menu.said().unwrap().contains("이미 시험한"));
    assert_eq!(menu.driven().len(), 3);
}

#[test]
fn the_report_measures_where_the_time_went() {
    let slow = Setup { aero: 2, wing: 1.0, gearbox: 0, ..Setup::default() };
    let game = driven_against("monza", slow, 60.0, 80.0);
    let race = game.race.as_ref().unwrap();
    let report = report(race).unwrap();
    let (own, other) = (report.own.unwrap(), report.other.unwrap());
    println!("{own:?} {other:?} best {:?}", report.best);
    assert!(own.top + 1.0 < other.top);
    assert!((own.bends + own.straights - report.best.unwrap()).abs() < 0.02, "the parts of the best lap do not add up");
    assert!(own.straights > other.straights);
    let [mine, theirs] = report.laps.as_ref().unwrap();
    assert!(mine.len() == theirs.len() && mine.len() > 200);
    for (line, best) in [(mine, report.best.unwrap()), (theirs, race.racers[report.against.unwrap()].best.unwrap())] {
        assert!(line.windows(2).all(|pair| pair[1][1] > pair[0][1]), "the clock ran backwards");
        assert!((line.last().unwrap()[1] - best).abs() < best * 0.02, "{:?} {best}", line.last());
        assert!(line.iter().all(|[speed, _]| (10.0..110.0).contains(speed)));
    }
    let fastest = |line: &[[f32; 2]]| line.iter().map(|point| point[0]).fold(0.0, f32::max);
    assert!((fastest(mine) - own.top).abs() < 1.5 && (fastest(theirs) - other.top).abs() < 1.5);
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

#[test]
fn a_lowered_car_sits_closer_to_its_wheels() {
    let mut game = Game::on(Track::named("monza").unwrap(), None);
    let mut gap = |height: f32| {
        game.set_setup(Setup { height, ..Setup::default() });
        let view = game.car_view();
        view.body.w_axis.y - view.wheels[0].w_axis.y
    };
    let [low, usual, high] = [-1.0, 0.0, 1.0].map(&mut gap);
    assert!(usual - low > 0.02 && high - usual > 0.02, "{low} {usual} {high}");
}

#[test]
fn the_engineer_names_the_wrong_part_whatever_is_fitted() {
    let mut told = Vec::new();
    for aero in 0..3 {
        let mut menu = Menu::new(Settings { circuit: "monaco".into(), slot: 1, ..Settings::default() });
        menu.settings.kit.setups[1] = Setup { aero, energy: 0, balance: 0.5, ..menu.settings.kit.setups[1] };
        let others = menu.settings.kit.setups;
        menu.open(Page::Garage);
        told.push(menu.outlook().unwrap().1.lap);
        if aero == 0 {
            let step = menu.advice().unwrap().step.unwrap();
            assert_eq!(step.change, Change::Part(0, 2));
            assert!(step.bends > 0.1 && step.gain > 0.1 && (step.bends + step.straights - step.gain).abs() < 0.01, "{step:?}");
        }
        let mut turns = 0;
        while menu.advice().unwrap().step.is_some() {
            let was = *menu.settings.setup();
            menu.point(Item::Advise);
            menu.press(Press::Accept);
            let now = *menu.settings.setup();
            assert!(changes(&was).iter().any(|change| change.on(was) == now), "{was:?} {now:?}");
            assert_eq!(menu.driven().last(), Some(&now));
            turns += 1;
            assert!(turns < 20, "{now:?}");
        }
        assert_eq!((menu.settings.slot, menu.settings.setup().aero), (1, 2));
        assert_ne!(menu.press(Press::Accept), Some(Act::Trial));
        assert_eq!((menu.settings.kit.setups[0], menu.settings.kit.setups[2]), (others[0], others[2]));
        assert!(menu.advice().unwrap().step.is_none(), "{:?}", menu.advice());
    }
    assert!(told.iter().all(|lap| (lap - told[0]).abs() < 0.001), "{told:?}");
}

#[test]
fn the_engineer_follows_the_setup_on_the_stand() {
    let mut menu = Menu::new(Settings { circuit: "monza".into(), slot: 0, ..Settings::default() });
    menu.settings.kit.setups[1] = Setup { aero: 2, ..Setup::default() };
    menu.open(Page::Garage);
    menu.point(Item::Slot);
    menu.press(Press::Right);
    assert_eq!(menu.advice().unwrap().pick, 1);
    assert!(matches!(menu.advice().unwrap().step.unwrap().change, Change::Part(0, _)));
}

#[test]
fn nothing_is_left_to_say_after_the_advice_is_taken() {
    for (name, _) in apex::course::BUNDLED {
        let course = Course::new(&Track::named(name).unwrap());
        let right = best(&course).0;
        for level in [0.0, 60.0, 100.0] {
            assert_eq!(improve(&course, &right, level), None, "{name} at {level}");
        }
    }
}

#[test]
fn the_result_tells_what_the_new_setup_did() {
    let first = driven_against("monza", Setup { aero: 2, wing: 1.0, ..Setup::default() }, 60.0, 20.0);
    let second = driven_against("monza", Setup { aero: 0, ..Setup::default() }, 60.0, 20.0);
    let mut profile = Profile::default();
    let past = Past::of(&first).unwrap();
    assert_eq!(profile.remember("monza", past), None);
    let kept: Profile = serde_json::from_str(&serde_json::to_string(&profile).unwrap()).unwrap();
    assert_eq!(kept, profile);
    let now = Past::of(&second).unwrap();
    let before = profile.remember("monza", now);
    assert_eq!(before, Some(past));
    let mut summary = Summary::of(&second, None, 0, false, before).unwrap();
    let bench = Bench::default();
    bench.want("monza", &summary.wishes(), &summary.day);
    summary.learn(&bench);
    assert!(summary.testing && effect(&summary).unwrap().concat().contains("시험 주행하고"));
    while summary.testing {
        std::thread::sleep(std::time::Duration::from_millis(20));
        summary.learn(&bench);
    }
    let [title, said, race] = effect(&summary).unwrap();
    println!("{title} / {said} / {race}");
    assert_eq!(title, "공력 다운포스 → 저항 줄임, 날개 각도 +4 → 0");
    assert!(said.contains("직선에서") && said.contains("벌고") && race.contains("5바퀴에"), "{said} {race}");
    let ground = Ground::new(Track::named("monza").unwrap());
    let lap = |game: &Game| ground.drive(&game.setup, 60.0, 0.0).unwrap().lap;
    let won = lap(&first) - lap(&second);
    assert!(won > 0.5 && said.contains(&format!("한 바퀴 {won:.2}초 빨라졌습니다")), "{said}");
    let raced = apex::pages::kept(&summary).expect("both races have a measured lap");
    assert!(raced > 0.0 && said.contains(&format!("레이스에서는 1번 전 레이스보다 {raced:.2}초 빨랐습니다")), "{raced} {said}");
    let alike = Summary::of(&second, None, 0, false, Some(Past { lap: now.lap + 0.5, ..now })).unwrap();
    assert_eq!(effect(&alike).unwrap()[1], "1번 전 레이스와 같은 세팅으로 0.50초 빨랐습니다.");
    assert_eq!(effect(&Summary { ago: 3, ..alike.clone() }).unwrap()[1], "3번 전 레이스와 같은 세팅으로 0.50초 빨랐습니다.");
    let other = now.tyre.map(|tyre| (tyre + 1) % 3);
    assert!(other.is_some(), "the fastest lap knows its tyre");
    summary.past = Some(Past { tyre: other, ..past });
    assert!(apex::pages::kept(&summary).is_none() && effect(&summary).unwrap()[1].contains("타이어가 달라"));
    let swapped = Summary::of(&second, None, 0, false, Some(Past { lap: now.lap + 0.5, tyre: other, ..now })).unwrap();
    assert_eq!(effect(&swapped).unwrap()[1], "1번 전 레이스와 같은 세팅으로 0.50초 빨랐습니다. 타이어는 달랐습니다.");
    let harder = Summary::of(&second, None, 0, false, Some(Past { level: 90.0, ..past })).unwrap();
    assert!(!harder.alike);
    assert!(effect(&harder).unwrap()[0].contains("→"));
    let longer = Summary::of(&second, None, 0, false, Some(Past { laps: 50, ..now })).unwrap();
    assert!(!longer.alike && effect(&longer).unwrap()[1].contains("이번 레이스에서는"));
    let wetter = Summary::of(&second, None, 0, false, Some(Past { water: 0.5, ..now })).unwrap();
    assert!(!wetter.alike);
}

#[test]
fn the_garage_believes_what_was_driven() {
    let mut menu = Menu::new(Settings { circuit: "budapest".into(), slot: 1, level: 60.0, ..Settings::default() });
    menu.settings.kit.setups[1] = Setup { aero: 2, gearbox: 1, suspension: 0, wing: 1.0, ratio: -1.0, ..Setup::default() };
    menu.hire(std::sync::Arc::new(Bench::default()));
    menu.open(Page::Garage);
    let wait = |menu: &mut Menu| while menu.progress().is_some() {
        std::thread::sleep(std::time::Duration::from_millis(20));
        menu.advance(0.0);
    };
    wait(&mut menu);
    menu.advance(0.0);
    let ground = Ground::new(Track::named("budapest").unwrap());
    let lap = |setup: &Setup| ground.drive(setup, 60.0, 0.0).unwrap().lap;
    let (own, right) = menu.outlook().unwrap();
    let before = *menu.settings.setup();
    assert_eq!(own.lap, lap(&before));
    assert_eq!(right.lap, lap(&menu.advice().unwrap().setup));
    let step = menu.advice().unwrap().step.unwrap();
    let race = |setup: &Setup| ground.test(setup, &menu.day()).unwrap().race();
    assert!(step.gain > 0.05 && (race(&before) - race(&step.change.on(before)) - step.gain).abs() < 0.001, "{step:?}");
    assert!((step.bends + step.straights + step.tyres - step.gain).abs() < 0.02, "{step:?}");
    menu.settings.know("budapest", before);
    menu.point(Item::Suspension);
    menu.press(Press::Right);
    let won = lap(&before) - lap(menu.settings.setup());
    menu.point(Item::Trial);
    menu.press(Press::Accept);
    let said = menu.said().unwrap();
    assert!(said.contains(&format!("{:.2}초 {}", won.abs(), if won > 0.0 { "빨라졌습니다" } else { "느려졌습니다" })), "{won} {said}");
    menu.point(Item::Suspension);
    menu.press(Press::Right);
    menu.point(Item::Aero);
    menu.press(Press::Right);
    menu.point(Item::Trial);
    menu.press(Press::Accept);
    assert!(menu.said().unwrap().contains("시험 주행하고") && menu.is_trying());
    wait(&mut menu);
    menu.advance(0.0);
    assert!(menu.said().unwrap().contains("한 바퀴") && !menu.is_trying());
}

#[test]
fn the_garage_says_when_a_change_pays_off_only_over_the_race() {
    let mut menu = Menu::new(Settings { circuit: "bahrain".into(), slot: 1, level: 60.0, laps: 5, ..Settings::default() });
    menu.settings.kit.setups[1] = Setup { suspension: 1, ..proven("bahrain").unwrap() };
    menu.hire(std::sync::Arc::new(Bench::default()));
    menu.open(Page::Garage);
    let wait = |menu: &mut Menu| while menu.progress().is_some() {
        std::thread::sleep(std::time::Duration::from_millis(20));
        menu.advance(0.0);
    };
    wait(&mut menu);
    let before = *menu.settings.setup();
    menu.settings.know("bahrain", before);
    menu.point(Item::Suspension);
    menu.press(Press::Right);
    menu.point(Item::Trial);
    menu.press(Press::Accept);
    wait(&mut menu);
    menu.advance(0.0);
    let said = menu.said().unwrap();
    println!("{said}");
    assert!(said.contains("한 바퀴") && said.contains("레이스 평균은"), "{said}");
}

#[test]
fn the_result_asks_again_after_the_garage_took_the_queue() {
    let race = driven("spielberg", Setup::default(), 60.0);
    let mut summary = Summary::of(&race, None, 0, false, None).unwrap();
    let bench = Bench::default();
    bench.want("spielberg", &summary.wishes(), &summary.day);
    summary.learn(&bench);
    bench.want("spielberg", &[Setup { aero: 2, wing: 2.0, ..Setup::default() }], &summary.day);
    let since = std::time::Instant::now();
    while summary.testing && since.elapsed().as_secs() < 90 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        summary.learn(&bench);
    }
    assert!(!summary.testing);
}

#[test]
fn the_energy_part_and_the_brakes_also_tell_what_they_change() {
    for item in [Item::Energy, Item::Balance] {
        let mut menu = Menu::new(Settings { circuit: "monza".into(), slot: 0, ..Settings::default() });
        menu.settings.kit.setups[0] = Setup::default();
        menu.settings.know("monza", Setup::default());
        menu.open(Page::Garage);
        menu.point(item);
        menu.press(Press::Right);
        menu.point(Item::Trial);
        menu.press(Press::Accept);
        assert!(menu.said().is_some_and(|said| said.contains("한 바퀴")), "{item:?} {:?}", menu.said());
    }
}

#[test]
fn the_engineer_before_a_ranked_race_picks_a_setup_and_then_changes_one_thing_at_a_time() {
    for circuit in ["monza", "budapest"] {
        let mut menu = Menu::new(Settings::default());
        let right = proven(circuit).unwrap();
        let kit = [Setup { aero: (right.aero + 1) % 3, gearbox: (right.gearbox + 1) % 3, ..right }, Setup { gearbox: (right.gearbox + 1) % 3, ..right }, Setup { aero: (right.aero + 2) % 3, gearbox: (right.gearbox + 1) % 3, ..right }];
        menu.settings.kit.setups = kit;
        menu.settings.slot = 0;
        menu.hire(std::sync::Arc::new(Bench::default()));
        menu.reveal(circuit, 60.0);
        let wait = |menu: &mut Menu| {
            while menu.progress().is_some() {
                std::thread::sleep(std::time::Duration::from_millis(20));
                menu.advance(0.0);
            }
            menu.advance(0.0);
        };
        wait(&mut menu);
        let ground = Ground::new(Track::named(circuit).unwrap());
        let race = |setup: &Setup| ground.test(setup, &menu.day()).unwrap().race();
        let quickest = kit.map(|setup| race(&setup)).into_iter().fold(f32::MAX, f32::min);
        let advice = menu.advice().unwrap().clone();
        assert_eq!(advice.setup, kit[advice.pick], "{circuit}: no setup that is not the player's own");
        assert!(race(&advice.setup) <= quickest + 1e-3, "{circuit}");
        menu.point(Item::Advise);
        if advice.pick != 0 {
            menu.press(Press::Accept);
            assert_eq!((menu.settings.slot, menu.settings.kit.setups), (advice.pick, kit), "{circuit}");
            wait(&mut menu);
        }
        let before = *menu.settings.setup();
        menu.press(Press::Accept);
        let after = *menu.settings.setup();
        assert!(apex::setup::changes(&before).into_iter().any(|change| change.on(before) == after), "{circuit}: {before:?} {after:?}");
        assert!(ground.test(&after, &menu.day()).unwrap().race() < ground.test(&before, &menu.day()).unwrap().race());
    }
}

#[test]
fn a_ranked_match_tells_the_chance_of_rain() {
    let mut menu = Menu::new(Settings::default());
    menu.reveal("spa", 60.0);
    assert_eq!(menu.odds(), apex::weather::chance("spa"));
    assert!(menu.odds() > 0.3);
}

#[test]
fn the_garage_answers_every_press_at_once() {
    let mut menu = Menu::new(Settings { circuit: "zandvoort".into(), ..Settings::default() });
    menu.hire(std::sync::Arc::new(Bench::default()));
    let mut slowest = (0.0f32, "");
    let mut timed = |name: &'static str, act: &mut dyn FnMut()| {
        let since = std::time::Instant::now();
        act();
        let taken = since.elapsed().as_secs_f32() * 1000.0;
        if taken > slowest.0 {
            slowest = (taken, name);
        }
    };
    timed("open", &mut || menu.open(Page::Garage));
    for round in 0..2 {
        for item in [Item::Aero, Item::Gearbox, Item::Suspension, Item::Energy, Item::Wing, Item::Ratio, Item::Balance, Item::Height, Item::Pressure, Item::Slot, Item::Trial, Item::Advise] {
            menu.point(item);
            timed("press", &mut || {
                menu.press(Press::Right);
            });
            timed("frame", &mut || {
                menu.advance(0.016);
            });
        }
        while round == 0 && menu.progress().is_some() {
            std::thread::sleep(std::time::Duration::from_millis(16));
            timed("frame", &mut || {
                menu.advance(0.016);
            });
        }
    }
    println!("slowest {slowest:?}");
    assert!(slowest.0 < 30.0, "{slowest:?}");
    assert!(menu.advice().is_some());
}

#[test]
fn the_garage_never_shows_the_times_of_the_circuit_before() {
    let mut menu = Menu::new(Settings { circuit: "monaco".into(), ..Settings::default() });
    menu.hire(std::sync::Arc::new(Bench::default()));
    let wait = |menu: &mut Menu| while menu.progress().is_some() {
        std::thread::sleep(std::time::Duration::from_millis(10));
        menu.advance(0.0);
    };
    menu.open(Page::Garage);
    wait(&mut menu);
    let monaco = menu.outlook().unwrap().0.lap;
    menu.press(Press::Back);
    menu.settings.circuit = "monza".into();
    menu.open(Page::Garage);
    wait(&mut menu);
    menu.point(Item::Wing);
    menu.press(Press::Right);
    menu.press(Press::Back);
    menu.settings.circuit = "monaco".into();
    menu.open(Page::Garage);
    for _ in 0..400 {
        menu.advance(0.01);
        if let Some((own, _)) = menu.outlook() {
            assert!((own.lap - monaco).abs() < 3.0, "{} shown at Monaco, where a lap takes {monaco}", own.lap);
        }
        assert!(menu.said().is_none_or(|said| !said.contains("한 바퀴가")), "{:?}", menu.said());
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    wait(&mut menu);
    assert!(menu.outlook().is_some());
}

#[test]
fn the_garage_puts_the_three_options_of_a_part_side_by_side() {
    let mut menu = Menu::new(Settings { circuit: "monaco".into(), ..Settings::default() });
    menu.hire(std::sync::Arc::new(Bench::default()));
    menu.open(Page::Garage);
    menu.point(Item::Slot);
    assert!(menu.options().is_none());
    menu.point(Item::Aero);
    while menu.progress().is_some() {
        std::thread::sleep(std::time::Duration::from_millis(20));
        menu.advance(0.0);
    }
    let (own, choices) = menu.options().unwrap();
    let [low, usual, high] = choices.map(|choice| choice.unwrap().guess.unwrap().told);
    assert_eq!(own, menu.settings.setup().aero);
    assert_eq!(menu.outlook().unwrap().0, [low, usual, high][menu.settings.setup().get(0)]);
    assert!(low.top > usual.top && usual.top > high.top, "{low:?} {usual:?} {high:?}");
    assert!(high.race() < usual.race() && usual.race() < low.race(), "{low:?} {usual:?} {high:?}");
}

fn told(menu: &mut Menu) {
    while menu.progress().is_some() {
        std::thread::sleep(std::time::Duration::from_millis(10));
        menu.advance(0.0);
    }
    menu.advance(0.0);
}

#[test]
fn an_option_shows_a_range_until_it_was_driven() {
    let mut menu = Menu::new(Settings { circuit: "monza".into(), slot: 0, ..Settings::default() });
    menu.settings.kit.setups[0] = Setup::default();
    menu.hire(std::sync::Arc::new(Bench::default()));
    menu.open(Page::Garage);
    let wide = |menu: &mut Menu| {
        told(menu);
        let now = menu.outlook().unwrap().0.race();
        let mut wide = 0.0;
        for item in [Item::Aero, Item::Gearbox, Item::Suspension, Item::Energy, Item::Wing, Item::Ratio, Item::Balance, Item::Height, Item::Pressure] {
            menu.point(item);
            let (own, choices) = menu.options().unwrap();
            for (k, choice) in choices.into_iter().enumerate().filter(|(k, _)| *k != own) {
                let guess = choice.unwrap().guess.unwrap();
                let (low, high) = guess.apart;
                let gap = guess.told.race() - now;
                assert!(low - 0.001 <= gap && gap <= high + 0.001, "{item:?} {k} says {low} to {high}, the truth is {gap}");
                assert_eq!(guess.driven, menu.driven().contains(&choice.unwrap().setup));
                assert!(guess.driven || high - low > 0.04, "{item:?} {k} gives the answer away: {low} to {high}");
                wide += high - low;
            }
        }
        wide
    };
    let sheet = menu.sheet();
    assert!(sheet.own.is_none() && sheet.best.is_none());
    let before = wide(&mut menu);
    assert!(menu.sheet().own.is_none(), "the garage knows a lap nobody drove");
    menu.point(Item::Trial);
    menu.press(Press::Accept);
    let after = wide(&mut menu);
    println!("{before} {after}");
    assert!(after < before * 0.7, "{before} {after}");
    assert!(menu.sheet().own.is_some());
    menu.point(Item::Aero);
    menu.press(Press::Left);
    told(&mut menu);
    assert!(menu.sheet().own.is_none() && menu.sheet().best.is_some());
    menu.point(Item::Aero);
    let (_, choices) = menu.options().unwrap();
    assert!(choices[1].unwrap().guess.unwrap().driven);
}

#[test]
fn a_season_tests_the_developed_car_and_counts_the_runs() {
    let mut season = Championship::new(0, 0, 10, 24, Default::default());
    while season.next() != Some("spa") {
        let circuit = season.next().unwrap().to_string();
        season.score(&circuit, &[1, 0, 2, 3, 4, 5, 6, 7, 8, 9], 10);
    }
    season.growth.points = 200;
    (0..3).for_each(|_| assert!(season.growth.raise(1) && season.growth.raise(0)));
    let mut menu = Menu::new(Settings::default());
    menu.hire(std::sync::Arc::new(Bench::default()));
    menu.follow(Some(&season));
    menu.show_season();
    menu.open(Page::Garage);
    told(&mut menu);
    let day = menu.day();
    assert_eq!(day.growth, season.growth.powers());
    let ground = Ground::new(Track::named("spa").unwrap());
    let own = *menu.settings.setup();
    let (grown, plain) = (ground.test(&own, &day).unwrap(), ground.test(&own, &apex::testing::Day { growth: [0; 8], ..day }).unwrap());
    assert_eq!(menu.outlook().unwrap().0, grown);
    assert!(grown.lap < plain.lap - 0.1, "{} {}", grown.lap, plain.lap);
    let left = menu.tests_left().unwrap();
    menu.point(Item::Advise);
    assert_eq!(menu.press(Press::Accept), Some(Act::Trial), "the engineer's way costs a run");
    season.test();
    menu.follow(Some(&season));
    assert_eq!(menu.tests_left(), Some(left - 1));
    for run in 1..left {
        menu.point(Item::Wing);
        menu.press(if run % 2 == 0 { Press::Right } else { Press::Left });
        menu.point([Item::Aero, Item::Energy, Item::Suspension][run as usize % 3]);
        menu.press(Press::Right);
        menu.point(Item::Trial);
        assert_eq!(menu.press(Press::Accept), Some(Act::Trial), "run {run} {:?}", menu.said());
        season.test();
        menu.follow(Some(&season));
    }
    assert_eq!(menu.tests_left(), Some(0));
    menu.point(Item::Balance);
    menu.press(Press::Right);
    menu.point(Item::Trial);
    assert_eq!(menu.press(Press::Accept), None);
    assert!(menu.said().unwrap().contains("모두 썼습니다"));
    told(&mut menu);
    let kept = *menu.settings.setup();
    menu.point(Item::Advise);
    assert_eq!((menu.press(Press::Accept), *menu.settings.setup()), (None, kept));
    let sheet = menu.sheet();
    assert_eq!(sheet.odds, 0.5);
    assert!(sheet.wet[1].unwrap() > sheet.best.unwrap().race() + 5.0, "{sheet:?}");
    season.score("spa", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9], 10);
    assert_eq!(season.tests_left(), left);
}

#[test]
fn the_engineer_tells_how_the_car_feels_once_it_ran() {
    let feel = |setup: Setup, circuit: &str, advised: bool| {
        let mut menu = Menu::new(Settings { circuit: circuit.into(), slot: 0, ..Settings::default() });
        menu.settings.kit.setups[0] = setup;
        menu.hire(std::sync::Arc::new(Bench::default()));
        menu.open(Page::Garage);
        told(&mut menu);
        let before = counsel(&menu);
        assert!(before.0.contains("시험 주행"), "{before:?}");
        for _ in 0..if advised { 14 } else { 0 } {
            if counsel(&menu).0.contains("잘 맞습니다") { break; }
            menu.point(Item::Advise);
            menu.press(Press::Accept);
            told(&mut menu);
        }
        menu.point(Item::Trial);
        menu.press(Press::Accept);
        told(&mut menu);
        let after = counsel(&menu);
        assert_ne!(before, after);
        assert!(!after.0.contains("잘 맞습니다") || !after.1[0].contains("가장 많이 잃습니다") && !after.1[0].contains("시간을 잃습니다"), "praise and blame at once: {after:?}");
        println!("{circuit} {after:?}");
        after
    };
    let heavy = feel(Setup { aero: 2, wing: 1.0, ..Setup::default() }, "monza", false);
    assert!(heavy.1[0].contains("직선") || heavy.1[0].contains("속도가 늦게"), "{heavy:?}");
    let light = feel(Setup { aero: 0, wing: -1.0, ..proven("suzuka").unwrap() }, "suzuka", false);
    assert!(light.1[0].contains("빠른 코너") || light.1[0].contains("중간 속도"), "{light:?}");
    let right = feel(Setup::default(), "monaco", true);
    assert!(right.0.contains("잘 맞습니다"), "{right:?}");
}

#[test]
fn a_season_does_not_know_what_was_tested_outside_it() {
    let mut menu = Menu::new(Settings { circuit: "monza".into(), ..Settings::default() });
    menu.hire(std::sync::Arc::new(Bench::default()));
    menu.open(Page::Garage);
    menu.point(Item::Trial);
    menu.press(Press::Accept);
    assert_eq!(menu.driven().len(), 1);
    let mut season = menu.found();
    season.circuits[0] = "monza".into();
    menu.follow(Some(&season));
    menu.show_season();
    menu.open(Page::Garage);
    assert_eq!((menu.circuit().id.as_str(), menu.driven().len()), ("monza", 0));
    menu.point(Item::Trial);
    assert_eq!(menu.press(Press::Accept), Some(Act::Trial));
    assert_eq!(menu.driven().len(), 1);
    let read = menu.settings.clone().sane();
    assert_eq!(read.driven.len(), 2, "both notebooks are kept on disk");
    menu.settings.forget_the_season();
    assert_eq!((menu.driven().len(), menu.settings.driven.len()), (0, 1));
}

#[test]
fn the_garage_and_the_result_page_urge_the_same_change() {
    let mut turned = [0; 2];
    for circuit in ["monza", "budapest"] {
        let right = proven(circuit).unwrap();
        for own in [Setup { wing: right.wing + 1.0, ratio: right.ratio - 1.0, ..right }, Setup { aero: (right.aero + 1) % 3, balance: right.balance + 0.5, ..right }] {
            let own = own.sane();
            let bench = std::sync::Arc::new(Bench::default());
            for (lost, season) in [Lost::Bends, Lost::Straights].into_iter().flat_map(|lost| [(lost, false), (lost, true)]) {
                let mut menu = Menu::new(Settings { circuit: if season { "suzuka" } else { circuit }.into(), ..Settings::default() });
                if season {
                    let mut round = Championship::new(0, 0, 6, 6, apex::championship::Terms { level: 60.0, share: 0 });
                    round.circuits[0] = circuit.into();
                    menu.follow(Some(&round));
                    menu.show_season();
                }
                menu.settings.kit.setups[menu.settings.slot] = own;
                menu.urge(None, Some((circuit.into(), lost)));
                menu.hire(bench.clone());
                menu.open(Page::Garage);
                while menu.progress().is_some() {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    menu.advance(0.0);
                }
                menu.advance(0.0);
                let steps = bench.steps(circuit, &own, &menu.day());
                let aimed = chosen(steps.clone(), Some(lost)).map(|step| step.change);
                assert_eq!(menu.advice().unwrap().step.map(|step| step.change), aimed, "{circuit} {lost:?} {season}");
                turned[season as usize] += (chosen(steps, None).map(|step| step.change) != aimed) as usize;
            }
        }
    }
    assert!(turned[0] > 0 && turned[1] > 0, "the loss never changed the advice");
}

#[test]
fn a_garage_before_a_race_with_changing_weather_plans_for_rain() {
    let mut menu = Menu::new(Settings { circuit: "monza".into(), weather: Sky::Changing, laps: 12, ..Settings::default() });
    menu.hire(std::sync::Arc::new(Bench::default()));
    menu.open(Page::Garage);
    told(&mut menu);
    assert_eq!((menu.odds(), menu.stops()), (1.0, None));
    let since = std::time::Instant::now();
    while menu.shelter().is_none() && since.elapsed().as_secs() < 90 {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let plan = menu.shelter().unwrap();
    println!("{plan:?} {:?}", apex::pages::sheltered(&plan));
    assert!((0.6..0.75).contains(&plan.turns.dry) && 2 <= plan.turns.from && plan.turns.from < plan.turns.to && plan.turns.to < 7, "{plan:?}");
    assert!((10.0..40.0).contains(&plan.stop) && plan.soaked > 2.0, "{plan:?}");
    menu.point(Item::Trial);
    menu.press(Press::Accept);
    told(&mut menu);
    let sheet = menu.sheet();
    assert!(sheet.wet[0].unwrap() > sheet.own.unwrap().race() + 1.0, "{sheet:?}");
}

#[test]
fn a_ranked_race_with_a_risk_of_rain_shows_what_rain_would_cost() {
    let plan = |circuit: &str| {
        let mut menu = Menu::new(Settings { weather: Sky::Dry, ..Settings::default() });
        menu.hire(std::sync::Arc::new(Bench::default()));
        menu.reveal(circuit, 60.0);
        let since = std::time::Instant::now();
        while menu.stops().is_none() && since.elapsed().as_secs() < 90 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(menu.stops().is_some(), "{circuit}");
        menu.shelter()
    };
    let spa = plan("spa").unwrap();
    assert!((10.0..40.0).contains(&spa.stop) && spa.soaked > 2.0, "{spa:?}");
    assert_eq!(plan("jeddah"), None);
}

#[test]
fn a_test_drive_is_compared_with_the_tested_setup_that_is_most_like_it() {
    let mut menu = Menu::new(Settings { circuit: "monza".into(), ..Settings::default() });
    menu.hire(std::sync::Arc::new(Bench::default()));
    menu.open(Page::Garage);
    told(&mut menu);
    menu.point(Item::Trial);
    menu.press(Press::Accept);
    told(&mut menu);
    assert!(menu.shift().is_none());
    let first = menu.sheet().own.unwrap().lap;
    menu.point(Item::Wing);
    menu.press(Press::Left);
    told(&mut menu);
    menu.point(Item::Trial);
    menu.press(Press::Accept);
    told(&mut menu);
    let second = menu.sheet().own.unwrap().lap;
    let gap = *menu.shift().unwrap().2.gaps.last().unwrap();
    assert!((gap - (second - first)).abs() < 0.002, "{gap} {first} {second}");
    let second = *menu.settings.setup();
    menu.point(Item::Ratio);
    menu.press(Press::Right);
    assert_eq!(menu.shift().unwrap().0, second);
    menu.press(Press::Left);
    menu.point(Item::Wing);
    menu.press(Press::Right);
    told(&mut menu);
    let first = *menu.settings.setup();
    menu.point(Item::Gearbox);
    menu.press(Press::Right);
    told(&mut menu);
    menu.point(Item::Trial);
    menu.press(Press::Accept);
    told(&mut menu);
    assert_eq!(menu.shift().unwrap().1, first, "one part was changed from the first setup, not from the second");
}

#[test]
fn a_tested_change_can_be_watched_side_by_side_and_the_garage_is_still_there_afterwards() {
    let mut menu = Menu::new(Settings { circuit: "monza".into(), ..Settings::default() });
    menu.hire(std::sync::Arc::new(Bench::default()));
    menu.open(Page::Garage);
    told(&mut menu);
    menu.point(Item::Trial);
    assert_eq!(menu.press(Press::Accept), None);
    told(&mut menu);
    assert!(!menu.is_comparable(), "there is nothing to compare the first setup with");
    menu.point(Item::Wing);
    menu.press(Press::Left);
    menu.point(Item::Trial);
    menu.press(Press::Accept);
    told(&mut menu);
    assert!(menu.is_comparable());
    assert_eq!(menu.press(Press::Accept), Some(Act::Pair));
    let (page, item) = (menu.page(), menu.item());
    menu.step_aside();
    assert!(!menu.is_open());
    menu.step_back();
    assert_eq!((menu.page(), menu.item()), (page, item));
    assert!(menu.is_comparable());
    menu.point(Item::Ratio);
    menu.press(Press::Right);
    menu.point(Item::Trial);
    assert!(!menu.is_comparable() && menu.press(Press::Accept) != Some(Act::Pair), "the new setup has not been driven");
}

#[test]
fn praise_for_a_setup_names_what_it_gives_up_and_what_it_wins() {
    use apex::rival::Forecast;
    let right = Forecast { lap: 90.0, top: 90.0, bends: 40.0, straights: 50.0, used: 0.0, tyres: 1.0, corners: [10.0, 15.0, 15.0], heat: 90.0 };
    let traded = apex::pages::suited(&Forecast { corners: [10.2, 15.0, 15.0], straights: 49.8, ..right }, &right);
    assert_eq!(traded, "느린 코너에서 잃는 시간을 직선에서 되찾습니다.");
    let slower = apex::pages::suited(&Forecast { corners: [10.0, 15.0, 15.1], ..right }, &right);
    assert!(slower.starts_with("빠른 코너에서 조금 잃지만"), "{slower}");
    assert_eq!(apex::pages::suited(&right, &right), "크게 모자란 곳이 없습니다.");
}

#[test]
fn the_ranked_page_names_the_button_for_a_part_it_has_no_row_for() {
    use apex::setup::{Change, Step};
    let step = |change| Step { change, gain: 0.2, bends: 0.2, straights: 0.0, tyres: 0.0 };
    let own = Setup::default();
    assert!(apex::pages::remedy(&step(Change::Part(3, 0)), &own).contains("엔지니어 추천 쓰기"));
    let wing = apex::pages::remedy(&step(Change::Wing(0.5)), &own);
    assert!(!wing.contains("추천 쓰기") && wing.contains("코너에서 법니다"), "{wing}");
}

#[test]
fn the_engineer_gives_no_verdict_while_the_neighbours_are_still_tested() {
    let mut menu = Menu::new(Settings { circuit: "monza".into(), slot: 0, level: 60.0, ..Settings::default() });
    menu.settings.kit.setups[0] = Setup { aero: 2, ..Setup::default() };
    menu.settings.know("monza", menu.settings.kit.setups[0]);
    menu.hire(std::sync::Arc::new(Bench::default()));
    menu.open(Page::Garage);
    let mut waited = 0;
    while menu.progress().is_some() {
        let said = counsel(&menu);
        let words = format!("{} {}", said.0, said.1.join(" "));
        assert!(!words.contains("하나씩으로는") && !words.contains("함께 바꿔") && !words.contains("잘 맞습니다"), "{words}");
        waited += (menu.sheet().own.is_some() && words.contains("시험")) as usize;
        std::thread::sleep(std::time::Duration::from_millis(5));
        menu.advance(0.0);
    }
    assert!(waited > 0, "the page tells what is going on");
}

#[test]
fn a_race_without_a_clean_lap_is_noted_and_judged_too() {
    let mut game = driven_against("monza", Setup::default(), 60.0, 20.0);
    let clean = Past::of(&game).unwrap();
    assert!(!clean.strayed);
    let race = game.race.as_mut().unwrap();
    let own = race.player.unwrap();
    race.racers[own].best = None;
    let quickest = race.racers[own].turns.iter().map(|turn| turn.time).min_by(f32::total_cmp).unwrap();
    let strayed = Past::of(&game).expect("the race is noted");
    assert!(strayed.strayed && strayed.lap == quickest);
    assert_eq!(strayed.unlike(&clean), Some("트랙 이탈 여부가"));
    let summary = Summary { testing: false, ..Summary::of(&game, None, 0, false, None).unwrap() };
    assert!(effect(&summary).unwrap()[1].contains("(트랙 이탈 포함)"), "{:?}", effect(&summary));
}
