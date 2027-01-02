use apex::canvas::Canvas;
use apex::championship::Championship;
use apex::course::BUNDLED;
use apex::flow::Flow;
use apex::game::Game;
use apex::input::{menu_key, Command, Keyboard};
use apex::lesson::{CIRCUIT, TRYOUT};
use apex::menu::{circuits, Act, Item, Menu, Mode, Page, Press, Repeat, Settings, Table};
use apex::pads::{Devices, Part, Signal};
use apex::pads::Hold;
use apex::pages::{back_area, called, hit, lesson, slots, stage, Standing, View};
use apex::profile::{Line, Outcome, Past, Profile, Summary};
use apex::setup::{Change, Step};
use apex::report::{Behind, Measured, Loss, Report, Tip};
use apex::setup::Setup;
use apex::input::{Action, Keys};
use apex::shop::{catalogue, Kind, Wallet};
use winit::keyboard::KeyCode;
use apex::store::Store;
use apex::teams::Season;
use apex::race::{ranked_laps, Turn};
use apex::rival::Ladder;
use apex::testing::Day;
use apex::track::Track;
use apex::weather::Sky;
use apex::tyres::Compound;
use glam::{Mat4, Vec2, Vec3};
use serde_json::json;

const PAGES: [Page; 20] = [
    Page::Main, Page::Race, Page::Free, Page::Settings, Page::Pause, Page::Garage, Page::Sound, Page::Aids, Page::Records, Page::Result, Page::Prepare, Page::Shop, Page::Confirm, Page::Credits, Page::Keys, Page::Pads, Page::School, Page::Season, Page::Founding, Page::Develop,
];
const SIZES: [(f32, f32); 7] = [(1280.0, 720.0), (1920.0, 1080.0), (3840.0, 2160.0), (3440.0, 1440.0), (5120.0, 1440.0), (1024.0, 768.0), (800.0, 1200.0)];

fn menu() -> Menu {
    Menu::new(Settings::default())
}

fn to(menu: &mut Menu, item: Item) {
    for _ in 0..30 {
        if menu.item() == Some(item) {
            return;
        }
        assert_eq!(menu.press(Press::Down), None);
    }
    panic!("{item:?} is not on {:?}", menu.page());
}

fn choose(menu: &mut Menu, item: Item) -> Option<Act> {
    to(menu, item);
    menu.press(Press::Accept)
}

fn standing() -> Standing {
    Standing { place: Some((22, 22)), lap: 57, laps: Some(70), current: 754.123, best: Some(83.456) }
}

fn raced() -> Profile {
    let mut profile = Profile::default();
    profile.duel = Some(apex::profile::Duel { foe: 17, won: 2, lost: 1 });
    for (id, _) in BUNDLED {
        for place in [21, 22] {
            profile.finish(&Outcome { circuit: id.into(), place, from: 0, of: 22, best: Some(119.888), level: 60.0, laps: 5, beaten: Some(true), pace: None, carried: false, late: false, foe: None }, true);
        }
    }
    profile.rating.value = 2088.0;
    let mut season = Championship::new(3, 1, 22, 24, Default::default());
    while let Some(circuit) = season.next().map(String::from) {
        season.score(&circuit, &(0..22).collect::<Vec<_>>(), 22);
    }
    profile.championship = Some(season);
    profile
}

fn past(lap: f32, aero: usize) -> Past {
    Past { setup: Setup { aero, ..Setup::default() }, lap, level: 60.0, carried: true, laps: 5, cars: 22, water: 0.0, strayed: false, measured: Some(Measured { top: 91.0, bends: 58.88, straights: 60.0 }), tyre: None, aids: None, growth: [0; 8], place: 3 }
}

#[test]
fn races_are_compared_although_the_rivals_changed_and_the_page_says_what_else_did() {
    use apex::assist::Aids;
    let aids = |trust| Some(Aids { trust, ..Aids::default() });
    let own = Past { carried: false, aids: aids(20), ..past(118.888, 0) };
    let said = |before: Past| {
        let mut summary = summary();
        (summary.now, summary.past, summary.carried) = (Some(own), Some(before), false);
        summary.alike = own.is_like(&before);
        (summary.alike, apex::pages::effect(&summary).unwrap()[1].clone())
    };
    let before = Past { lap: 119.9, setup: Setup { aero: 2, ..own.setup }, measured: Some(Measured { top: 90.0, bends: 59.5, straights: 60.4 }), ..own };
    let (alike, text) = said(Past { level: 54.0, ..before });
    assert!(alike && text.contains("레이스에서는 1번 전 레이스보다 1.02초 빨랐습니다") && !text.contains("보조"), "{text}");
    let (alike, text) = said(Past { aids: aids(12), ..before });
    assert!(alike && text.contains("레이스에서는") && text.contains("제동 보조도 더 늦게 밟았습니다"), "{text}");
    let (_, text) = said(Past { aids: Some(Aids { grip: false, ..Aids::default() }), ..before });
    assert!(text.contains("운전 보조가 달랐습니다"), "{text}");
    for (other, reason) in [(Past { laps: 9, ..before }, "바퀴 수가"), (Past { cars: 9, ..before }, "차 대수가"), (Past { water: 0.8, ..before }, "날씨가"), (Past { carried: true, ..before }, "운전한 사람이"), (Past { growth: [2; 8], ..before }, "차 개발 단계가")] {
        let (alike, text) = said(other);
        assert!(!alike && text.contains(&format!("레이스 기록은 {reason} 달라 비교하지 않았습니다")), "{text}");
    }
    assert!(!Past { carried: true, ..own }.is_like(&Past { carried: true, level: 90.0, ..own }), "the automatic driver is as quick as the level");
}

#[test]
fn the_level_moves_to_the_next_step_from_a_level_in_between() {
    let mut menu = Menu::new(Settings { level: 58.0, ..Settings::default() });
    menu.open(Page::Race);
    menu.point(Item::Level);
    menu.press(Press::Right);
    assert_eq!(menu.settings.level, 60.0);
    menu.settings.level = 58.0;
    menu.press(Press::Left);
    assert_eq!(menu.settings.level, 55.0);
    menu.press(Press::Left);
    assert_eq!(menu.settings.level, 50.0);
}

#[test]
fn tested_times_stay_when_the_rivals_follow_the_driver() {
    let day = |level: f32, auto: bool| {
        let mut settings = Settings { level, ..Settings::default() };
        settings.aids.auto = auto;
        Menu::new(settings).day().level
    };
    assert_eq!(day(60.0, false), day(54.0, false));
    assert_eq!(day(15.0, false), day(9.0, false));
    assert_ne!(day(60.0, false), day(9.0, false), "beginners are tested by a slower driver");
    assert_eq!(day(54.0, true), 54.0, "the automatic driver is as quick as the level");
}

fn sample_turns(late: u32) -> Vec<Turn> {
    (0..50)
        .map(|k| {
            let stops = (k >= 20 + late) as u32;
            let since = if stops == 1 { k - 20 - late } else { k };
            let compound = if stops == 1 { Compound::Hard } else { Compound::Soft };
            Turn { time: 118.0 + since as f32 * 0.07 + if k == 20 + late { 22.0 } else { 0.0 }, life: 1.0 - since as f32 / 32.0, heat: 88.8 + since as f32 * 0.4, compound, stops, lost: 0.0, unfit: 0.0, cause: apex::race::Cause::Driven }
        })
        .collect()
}

fn sample_laps() -> [Vec<[f32; 2]>; 2] {
    let line = |lap: f32, wave: f32| (0..256).map(|k| [60.0 + 28.0 * (k as f32 * wave).sin(), lap * (k + 1) as f32 / 256.0 + (k as f32 * 0.05).sin() * 0.2]).collect();
    [line(118.888, 0.10), line(88.888, 0.11)]
}

fn summary() -> Summary {
    let line = |k: usize| Line { code: "HUL".into(), team: k % 11, colour: [0.9, 0.2, 0.1], time: match k { 19 => "리타이어".into(), 20 => "+1바퀴".into(), _ => format!("+{}:28.888", k % 10) }, player: k == 21, nemesis: k == 3, best: Some(118.888), quickest: k == 5, stops: 2, tyres: vec![Compound::Soft, Compound::Medium, Compound::Hard], penalty: 15.0 };
    Summary {
        circuit: "monaco".into(),
        report: Report { turns: [sample_turns(1), sample_turns(0)], bends: (1..=20).map(|k| (k, k as f32 / 21.0)).collect(), laps: Some(sample_laps()), from: 18, behind: Some(Behind { ahead: 0, gap: 88.88, start: 11.12, traffic: 8.88, pits: 28.88, mishap: 0.0, neutral: 0.0, tyres: 10.0, choice: 0.0, pace: 30.0, clear: 40 }), place: 22, of: 22, best: Some(118.888), against: Some(0), worst: Some(Loss { number: 8, place: [0.30, 0.36], seconds: 0.88, tip: Tip::BrakeEarlier, slower: 2.0 }), own: Some(Measured { top: 91.0, bends: 58.88, straights: 60.0 }), other: Some(Measured { top: 92.0, bends: 58.0, straights: 58.88 }) },
        rows: (0..22).map(line).collect(),
        ahead: Some("HUL".into()),
        style: apex::style::Style::Straights,
        gained: Some(-28.4),
        credits: 180,
        grown: 9, moved: Some([88.0, 82.0]), trusted: Some([2, 3]), eased: true, stopped: Some(apex::radio::Verdict { code: "HAM".into(), ahead: true, apart: 18.8 }),
        beaten: Some(false),
        duel: Some(apex::profile::Duel { foe: 9, won: 1, lost: 3 }),
        record: true,
        carried: true,
        step: Some(Step { change: Change::Part(2, 0), gain: 0.38, bends: 0.88, straights: -0.88, tyres: -0.88 }),
        told: 118.888,
        now: Some(past(118.888, 0)),
        past: Some(past(128.888, 2)),
        ago: 1,
        hoped: -0.88,
        sides: [0.10, -0.98, 0.02],
        aided: true,
        level: 60.0,
        day: apex::testing::Day::dry(60.0, 5),
        alike: true,
        testing: false,
    }
}

#[test]
fn a_fresh_menu_starts_a_race_or_a_free_drive() {
    let mut menu = menu();
    assert_eq!(menu.page(), Some(Page::Main));
    assert_eq!(menu.items(), [Item::Next, Item::Ranked, Item::Season, Item::Race, Item::Free, Item::Garage, Item::School, Item::Shop, Item::Records, Item::Settings, Item::Quit]);
    assert_eq!(choose(&mut menu, Item::Race), None);
    assert_eq!(menu.page(), Some(Page::Race));
    assert_eq!(choose(&mut menu, Item::Go), Some(Act::Start(Mode::Race)));
    assert_eq!(menu.page(), None);
    let mut menu = Menu::new(Settings::default());
    choose(&mut menu, Item::Free);
    assert_eq!(menu.page(), Some(Page::Free));
    for item in [Item::Level, Item::Cars, Item::Laps, Item::Qualifying] {
        assert!(!menu.items().contains(&item));
    }
    assert_eq!(choose(&mut menu, Item::Go), Some(Act::Start(Mode::Free)));
}

#[test]
fn accept_on_a_choice_moves_to_the_start_button() {
    let mut menu = menu();
    choose(&mut menu, Item::Race);
    assert_eq!(menu.item(), Some(Item::Circuit));
    assert_eq!(menu.press(Press::Accept), None);
    assert_eq!(menu.item(), Some(Item::Go));
}

#[test]
fn the_focus_wraps_around_and_back_returns_to_where_it_was() {
    let mut menu = menu();
    menu.press(Press::Up);
    assert_eq!(menu.item(), Some(Item::Quit));
    assert_eq!(menu.press(Press::Accept), Some(Act::Quit));
    menu.press(Press::Down);
    assert_eq!(menu.item(), Some(Item::Next));
    choose(&mut menu, Item::Settings);
    assert_eq!(menu.page(), Some(Page::Settings));
    assert_eq!(menu.press(Press::Back), None);
    assert_eq!((menu.page(), menu.item()), (Some(Page::Main), Some(Item::Settings)));
    assert_eq!(menu.press(Press::Back), None);
    assert_eq!((menu.page(), menu.item()), (Some(Page::Main), Some(Item::Quit)));
}

#[test]
fn escape_pauses_and_every_way_out_works() {
    for (item, act, after) in [
        (Item::Resume, Act::Resume, None),
        (Item::Restart, Act::Restart, None),
        (Item::Leave, Act::Leave, Some(Page::Main)),
    ] {
        let mut menu = Menu::driving(Settings::default(), Mode::Race);
        assert_eq!(menu.page(), None);
        assert_eq!(menu.press(Press::Accept), None);
        menu.pause();
        assert_eq!(menu.page(), Some(Page::Pause));
        assert_eq!(choose(&mut menu, item), Some(act));
        assert_eq!(menu.page(), after);
    }
    let mut menu = Menu::driving(Settings::default(), Mode::Race);
    menu.pause();
    assert_eq!(menu.press(Press::Back), Some(Act::Resume));
}

#[test]
fn changing_the_set_up_from_a_pause_can_be_cancelled() {
    for (mode, page) in [(Mode::Race, Page::Race), (Mode::Free, Page::Free)] {
        let mut menu = Menu::driving(Settings::default(), mode);
        menu.pause();
        choose(&mut menu, Item::Change);
        assert_eq!(menu.page(), Some(page));
        assert!(menu.is_paused());
        menu.press(Press::Back);
        assert_eq!(menu.page(), Some(Page::Pause));
        choose(&mut menu, Item::Change);
        assert_eq!(choose(&mut menu, Item::Go), Some(Act::Start(mode)));
        assert!(!menu.is_paused());
    }
}

#[test]
fn choices_step_and_stay_inside_their_limits() {
    let mut menu = menu();
    choose(&mut menu, Item::Race);
    let ends = |menu: &mut Menu, item: Item, read: fn(&Settings) -> f32| {
        to(menu, item);
        let start = read(&menu.settings);
        menu.press(Press::Right);
        let step = read(&menu.settings) - start;
        (0..120).for_each(|_| assert_eq!(menu.press(Press::Left), None));
        let low = read(&menu.settings);
        (0..120).for_each(|_| assert_eq!(menu.press(Press::Right), None));
        (step, low, read(&menu.settings))
    };
    assert_eq!(ends(&mut menu, Item::Level, |s| s.level), (5.0, 0.0, 100.0));
    assert_eq!(ends(&mut menu, Item::Cars, |s| s.cars as f32), (1.0, 2.0, 22.0));
    let most = circuits().iter().find(|c| c.id == menu.settings.circuit).unwrap().laps as f32;
    assert_eq!(ends(&mut menu, Item::Laps, |s| s.laps as f32), (1.0, 1.0, most));
    menu.press(Press::Back);
    choose(&mut menu, Item::Settings);
    choose(&mut menu, Item::Sound);
    assert_eq!(ends(&mut menu, Item::Volume, |s| s.volume as f32), (5.0, 0.0, 100.0));
    for item in [Item::Engine, Item::Others, Item::Effects, Item::Crowd] {
        to(&mut menu, item);
        menu.press(Press::Left);
    }
    let chosen = &menu.settings;
    assert_eq!([chosen.engine, chosen.others, chosen.effects, chosen.crowd], [95; 4]);
}

#[test]
fn every_circuit_team_and_time_can_be_reached_and_wraps() {
    let mut menu = menu();
    choose(&mut menu, Item::Race);
    let round = |menu: &mut Menu, item: Item, read: fn(&Settings) -> String| {
        to(menu, item);
        let first = read(&menu.settings);
        let mut seen = vec![first.clone()];
        loop {
            menu.press(Press::Right);
            let now = read(&menu.settings);
            if now == first {
                break seen;
            }
            assert!(!seen.contains(&now));
            seen.push(now);
        }
    };
    let seen = round(&mut menu, Item::Circuit, |s| s.circuit.clone());
    assert_eq!(seen, BUNDLED.map(|(id, _)| id.to_string()));
    assert_eq!(round(&mut menu, Item::Team, |s| s.team.to_string()).len(), 11);
    assert_eq!(round(&mut menu, Item::Driver, |s| s.driver.to_string()).len(), 2);
    assert_eq!(round(&mut menu, Item::Tyre, |s| s.tyre.to_string()).len(), 5);
    assert_eq!(round(&mut menu, Item::Time, |s| s.time.clone()), ["day", "sunset", "night"]);
    assert_eq!(round(&mut menu, Item::Weather, |s| format!("{:?}", s.weather)), ["Dry", "Rain", "Changing", "Forecast"]);
    menu.press(Press::Back);
    choose(&mut menu, Item::Settings);
    assert_eq!(round(&mut menu, Item::Quality, |s| s.quality.clone()).len(), 4);
    choose(&mut menu, Item::Sound);
    let muted = menu.settings.muted;
    choose(&mut menu, Item::Mute);
    assert_ne!(menu.settings.muted, muted);
}

#[test]
fn laps_shrink_to_the_real_distance_of_a_shorter_race() {
    let most = |id: &str| circuits().iter().find(|c| c.id == id).unwrap().laps;
    let mut menu = Menu::new(Settings { circuit: "monaco".into(), laps: most("monaco"), ..Default::default() });
    choose(&mut menu, Item::Race);
    menu.press(Press::Right);
    let after = menu.settings.circuit.clone();
    assert!(most(&after) < most("monaco"));
    assert_eq!(menu.settings.laps, most(&after));
}

#[test]
fn the_circuit_list_shows_real_names_lengths_and_outlines() {
    assert_eq!(circuits().len(), BUNDLED.len());
    let suzuka = circuits().iter().find(|c| c.id == "suzuka").unwrap();
    assert_eq!((suzuka.name.as_str(), suzuka.laps), ("Suzuka Circuit", 53));
    assert!((suzuka.length / 5807.0 - 1.0).abs() < 0.01, "{}", suzuka.length);
    for circuit in circuits() {
        assert!(!circuit.place.is_empty(), "{}", circuit.id);
        assert!(circuit.outline.len() > 60, "{}", circuit.id);
    }
}

#[test]
fn an_old_settings_file_with_only_a_level_is_kept() {
    let read = Settings::read(&json!({ "level": 85.0 }));
    assert_eq!(read, Settings { level: 85.0, ..Default::default() });
}

#[test]
fn damaged_values_fall_back_one_by_one() {
    let read = Settings::read(&json!({
        "level": "fast", "circuit": "atlantis", "team": 99, "driver": -1, "tyre": 2, "cars": 500, "laps": 0,
        "time": "noon", "quality": 7, "volume": 1e9, "muted": true, "wheel": 0, "extra": [],
    }));
    assert_eq!(read, Settings { tyre: 2, cars: 22, laps: 1, volume: 100, muted: true, wheel: 50, ..Default::default() });
    for broken in [json!(null), json!([1, 2]), json!("x"), json!({ "level": 1e300 })] {
        let read = Settings::read(&broken);
        assert!((0.0..=100.0).contains(&read.level));
    }
}

#[test]
fn choices_survive_a_restart_and_a_broken_file_does_not_stop_the_game() {
    let folder = std::env::temp_dir().join(format!("apex_menu_{}", std::process::id()));
    let store = Store::at(folder.clone());
    let mut menu = menu();
    choose(&mut menu, Item::Race);
    for item in [Item::Circuit, Item::Team, Item::Driver, Item::Tyre, Item::Level, Item::Cars, Item::Laps, Item::Time] {
        to(&mut menu, item);
        menu.press(Press::Right);
        menu.press(Press::Right);
    }
    menu.settings.save(&store).unwrap();
    assert_ne!(menu.settings, Settings::default());
    assert_eq!(Settings::load(&store), menu.settings);
    std::fs::write(folder.join("settings.json"), "{ not json").unwrap();
    assert_eq!(Settings::load(&store), Settings::default());
    menu.settings.save(&store).unwrap();
    assert_eq!(Settings::load(&store), menu.settings);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_held_direction_repeats_after_a_pause() {
    let mut repeat = Repeat::default();
    let mut fired = |held, seconds: f32| (0..(seconds * 100.0) as usize).filter(|_| repeat.advance(held, 0.01).is_some()).count();
    assert_eq!(fired(Some(Press::Right), 0.35), 0);
    assert!((8..=16).contains(&fired(Some(Press::Right), 1.0)));
    assert_eq!(fired(Some(Press::Left), 0.35), 0);
    assert_eq!(fired(None, 2.0), 0);
    assert_eq!(fired(Some(Press::Accept), 2.0), 0);
}

#[test]
fn a_pedal_that_is_still_down_when_the_menu_opens_does_not_move_it() {
    let mut repeat = Repeat::default();
    repeat.rest(Some(Press::Up));
    assert!((0..300).all(|_| repeat.advance(Some(Press::Up), 0.01).is_none()));
    assert!(repeat.advance(None, 0.01).is_none());
    assert!((0..100).any(|_| repeat.advance(Some(Press::Up), 0.01).is_some()));
}

#[test]
fn keys_and_a_gamepad_can_do_everything() {
    for (code, press) in [
        (KeyCode::ArrowUp, Press::Up), (KeyCode::KeyS, Press::Down), (KeyCode::ArrowLeft, Press::Left), (KeyCode::KeyD, Press::Right),
        (KeyCode::Enter, Press::Accept), (KeyCode::Escape, Press::Back),
    ] {
        assert_eq!(menu_key(code), Some(press));
    }
    let mut keyboard = Keyboard::default();
    keyboard.press(KeyCode::ArrowRight);
    assert_eq!(keyboard.direction(), Some(Press::Right));
    keyboard.release(KeyCode::ArrowRight);
    assert_eq!(keyboard.direction(), None);
    let mut devices = Devices::new(None);
    devices.apply(Signal::Connected { device: 0, key: "pad".into(), name: "pad".into(), standard: true });
    let mut code = 0;
    let mut tap = |devices: &mut Devices, part: Part| {
        code += 1;
        let made = devices.apply(Signal::Button { device: 0, code, down: true, part });
        let held = devices.direction();
        assert_eq!(devices.apply(Signal::Button { device: 0, code, down: false, part }), None);
        assert_eq!(devices.direction(), None);
        (made, held)
    };
    for (part, press) in [(Part::Up, Press::Up), (Part::Down, Press::Down), (Part::Left, Press::Left), (Part::Right, Press::Right)] {
        assert_eq!(tap(&mut devices, part), (Some(Command::Press(press)), Some(press)));
    }
    assert_eq!(tap(&mut devices, Part::Accept).0, Some(Command::Press(Press::Accept)));
    assert_eq!(tap(&mut devices, Part::Back).0, Some(Command::Press(Press::Back)));
    assert_eq!(tap(&mut devices, Part::Pause).0, Some(Command::Pause));
}

#[test]
fn a_stick_presses_once_until_it_returns() {
    let mut devices = Devices::new(None);
    devices.apply(Signal::Connected { device: 0, key: "pad".into(), name: "pad".into(), standard: true });
    let mut lean = |code, value, part| {
        let made = devices.apply(Signal::Axis { device: 0, code, value, part });
        (made, devices.direction())
    };
    let (up, right) = (Some(Press::Up), Some(Press::Right));
    assert_eq!(lean(1, 0.3, Part::Along), (None, None));
    assert_eq!(lean(1, 0.8, Part::Along), (Some(Command::Press(Press::Up)), up));
    assert_eq!(lean(1, 1.0, Part::Along), (None, up));
    assert_eq!(lean(1, 0.5, Part::Along), (None, up));
    assert_eq!(lean(1, 0.1, Part::Along), (None, None));
    assert_eq!(lean(1, -1.0, Part::Along).0, Some(Command::Press(Press::Down)));
    assert_eq!(lean(1, 0.0, Part::Along), (None, None));
    assert_eq!(lean(0, 0.9, Part::Steer), (Some(Command::Press(Press::Right)), right));
    assert_eq!(lean(0, 0.0, Part::Steer), (None, None));
    assert_eq!(lean(6, -1.0, Part::Across).0, Some(Command::Press(Press::Left)));
}

#[test]
fn the_mouse_finds_every_row_and_its_arrows() {
    for (w, h) in SIZES {
        let size = Vec2::new(w, h);
        for page in PAGES {
            let mut menu = menu();
            menu.open(page);
            for slot in slots(size, &menu) {
                let middle = slot.area.middle();
                assert_eq!(hit(size, &menu, middle).map(|(item, _)| item), Some(slot.item));
                match slot.arrows {
                    Some([left, right]) => {
                        assert_eq!(hit(size, &menu, left.middle()), Some((slot.item, Some(Press::Left))));
                        assert_eq!(hit(size, &menu, right.middle()), Some((slot.item, Some(Press::Right))));
                    }
                    None => assert_eq!(hit(size, &menu, middle), Some((slot.item, Some(Press::Accept)))),
                }
                menu.point(slot.item);
                assert_eq!(menu.item(), Some(slot.item));
            }
            assert_eq!(hit(size, &menu, Vec2::new(w * 0.9, h * 0.8)), None);
        }
    }
}

fn inspect(canvas: &Canvas, size: Vec2, what: &str) {
    for (k, (area, text)) in canvas.written.iter().enumerate() {
        assert!(area.x >= 0.0 && area.y >= 0.0 && area.x + area.w <= size.x && area.y + area.h <= size.y, "{what}: {text} {area:?} {size}");
        for (other, second) in &canvas.written[..k] {
            assert!(!area.meets(other), "{what} {size}: {text} {area:?} over {second} {other:?}");
        }
    }
    assert!(canvas.missing.is_empty(), "{what}: {:?}", canvas.missing);
}

#[test]
fn nothing_overlaps_or_leaves_the_screen() {
    let season = Season::load().unwrap();
    let mut canvas = Canvas::new().unwrap();
    let (profile, summary) = (raced(), summary());
    for (k, circuit) in circuits().iter().enumerate() {
        let size = Vec2::from(SIZES[k % SIZES.len()]);
        let settings = Settings { circuit: circuit.id.clone(), team: k % 11, driver: k % 2, level: 100.0, cars: 22, laps: circuit.laps, volume: 100, ..Default::default() };
        for page in PAGES {
            for hold in [Hold::Keys, Hold::Pad, Hold::Touch] {
                let mut menu = Menu::new(settings.clone());
                menu.open(page);
                for item in menu.items() {
                    menu.point(*item);
                    canvas.begin();
                    View { size, hold, standing: Some(&standing()), season: &season, profile: &profile, summary: Some(&summary), flow: &Flow::settled() }.draw(&mut canvas, &menu);
                    assert!(canvas.written.len() > 4);
                    inspect(&canvas, size, &format!("{page:?} {item:?} {}", circuit.id));
                    let before = canvas.vertices.len();
                    View { size, hold, standing: Some(&standing()), season: &season, profile: &profile, summary: Some(&summary), flow: &Flow::settled() }.awaiting(&mut canvas, &menu, 1.5, "서킷");
                    inspect(&canvas, size, &format!("{page:?} {item:?} while the garage loads"));
                    if page == Page::Main {
                        assert!(canvas.vertices.len() > before && canvas.written.iter().any(|(_, text)| text.contains("불러오는 중")), "an empty garage says nothing");
                    }
                }
            }
        }
        canvas.begin();
        View { size, hold: apex::pads::Hold::Keys, standing: None, season: &season, profile: &profile, summary: None, flow: &Flow::settled() }.loading(&mut canvas, &Menu::new(settings.clone()), 1.5, "서킷");
        inspect(&canvas, size, "loading");
    }
}

#[test]
fn a_second_step_of_a_part_and_a_wide_pit_duel_fit_every_screen() {
    let season = Season::load().unwrap();
    let mut canvas = Canvas::new().unwrap();
    let mut profile = Profile::default();
    let mut running = Championship::new(3, 1, 22, 24, Default::default());
    (running.growth.levels, running.growth.fresh) = ([1; 4], [100; 4]);
    running.growth.coming[0] = Some(apex::growth::Project { left: 1, bold: false, kind: 0 });
    profile.championship = Some(running);
    let mut close = summary();
    (close.grown, close.eased, close.trusted, close.beaten) = (0, false, None, None);
    close.stopped = Some(apex::radio::Verdict { code: "LAW".into(), ahead: true, apart: 11.5 });
    for (w, h) in SIZES {
        let size = Vec2::new(w, h);
        for (page, wanted) in [(Page::Develop, "새 부품 도착"), (Page::Result, "LAW보다 11.5초 앞")] {
            let mut menu = menu();
            menu.open(page);
            canvas.begin();
            View { size, hold: apex::pads::Hold::Keys, standing: Some(&standing()), season: &season, profile: &profile, summary: Some(&close), flow: &Flow::settled() }.draw(&mut canvas, &menu);
            assert!(canvas.written.iter().any(|(_, text)| text.contains(wanted)), "{wanted}: {:?}", canvas.written);
            inspect(&canvas, size, &format!("{page:?}"));
        }
    }
}

#[test]
fn the_table_of_tyres_fits_every_screen_and_tells_what_happened() {
    let season = Season::load().unwrap();
    let mut canvas = Canvas::new().unwrap();
    let profile = raced();
    let mut hot = summary();
    hot.report.turns[0].iter_mut().for_each(|turn| turn.heat += 60.0);
    let mut short = summary();
    short.report.turns = [Vec::new(), Vec::new()];
    for (w, h) in SIZES {
        let size = Vec2::new(w, h);
        for (summary, wanted) in [(&summary(), "마지막 타이어를 거의 다 썼습니다."), (&hot, "타이어가 자주 과열됐습니다. 뜨거우면 덜 붙고 빨리 닳습니다."), (&short, "두 바퀴 이상 달려야 보입니다.")] {
            let mut menu = menu();
            menu.open(Page::Result);
            menu.point(Item::Compare);
            menu.press(Press::Left);
            assert_eq!(menu.table(), Table::Tyres);
            canvas.begin();
            View { size, hold: apex::pads::Hold::Keys, standing: None, season: &season, profile: &profile, summary: Some(summary), flow: &Flow::settled() }.draw(&mut canvas, &menu);
            inspect(&canvas, size, "tyres");
            assert!(canvas.written.iter().any(|(_, text)| text == wanted), "{wanted}: {:?}", canvas.written);
        }
    }
}

#[test]
fn the_comparison_of_two_laps_fits_every_screen_and_says_when_there_is_none() {
    let season = Season::load().unwrap();
    let mut canvas = Canvas::new().unwrap();
    let profile = raced();
    let whole = summary();
    let mut empty = summary();
    empty.report.laps = None;
    for (w, h) in SIZES {
        let size = Vec2::new(w, h);
        for (summary, wanted) in [(&whole, ["벌어진 시간", "HUL보다 30.00초 느림"]), (&empty, ["가장 빠른 바퀴 비교", "두 차 모두 끝까지 달린 바퀴가 있어야 합니다."])] {
            for (circuit, team) in [("monaco", 0), ("spa", 1), ("baku", 9)] {
                let mut menu = Menu::new(Settings { circuit: circuit.into(), team, ..Settings::default() });
                menu.open(Page::Result);
                menu.point(Item::Compare);
                menu.press(Press::Right);
                canvas.begin();
                let summary = Summary { circuit: circuit.into(), ..summary.clone() };
                View { size, hold: apex::pads::Hold::Keys, standing: Some(&standing()), season: &season, profile: &profile, summary: Some(&summary), flow: &Flow::settled() }.draw(&mut canvas, &menu);
                inspect(&canvas, size, "comparison");
                for words in wanted {
                    assert!(canvas.written.iter().any(|(_, text)| text == words), "{words}: {:?}", canvas.written);
                }
            }
        }
    }
}

#[test]
fn the_engineer_points_the_way_without_giving_the_answer() {
    let season = Season::load().unwrap();
    let mut canvas = Canvas::new().unwrap();
    let profile = Profile::default();
    let size = Vec2::new(1920.0, 1080.0);
    let mut told = std::collections::BTreeSet::new();
    let usual = Setup::default();
    let tried = (0..3).map(|aero| Setup { aero, ..usual }).chain((0..3).map(|gearbox| Setup { gearbox, ..usual })).chain([-1.0, 1.0].into_iter().flat_map(|trim| [Setup { wing: trim, ..usual }, Setup { ratio: trim, ..usual }, Setup { balance: trim, ..usual }]));
    for (setup, circuit) in tried.flat_map(|setup| ["monza", "monaco", "spa"].map(|circuit| (setup, circuit))) {
        let mut menu = Menu::new(Settings { circuit: circuit.into(), slot: 0, ..Settings::default() });
        menu.settings.kit.setups[0] = setup;
        menu.settings.know(circuit, setup);
        menu.open(Page::Garage);
        canvas.begin();
        View { size, hold: apex::pads::Hold::Keys, standing: None, season: &season, profile: &profile, summary: None, flow: &Flow::settled() }.draw(&mut canvas, &menu);
        inspect(&canvas, size, "garage");
        let Some(words) = canvas.written.iter().map(|(_, text)| text).find(|text| text.starts_with("엔지니어: ") && text.ends_with("보세요")) else { continue };
        assert!(!words.chars().any(|c| c.is_ascii_digit()), "{words}");
        assert!(!["저항", "다운포스", "균형으로", "최고 속도", "민첩", "안정", "출력", "회생", "가운데"].iter().any(|answer| words.contains(answer)), "{words}");
        told.insert(words.clone());
    }
    println!("{told:?}");
    assert!(told.len() >= 4, "{told:?}");
}

#[test]
fn a_part_changed_during_a_race_is_announced_for_the_next_one() {
    let said = |pages: &[Page]| {
        let mut menu = Menu::driving(Settings { circuit: "monza".into(), ..Default::default() }, Mode::Race);
        pages.iter().for_each(|page| menu.open(*page));
        menu.point(Item::Aero);
        menu.press(Press::Right);
        (menu.is_midrace(), menu.said().unwrap_or_default().starts_with("다음 레이스부터"))
    };
    assert_eq!(said(&[Page::Pause, Page::Garage]), (true, true));
    assert_eq!(said(&[Page::Result, Page::Garage]), (false, false));
}

#[test]
fn text_is_sharp_and_numbers_do_not_jump() {
    let mut canvas = Canvas::new().unwrap();
    let wide = |canvas: &mut Canvas, text: &str| canvas.width(text, apex::canvas::Face::Number, 40.0);
    assert_eq!(wide(&mut canvas, "1:11.111"), wide(&mut canvas, "8:08.888"));
    canvas.begin();
    canvas.text("출발 GO", Vec2::new(10.4, 60.7), apex::canvas::Face::Title, 40.0, 0.0, [1.0; 4]);
    for vertex in &canvas.vertices {
        assert_eq!(vertex.pos.map(f32::fract), [0.0; 2]);
    }
}

#[test]
fn a_full_glyph_sheet_is_started_again() {
    let mut canvas = Canvas::new().unwrap();
    for size in 0..400 {
        canvas.begin();
        canvas.text("서킷 레이스 출발", Vec2::new(0.0, 300.0), apex::canvas::Face::Title, 20.0 + size as f32, 0.0, [1.0; 4]);
        assert!(!canvas.vertices.is_empty());
    }
}

#[test]
fn team_colours_are_readable_on_the_dark_panels() {
    for team in Season::load().unwrap().teams {
        let [r, g, b] = team.tint();
        let light = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        assert!((light + 0.05) / 0.055 >= 3.0, "{} {light}", team.short);
    }
}

#[test]
fn the_swinging_camera_keeps_the_car_beside_the_menu_and_stays_on_the_track() {
    for name in ["monaco", "suzuka", "baku", "jeddah", "aurora_speedway"] {
        let game = Game::on(Track::named(name).unwrap(), None);
        let body = game.car.body_transform();
        for (w, h) in [(1280.0, 720.0), (3440.0, 1440.0)] {
            let edge = 800.0 * h / 1080.0 / w * 2.0 - 1.0;
            for second in 0..100 {
                let camera = stage(&game, Vec2::new(w, h), second as f32);
                let place = game.track.locate(camera.eye.x, camera.eye.z, Some(game.car.track_index()));
                let wall = game.track.at(place.s).barrier[(place.d > 0.0) as usize];
                assert!(place.d.abs() < wall, "{name} {second}: {place:?} {wall}");
                let see = Mat4::perspective_rh(camera.fov, w / h, 0.1, 500.0) * Mat4::look_at_rh(camera.eye, camera.target, camera.up);
                for corner in 0..8 {
                    let side = |bit: usize| if corner >> bit & 1 == 0 { -1.0 } else { 1.0 };
                    let seen = see.project_point3(body.transform_point3(Vec3::new(side(0) * 0.9, 0.35 + side(1) * 0.35, side(2) * 2.6)));
                    assert!(seen.x > edge && seen.x < 1.0 && seen.y.abs() < 1.0, "{name} {w} {second}: {seen}");
                }
            }
        }
    }
}

#[test]
fn the_garage_keeps_three_setups() {
    let mut menu = menu();
    choose(&mut menu, Item::Race);
    choose(&mut menu, Item::Garage);
    assert_eq!(menu.page(), Some(Page::Garage));
    let before = menu.settings.kit.clone();
    to(&mut menu, Item::Slot);
    menu.press(Press::Right);
    let slot = menu.settings.slot;
    for (item, part) in [(Item::Aero, 0), (Item::Gearbox, 1), (Item::Suspension, 2), (Item::Energy, 3)] {
        to(&mut menu, item);
        menu.press(Press::Right);
        assert_eq!(menu.settings.setup().get(part), (before.setups[slot].get(part) + 1) % 3);
    }
    for item in [Item::Wing, Item::Ratio, Item::Balance, Item::Height, Item::Pressure] {
        to(&mut menu, item);
        (0..20).for_each(|_| assert_eq!(menu.press(Press::Right), None));
    }
    let made = *menu.settings.setup();
    assert_eq!((made.wing, made.ratio, made.balance), (1.0, 1.0, 1.0));
    for other in (0..3).filter(|other| *other != slot) {
        assert_eq!(menu.settings.kit.setups[other], before.setups[other]);
    }
    menu.press(Press::Back);
    assert_eq!((menu.page(), menu.item()), (Some(Page::Race), Some(Item::Garage)));
}

#[test]
fn the_engineer_picks_a_setup_for_the_circuit() {
    let picked = |circuit: &str| {
        let mut menu = Menu::new(Settings::default());
        choose(&mut menu, Item::Ranked);
        menu.reveal(circuit, 60.0);
        assert_eq!(menu.page(), Some(Page::Prepare));
        let kit = menu.settings.kit.clone();
        let advice = menu.advice().unwrap().clone();
        menu.settings.slot = (advice.pick + 1) % 3;
        assert_eq!(choose(&mut menu, Item::Advise), None);
        assert_eq!((menu.settings.slot, *menu.settings.setup()), (advice.pick, advice.setup));
        assert_eq!(menu.settings.kit, kit, "picking a setup leaves the three setups as they were");
        advice.pick
    };
    assert_eq!((picked("monza"), picked("monaco"), picked("lusail")), (0, 1, 2));
}

#[test]
fn a_preset_sets_every_aid_and_single_aids_make_it_custom() {
    let mut menu = menu();
    choose(&mut menu, Item::Settings);
    choose(&mut menu, Item::Aids);
    let aids = |menu: &Menu| { let a = menu.settings.aids; [a.brake, a.steer, a.grip, a.line] };
    to(&mut menu, Item::Preset);
    assert_eq!(aids(&menu), [true, false, true, true]);
    menu.press(Press::Left);
    assert_eq!(aids(&menu), [true; 4]);
    menu.press(Press::Left);
    assert_eq!(aids(&menu), [false; 4]);
    choose(&mut menu, Item::Line);
    assert_eq!(aids(&menu), [false, false, false, true]);
    to(&mut menu, Item::Preset);
    menu.press(Press::Right);
    assert_eq!(aids(&menu), [true; 4]);
}

#[test]
fn a_finished_race_shows_its_result_and_can_be_run_again() {
    for (item, act, after) in [(Item::Again, Some(Act::Restart), None), (Item::Leave, Some(Act::Leave), Some(Page::Main)), (Item::Change, None, Some(Page::Race)), (Item::Garage, None, Some(Page::Garage))] {
        let mut menu = Menu::driving(Settings::default(), Mode::Race);
        menu.open(Page::Result);
        assert!(menu.is_paused());
        assert_eq!(choose(&mut menu, item), act);
        assert_eq!(menu.page(), after);
    }
    let mut menu = Menu::driving(Settings::default(), Mode::Race);
    menu.open(Page::Result);
    assert_eq!(menu.press(Press::Back), Some(Act::Resume));
}

#[test]
fn the_result_turns_from_the_order_to_the_comparison_of_two_laps_and_back() {
    for mode in [Mode::Race, Mode::Season, Mode::Ranked, Mode::School(1)] {
        let mut menu = Menu::driving(Settings::default(), mode);
        menu.open(Page::Result);
        assert!(!menu.is_comparing());
        to(&mut menu, Item::Compare);
        assert_eq!(menu.press(Press::Right), None);
        assert!(menu.is_comparing() && menu.page() == Some(Page::Result));
        assert_eq!(menu.press(Press::Accept), None);
        assert!(menu.table() == Table::Tyres && !menu.is_comparing());
        menu.press(Press::Accept);
        assert_eq!(menu.table(), Table::Order);
        menu.press(Press::Left);
        menu.open(Page::Result);
        assert!(!menu.is_comparing());
    }
}

#[test]
fn settings_kept_from_before_get_the_easier_brakes_once() {
    let before = json!({ "brake": false, "steer": false, "grip": true, "line": false, "gears": true, "keys": true, "pits": true, "auto": true });
    let read = Settings::read(&json!({ "aids": before }));
    assert!(read.aids.brake && read.aids.line && read.aids.auto && read.eased);
    let mut chosen = before.clone();
    chosen["gears"] = json!(false);
    let kept = Settings::read(&json!({ "aids": chosen }));
    assert!(!kept.aids.brake && !kept.aids.line);
    let again = Settings::read(&json!({ "aids": before, "eased": true }));
    assert!(!again.aids.brake && !again.aids.line);
}

#[test]
fn a_damaged_kit_falls_back_to_one_that_works() {
    let read = Settings::read(&json!({
        "slot": 9, "aids": { "brake": true }, "engine": 400,
        "kit": { "setups": [{ "aero": 7, "wing": 50.0 }, {}, {}] },
    }));
    assert!(read.slot < 3 && read.engine == 100 && read.aids.brake && read.aids.grip);
    assert_eq!(read.kit.setups[0], Setup { aero: 2, wing: 1.0, ..Setup::default() });
    assert_eq!(Settings::read(&json!({ "kit": { "setups": [] } })).kit, Settings::default().kit);
}

fn matched() -> Menu {
    let mut menu = menu();
    assert_eq!(choose(&mut menu, Item::Ranked), Some(Act::Match));
    menu.reveal("monza", 60.0);
    menu
}

#[test]
fn a_ranked_match_shows_its_circuit_and_leaves_the_chosen_one_alone() {
    let mut menu = matched();
    assert_eq!((menu.page(), menu.mode()), (Some(Page::Prepare), Mode::Ranked));
    assert_eq!((menu.circuit().id.as_str(), menu.settings.circuit.as_str()), ("monza", "aurora_speedway"));
    assert_eq!(menu.advice().unwrap().pick, 0);
    choose(&mut menu, Item::Advise);
    assert_eq!(menu.settings.slot, 0);
    for item in [Item::Aero, Item::Circuit, Item::Level, Item::Cars] {
        assert!(!menu.items().contains(&item));
    }
    assert_eq!(choose(&mut menu, Item::Ready), Some(Act::Start(Mode::Ranked)));
    assert!(!menu.is_open());
}

#[test]
fn the_ranked_page_tests_at_the_same_pace_as_the_garage_and_the_result() {
    use apex::setup::tested;
    for level in [20.0, 37.0, 38.0, 47.0] {
        for auto in [false, true] {
            let mut menu = menu();
            menu.settings.aids.auto = auto;
            choose(&mut menu, Item::Ranked);
            menu.reveal("monza", level);
            assert_eq!(menu.day().level, tested(level, auto), "{level} {auto}");
        }
    }
}

#[test]
fn the_preparation_ends_by_itself() {
    let mut menu = matched();
    let mut seconds = 0;
    while menu.advance(1.0).is_none() {
        seconds += 1;
        assert!(menu.left().unwrap() > 0.0 && seconds < 90);
    }
    assert!((50..=60).contains(&seconds), "{seconds}");
    assert!(!menu.is_open());
    assert_eq!(menu.advance(100.0), None);
}

#[test]
fn a_ranked_match_can_be_left_but_not_restarted() {
    let mut menu = matched();
    choose(&mut menu, Item::Back);
    assert_eq!((menu.page(), menu.circuit().id.as_str()), (Some(Page::Main), "aurora_speedway"));
    assert_eq!(menu.advance(100.0), None);
    let mut menu = matched();
    choose(&mut menu, Item::Ready);
    menu.pause();
    assert!(!menu.items().contains(&Item::Restart) && !menu.items().contains(&Item::Change));
    assert_eq!(choose(&mut menu, Item::Leave), None, "leaving costs the last place, so it is asked first");
    assert!(menu.said().unwrap().contains("한 번 더") && menu.page() == Some(Page::Pause));
    assert_eq!(menu.press(Press::Accept), Some(Act::Leave));
    let mut menu = matched();
    choose(&mut menu, Item::Ready);
    menu.open(Page::Result);
    assert_eq!(choose(&mut menu, Item::Ranked), Some(Act::Match));
}

#[test]
fn the_shop_shows_goods_on_the_car_and_asks_before_it_takes_credits() {
    let mut wallet = Wallet::default();
    wallet.earn(5000);
    let mut menu = menu();
    choose(&mut menu, Item::Shop);
    assert_eq!(menu.page(), Some(Page::Shop));
    let first = menu.goods().unwrap();
    assert_eq!(menu.trying(&wallet.dress()).get(Kind::Finish), Some(first));
    to(&mut menu, Item::Goods);
    menu.press(Press::Right);
    let second = menu.goods().unwrap();
    assert_ne!(first, second);
    to(&mut menu, Item::Kind);
    menu.press(Press::Right);
    assert_eq!(menu.goods().unwrap().kind, Kind::Helmet);
    menu.press(Press::Left);
    assert_eq!(menu.goods(), Some(second));
    assert_eq!(choose(&mut menu, Item::Deal), Some(Act::Deal(&second.id)));
    menu.open(Page::Confirm);
    assert_eq!(menu.item(), Some(Item::Back));
    assert_eq!(choose(&mut menu, Item::Pay), Some(Act::Buy(&second.id)));
    assert_eq!(menu.page(), Some(Page::Shop));
    wallet.buy(&second.id).unwrap();
    menu.press(Press::Back);
    assert_eq!(menu.trying(&wallet.dress()), wallet.dress());
}

#[test]
fn a_pack_of_credits_is_ordered_from_its_page() {
    let mut menu = menu();
    choose(&mut menu, Item::Shop);
    choose(&mut menu, Item::Credits);
    assert_eq!(menu.page(), Some(Page::Credits));
    to(&mut menu, Item::Pack);
    menu.press(Press::Right);
    let pack = menu.pack();
    assert_eq!(pack.id, catalogue().packs[1].id);
    assert_eq!(choose(&mut menu, Item::Order), Some(Act::Order(&pack.id)));
    assert_eq!(menu.page(), Some(Page::Credits));
}

#[test]
fn a_key_is_changed_by_choosing_it_and_pressing_the_new_one() {
    let mut menu = menu();
    choose(&mut menu, Item::Settings);
    choose(&mut menu, Item::Keys);
    assert_eq!(menu.page(), Some(Page::Keys));
    assert!(!menu.type_key(KeyCode::KeyI));
    choose(&mut menu, Item::Key(Action::Throttle));
    assert_eq!(menu.asking(), Some(Action::Throttle));
    assert!(menu.type_key(KeyCode::KeyI));
    assert_eq!((menu.asking(), menu.settings.keys.name(Action::Throttle)), (None, "I"));
    choose(&mut menu, Item::Key(Action::Boost));
    assert!(menu.type_key(KeyCode::Escape));
    assert_eq!((menu.asking(), menu.settings.keys.name(Action::Boost)), (None, "SPACE"));
    choose(&mut menu, Item::Key(Action::Boost));
    assert!(menu.type_key(KeyCode::KeyN));
    assert_eq!(menu.asking(), Some(Action::Boost));
    assert!(menu.said().unwrap().contains("N"));
    assert!(menu.type_key(KeyCode::KeyI));
    assert!(menu.said().unwrap().contains("가속"));
    menu.press(Press::Down);
    assert_eq!(menu.said(), None);
    choose(&mut menu, Item::Usual);
    assert_eq!(menu.settings.keys, Keys::default());
}

#[test]
fn lessons_start_on_their_own_circuit_and_lead_back_to_the_list() {
    let mut menu = menu();
    let chosen = menu.settings.clone();
    choose(&mut menu, Item::School);
    assert_eq!(menu.page(), Some(Page::School));
    assert_eq!(choose(&mut menu, Item::Lesson(1)), Some(Act::Start(Mode::School(1))));
    assert_eq!((menu.mode(), menu.circuit().id.as_str(), menu.is_open()), (Mode::School(1), CIRCUIT, false));
    assert_eq!(menu.settings, chosen);
    menu.pause();
    assert_eq!(menu.items(), [Item::Resume, Item::Restart, Item::Settings, Item::Leave]);
    menu.open(Page::Result);
    choose(&mut menu, Item::School);
    assert_eq!(choose(&mut menu, Item::Lesson(0)), Some(Act::Start(Mode::School(0))));
    menu.pause();
    assert_eq!(choose(&mut menu, Item::Leave), Some(Act::Leave));
    assert_eq!(menu.circuit().id, chosen.circuit);
    choose(&mut menu, Item::School);
    assert_eq!(choose(&mut menu, Item::Lesson(TRYOUT)), Some(Act::Start(Mode::School(TRYOUT))));
    assert_eq!((menu.circuit().id.as_str(), menu.is_open()), (apex::tryout::CIRCUIT, false));
}

#[test]
fn choosing_a_circuit_brings_the_hour_of_its_real_race() {
    let mut menu = menu();
    choose(&mut menu, Item::Race);
    to(&mut menu, Item::Circuit);
    let mut seen = std::collections::BTreeMap::new();
    for _ in 0..apex::course::BUNDLED.len() {
        menu.press(Press::Right);
        seen.insert(menu.settings.circuit.clone(), menu.settings.time.clone());
    }
    for night in ["bahrain", "jeddah", "singapore", "las_vegas", "lusail"] {
        assert_eq!(seen[night], "night", "{night}");
    }
    assert_eq!(seen["yas_marina"], "sunset");
    assert_eq!((seen["monaco"].as_str(), seen["suzuka"].as_str()), ("day", "day"));
}

#[test]
fn a_ranked_match_runs_at_the_hour_of_its_circuit() {
    let mut menu = menu();
    choose(&mut menu, Item::Ranked);
    menu.reveal("singapore", 60.0);
    assert_eq!((menu.hour(), menu.settings.time.as_str()), ("night", "day"));
    menu.press(Press::Back);
    let mut menu = matched();
    assert_eq!(menu.hour(), "day");
    choose(&mut menu, Item::Ready);
}

#[test]
fn team_colours_stay_readable_on_their_own_wall() {
    let light = |[r, g, b, _]: [f32; 4]| 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let ratio = |a: f32, b: f32| (a.max(b) + 0.05) / (a.min(b) + 0.05);
    for team in Season::load().unwrap().teams {
        let [r, g, b] = team.tint();
        let tint = [r, g, b, 1.0];
        let [r, g, b, _] = apex::pages::wall(1.0);
        let wall = light([r, g, b, 1.0]);
        assert!(wall < 0.004 && r.max(g).max(b) - r.min(g).min(b) < 0.001, "the wall is black");
        assert!(ratio(light(apex::pages::clear(tint)), wall) >= 4.5, "{}", team.short);
        assert!(ratio(light(apex::pages::ink(tint)), light(tint)) >= 3.0, "{}", team.short);
        assert!(ratio(0.44, wall) >= 4.5, "{}", team.short);
    }
}

#[test]
fn circuits_show_their_official_length() {
    let shown = |id: &str| apex::menu::circuits().iter().find(|c| c.id == id).unwrap().length;
    assert_eq!((shown("monaco"), shown("spa"), shown("monza")), (3337.0, 7004.0, 5793.0));
}

fn covered(canvas: &Canvas, at: Vec2) -> Option<[f32; 4]> {
    let mut shown = None;
    for face in canvas.vertices.chunks(3).filter(|face| face.iter().all(|v| v.uv[0] < 0.0)) {
        let [a, b, c] = [0, 1, 2].map(|k| Vec2::from(face[k].pos));
        let whole = (b - a).perp_dot(c - a);
        let part = [(b - a).perp_dot(at - a), (c - b).perp_dot(at - b), (a - c).perp_dot(at - c)];
        if whole.abs() > 1e-3 && part.iter().all(|p| p / whole >= -1e-4) && face.iter().all(|v| v.colour[3] > 0.99) {
            shown = Some(face[0].colour);
        }
    }
    shown
}

#[test]
fn a_wipe_hides_the_whole_screen_only_in_the_middle() {
    let season = Season::load().unwrap();
    let profile = Profile::default();
    let mut canvas = Canvas::new().unwrap();
    let menu = Menu::new(Settings::default());
    for size in [Vec2::new(1280.0, 720.0), Vec2::new(3440.0, 1440.0), Vec2::new(1024.0, 768.0)] {
        for side in [1.0, -1.0] {
            let mut share = |phase: f32| {
                canvas.begin();
                View { size, hold: apex::pads::Hold::Keys, standing: None, season: &season, profile: &profile, summary: None, flow: &Flow::settled() }.wipe(&mut canvas, &menu, phase, side);
                let points: Vec<Vec2> = (0..400).map(|k| Vec2::new((k % 20) as f32 + 0.5, (k / 20) as f32 + 0.5) / 20.0 * size).collect();
                points.iter().filter(|p| covered(&canvas, **p).is_some()).count() as f32 / 400.0
            };
            assert_eq!(share(1.0), 1.0, "{size} {side}");
            assert!(share(0.0) < 0.02 && share(2.0) < 0.02, "{size} {side}");
            let parts: Vec<f32> = (0..=20).map(|k| share(k as f32 / 10.0)).collect();
            assert!(parts[..=10].windows(2).all(|w| w[1] >= w[0]) && parts[10..].windows(2).all(|w| w[1] <= w[0]), "{parts:?}");
        }
    }
}

#[test]
fn a_team_is_shown_by_its_logo() {
    let season = Season::load().unwrap();
    let profile = Profile::default();
    let mut canvas = Canvas::new().unwrap();
    let mut menu = Menu::new(Settings { team: 3, ..Default::default() });
    menu.open(Page::Free);
    canvas.begin();
    View { size: Vec2::new(1920.0, 1080.0), hold: apex::pads::Hold::Keys, standing: None, season: &season, profile: &profile, summary: None, flow: &Flow::settled() }.draw(&mut canvas, &menu);
    let logo: Vec<_> = canvas.vertices.iter().filter(|v| v.uv[0] >= 2.0).collect();
    assert!(!logo.is_empty());
    assert!(logo.iter().all(|v| (3.0 / 11.0 - 1e-4..=4.0 / 11.0 + 1e-4).contains(&v.uv[1]) && v.uv[0] <= 3.0));
}

#[test]
fn the_window_and_the_field_can_be_changed_and_stay_in_range() {
    let mut menu = Menu::new(Settings::default());
    menu.open(Page::Settings);
    to(&mut menu, Item::Full);
    menu.press(Press::Right);
    assert!(menu.settings.full);
    to(&mut menu, Item::Field);
    assert_eq!(menu.settings.field, 74);
    (0..20).for_each(|_| { menu.press(Press::Right); });
    assert_eq!(menu.settings.field, 94);
    assert_eq!(Settings::read(&json!({"field": 900, "full": true})).field, 94);
    let mut keyboard = Keyboard::default();
    assert_eq!(keyboard.press(KeyCode::F11), Some(Command::Full));
}

#[test]
fn the_race_opening_can_be_switched_off_and_stays_off() {
    let mut menu = Menu::new(Settings::default());
    assert!(menu.settings.opening);
    menu.open(Page::Settings);
    to(&mut menu, Item::Opening);
    menu.press(Press::Right);
    assert!(!menu.settings.opening);
    let kept = serde_json::to_value(&menu.settings).unwrap();
    assert!(!Settings::read(&kept).opening);
}

#[test]
fn the_level_is_set_from_a_lesson() {
    let mut menu = Menu::new(Settings::default());
    menu.suggest(33.4);
    assert_eq!(menu.settings.level, 35.0);
    assert!(menu.said().is_some_and(|words| words.contains("35")));
}

#[test]
fn the_season_shows_and_changes_the_car_it_is_driven_with() {
    let season = apex::championship::Championship::new(2, 1, 22, 5, Default::default());
    let mut menu = menu();
    (menu.settings.team, menu.settings.driver) = (0, 0);
    menu.follow(Some(&season));
    assert_eq!(menu.seat(), (0, 0));
    menu.show_season();
    assert_eq!(menu.seat(), (2, 1));
    to(&mut menu, Item::Team);
    menu.press(Press::Right);
    assert_eq!(menu.seat(), (3, 1));
    assert_eq!(menu.settings.team, 0);
    menu.press(Press::Back);
    assert_eq!(menu.seat(), (0, 0));
}

#[test]
fn a_new_version_can_be_taken_from_the_main_menu() {
    let mut menu = Menu::new(Settings::default());
    menu.point(Item::Quit);
    assert!(!menu.items().contains(&Item::Renew));
    menu.offer_renewal();
    assert_eq!(menu.item(), Some(Item::Quit));
    assert!(menu.said().is_some());
    menu.point(Item::Renew);
    assert_eq!(menu.press(Press::Accept), Some(Act::Renew));
}

#[test]
fn a_new_version_heard_of_deep_in_the_menu_leaves_the_place_alone() {
    let mut menu = Menu::new(Settings::default());
    menu.open(Page::Settings);
    menu.point(Item::Sound);
    menu.offer_renewal();
    assert_eq!((menu.page(), menu.item()), (Some(Page::Settings), Some(Item::Sound)));
}

#[test]
fn a_new_season_is_founded_with_the_seat_on_the_screen() {
    let mut menu = Menu::new(Settings { team: 0, driver: 0, ..Settings::default() });
    let running = Championship::new(3, 1, 8, 5, Default::default());
    menu.follow(Some(&running));
    menu.show_season();
    menu.point(Item::Fresh);
    menu.press(Press::Accept);
    assert_eq!((menu.page(), menu.seat()), (Some(Page::Founding), (3, 1)));
    menu.point(Item::Team);
    menu.press(Press::Right);
    menu.press(Press::Right);
    assert_eq!(menu.seat(), (5, 1));
    let founded = menu.found();
    assert_eq!((founded.team, founded.driver), (5, 1));
    menu.press(Press::Back);
    assert_eq!((menu.page(), menu.seat()), (Some(Page::Season), (3, 1)), "going back leaves the running season as it was");
}

#[test]
fn the_preparation_advises_for_the_ranked_race() {
    let mut menu = Menu::new(Settings { weather: Sky::Rain, laps: 40, level: 20.0, ..Settings::default() });
    choose(&mut menu, Item::Ranked);
    menu.reveal("monza", 75.0);
    let laps = ranked_laps(&std::sync::Arc::new(Ladder::new(&Track::named("monza").unwrap())));
    assert_eq!(menu.day(), Day::dry(60.0, laps));
}

#[test]
fn the_garage_is_one_step_from_the_start_and_from_every_result() {
    let mut menu = menu();
    choose(&mut menu, Item::Garage);
    assert_eq!(menu.page(), Some(Page::Garage));
    menu.open(Page::Result);
    assert!(menu.items().contains(&Item::Garage));
    menu.reveal("monza", 60.0);
    assert_eq!(menu.mode(), Mode::Ranked);
    menu.open(Page::Result);
    assert!(menu.items().contains(&Item::Garage));
    let season = menu.found();
    menu.follow(Some(&season));
    menu.show_season();
    assert_eq!(menu.mode(), Mode::Season);
    menu.open(Page::Result);
    assert!(menu.items().contains(&Item::Garage));
}

#[test]
fn a_first_race_is_against_rivals_a_newcomer_can_meet() {
    let fresh = Settings::default();
    assert!(fresh.level <= 20.0);
    let ground = apex::testing::Ground::new(Track::named(&fresh.circuit).unwrap());
    let lap = |setup: &Setup| ground.test(setup, &Day::dry(fresh.level, fresh.laps)).unwrap().race();
    let laps = fresh.kit.setups.each_ref().map(lap);
    assert_eq!(laps[fresh.slot], laps.iter().copied().fold(f32::MAX, f32::min), "{laps:?}");
}

#[test]
fn a_driver_with_the_brake_aid_is_not_told_to_brake_later() {
    let mut summary = summary();
    summary.carried = false;
    summary.report.worst.as_mut().unwrap().tip = Tip::BrakeLater;
    summary.aided = true;
    assert!(!lesson(&summary).unwrap().contains("더 늦게"));
    summary.aided = false;
    assert!(lesson(&summary).unwrap().contains("더 늦게"));
}

#[test]
fn the_pillar_in_front_of_the_driver_can_be_seen_through_or_hidden() {
    let mut menu = menu();
    menu.open(Page::Aids);
    to(&mut menu, Item::Pillar);
    let seen: Vec<f32> = (0..3).map(|_| { menu.press(Press::Right); apex::menu::PILLARS[menu.settings.pillar] }).collect();
    assert_eq!(seen, [1.0, 0.0, 0.5]);
    let mut kept = serde_json::to_value(&menu.settings).unwrap();
    kept["pillar"] = 9.into();
    kept["curve"] = 9.into();
    let read = Settings::read(&kept);
    assert!(read.pillar < 3 && read.curve < 3);
}

#[test]
fn the_seasons_car_stays_on_the_screen_while_its_track_is_loaded() {
    let mut menu = Menu::new(Settings { team: 3, driver: 1, ..Settings::default() });
    menu.follow(Some(&Championship::new(0, 0, 22, 5, Default::default())));
    menu.show_season();
    menu.point(Item::Go);
    assert_eq!(menu.press(Press::Accept), Some(Act::Start(Mode::Season)));
    assert!(!menu.is_open());
    assert_eq!(menu.seat(), (0, 0), "the road is loaded behind the season's own colours");
    menu.open(Page::Result);
    assert_eq!(menu.seat(), (0, 0));
    menu.open(Page::Main);
    assert_eq!(menu.seat(), (3, 1), "a single race keeps its own car");
}

#[test]
fn the_open_page_tells_which_drive_comes_next() {
    let mut menu = menu();
    assert_eq!(menu.heading(), Mode::Race);
    choose(&mut menu, Item::Free);
    assert_eq!(menu.heading(), Mode::Free);
    choose(&mut menu, Item::Go);
    menu.pause();
    assert_eq!(menu.heading(), Mode::Free);
    choose(&mut menu, Item::Leave);
    choose(&mut menu, Item::Race);
    assert_eq!((menu.mode(), menu.heading()), (Mode::Free, Mode::Race));
    menu.reveal("monza", 60.0);
    assert_eq!(menu.heading(), Mode::Ranked);
    let season = menu.found();
    menu.follow(Some(&season));
    menu.show_season();
    assert_eq!(menu.heading(), Mode::Season);
}

#[test]
fn settings_that_are_not_a_list_of_choices_are_kept_aside() {
    for text in ["[]", "null", "5"] {
        let folder = std::env::temp_dir().join(format!("apex odd settings {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("settings.json"), text).unwrap();
        let found = Settings::load(&Store::at(folder.clone()));
        assert_eq!(found, Settings { unread: found.unread, ..Settings::default() });
        assert_eq!(std::fs::read_to_string(folder.join("settings.json.broken")).unwrap(), text);
    }
}

#[test]
fn a_long_message_leaves_the_result_readable() {
    let season = Season::load().unwrap();
    let mut canvas = Canvas::new().unwrap();
    let (profile, summary) = (raced(), summary());
    for size in [[1024.0, 768.0], [1280.0, 720.0], [1920.0, 1080.0], [3840.0, 2160.0]] {
        let size = Vec2::from(size);
        let mut menu = menu();
        menu.open(Page::Result);
        menu.tell("새 버전을 다 받았습니다. 게임을 껐다가 다시 켜면 새 버전으로 바뀌고, 그동안의 기록과 설정은 그대로 남습니다.".into());
        canvas.begin();
        View { size, hold: apex::pads::Hold::Keys, standing: None, season: &season, profile: &profile, summary: Some(&summary), flow: &Flow::settled() }.draw(&mut canvas, &menu);
        inspect(&canvas, size, "message");
    }
}

#[test]
fn a_finished_race_can_be_watched_again() {
    let mut menu = menu();
    menu.open(Page::Result);
    menu.point(Item::Replay);
    assert_eq!(menu.item(), Some(Item::Replay));
    assert_eq!(menu.press(Press::Accept), Some(Act::Replay));
    menu.shut();
    assert!(!menu.is_open());
}

#[test]
fn a_season_race_is_neither_left_nor_restarted_by_a_single_press() {
    for (item, act) in [(Item::Leave, Act::Leave), (Item::Restart, Act::Restart)] {
        let mut menu = Menu::driving(Settings::default(), Mode::Season);
        menu.pause();
        assert_eq!(choose(&mut menu, item), None);
        menu.press(Press::Down);
        assert_eq!(choose(&mut menu, item), None, "another key in between starts over");
        assert_eq!(menu.press(Press::Accept), Some(act));
    }
}

#[test]
fn the_stick_can_be_set_on_the_page_for_pads_and_wheels() {
    let mut menu = menu();
    menu.open(Page::Aids);
    choose(&mut menu, Item::Pads);
    assert_eq!(menu.page(), Some(Page::Pads));
    to(&mut menu, Item::Dead);
    menu.press(Press::Left);
    to(&mut menu, Item::Curve);
    menu.press(Press::Right);
    menu.press(Press::Right);
    assert_eq!((menu.settings.dead, menu.settings.curve), (10, 2));
    assert!(menu.items().iter().filter(|item| **item != Item::Back).all(|item| item.is_choice()), "every row but the way back shows its value");
}

#[test]
fn a_finished_race_is_left_without_a_warning() {
    for mode in [Mode::Season, Mode::Ranked] {
        let mut menu = Menu::driving(Settings::default(), mode);
        menu.finished = true;
        menu.pause();
        assert_eq!(choose(&mut menu, Item::Leave), Some(Act::Leave));
    }
}

#[test]
fn the_garage_keeps_a_notebook_of_the_races_here_and_fits_one_of_their_setups_again() {
    let mut menu = menu();
    menu.open(Page::Garage);
    let own = *menu.settings.setup();
    assert_eq!(choose(&mut menu, Item::Past), None);
    assert!(menu.said().unwrap().contains("레이스를 마치면") && *menu.settings.setup() == own);
    let circuit = menu.settings.circuit.clone();
    let races = vec![Past { setup: own, ..past(80.0, 0) }, past(81.0, 2), past(82.0, 1)];
    menu.notebook = [(circuit, races.clone()), ("spa".into(), vec![past(110.0, 0)])].into();
    choose(&mut menu, Item::Past);
    assert!(menu.said().unwrap().contains("같습니다"));
    menu.press(Press::Right);
    assert_eq!(menu.press(Press::Accept), None);
    assert_eq!(*menu.settings.setup(), races[1].setup);
    menu.press(Press::Right);
    menu.press(Press::Right);
    assert_eq!(menu.leaf(), 0, "round to the newest");
    menu.press(Press::Left);
    assert_eq!(menu.races()[menu.leaf()].lap, 82.0);
    menu.settings.circuit = "spa".into();
    assert_eq!((menu.races().len(), menu.leaf()), (1, 0));
}

#[test]
fn many_changes_are_named_in_short() {
    use apex::pages::briefly;
    let own = Setup::default();
    assert_eq!(briefly(&own, &own), "없음");
    let one = briefly(&own, &Setup { wing: 0.5, ..own });
    assert!(one.contains("→") && one.starts_with("날개 각도"), "{one}");
    let many = briefly(&own, &Setup { wing: 0.5, ratio: 0.5, balance: 0.5, height: 0.5, pressure: 0.5, ..own });
    assert_eq!(many, "날개 각도, 기어비, 제동 균형 외 2");
}

fn with_notebook() -> (Menu, Vec<Past>) {
    let mut menu = menu();
    let races = vec![past(80.0, 0), past(81.0, 2), past(82.0, 1)];
    menu.notebook = [(menu.settings.circuit.clone(), races.clone()), ("spa".into(), races.clone())].into();
    (menu, races)
}

#[test]
fn an_old_setup_is_fitted_with_the_mouse_too() {
    let (mut menu, races) = with_notebook();
    menu.open(Page::Garage);
    menu.point(Item::Past);
    for (w, h) in SIZES {
        let size = Vec2::new(w, h);
        let area = slots(size, &menu).into_iter().find(|slot| slot.item == Item::Past).unwrap().area;
        assert_eq!(hit(size, &menu, area.middle()), Some((Item::Past, Some(Press::Accept))), "{w}x{h}");
        let lines: Vec<usize> = (0..(h as usize)).filter_map(|y| apex::pages::leaf_at(size, &menu, Vec2::new(w * 0.75, y as f32))).collect();
        assert!((0..races.len()).all(|k| lines.iter().filter(|line| **line == k).count() > 5) && lines.is_sorted(), "{w}x{h}: {lines:?}");
        assert_eq!(apex::pages::leaf_at(size, &menu, Vec2::new(w * 0.2, h * 0.8)), None);
    }
    menu.turn_to(1);
    assert_eq!(menu.leaf(), 1);
    assert_ne!(*menu.settings.setup(), races[1].setup, "the first click only chooses");
    menu.turn_to(1);
    assert_eq!(*menu.settings.setup(), races[1].setup);
}

#[test]
fn fitting_an_old_setup_can_be_taken_back_and_says_when_it_counts() {
    let (mut menu, races) = with_notebook();
    menu.open(Page::Pause);
    menu.open(Page::Garage);
    let own = *menu.settings.setup();
    menu.point(Item::Past);
    menu.press(Press::Right);
    menu.press(Press::Accept);
    assert_eq!(*menu.settings.setup(), races[1].setup);
    let said = menu.said().unwrap();
    assert!(said.contains("다음 레이스부터") && said.contains("되돌"), "{said}");
    menu.press(Press::Accept);
    assert_eq!(*menu.settings.setup(), own, "pressed again it is taken back");
    menu.press(Press::Accept);
    menu.point(Item::Aero);
    menu.press(Press::Right);
    let changed = *menu.settings.setup();
    menu.point(Item::Past);
    menu.press(Press::Accept);
    assert_ne!(*menu.settings.setup(), changed);
}

#[test]
fn the_notebook_opens_at_the_newest_race() {
    let (mut menu, _) = with_notebook();
    menu.open(Page::Race);
    menu.open(Page::Garage);
    menu.point(Item::Past);
    menu.press(Press::Right);
    assert_eq!(menu.leaf(), 1);
    menu.press(Press::Back);
    menu.open(Page::Garage);
    assert_eq!(menu.leaf(), 0);
}

#[test]
fn advice_after_a_wet_race_says_that_it_is_for_the_rain() {
    use apex::pages::onward;
    let mut summary = summary();
    summary.testing = false;
    summary.day.water = 0.0;
    let dry = onward(&summary);
    summary.day.water = 0.6;
    let wet = onward(&summary);
    assert!(summary.step.is_some() && dry[0].starts_with("다음에는") && wet[0].starts_with("또 비가 오면"), "{dry:?} {wet:?}");
    summary.step = None;
    assert!(onward(&summary)[0].contains("비"));
}

#[test]
fn hints_name_the_button_of_the_device_in_use() {
    assert_eq!(called("Enter로 개발합니다", Hold::Keys), "Enter로 개발합니다");
    assert_eq!(called("Enter로 개발합니다", Hold::Pad), "A로 개발합니다");
}

#[test]
fn the_card_about_a_changed_part_says_when_the_numbers_are_for_the_rain() {
    use apex::pages::effect;
    let mut summary = summary();
    summary.alike = false;
    let dry = effect(&summary).unwrap()[1].clone();
    summary.day.water = 0.6;
    let wet = effect(&summary).unwrap()[1].clone();
    assert!(!dry.contains("젖은") && wet.starts_with("젖은 노면 기준"), "{dry} {wet}");
    summary.day.water = 0.0;
    (summary.hoped, summary.sides) = (-0.01, [-0.004, -0.004, 0.0]);
    let tiny = effect(&summary).unwrap()[1].clone();
    assert!(tiny.starts_with("빈 트랙에서는"), "{tiny:?}");
}

#[test]
fn two_places_are_joined_with_the_right_particle() {
    use apex::pages::hint;
    let step = Step { change: Change::Part(2, 0), gain: 0.4, bends: 0.1, straights: 0.3, tyres: 0.0 };
    assert!(hint(&step, &Setup::default())[1].contains("직선과 코너에서"));
    assert!(hint(&Step { bends: 0.3, straights: 0.1, ..step }, &Setup::default())[1].contains("코너와 직선에서"));
}

#[test]
fn the_garage_says_when_it_tests_in_the_rain() {
    let mut menu = menu();
    assert_eq!(menu.proving(), "빈 트랙");
    menu.settings.weather = Sky::Rain;
    assert!(menu.day().water > 0.0 && menu.proving().contains("비에 젖은"));
}

#[test]
fn a_finger_can_leave_every_page_but_the_first() {
    for size in [Vec2::new(2532.0, 1170.0), Vec2::new(2340.0, 1080.0), Vec2::new(1334.0, 750.0)] {
        for page in PAGES {
            let mut menu = Menu::new(Settings::default());
            menu.open(page);
            let back = back_area(size, page);
            assert_eq!(back.is_none(), page == Page::Main);
            let Some(back) = back else { continue };
            assert!(back.h >= size.y * 0.06 && back.y + back.h <= size.y, "{page:?}");
            for slot in slots(size, &menu) {
                assert!(!slot.area.meets(&back), "{page:?} {:?} lies under the way back", slot.item);
            }
        }
    }
}

#[test]
fn nothing_told_to_a_finger_names_a_key() {
    for words in ["Enter로 개발합니다", "Enter를 누른 뒤 새 키", "←→ 고르기     Enter 이 부품으로 달리기"] {
        let told = called(words, Hold::Touch);
        assert!(!told.contains("Enter") && !told.contains('←'), "{told}");
    }
}
