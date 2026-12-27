use apex::assist::Aids;
use apex::game::Game;
use apex::race::Racer;
use apex::rival::{Ladder, Rival};
use apex::setup::Tune;
use apex::sim::{Controls, Device};
use apex::track::Track;
use apex::tyres::Compound;
use std::sync::Arc;

const EXPERT: Aids = Aids { brake: false, steer: false, grip: true, line: false, gears: true, keys: false, lead: 1, pits: false, auto: false, trust: 12 };

fn own(game: &Game) -> &Racer {
    let race = game.race.as_ref().unwrap();
    &race.racers[race.player.unwrap()]
}

struct Person(Rival);

impl Person {
    fn new(track: &Track) -> Person {
        Person(Rival::new(Arc::new(Arc::new(Ladder::tuned(track, &Tune::default())).pace(60.0)), 1))
    }

    fn hands(&mut self, game: &Game, pits: bool) -> Controls {
        let lane = game.track.lane.unwrap();
        let own = own(game);
        let along = lane.along(own.s);
        let inside = along > -150.0 && along < lane.end + 20.0;
        let asked = if pits && inside { self.0.visit(&own.car, &game.track, &lane, own.stall, own.served, &[], 0) } else { self.0.alone(&own.car, &game.track) };
        Controls { device: Device::Wheel, steer: asked.steer * apex::sim::steer_lock(own.car.velocity.length()) / apex::sim::MAX_STEER, ..asked }
    }
}

fn drive(game: &mut Game, person: &mut Person, pits: bool, seconds: f32, done: impl Fn(&Racer) -> bool) -> bool {
    for _ in 0..(seconds * 240.0) as usize {
        let hands = person.hands(game, pits);
        game.advance(hands, 1.0 / 240.0);
        if done(own(game)) {
            return true;
        }
    }
    false
}

fn begin(track: &str, cars: usize, aids: Aids) -> (Game, Person) {
    let mut game = Game::on(Track::named(track).unwrap(), None);
    game.level = 70.0;
    game.set_aids(aids);
    game.begin(cars, 70.0, 6, 5, false);
    game.proceed();
    let person = Person::new(&game.track);
    (game, person)
}

#[test]
fn switching_the_driver_on_at_the_box_without_the_pit_aid_does_not_break_the_car() {
    let mut broken = Vec::new();
    for track in ["spielberg", "melbourne", "monza"] {
        for left in [1.5, -9.0] {
            let (mut game, mut person) = begin(track, 1, EXPERT);
            assert!(drive(&mut game, &mut person, false, 60.0, |own| own.distance > 300.0), "{track} does not start");
            assert!(drive(&mut game, &mut person, true, 200.0, |own| if left > 0.0 { own.service.is_some_and(|now| now < left) } else { own.served && own.service.is_none() }), "{track} does not reach the box");
            assert_eq!((game.car.damage.wing, game.car.damage.suspension), (0, 0));
            assert!(!own(&game).pitting);
            game.set_aids(Aids { auto: true, ..EXPERT });
            for _ in 0..240 * 25 {
                game.advance(Controls::default(), 1.0 / 240.0);
            }
            if game.car.damage.wing + game.car.damage.suspension > 0 {
                broken.push(track);
            }
        }
    }
    assert!(broken.is_empty(), "{broken:?}");
}

#[test]
fn switching_the_driver_off_after_the_stop_ends_the_stop() {
    let aids = Aids { brake: true, ..EXPERT };
    let (mut game, mut person) = begin("spielberg", 2, Aids { auto: true, ..aids });
    assert!(drive(&mut game, &mut person, false, 60.0, |own| own.distance > 300.0));
    game.race.as_mut().unwrap().call(Some(Compound::Medium));
    assert!(drive(&mut game, &mut person, false, 200.0, |own| own.served && own.service.is_none()));
    game.set_aids(aids);
    let from = own(&game).distance;
    assert!(drive(&mut game, &mut person, true, 200.0, |own| own.distance > from + 3000.0));
    let (s, d) = (own(&game).s, own(&game).d);
    let speed = own(&game).car.velocity.length();
    let race = game.race.as_mut().unwrap();
    let k = race.player.unwrap();
    let distance = race.racers[k].distance;
    let other = 1 - k;
    race.racers[other].put(&game.track, s + 60.0, d);
    race.racers[other].car.roll(speed * 0.4);
    (race.racers[other].s, race.racers[other].d, race.racers[other].distance) = (s + 60.0, d, distance + 60.0);
    let seen = race.held_up(&game.track);
    race.racers[k].pitting = false;
    let should = race.held_up(&game.track);
    race.racers[k].pitting = true;
    assert_eq!(seen, should);
}

#[test]
fn a_called_stop_survives_the_switch() {
    let mut lost = Vec::new();
    for track in ["spielberg", "monza", "silverstone"] {
        for at in [-160.0f32, -100.0, -50.0, 20.0, 45.0] {
            for on in [true, false] {
                let aids = Aids { pits: true, ..EXPERT };
                let (mut game, mut person) = begin(track, 1, Aids { auto: !on, ..aids });
                let lane = game.track.lane.unwrap();
                assert!(drive(&mut game, &mut person, false, 60.0, |own| own.distance > 300.0));
                game.race.as_mut().unwrap().call(Some(Compound::Medium));
                assert!(drive(&mut game, &mut person, false, 200.0, |own| { let along = lane.along(own.s); own.distance > 1000.0 && along > at && along < at + 30.0 }));
                game.set_aids(Aids { auto: on, ..aids });
                let from = own(&game).distance;
                drive(&mut game, &mut person, false, 90.0, |own| own.distance > from + 1500.0);
                let o = own(&game);
                if o.stops == 0 { lost.push((track, at, on)); }
            }
        }
    }
    assert!(lost.is_empty());
}
