use apex::game::Game;
use apex::track::Track;
use glam::Vec3;

const FRAME: f32 = 1.0 / 60.0;

fn place(view: &apex::render::CarView) -> Vec3 {
    view.body.transform_point3(Vec3::ZERO)
}

#[test]
fn the_best_lap_drives_along_as_a_ghost_in_free_practice() {
    let mut game = Game::on(Track::aurora(), None);
    game.autopilot = true;
    let mut trail: Vec<(f32, Vec3)> = Vec::new();
    while game.timer.best.is_none() {
        game.advance(Default::default(), FRAME);
        assert!(game.timer.best.is_some() || game.views().len() == 1);
        if game.timer.lap == 1 && game.timer.best.is_none() {
            trail.push((game.timer.current, place(&game.car_view())));
        }
        assert!(trail.len() < 60 * 200, "no lap was completed");
    }
    game.autopilot = false;
    for _ in 0..60 * 12 {
        game.advance(Default::default(), FRAME);
    }
    let views = game.views();
    assert_eq!(views.len(), 2);
    assert!(views[1].ghost && !views[0].ghost);
    let now = game.timer.current;
    let (_, then) = trail.iter().min_by(|a, b| (a.0 - now).abs().total_cmp(&(b.0 - now).abs())).unwrap();
    assert!(place(&views[1]).distance(*then) < 2.5, "{} {then}", place(&views[1]));
    for wheel in views[1].wheels {
        assert!(wheel.transform_point3(Vec3::ZERO).distance(place(&views[1])) < 3.0);
    }
    assert!(place(&views[1]).distance(place(&views[0])) > 20.0);
}

#[test]
fn a_race_has_no_ghost() {
    let mut game = Game::on(Track::aurora(), None);
    game.line_up(4, 0.5, 3, 1);
    game.advance(Default::default(), FRAME);
    assert!(game.views().iter().all(|view| !view.ghost) && game.views().len() == 4);
}
