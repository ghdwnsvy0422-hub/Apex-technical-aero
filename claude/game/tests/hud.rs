use apex::assets;
use apex::game::Game;
use apex::hud::{Board, Hud, Row, Status};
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
    let status = Status { car: &game.car, track: &game.track, timer: &game.timer, fps: Some(60.0), costs: None, note: None, radio, prompt: None, inside: false, board, seconds };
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
            for verdict in [None, Some(Verdict::Warned(2)), Some(Verdict::CausedCollision)] {
                board.verdict = verdict;
                board.lights = 0.0;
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
    let early = top(&hud, "WRONG WAY");
    for k in 0..40 {
        draw(&mut hud, size, &game, Some(&board), 1.05 + k as f32 / 60.0, None);
    }
    assert!((top(&hud, "WRONG WAY") - early).abs() > 5.0);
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
