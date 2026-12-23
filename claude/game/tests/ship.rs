use apex::assets::{self, SURFACES};
use apex::desktop;
use apex::light::times;
use apex::render::Quality;
use apex::ship;
use apex::store::Store;
use apex::teams::Season;
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

fn empty(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("apex_ship_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn full() -> Vec<String> {
    ship::files(&Season::load().unwrap().teams, &[Quality::named("high").body_cell]).unwrap()
}

#[test]
fn the_list_holds_every_team_sky_and_surface_once() {
    let files = full();
    let unique: BTreeSet<_> = files.iter().collect();
    assert_eq!(unique.len(), files.len());
    let count = |start: &str| files.iter().filter(|name| name.starts_with(start)).count();
    assert_eq!(count("cache/body_"), 11);
    assert_eq!(count("cache/simpler_cockpit_"), 3);
    assert_eq!(count("cache/simpler_"), 11 + 4 + 3);
    assert_eq!(count("cache/surface_"), SURFACES.len());
    assert_eq!(count("livery/"), 11 * 4);
    assert_eq!(count("font_"), 6);
    assert_eq!((count("people/"), count("cache/people_")), (1, 1));
    for time in times() {
        assert!(unique.contains(&time.sky), "{}", time.sky);
    }
}

#[test]
fn source_pictures_already_covered_by_a_cache_stay_home() {
    for name in full() {
        assert!(!name.ends_with(".jpg") && !name.contains("source") && !name.contains("plain"), "{name}");
    }
}

#[test]
fn everything_that_is_not_built_is_present() {
    for name in full().iter().filter(|name| !name.starts_with("cache/")) {
        assert!(assets::folder().join(name).is_file(), "{name}");
    }
}

#[test]
fn a_second_quality_adds_only_its_own_bodies() {
    let teams = Season::load().unwrap().teams;
    let both = ship::files(&teams, &[0.0075, 0.011]).unwrap();
    assert_eq!(both.len(), full().len() + 2 * teams.len());
}

#[test]
fn preparing_an_empty_folder_writes_exactly_the_listed_models() {
    let folder = empty("models");
    let teams = &Season::load().unwrap().teams[..1];
    ship::build(&folder, teams, &[0.05]).unwrap();
    let made: BTreeSet<String> = fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    let listed: BTreeSet<String> = ship::models(teams, &[0.05]).unwrap().into_iter().collect();
    fs::remove_dir_all(&folder).unwrap();
    assert_eq!(made, listed);
}

#[test]
fn a_game_run_without_its_assets_says_how_to_unpack_it() {
    let folder = empty("bare");
    let reason = assets::check(&folder).unwrap_err();
    assert!(reason.contains("압축") && reason.contains(&folder.display().to_string()), "{reason}");
    fs::write(folder.join("sky.hdr"), "x").unwrap();
    assert_eq!(assets::check(&folder), Ok(()));
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_failure_names_the_reason_and_the_record() {
    let text = desktop::message("그래픽 카드를 찾지 못했습니다", Some(&PathBuf::from("somewhere/log.txt")));
    assert!(text.contains("그래픽 카드를 찾지 못했습니다") && text.contains("log.txt"), "{text}");
    assert!(!desktop::message("이유", None).contains("기록"));
}

#[test]
fn the_record_sits_beside_the_settings() {
    let folder = empty("store").join("deep");
    assert_eq!(Store::at(folder.clone()).folder(), folder);
    let path = desktop::record(&folder).unwrap().1;
    assert!(path.starts_with(&folder) && path.is_file());
    fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}
