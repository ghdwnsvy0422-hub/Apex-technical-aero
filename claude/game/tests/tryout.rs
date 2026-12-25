use apex::assist::Aids;
use apex::game::{Game, View};
use apex::lesson::{Lesson, AFTER};
use apex::sim::Controls;
use apex::track::Track;
use apex::tryout::{Stage, Tryout, CIRCUIT};

const FRAME: f32 = 1.0 / 60.0;

fn drive(game: &mut Game, tryout: &mut Tryout) -> f32 {
    let begun = game.time;
    if let Some(setup) = tryout.order() {
        game.fly(setup);
    }
    while tryout.stage == Stage::Driving {
        for _ in 0..tryout.pace() {
            game.advance(Controls::default(), FRAME);
        }
        tryout.watch(&game.timer);
        assert!(game.time - begun < 200.0);
    }
    tryout.laps[tryout.chosen].unwrap()
}

#[test]
fn one_part_is_worth_a_clear_second_on_the_road() {
    let mut game = Game::on(Track::named(CIRCUIT).unwrap(), None);
    game.set_aids(Aids { auto: true, ..Aids::default() });
    let mut tryout = Tryout::default();
    let first = drive(&mut game, &mut tryout);
    assert!(!tryout.is_learnt());
    tryout.turn(-1);
    assert_eq!(tryout.chosen, 2);
    assert!(tryout.accept());
    assert_eq!(tryout.before, Some(first));
    let second = drive(&mut game, &mut tryout);
    println!("{first} {second}");
    assert!((0.7..2.5).contains(&(first - second)), "{first} {second}");
    assert!(tryout.is_learnt() && !tryout.accept());
    tryout.turn(-1);
    assert!(tryout.accept());
    let third = drive(&mut game, &mut tryout);
    assert!(second < third && third < first, "{first} {second} {third}");
}

#[test]
fn choosing_what_was_just_driven_does_not_drive_it_again() {
    let mut game = Game::on(Track::named(CIRCUIT).unwrap(), None);
    game.set_aids(Aids { auto: true, ..Aids::default() });
    let mut tryout = Tryout::default();
    let slow = tryout.pace();
    assert!(tryout.accept() && tryout.pace() > slow * 4);
    drive(&mut game, &mut tryout);
    assert!(tryout.accept() && tryout.stage == Stage::Choosing);
    tryout.turn(1);
    assert!(tryout.accept() && tryout.stage == Stage::Driving);
    tryout.turn(1);
    assert_eq!(tryout.chosen, 1);
}

#[test]
fn the_lessons_follow_one_another() {
    assert_eq!(AFTER.iter().filter_map(|next| *next).count(), 3);
    let mut number = 0;
    let mut seen = vec![0];
    while let Some(next) = AFTER[number] {
        seen.push(next);
        number = next;
    }
    assert_eq!(seen, [0, 3, 1, 2]);
    assert_eq!(Lesson::new(3).plan().circuit, CIRCUIT);
    assert!(Lesson::new(3).plan().aids.auto && Lesson::new(3).tryout.is_some() && Lesson::new(0).tryout.is_none());
}

#[test]
fn a_flying_lap_leaves_the_view_and_the_team_alone() {
    let mut game = Game::on(Track::named("spielberg").unwrap(), None);
    (game.view, game.team) = (View::Cockpit, 3);
    game.set_aids(Aids { auto: true, ..Aids::default() });
    game.fly(apex::setup::Setup::default());
    assert!(game.view == View::Cockpit && game.team == 3 && game.timer.last.is_none() && game.car.velocity.length() > 30.0);
}
