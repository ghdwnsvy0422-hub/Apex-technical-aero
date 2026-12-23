use apex::game::Game;
use apex::hud::clock;
use apex::race::{Flag, Phase, Race};
use apex::rules::{Verdict, PENALTY};
use apex::sim::{Controls, TICK};
use apex::track::Track;

const CIRCUITS: [&str; 4] = ["monza", "monaco", "spa", "bahrain"];

fn broken_down(track: &Track, cars: usize, player: Option<usize>, laps: u32, seed: u32, at: f32) -> Race {
    let mut race = Race::new(track, cars, player, 60.0, laps, seed);
    race.break_down(2, track.length * at);
    race
}

#[test]
fn a_broken_car_parks_off_the_line_and_is_taken_away() {
    std::thread::scope(|scope| {
        for id in CIRCUITS {
            scope.spawn(move || {
                let track = Track::named(id).unwrap();
                let mut race = broken_down(&track, 8, None, 4, 3, 1.3);
                let mut lowest = f32::MAX;
                let mut slowed = 0.0;
                while race.phase() != Phase::Over {
                    race.step(&track, Controls::default());
                    if race.neutral().is_some() {
                        slowed += TICK;
                        lowest = lowest.min(race.racers[2].car.velocity.length());
                    }
                }
                let car = &race.racers[2];
                println!("{id} slowed for {slowed:.1} s, d {:.1} of {:.1}, order {:?}", car.d, track.half_width, race.order());
                assert!(car.retired && car.finish.is_none() && lowest < 1.0, "{id} {lowest}");
                assert!(car.d.abs() > track.half_width - 2.2, "{id} parked at {}", car.d);
                assert!((30.0..70.0).contains(&slowed), "{id} {slowed}");
                assert_eq!(race.order()[7], 2, "{id}");
                assert!(race.racers.iter().enumerate().all(|(k, racer)| k == 2 || racer.finish.is_some()), "{id}");
                assert!(race.racers.iter().all(|racer| racer.conduct.penalty < 6.0), "{id} {:?}", race.racers.iter().map(|racer| racer.conduct.penalty).collect::<Vec<_>>());
            });
        }
    });
}

#[test]
fn everyone_slows_down_together_while_the_race_is_neutral() {
    let track = Track::named("bahrain").unwrap();
    let mut race = broken_down(&track, 8, None, 4, 3, 1.3);
    let mut worst = 0.0f32;
    let mut since = 0.0;
    while race.phase() != Phase::Over {
        race.step(&track, Controls::default());
        since = if race.neutral().is_some() { since + TICK } else { 0.0 };
        if since > 7.0 {
            for racer in race.racers.iter().filter(|racer| !racer.retired && !racer.pitting && racer.finish.is_none()) {
                worst = worst.max(racer.car.velocity.length() / race.allowed(racer.s).unwrap());
            }
        }
    }
    assert!(worst < 1.12, "{worst}");
}

#[test]
fn a_driver_who_ignores_the_slow_speed_is_penalised_once_and_a_careful_one_is_not() {
    let track = Track::named("bahrain").unwrap();
    for careful in [false, true] {
        let mut race = broken_down(&track, 4, Some(0), 4, 3, 1.3);
        let pace = apex::rival::Pace::new(&track, 90.0);
        let mut driver = apex::rival::Rival::new(std::sync::Arc::new(pace), 1);
        let (mut seen, mut verdicts) = (0.0, 0);
        while race.phase() != Phase::Over && (seen == 0.0 || race.neutral().is_some()) {
            let mut controls = driver.alone(&race.racers[0].car, &track);
            if let Some(limit) = race.allowed(race.racers[0].s).filter(|_| careful) {
                if race.racers[0].car.velocity.length() > limit * 0.98 {
                    (controls.throttle, controls.brake) = (0.0, 0.5);
                }
            }
            let before = race.racers[0].conduct.penalty;
            race.step(&track, controls);
            seen += if race.neutral().is_some() { TICK } else { 0.0 };
            if race.racers[0].conduct.penalty > before {
                assert_eq!(race.racers[0].conduct.last.unwrap().0, Verdict::TooFast);
                verdicts += 1;
            }
        }
        assert!(seen > 20.0);
        assert_eq!(race.racers[0].conduct.penalty, if careful { 0.0 } else { PENALTY }, "{careful} {verdicts}");
    }
}

#[test]
fn rivals_use_the_slow_laps_to_stop() {
    let track = Track::named("bahrain").unwrap();
    let stops = |broken: bool| {
        (1..4)
            .map(|seed| {
                let mut race = Race::new(&track, 10, None, 60.0, 6, seed);
                if broken {
                    race.break_down(2, track.length * 1.7);
                }
                let mut early = 0;
                while race.racers.iter().filter(|racer| !racer.retired).any(|racer| racer.distance < track.length * 2.3) {
                    race.step(&track, Controls::default());
                }
                early += race.racers.iter().map(|racer| racer.stops).sum::<u32>();
                early
            })
            .sum::<u32>()
    };
    let (usual, slowed) = (stops(false), stops(true));
    assert!(slowed > usual, "{slowed} stops with a neutral race and {usual} without");
}

#[test]
fn some_races_are_eventful_but_most_are_not_and_the_player_never_breaks_down() {
    let track = Track::aurora();
    let mut eventful = 0;
    for seed in 0..40 {
        let mut race = Race::new(&track, 8, Some(7), 60.0, 5, seed);
        race.tempt_fate();
        if let Some((racer, at)) = race.fate() {
            eventful += 1;
            assert!(racer != 7 && Some(racer) != race.nemesis());
            assert!((track.length..track.length * 3.8).contains(&at), "{at}");
        }
        let mut short = Race::new(&track, 8, Some(7), 60.0, 3, seed);
        short.tempt_fate();
        assert_eq!(short.fate(), None);
    }
    assert!((8..=20).contains(&eventful), "{eventful}");
}

#[test]
fn the_board_shows_the_slow_speed_and_the_car_that_is_out() {
    let mut game = Game::on(Track::named("bahrain").unwrap(), None);
    game.autopilot = true;
    game.line_up(6, 60.0, 4, 3);
    let far = game.track.length * 1.1;
    game.race.as_mut().unwrap().break_down(1, far);
    let mut seen = false;
    let mut cars = 7;
    for _ in 0..(400.0 * 60.0) as usize {
        game.advance(Controls::default(), 1.0 / 60.0);
        let board = game.board().unwrap();
        if board.flag == Some(Flag::Virtual) {
            seen = true;
            assert!(board.allowed.is_some_and(|limit| limit > 5.0 && limit < 100.0));
        }
        if seen && board.flag != Some(Flag::Virtual) {
            assert_eq!(board.rows.iter().filter(|row| row.out).count(), 1);
            assert!(board.rows[5].out);
            cars = game.views().iter().filter(|view| !view.ghost).count();
            break;
        }
    }
    assert!(seen, "no neutral race by {}", clock(game.time));
    assert_eq!(cars, 5);
}
