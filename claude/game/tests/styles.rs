use apex::game::Game;
use apex::race::{Phase, Race};
use apex::radio::Radio;
use apex::rival::Course;
use apex::setup::{proven, Setup};
use apex::style::Style;
use apex::teams::Season;
use apex::track::Track;

const FRAME: f32 = 1.0 / 60.0;

#[test]
fn every_style_trades_one_thing_for_another_and_stays_close() {
    for name in ["zandvoort", "suzuka", "budapest", "monza"] {
        let course = Course::new(&Track::named(name).unwrap());
        let right = proven(name).unwrap();
        let of = |style: Style| course.forecast(&style.on(right).tune(), 60.0);
        let even = of(Style::Even);
        assert_eq!(Style::Even.on(right), right);
        for style in Style::ALL {
            let told = of(style);
            assert!(told.lap - even.lap < 0.35, "{name} {style:?} {}", told.lap - even.lap);
        }
        let (straights, bends) = (of(Style::Straights), of(Style::Bends));
        assert!(straights.straights <= bends.straights - 0.08 && bends.bends <= straights.bends - 0.08, "{name} {straights:?} {bends:?}");
        assert!(of(Style::Tyres).used <= even.used && Style::Attack.on(right).tune().surge > 2.0, "{name}");
        assert_eq!(Style::Tyres.on(right).sane(), Style::Tyres.on(right));
    }
}

#[test]
fn the_teams_do_not_all_build_the_same_car() {
    let teams = Season::load().unwrap().teams;
    for style in Style::ALL {
        let count = teams.iter().filter(|team| team.style == style).count();
        assert!((1..=4).contains(&count), "{style:?} {count}");
    }
    let mut game = Game::on(Track::named("zandvoort").unwrap(), None);
    game.begin(12, 60.0, 3, 5, false);
    let styles = |game: &Game| {
        let race = game.race.as_ref().unwrap();
        let player = race.player.unwrap();
        for k in (0..race.racers.len()).filter(|k| *k != player) {
            assert_eq!(race.style(k), teams[game.seat(k).0].style);
            let load = race.racers[k].car.tune.downforce;
            let even = proven("zandvoort").unwrap().tune().downforce;
            match race.style(k) {
                Style::Straights => assert!(load < even - 0.02),
                Style::Bends => assert!(load > even + 0.02),
                _ => assert_eq!(load, even),
            }
        }
        (0..race.racers.len()).map(|k| race.style(k)).collect::<Vec<_>>()
    };
    let first = styles(&game);
    let again = game.race.as_ref().unwrap().again(&game.track, 60.0);
    assert_eq!((0..12).map(|k| again.style(k)).collect::<Vec<_>>(), first);
    game.begin(12, 60.0, 3, 5, true);
    assert_eq!(styles(&game), first);
}

#[test]
fn no_style_decides_the_race_by_itself() {
    let track = Track::named("zandvoort").unwrap();
    let mut race = Race::new(&track, 10, None, 60.0, 3, 9);
    let laps = |race: &Race| race.racers.iter().map(|racer| racer.rival.as_ref().unwrap().pace.lap).collect::<Vec<f32>>();
    let before = laps(&race);
    race.lean(&track, &(0..10).map(|k| Style::ALL[k % 5]).collect::<Vec<_>>());
    let paces: Vec<f32> = laps(&race).iter().zip(&before).map(|(after, before)| after - before).collect();
    println!("{paces:?}");
    assert!(paces.iter().all(|extra| extra.abs() < 0.4), "{paces:?}");
}

#[test]
fn the_engineer_introduces_the_rival_on_the_grid() {
    let mut game = Game::on(Track::named("zandvoort").unwrap(), None);
    game.begin(12, 60.0, 3, 5, false);
    let race = game.race.as_ref().unwrap();
    let rival = race.nemesis().unwrap();
    let (code, style) = (game.code(rival), race.style(rival));
    let aim = apex::profile::goal("zandvoort", race.lined_up(race.player.unwrap()), race.racers.len());
    let mut radio = Radio::default();
    let mut words = Vec::new();
    for _ in 0..60 * 12 {
        assert_eq!(game.race.as_ref().unwrap().phase(), Phase::Grid);
        if radio.listen(&game, FRAME) {
            words.push(radio.message().unwrap().text.clone());
        }
        game.advance(Default::default(), FRAME);
    }
    assert_eq!(words, vec![format!("오늘 목표는 {aim}위입니다. 라이벌은 {code}. {}", style.strength())]);
    assert_eq!(Setup::default(), Style::Even.on(Setup::default()));
}
