use apex::driver::autopilot;
use apex::game::Game;
use apex::input::Keys;
use apex::lesson::{Lesson, CIRCUIT};
use apex::pads::{Binding, Devices, Hold, Part, Range, Signal, Source};
use apex::race::{Kind, Phase};
use apex::sim::Controls;
use apex::track::Track;

const FRAME: f32 = 1.0 / 60.0;

fn words(lesson: &Lesson, game: &Game) -> String {
    lesson.words(game, &Keys::default(), Hold::Keys).unwrap_or_default()
}

#[test]
fn the_first_lesson_waits_for_each_skill_and_ends_with_a_lap() {
    let mut game = Game::on(Track::named(CIRCUIT).unwrap(), None);
    let mut lesson = Lesson::new(0);
    let mut heard = vec![words(&lesson, &game)];
    assert!(heard[0].contains('W'));
    for _ in 0..300 {
        game.advance(Controls::default(), FRAME);
        lesson.watch(&game, FRAME);
    }
    assert_eq!(words(&lesson, &game), heard[0]);
    for step in 0..(200.0 / FRAME) as usize {
        let controls = Controls { boost: step % 900 < 300, ..autopilot(&game.car, &game.track) };
        game.advance(controls, FRAME);
        lesson.watch(&game, FRAME);
        let now = words(&lesson, &game);
        if heard.last() != Some(&now) {
            heard.push(now);
        }
        if lesson.is_over() {
            break;
        }
    }
    assert!(lesson.is_over(), "{heard:?}");
    assert_eq!(heard.len(), 7, "{heard:?}");
}

#[test]
fn the_first_lesson_does_not_pass_a_corner_taken_off_the_road() {
    let mut game = Game::on(Track::named(CIRCUIT).unwrap(), None);
    let mut lesson = Lesson::new(0);
    for _ in 0..(40.0 / FRAME) as usize {
        game.advance(Controls { throttle: 0.6, ..Default::default() }, FRAME);
        lesson.watch(&game, FRAME);
    }
    assert!(!lesson.is_over());
    assert!(!words(&lesson, &game).is_empty());
}

#[test]
fn the_race_lessons_speak_to_the_moment() {
    let mut game = Game::on(Track::named(CIRCUIT).unwrap(), None);
    let mut lesson = Lesson::new(2);
    let plan = lesson.plan();
    assert!(plan.qualifying && plan.laps >= 4);
    game.begin(plan.cars, plan.level, plan.laps, 3, plan.qualifying);
    lesson.watch(&game, FRAME);
    assert!(words(&lesson, &game).contains("출발 순서"));
    game.autopilot = true;
    while game.race.as_ref().unwrap().phase() != Phase::Over {
        game.advance(Controls::default(), FRAME);
        assert!(game.time < 300.0);
    }
    lesson.watch(&game, FRAME);
    assert!(!lesson.is_over());
    game.proceed();
    assert!(game.race.as_ref().unwrap().kind == Kind::Race);
    assert!(words(&lesson, &game).contains("타이어"));
    let race = game.race.as_mut().unwrap();
    let player = race.player.unwrap();
    while race.phase() == Phase::Grid {
        race.step(&game.track, Controls::default());
    }
    race.racers[player].distance = game.track.length * 1.1;
    assert!(words(&lesson, &game).starts_with('P'), "{}", words(&lesson, &game));
    game.call_pit();
    assert!(words(&lesson, &game).contains("피트 길"));
    game.race.as_mut().unwrap().racers[player].stops = 1;
    assert!(!lesson.is_over());
    let race = game.race.as_mut().unwrap();
    let goal = game.track.length * plan.laps as f32;
    race.racers.iter_mut().for_each(|racer| racer.distance = goal + racer.s);
    game.advance(Controls::default(), FRAME);
    lesson.watch(&game, FRAME);
    assert!(lesson.is_over());
}

#[test]
fn words_about_a_controller_read_as_korean() {
    use apex::lesson::{object, with};
    assert_eq!([object("오른쪽 트리거"), object("A 버튼"), object("W 키")], ["오른쪽 트리거를", "A 버튼을", "W 키를"]);
    assert_eq!([with("왼쪽 트리거"), with("X 버튼"), with("연필")], ["왼쪽 트리거로", "X 버튼으로", "연필로"]);
    let game = Game::on(Track::named(CIRCUIT).unwrap(), None);
    let lesson = Lesson::new(0);
    assert_eq!(lesson.words(&game, &Keys::default(), Hold::Pad).unwrap(), "오른쪽 트리거를 길게 눌러 출발하세요.");
    assert_eq!(words(&lesson, &game), "W 키를 길게 눌러 출발하세요.");
}

#[test]
fn a_wheel_is_not_told_to_use_triggers_and_buttons_it_does_not_have() {
    let range = |code| Range { source: Source { device: "wheel".into(), code }, rest: 0.0, full: 1.0 };
    let mut devices = Devices::new(Some(Binding { left: range(0), throttle: range(1), brake: range(2), view: None, reset: None, boost: None, pit: None, pause: None, up: None, down: None, behind: None }));
    devices.apply(Signal::Connected { device: 1, key: "wheel".into(), name: "Wheel".into(), standard: false });
    devices.apply(Signal::Axis { device: 1, code: 0, value: 0.0, part: Part::Other });
    let game = Game::on(Track::named("spielberg").unwrap(), None);
    let words = Lesson::new(0).words(&game, &Keys::default(), devices.hold()).unwrap();
    assert_eq!((devices.hold(), words.as_str()), (Hold::Wheel, "가속 페달을 밟아 출발하세요."));
}

#[test]
fn the_first_lesson_waits_until_the_steering_keys_are_used() {
    let mut game = Game::on(Track::named(CIRCUIT).unwrap(), None);
    game.set_aids(apex::assist::Aids { lead: 2, ..Lesson::new(0).plan().aids });
    let mut lesson = Lesson::new(0);
    let mut told = |game: &mut Game, steer: f32, seconds: f32| {
        for _ in 0..(seconds / FRAME) as usize {
            let throttle = (game.car.velocity.length() < 32.0) as u8 as f32;
            game.advance(Controls { throttle, steer, ..Default::default() }, FRAME);
            lesson.watch(game, FRAME);
        }
        words(&lesson, game)
    };
    let waiting = told(&mut game, 0.0, 14.0);
    assert!(waiting.contains("초록 줄"), "{waiting}");
    let next = told(&mut game, 0.3, 0.2);
    assert!(next.contains("브레이크 놓기"), "{next}");
}
