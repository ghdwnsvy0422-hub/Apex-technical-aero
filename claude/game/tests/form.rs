use apex::profile::{followed, goal, Outcome, Profile};
use apex::race::SPREAD;

fn outcome(place: usize, pace: f32) -> Outcome {
    Outcome { circuit: "monza".into(), place, from: 5, of: 8, best: None, level: 40.0, laps: 5, beaten: None, pace: Some(pace), carried: false, late: false, foe: None }
}

#[test]
fn rivals_come_down_to_a_driver_who_keeps_finishing_at_the_back() {
    let mut level = 60.0;
    for _ in 0..12 {
        let place = if level - SPREAD * 3.5 > 22.0 { 8 } else { 4 };
        let next = followed(level, &outcome(place, 20.0));
        assert!(next <= level && level - next <= 6.0, "{level} to {next}");
        level = next;
    }
    assert!((18.0..28.0).contains(&level), "{level}");
    assert_eq!(followed(level, &outcome(4, 20.0)), level, "a race in the middle changes nothing");
}

#[test]
fn a_good_setup_is_not_taken_back_at_once() {
    assert_eq!(followed(40.0, &outcome(2, 60.0)), 40.0);
    let won = followed(40.0, &outcome(1, 60.0));
    assert!(won > 40.0 && won <= 43.0, "{won}");
    assert_eq!(followed(40.0, &outcome(1, 30.0)), 40.0, "a lucky win does not make it harder");
}

#[test]
fn reaching_the_goal_never_makes_the_rivals_easier() {
    for (circuit, from, place, of) in [("monza", 8, 6, 8), ("monza", 22, 17, 22), ("shanghai", 8, 7, 8)] {
        for pace in [Some(45.0), Some(10.0), None] {
            let done = Outcome { circuit: circuit.into(), from, of, pace, ..outcome(place, 0.0) };
            assert_eq!((done.has_reached(), followed(40.0, &done)), (Some(true), 40.0), "{circuit} {from} to {place}, {pace:?}");
        }
    }
    let last = Outcome { circuit: "monaco".into(), from: 2, of: 2, ..outcome(2, 10.0) };
    assert!(last.has_reached() == Some(false) && followed(40.0, &last) < 40.0, "the last place is never the goal");
}

#[test]
fn a_fast_driver_who_crashed_gets_only_a_little_relief() {
    let next = followed(40.0, &outcome(8, 55.0));
    assert!((38.0..40.0).contains(&next), "{next}");
}

#[test]
fn a_level_that_moved_by_single_points_is_kept_when_the_game_is_opened_again() {
    use apex::menu::Settings;
    for level in [13.0, 58.0, 63.0] {
        assert_eq!(Settings { level, ..Settings::default() }.sane().level, level);
    }
}

#[test]
fn where_passing_is_rare_the_goal_is_to_hold_the_place_and_the_rivals_do_not_ease_for_it() {
    assert_eq!([1, 2, 5, 8, 22].map(|from| goal("monaco", from, 22)), [1, 2, 5, 7, 20]);
    let there = |place, pace| Outcome { circuit: "monaco".into(), ..outcome(place, pace) };
    assert_eq!(there(5, 40.0).has_reached(), Some(true));
    assert_eq!(followed(40.0, &there(8, 45.0)), 40.0, "stuck behind slower cars");
    let slow = followed(40.0, &there(8, 10.0));
    assert!(slow < 40.0, "{slow}");
    assert_eq!(slow, followed(40.0, &outcome(8, 10.0)), "really slow counts everywhere");
}

#[test]
fn a_driver_at_the_back_without_one_clean_lap_is_helped_too() {
    let lost = |place| Outcome { pace: None, ..outcome(place, 0.0) };
    let next = followed(40.0, &lost(8));
    assert!((34.0..=38.0).contains(&next), "{next}");
    assert_eq!(followed(40.0, &lost(4)), 40.0);
    assert_eq!(followed(40.0, &lost(1)), 40.0, "nothing shows that it was too easy");
    assert_eq!(followed(40.0, &Outcome { carried: true, ..lost(8) }), 40.0);
    assert!(followed(40.0, &Outcome { circuit: "monaco".into(), ..lost(8) }) < 40.0);
}

#[test]
fn where_few_cars_pass_the_goal_asks_for_less() {
    for circuit in ["shanghai", "mexico", "madrid", "austin", "silverstone"] {
        assert_eq!([1, 2, 5, 8, 22].map(|from| goal(circuit, from, 22)), [1, 1, 4, 7, 19], "{circuit}");
    }
    for (circuit, _) in apex::course::BUNDLED {
        assert_eq!(apex::profile::passing(circuit).is_some(), goal(circuit, 8, 22) > goal("monza", 8, 22), "{circuit}: the race page says so");
    }
}

#[test]
fn an_automatic_race_changes_nothing() {
    assert_eq!(followed(40.0, &Outcome { carried: true, ..outcome(8, 10.0) }), 40.0);
    assert_eq!(followed(40.0, &Outcome { of: 1, ..outcome(1, 80.0) }), 40.0);
    assert!(followed(1.0, &outcome(8, 0.0)) >= 0.0 && followed(99.5, &outcome(1, 100.0)) <= 100.0);
}

#[test]
fn the_goal_lies_a_little_ahead_of_the_place_on_the_grid_and_pays() {
    assert_eq!([1, 2, 3, 5, 8, 22].map(|from| goal("monza", from, 22)), [1, 1, 2, 4, 6, 17]);
    let paid = |place| Profile::reward(&outcome(place, 40.0), true);
    let step = paid(6) - paid(7);
    assert!(paid(4) - paid(5) > step + 15, "reaching the goal is worth more than a place");
    assert_eq!(paid(3) - paid(4), step);
}

#[test]
fn the_words_about_a_narrow_circuit_promise_no_more_than_the_goal() {
    assert!(!apex::profile::passing("monaco").unwrap().contains("지키면"));
}

#[test]
fn a_driver_who_keeps_winning_meets_their_match_within_a_few_races() {
    use apex::profile::chased;
    assert_eq!(chased(15.0, &outcome(1, 45.0), 1), followed(15.0, &outcome(1, 45.0)), "one win may be a good setup");
    let mut profile = Profile::default();
    let (mut level, mut lonely) = (15.0, 0);
    for _ in 0..8 {
        let place = if level < 45.0 { 1 } else { 3 };
        lonely += (level < 38.0) as usize;
        let done = outcome(place, 45.0);
        let run = profile.streak(&done);
        let next = chased(level, &done, run);
        assert!(next - level <= 12.0, "{level} to {next}");
        level = next;
    }
    assert!(lonely <= 4 && (40.0..60.0).contains(&level), "{lonely} lonely wins, {level}");
    assert_eq!(profile.streak(&outcome(2, 45.0)), 0);
}

#[test]
fn someone_who_keeps_finishing_low_against_easy_rivals_is_told_about_the_steering_aid() {
    let mut profile = Profile::default();
    let told: Vec<bool> = [(5, 15.0), (7, 9.0), (6, 3.0), (3, 0.0), (8, 0.0), (8, 0.0)].into_iter().map(|(place, level)| {
        let done = outcome(place, 0.0);
        profile.streak(&done);
        profile.is_struggling(level)
    }).collect();
    assert_eq!(told, [false, true, true, false, false, true]);
    assert!(!profile.is_struggling(40.0), "strong rivals are a reason of their own");
}
