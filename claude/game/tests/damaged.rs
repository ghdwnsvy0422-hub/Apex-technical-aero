use apex::game::Game;
use apex::pads::{Binding, Devices, Part, Signal};
use apex::phantom::Reference;
use apex::profile::Profile;
use apex::store::Store;
use apex::track::Track;
use std::path::PathBuf;

fn home(name: &str) -> (PathBuf, Store) {
    let folder = std::env::temp_dir().join(format!("apex_damaged_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    (folder.clone(), Store::at(folder))
}

#[test]
fn a_huge_number_in_the_wheel_file_never_reaches_the_steering() {
    let (folder, store) = home("wheel");
    let range = |code: u32, rest: &str, full: &str| format!(r#"{{"source":{{"device":"w","code":{code}}},"rest":{rest},"full":{full}}}"#);
    let text = format!(r#"{{"left":{},"throttle":{},"brake":{},"view":null,"reset":null}}"#, range(0, "1e39", "-0.5"), range(1, "-1.0", "1.0"), range(2, "-1.0", "1.0"));
    std::fs::write(folder.join("controller.json"), text).unwrap();
    let binding: Option<Binding> = store.load("controller.json").unwrap();
    let mut devices = Devices::new(binding);
    devices.apply(Signal::Connected { device: 0, key: "w".into(), name: "wheel".into(), standard: false });
    devices.apply(Signal::Axis { device: 0, code: 1, value: 1.0, part: Part::Other });
    let mut game = Game::on(Track::named("spielberg").unwrap(), None);
    for _ in 0..600 {
        game.advance(devices.controls().unwrap_or_default(), 1.0 / 60.0);
    }
    assert!(devices.controls().is_none_or(|controls| controls.steer.is_finite()));
}

#[test]
fn a_negative_lap_in_the_ghost_file_does_not_stop_new_bests() {
    let (folder, store) = home("lap");
    let track = Track::named("spielberg").unwrap();
    std::fs::write(folder.join("lap_spielberg.json"), format!(r#"{{"length":{},"marks":[0.0,1.0,-5.0],"trail":[],"wheels":[]}}"#, track.length)).unwrap();
    let known: Option<Reference> = store.load("lap_spielberg.json").unwrap();
    let mut game = Game::on(track, None);
    game.autopilot = false;
    game.recall(known.unwrap());
    let length = game.track.length;
    let mut s = length - 12.0;
    for _ in 0..(200 * 240) {
        s += 60.0 / 240.0;
        game.timer.advance(s.rem_euclid(length), length, 1.0 / 240.0);
    }
    assert_eq!(game.timer.goal(), game.timer.best);
}

#[test]
fn a_second_damaged_file_keeps_the_first_one() {
    let (folder, store) = home("twice");
    std::fs::write(folder.join("profile.json"), r#"{"races": 57, "wallet": {"credits": 9000}, "rating"#).unwrap();
    let first = Profile::load(&store);
    first.save(&store).unwrap();
    std::fs::write(folder.join("profile.json"), "x").unwrap();
    let _ = Profile::load(&store);
    let mut left: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|e| { let e = e.unwrap(); (e.file_name().into_string().unwrap(), std::fs::read_to_string(e.path()).unwrap().chars().take(30).collect::<String>()) }).collect();
    left.sort();
    assert!(left.iter().any(|(_, text)| text.contains("57")), "the 57 races are gone");
}

#[test]
fn an_impossible_lap_in_the_profile_gives_way_to_a_real_one() {
    let (folder, store) = home("numbers");
    std::fs::write(folder.join("profile.json"), r#"{"circuits":{"spielberg":{"races":3,"lap":-3.0,"place":1}}}"#).unwrap();
    let mut profile = Profile::load(&store);
    assert!(profile.lap("spielberg", 70.0));
    assert_eq!(profile.circuits["spielberg"].lap, Some(70.0));
}
