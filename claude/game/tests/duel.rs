use apex::game::Game;
use apex::profile::{Duel, Outcome, Profile};
use apex::track::Track;

fn raced(foe: usize, beaten: Option<bool>) -> Outcome {
    Outcome { circuit: "monza".into(), place: 5, from: 0, of: 20, best: None, level: 60.0, laps: 5, beaten, pace: None, carried: true, late: false, foe: Some(foe) }
}

#[test]
fn a_duel_lasts_until_one_of_the_two_has_won_three_times() {
    let mut profile = Profile::default();
    assert_eq!(profile.opponent(), None);
    for (beaten, score) in [(true, (1, 0)), (false, (1, 1)), (true, (2, 1))] {
        profile.finish(&raced(9, Some(beaten)), false);
        assert_eq!(profile.duel, Some(Duel { foe: 9, won: score.0, lost: score.1 }));
        assert_eq!((profile.opponent(), profile.prize), (Some(9), 0));
    }
    let before = profile.wallet.credits;
    profile.finish(&raced(9, Some(true)), false);
    assert!(profile.duel.unwrap().is_decided());
    assert_eq!((profile.duels, profile.opponent()), (1, None));
    assert!(profile.prize > 0);
    assert_eq!(profile.wallet.credits - before, Profile::reward(&raced(9, Some(true)), false) + profile.prize);
    profile.finish(&raced(14, Some(false)), false);
    assert_eq!((profile.duel, profile.prize), (Some(Duel { foe: 14, won: 0, lost: 1 }), 0));
}

#[test]
fn only_a_race_that_was_finished_against_the_same_rival_counts() {
    let mut profile = Profile::default();
    profile.finish(&raced(9, Some(true)), false);
    profile.finish(&raced(9, None), false);
    profile.finish(&raced(4, Some(true)), false);
    assert_eq!(profile.duel, Some(Duel { foe: 9, won: 1, lost: 0 }));
}

#[test]
fn a_lost_duel_pays_nothing_and_brings_a_new_rival() {
    let mut profile = Profile::default();
    (0..3).for_each(|_| {
        profile.finish(&raced(9, Some(false)), false);
    });
    assert_eq!((profile.duels, profile.prize, profile.opponent()), (0, 0, None));
}

#[test]
fn the_rival_of_the_duel_comes_back_whatever_the_field() {
    let track = Track::aurora();
    for (cars, seed) in [(2, 1), (6, 2), (20, 3), (22, 4)] {
        for foe in [0, 9, 21] {
            let mut game = Game::on(track.clone(), None);
            (game.team, game.driver) = (3, 1);
            game.duel = Some(Duel { foe, won: 1, lost: 1 });
            game.begin(cars, 60.0, 3, seed, seed % 2 == 0);
            let nemesis = game.race.as_ref().unwrap().nemesis().unwrap();
            assert_eq!(game.foe(), Some(foe), "{cars} {seed}");
            assert_eq!(game.seat(nemesis), (foe / 2, foe % 2));
            let mut seats: Vec<(usize, usize)> = (0..cars).map(|k| game.seat(k)).collect();
            seats.sort();
            seats.dedup();
            assert_eq!(seats.len(), cars);
            let own = game.race.as_ref().unwrap().player.unwrap();
            assert_eq!(game.seat(own), (3, 1));
        }
    }
}

#[test]
fn a_duel_with_the_own_seat_is_left_alone() {
    let mut game = Game::on(Track::aurora(), None);
    (game.team, game.driver) = (3, 1);
    game.duel = Some(Duel { foe: 7, won: 1, lost: 1 });
    game.begin(8, 60.0, 3, 1, false);
    let own = game.race.as_ref().unwrap().player.unwrap();
    assert_eq!(game.seat(own), (3, 1));
    assert_ne!(game.foe(), Some(7));
}
