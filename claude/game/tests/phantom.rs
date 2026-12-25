use apex::assist::Aids;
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

#[test]
fn the_best_lap_is_kept_for_the_next_session_and_for_qualifying() {
    let track = Track::aurora();
    let mut game = Game::on(track.clone(), None);
    game.autopilot = true;
    while game.timer.best.is_none() {
        game.advance(Default::default(), FRAME);
    }
    game.autopilot = false;
    let kept = game.fresh_reference().expect("a new best lap");
    assert!(game.fresh_reference().is_none());
    let text = serde_json::to_string(&kept).unwrap();
    let kept: apex::phantom::Reference = serde_json::from_str(&text).unwrap();
    let mut next = Game::on(track.clone(), None);
    next.recall(kept.clone());
    next.begin(3, 40.0, 3, 1, true);
    next.autopilot = true;
    let mut ghosts = 0;
    while next.timer.lap == 0 || next.timer.current < 20.0 {
        next.advance(Default::default(), FRAME);
        ghosts += next.views().iter().filter(|view| view.ghost).count();
    }
    assert!(next.timer.delta().is_some_and(|delta| delta.abs() < 3.0), "{:?}", next.timer.delta());
    println!("{ghosts}");
    assert!(next.timer.best.is_none() && next.timer.goal() == kept.marks.last().copied());
    next.begin(3, 40.0, 3, 1, false);
    assert!(next.timer.goal().is_some() && next.views().iter().all(|view| !view.ghost));
    let mut other = Game::on(Track::named("monza").unwrap(), None);
    other.recall(kept);
    assert!(other.timer.goal().is_none());
}

#[test]
fn a_recalled_ghost_drives_the_recorded_line() {
    let mut game = Game::on(Track::aurora(), None);
    game.autopilot = true;
    while game.timer.best.is_none() {
        game.advance(Default::default(), FRAME);
    }
    game.autopilot = false;
    let kept = game.fresh_reference().unwrap();
    for _ in 0..60 * 12 {
        game.advance(Default::default(), FRAME);
    }
    let own = game.views()[1];
    game.recall(kept);
    let recalled = game.views()[1];
    assert!(recalled.ghost && place(&own).distance(place(&recalled)) < 0.05);
    for (a, b) in own.wheels.iter().zip(&recalled.wheels) {
        assert!(a.transform_point3(Vec3::ZERO).distance(b.transform_point3(Vec3::ZERO)) < 0.2);
    }
}

#[test]
fn a_lap_driven_by_the_computer_does_not_replace_the_drivers_ghost() {
    let track = Track::aurora();
    let mut game = Game::on(track.clone(), None);
    game.level = 100.0;
    game.autopilot = true;
    while game.timer.best.is_none() {
        game.advance(Default::default(), FRAME);
    }
    game.autopilot = false;
    let own = game.fresh_reference().unwrap();
    game.set_aids(Aids { auto: true, ..Aids::default() });
    let start = game.timer.lap;
    while game.timer.lap < start + 3 {
        game.advance(Default::default(), FRAME);
    }
    game.set_aids(Aids::default());
    game.autopilot = true;
    let lap = game.timer.lap;
    while game.timer.lap == lap {
        game.advance(Default::default(), FRAME);
    }
    game.autopilot = false;
    for _ in 0..(3.0 / FRAME) as usize {
        game.advance(Default::default(), FRAME);
    }
    game.autopilot = true;
    let (mut worst, mut seen) = (0.0f32, 0);
    for _ in 0..(20.0 / FRAME) as usize {
        game.advance(Default::default(), FRAME);
        let views = game.views();
        let Some(ghost) = views.iter().find(|view| view.ghost) else { continue };
        seen += 1;
        let known = own.trail[(game.timer.current / 0.1) as usize];
        worst = worst.max(place(ghost).distance(Vec3::new(known[0], known[1], known[2])));
    }
    assert!(seen > 600 && worst < 12.0, "seen {seen}, {worst} m away from the driver's own lap");
}
