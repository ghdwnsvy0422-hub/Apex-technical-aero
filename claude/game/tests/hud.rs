use apex::assets;
use apex::game::Game;
use apex::hud::{Beside, Board, Hud, Row, Status};
use apex::race::Flag;
use apex::radio::Message;
use apex::rules::Verdict;
use apex::track::Track;
use glam::Vec2;

const SIZES: [(f32, f32); 5] = [(1280.0, 720.0), (1920.0, 1080.0), (3440.0, 1440.0), (1024.0, 768.0), (3840.0, 2160.0)];

fn board(cars: usize) -> Board {
    let mut game = Game::on(Track::aurora(), None);
    game.line_up(cars, 60.0, 3, 1);
    game.board().unwrap()
}

fn draw(hud: &mut Hud, size: Vec2, game: &Game, board: Option<&Board>, seconds: f32, radio: Option<&Message>) {
    let status = Status { car: &game.car, track: &game.track, timer: &game.timer, fps: Some(60.0), costs: None, note: None, radio, prompt: None, inside: false, televised: false, slowing: 0.6, helping: false, said: Default::default(), brake_key: "S", board, seconds };
    hud.build(size, &status);
}

fn hud() -> Hud {
    Hud::new(assets::glyphs().unwrap().1)
}

fn top(hud: &Hud, code: &str) -> f32 {
    hud.written.iter().find(|(_, text)| text == code).unwrap().0.y
}

#[test]
fn nothing_on_the_hud_overlaps_or_leaves_the_screen() {
    let game = Game::on(Track::aurora(), None);
    for (w, h) in SIZES {
        for cars in [2, 10, 22] {
            let mut board = board(cars);
            for row in &mut board.rows {
                (row.penalty, row.gap) = (10.0, 88.8);
            }
            board.duel = Some(Beside { code: "HAM".into(), ahead: true, gaps: [-2.88, 2.88] });
            for verdict in [None, Some(Verdict::Warned(2)), Some(Verdict::CausedCollision(5))] {
                board.verdict = verdict;
                board.flag = verdict.map(|_| Flag::Yellow);
                board.lights = 0.0;
                board.order = verdict.map(|_| apex::race::Order::Push);
                board.stop = verdict.map(|_| apex::race::Stop { lap: 12, compound: apex::tyres::Compound::Hard, was: Some(10) });
                board.speed = verdict.map(|given| apex::haste::Speed { pace: 8, seeking: given == Verdict::Warned(2) });
                let mut hud = hud();
                draw(&mut hud, Vec2::new(w, h), &game, Some(&board), 0.0, None);
                for (k, (area, text)) in hud.written.iter().enumerate() {
                    assert!(area.x >= 0.0 && area.y >= 0.0 && area.x + area.w <= w && area.y + area.h <= h, "{text} {area:?} on {w}x{h}");
                    for (other, second) in &hud.written[..k] {
                        assert!(!area.meets(other), "{w}x{h}, {cars} cars: {text} {area:?} over {second} {other:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_row_glides_to_its_new_place() {
    let game = Game::on(Track::aurora(), None);
    let mut board = board(6);
    let size = Vec2::new(1920.0, 1080.0);
    let mut hud = hud();
    draw(&mut hud, size, &game, Some(&board), 1.0, None);
    let (first, second): (Row, Row) = (board.rows[2].clone(), board.rows[3].clone());
    let (from, to) = (top(&hud, &second.code), top(&hud, &first.code));
    board.rows.swap(2, 3);
    draw(&mut hud, size, &game, Some(&board), 1.05, None);
    let between = top(&hud, &second.code);
    assert!(between < from - 1.0 && between > to + 1.0, "{from} {between} {to}");
    for k in 0..60 {
        draw(&mut hud, size, &game, Some(&board), 1.1 + k as f32 / 60.0, None);
    }
    assert!((top(&hud, &second.code) - to).abs() < 1.0);
    assert!((top(&hud, &first.code) - from).abs() < 1.0);
}

#[test]
fn a_verdict_slides_in_and_settles() {
    let game = Game::on(Track::aurora(), None);
    let mut board = board(4);
    let size = Vec2::new(1920.0, 1080.0);
    let mut hud = hud();
    draw(&mut hud, size, &game, Some(&board), 1.0, None);
    board.verdict = Some(Verdict::WrongWay);
    let seen = |hud: &Hud| hud.vertices.iter().map(|v| v.pos[0]).fold(f32::MIN, f32::max);
    draw(&mut hud, size, &game, Some(&board), 1.02, None);
    let early = top(&hud, "역주행");
    for k in 0..40 {
        draw(&mut hud, size, &game, Some(&board), 1.05 + k as f32 / 60.0, None);
    }
    assert!((top(&hud, "역주행") - early).abs() > 5.0);
    assert!(seen(&hud).is_finite());
}

#[test]
fn the_hud_fits_its_buffer_with_a_full_field() {
    for track in ["spa", "monaco", "jeddah", "aurora_speedway"] {
        let mut game = Game::on(Track::named(track).unwrap(), None);
        game.line_up(22, 60.0, 3, 1);
        let mut board = game.board().unwrap();
        board.lights = 5.0;
        board.verdict = Some(Verdict::WrongWay);
        let mut hud = hud();
        draw(&mut hud, Vec2::new(1920.0, 1080.0), &game, Some(&board), 1.0, None);
        assert!(hud.vertices.len() < apex::render::MAX_HUD as usize, "{track} {}", hud.vertices.len());
        assert!(hud.vertices.iter().all(|v| v.pos.iter().chain(&v.colour).all(|p| p.is_finite())));
    }
}

fn says(hud: &Hud, wanted: &str) -> bool {
    hud.written.iter().any(|(_, text)| text.contains(wanted))
}

#[test]
fn the_flag_is_shown_as_soon_as_the_player_crosses_the_line() {
    let game = Game::on(Track::aurora(), None);
    let mut board = board(8);
    let size = Vec2::new(1920.0, 1080.0);
    let mut hud = hud();
    draw(&mut hud, size, &game, Some(&board), 1.0, None);
    assert!(!says(&hud, "완주"));
    board.done = true;
    let own = board.rows.iter().position(|row| row.player).unwrap();
    board.rows[own].finished = false;
    draw(&mut hud, size, &game, Some(&board), 1.05, None);
    assert!(says(&hud, "경기 종료") && !says(&hud, "완주"));
    board.rows[own].finished = true;
    draw(&mut hud, size, &game, Some(&board), 1.1, None);
    assert!(says(&hud, "완주") && says(&hud, "건너뛰기") && !says(&hud, "새 레이스"));
    (board.over, board.free) = (true, true);
    draw(&mut hud, size, &game, Some(&board), 1.2, None);
    assert!(says(&hud, "결과 보기") && says(&hud, "새 레이스"));
    board.free = false;
    draw(&mut hud, size, &game, Some(&board), 1.3, None);
    assert!(says(&hud, "결과 보기") && !says(&hud, "새 레이스"));
}

#[test]
fn the_gauge_steps_aside_while_the_crew_works() {
    let mut game = Game::on(Track::aurora(), None);
    game.line_up(4, 60.0, 3, 1);
    let mut board = game.board().unwrap();
    let mut hud = hud();
    let size = Vec2::new(1600.0, 900.0);
    draw(&mut hud, size, &game, Some(&board), 1.0, None);
    assert!(says(&hud, "배터리"));
    (board.pit.inside, board.pit.service) = (true, Some(1.4));
    draw(&mut hud, size, &game, Some(&board), 1.1, None);
    assert!(says(&hud, "1.4") && !says(&hud, "배터리"));
}

#[test]
fn the_wheel_shows_the_battery_the_boost_and_the_wings() {
    let mut game = Game::on(Track::aurora(), None);
    (game.car.charge, game.car.boost) = (0.84, 0.31);
    let mut hud = hud();
    hud.display(&game.car, &game.timer);
    for wanted in ["84%", "31%", "WING", "OVERTAKE"] {
        assert!(says(&hud, wanted), "{wanted}");
    }
}

#[test]
fn the_gap_to_the_best_lap_is_shown_once_there_is_one() {
    let mut game = Game::on(Track::aurora(), None);
    let size = Vec2::new(1920.0, 1080.0);
    let mut hud = hud();
    draw(&mut hud, size, &game, None, 1.0, None);
    assert!(!hud.written.iter().any(|(_, text)| text.starts_with('+') || text.starts_with('-') && !text.contains(':')));
    let length = game.track.length;
    for k in 0..(2.5 * length / 10.0) as usize {
        game.timer.advance((length - 10.0 + k as f32 * 10.0) % length, length, if k as f32 * 10.0 > length { 0.21 } else { 0.2 });
    }
    draw(&mut hud, size, &game, None, 1.1, None);
    assert!(hud.written.iter().any(|(_, text)| text.starts_with("+")), "{:?}", hud.written);
    assert!(says(&hud, "S1"));
}

#[test]
fn korean_words_on_the_hud_have_letters_and_fit_their_panels() {
    use apex::canvas::{Canvas, Face};
    use apex::pads::Prompt;
    let game = Game::on(Track::aurora(), None);
    let mut canvas = Canvas::new().unwrap();
    canvas.begin();
    let mut hud = hud();
    let mut seen = 0;
    let verdicts = [Verdict::Warned(2), Verdict::Penalised(5), Verdict::WrongWay, Verdict::CausedCollision(10), Verdict::Gained(5), Verdict::JumpStart, Verdict::PassedUnderYellow, Verdict::OneCompound];
    let mut board = board(8);
    for (k, verdict) in verdicts.into_iter().enumerate() {
        board.verdict = Some(verdict);
        board.flag = Some([Flag::Yellow, Flag::Blue][k % 2]);
        (board.over, board.waiting) = (k > 4, (k == 2).then_some(12.0));
        let prompt = Prompt { step: 1, steps: 13, text: "휠을 왼쪽으로 90도 돌린 채 기다리세요", held: 0.5 };
        let radio = Message { text: "타이어가 다 닳았습니다. 피트로 들어오세요".into(), age: 1.0 };
        let status = Status { car: &game.car, track: &game.track, timer: &game.timer, fps: None, costs: None, note: Some("한 번 더 누르면 이 레이스를 버리고 새로 시작합니다"), radio: Some(&radio), prompt: Some(&prompt), inside: false, televised: false, slowing: 0.6, helping: false, said: Default::default(), brake_key: "S", board: Some(&board), seconds: k as f32 };
        hud.build(Vec2::new(1280.0, 720.0), &status);
        hud.caption(&mut canvas);
        for caption in &hud.captions {
            let (area, _) = hud.written.iter().find(|(_, text)| *text == caption.text).unwrap();
            let wide = canvas.width(&caption.text, if caption.title { Face::Title } else { Face::Text }, caption.height);
            assert!((wide / area.w - 1.0).abs() < 0.10, "{} {wide} {}", caption.text, area.w);
            seen += 1;
        }
    }
    assert!(seen > 30 && canvas.missing.is_empty(), "{seen} {:?}", canvas.missing);
    hud.clear();
    assert!(hud.captions.is_empty());
}

fn lamps(hud: &Hud) -> Vec<(f32, f32)> {
    hud.vertices.iter().filter(|v| v.uv[0] < -5.0).collect::<Vec<_>>().chunks(6).map(|six| (six.iter().map(|v| v.pos[0]).sum::<f32>() / 6.0, six[0].colour[0])).collect()
}

#[test]
fn start_lights_come_on_in_columns_and_go_out_together() {
    let game = Game::on(Track::aurora(), None);
    let mut board = board(8);
    let size = Vec2::new(1920.0, 1080.0);
    let mut hud = hud();
    draw(&mut hud, size, &game, Some(&board), 1.0, None);
    let mut now = 1.0;
    for lit in 1..=5 {
        board.lights = lit as f32;
        for _ in 0..30 {
            now += 1.0 / 60.0;
            draw(&mut hud, size, &game, Some(&board), now, None);
        }
        let all = lamps(&hud);
        assert_eq!(all.len(), 10);
        let edge = all.iter().filter(|lamp| lamp.1 > 0.9).map(|lamp| lamp.0).fold(0.0, f32::max);
        assert_eq!(all.iter().filter(|lamp| lamp.1 > 0.9).count(), lit * 2);
        assert!(all.iter().all(|lamp| lamp.1 > 0.9 || (lamp.1 == 0.0 && lamp.0 > edge)));
    }
    board.lights = 0.0;
    draw(&mut hud, size, &game, Some(&board), now + 0.1, None);
    assert!(lamps(&hud).len() == 10 && lamps(&hud).iter().all(|lamp| lamp.1 == 0.0));
    for k in 0..120 {
        draw(&mut hud, size, &game, Some(&board), now + 0.1 + k as f32 / 60.0, None);
    }
    assert!(lamps(&hud).is_empty());
}

#[test]
fn the_brake_call_names_the_key_and_says_when_the_game_brakes() {
    let game = Game::on(Track::aurora(), None);
    use apex::assist::Said;
    let said = |slowing: f32, helping: bool, wanted: &str| {
        let mut hud = hud();
        let status = Status { car: &game.car, track: &game.track, timer: &game.timer, fps: None, costs: None, note: None, radio: None, prompt: None, inside: false, televised: false, slowing, helping, said: if slowing > 0.0 { Said::Press } else { Said::Quiet }, brake_key: "S", board: None, seconds: 1.0 };
        hud.build(Vec2::new(1920.0, 1080.0), &status);
        says(&hud, wanted)
    };
    assert!(said(0.6, false, "브레이크  S") && !said(0.0, false, "브레이크  S"));
    assert!(said(0.6, true, "자동 제동 중") && !said(0.6, true, "브레이크  S"));
}

#[test]
fn the_state_of_the_car_and_the_sky_is_told_in_korean() {
    use apex::hud::Sign;
    let mut game = Game::on(Track::aurora(), None);
    (game.car.damage.wing, game.car.damage.suspension) = (1, 2);
    for (w, h) in SIZES {
        for (rain, water, turn, wanted) in [(0.0, 0.0, Some(130.0), ["3분 뒤", "마름"]), (0.4, 0.3, Some(500.0), ["9분 뒤 그침", "젖음"]), (0.9, 0.9, None, ["강함", "흠뻑 젖음"]), (0.3, 0.05, None, ["약함", "축축함"])] {
            let mut board = board(20);
            board.sign = Some(Sign { rain, water, turn });
            let mut hud = hud();
            draw(&mut hud, Vec2::new(w, h), &game, Some(&board), 0.0, None);
            for word in ["비", "노면", "앞날개", "휨", "서스펜션", "부서짐", "배터리", "부스트", "가속", "제동"].into_iter().chain(wanted) {
                assert!(hud.written.iter().any(|(_, text)| text == word), "{word} on {w}x{h}");
            }
            for word in ["RAIN", "TRACK", "WING", "SUSP", "BENT", "BROKEN", "BATTERY", "BOOST", "THR", "BRK"] {
                assert!(!hud.written.iter().any(|(_, text)| text == word), "{word}");
            }
            for (k, (area, text)) in hud.written.iter().enumerate() {
                for (other, second) in &hud.written[..k] {
                    assert!(!area.meets(other), "{w}x{h}: {text} {area:?} over {second} {other:?}");
                }
            }
        }
    }
}

#[test]
fn from_the_seat_the_order_shows_the_cars_around_and_leaves_the_mirror_free() {
    let game = Game::on(Track::aurora(), None);
    let mut around = board(20);
    let codes: Vec<String> = around.rows.iter().map(|row| row.code.clone()).collect();
    for own in [0, 1, 9, 18, 19] {
        for (k, row) in around.rows.iter_mut().enumerate() {
            row.player = k == own;
        }
        let mut hud = hud();
        let status = Status { car: &game.car, track: &game.track, timer: &game.timer, fps: None, costs: None, note: None, radio: None, prompt: None, inside: true, televised: false, slowing: 0.0, helping: false, said: Default::default(), brake_key: "S", board: Some(&around), seconds: 1.0 };
        hud.build(Vec2::new(1920.0, 1080.0), &status);
        let shown: Vec<usize> = (0..20).filter(|k| hud.written.iter().any(|(_, text)| *text == codes[*k])).collect();
        let first = (own as i32 - 2).clamp(0, 15) as usize;
        assert_eq!(shown, (first..first + 5).collect::<Vec<_>>());
        for k in shown {
            assert!(top(&hud, &codes[k]) < 400.0);
        }
    }
}

#[test]
fn the_broadcast_view_shows_a_plate_instead_of_the_drivers_instruments() {
    let game = Game::on(Track::aurora(), None);
    let around = board(20);
    let code = around.rows.iter().find(|row| row.player).unwrap().code.clone();
    for (televised, words) in [(false, ["가속", "부스트"]), (true, [code.as_str(), "KM/H"])] {
        for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0), (2560.0, 1080.0)] {
            let mut hud = hud();
            let status = Status { car: &game.car, track: &game.track, timer: &game.timer, fps: None, costs: None, note: None, radio: None, prompt: None, inside: false, televised, slowing: 0.6, helping: false, said: Default::default(), brake_key: "S", board: Some(&around), seconds: 1.0 };
            hud.build(Vec2::new(w, h), &status);
            for word in words {
                assert!(hud.written.iter().any(|(_, text)| text == word), "{word}");
            }
            assert_eq!(hud.written.iter().any(|(_, text)| text == "제동"), !televised);
            for (k, (area, text)) in hud.written.iter().enumerate() {
                for (other, second) in &hud.written[..k] {
                    assert!(!area.meets(other), "{w}x{h}: {text} over {second}");
                }
            }
        }
    }
}

#[test]
fn the_qualifying_card_and_the_handover_fit_every_screen() {
    let game = Game::on(Track::aurora(), None);
    let mut plan = Game::on(Track::aurora(), None);
    plan.begin(22, 60.0, 3, 1, true);
    let waiting = plan.board().unwrap();
    plan.proceed();
    (0..12).for_each(|_| plan.advance(apex::sim::Controls::default(), 1.0 / 60.0));
    let rolling = plan.board().unwrap();
    assert!(waiting.briefing.is_some() && rolling.briefing.is_none() && rolling.handover.is_some());
    for (w, h) in SIZES {
        for (board, words) in [(&waiting, "Enter 시작"), (&rolling, "곧 운전을")] {
            let mut hud = hud();
            draw(&mut hud, Vec2::new(w, h), &game, Some(board), 0.0, None);
            assert!(hud.written.iter().any(|(_, text)| text.contains(words)), "{words} is missing on {w}x{h}");
            for (k, (area, text)) in hud.written.iter().enumerate() {
                assert!(area.x >= 0.0 && area.y >= 0.0 && area.x + area.w <= w && area.y + area.h <= h, "{text} {area:?} on {w}x{h}");
                for (other, second) in &hud.written[..k] {
                    assert!(!area.meets(other), "{w}x{h}: {text} {area:?} over {second} {other:?}");
                }
            }
        }
    }
}

#[test]
fn the_tower_shows_no_gaps_until_the_race_is_on() {
    let size = Vec2::new(1920.0, 1080.0);
    let mut game = Game::on(Track::named("monza").unwrap(), None);
    game.begin(6, 60.0, 3, 3, false);
    let mut hud = hud();
    draw(&mut hud, size, &game, game.board().as_ref(), 0.0, None);
    let gaps = |hud: &Hud| hud.written.iter().filter(|(_, text)| text.starts_with('+') || text == "LEADER").count();
    assert_eq!(gaps(&hud), 0);
    for _ in 0..60 * 30 {
        game.advance(Default::default(), 1.0 / 60.0);
    }
    draw(&mut hud, size, &game, game.board().as_ref(), 0.0, None);
    assert!(gaps(&hud) > 3);
}

#[test]
fn the_hints_name_the_buttons_of_the_pad_in_use() {
    let size = Vec2::new(1920.0, 1080.0);
    let mut game = Game::on(Track::named("monza").unwrap(), None);
    game.begin(6, 60.0, 3, 3, true);
    let mut hud = hud();
    let told = |hud: &mut Hud, game: &Game| {
        draw(hud, size, game, game.board().as_ref(), 0.0, None);
        hud.written.iter().map(|(_, text)| text.clone()).filter(|text| text.contains("시작") || text.contains("건너뛰기")).collect::<Vec<_>>().join(" ")
    };
    game.name_keys(&Default::default(), false);
    assert!(told(&mut hud, &game).contains("Enter 시작     P 예선 건너뛰기"), "{}", told(&mut hud, &game));
    game.name_keys(&Default::default(), true);
    assert!(told(&mut hud, &game).contains("A 시작     X 예선 건너뛰기"), "{}", told(&mut hud, &game));
    assert_eq!(game.order_keys, ["LB", "RB"]);
}

#[test]
fn the_brake_call_stays_while_braking_and_says_when_to_let_go() {
    use apex::assist::{Call, Cue, Said};
    let mut cue = Cue::default();
    let mut said = Vec::new();
    for (due, pressed, seconds) in [(false, false, 2.0), (true, false, 0.4), (true, true, 1.5), (false, true, 0.3), (false, false, 0.4), (true, false, 0.2), (false, false, 3.0), (true, false, 0.1)] {
        (0..(seconds * 60.0) as usize).for_each(|_| cue.follow(Call { now: due, still: due, ..Call::default() }, pressed, 1.0 / 60.0));
        said.push((cue.said, cue.rung));
    }
    assert_eq!(said, [(Said::Quiet, 0), (Said::Press, 1), (Said::Hold, 1), (Said::Release, 1), (Said::Quiet, 1), (Said::Press, 1), (Said::Quiet, 1), (Said::Press, 2)]);
    (0..200).for_each(|_| cue.follow(Call::default(), true, 1.0 / 60.0));
    assert_eq!(cue.said, Said::Quiet, "braking on without a call is the driver's own choice");
    let game = Game::on(Track::aurora(), None);
    let shown = |slowing: f32, said: Said, wanted: &str| {
        let mut hud = hud();
        let status = Status { car: &game.car, track: &game.track, timer: &game.timer, fps: None, costs: None, note: None, radio: None, prompt: None, inside: false, televised: false, slowing, helping: false, said, brake_key: "왼쪽 트리거", board: None, seconds: 1.0 };
        hud.build(Vec2::new(1920.0, 1080.0), &status);
        says(&hud, wanted)
    };
    assert!(shown(0.6, Said::Press, "브레이크  왼쪽 트리거") && shown(0.6, Said::Hold, "브레이크 유지") && shown(0.0, Said::Release, "브레이크 놓기"));
    assert!(shown(0.2, Said::Ready, "브레이크 준비") && shown(0.2, Said::Soon, "곧 자동 제동"));
}

#[test]
fn the_brake_call_gives_a_warning_first_and_no_orders_when_the_game_brakes_itself() {
    use apex::assist::{Call, Cue, Said};
    let told = |spared: bool| {
        let mut cue = Cue::default();
        [(true, false, false, 0.5), (true, true, true, 0.3), (true, false, true, 0.3), (true, false, false, 0.3)].map(|(soon, now, still, seconds)| {
            (0..(seconds * 60.0) as usize).for_each(|_| cue.follow(Call { soon, now, still, spared }, false, 1.0 / 60.0));
            (cue.said, cue.rung)
        })
    };
    assert_eq!(told(false), [(Said::Ready, 0), (Said::Press, 1), (Said::Press, 1), (Said::Quiet, 1)]);
    assert_eq!(told(true), [(Said::Soon, 0), (Said::Quiet, 0), (Said::Soon, 0), (Said::Soon, 0)]);
}

#[test]
fn a_driver_stopped_beside_the_box_is_told_which_way_it_is() {
    let mut game = Game::on(Track::named("monza").unwrap(), None);
    game.line_up(4, 60.0, 3, 1);
    let lane = game.track.lane.unwrap();
    let race = game.race.as_mut().unwrap();
    let player = race.player.unwrap();
    let (along, d) = lane.stall(race.racers[player].stall);
    let mut told = |aside: f32, speed: f32| {
        let racer = &mut game.race.as_mut().unwrap().racers[player];
        (racer.s, racer.d) = (lane.at(along), d - lane.sign() * aside);
        racer.car.velocity = glam::Vec3::X * speed;
        let mut hud = hud();
        draw(&mut hud, Vec2::new(1600.0, 900.0), &game, game.board().as_ref(), 0.0, None);
        (says(&hud, "오른쪽 상자로 더 붙이세요"), says(&hud, "왼쪽 상자로 더 붙이세요"))
    };
    let right = lane.sign() > 0.0;
    assert_eq!(told(3.0, 0.0), (right, !right));
    assert_eq!(told(0.5, 0.0), (false, false), "in the box");
    assert_eq!(told(3.0, 15.0), (false, false), "still driving in");
    let mut along_it = |past: f32| {
        let racer = &mut game.race.as_mut().unwrap().racers[player];
        (racer.s, racer.d) = (lane.at(along + past), d);
        racer.car.velocity = glam::Vec3::ZERO;
        let mut hud = hud();
        draw(&mut hud, Vec2::new(1600.0, 900.0), &game, game.board().as_ref(), 0.0, None);
        (says(&hud, "상자까지 조금 더 앞으로"), says(&hud, "지나쳤습니다. 브레이크로 후진"))
    };
    assert_eq!([along_it(-5.0), along_it(0.0), along_it(5.0), along_it(-40.0)], [(true, false), (false, false), (false, true), (false, false)]);
}
