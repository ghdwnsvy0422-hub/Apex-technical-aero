use apex::update::{self, Begin, News, Part, Parts};
use flate2::{write::GzEncoder, Compression};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

type Feed = HashMap<String, Vec<u8>>;

fn home(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("apex update {name} {}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("assets/songs")).unwrap();
    folder
}

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

fn part(path: &str, bytes: &[u8], sent: bool) -> Part {
    Part { path: path.into(), sha: sha(bytes), size: bytes.len() as u64, pack: sent.then(|| format!("{}.gz", &sha(bytes)[..16])) }
}

fn install(folder: &Path, number: u64, files: &[(&str, &[u8])]) {
    files.iter().for_each(|(path, bytes)| fs::write(folder.join(path), bytes).unwrap());
    Parts { number, refused: 0, parts: files.iter().map(|(path, bytes)| part(path, bytes, false)).collect() }.keep(folder).unwrap();
}

fn publish(number: u64, files: &[(&str, &[u8], bool)]) -> (News, Feed) {
    let packed = |bytes: &[u8]| {
        let mut pack = GzEncoder::new(Vec::new(), Compression::fast());
        pack.write_all(bytes).unwrap();
        pack.finish().unwrap()
    };
    let parts: Vec<Part> = files.iter().map(|(path, bytes, sent)| part(path, bytes, *sent)).collect();
    let feed = parts.iter().zip(files).filter_map(|(part, (_, bytes, _))| Some((part.pack.clone()?, packed(bytes)))).collect();
    (News { number, whole: "https://example.com/whole".into(), parts }, feed)
}

fn reach(feed: &Feed) -> impl Fn(&str) -> Result<Box<dyn Read>, String> + '_ {
    |name| feed.get(name).map(|bytes| Box::new(Cursor::new(bytes.clone())) as Box<dyn Read>).ok_or(format!("{name} is not there"))
}

fn text(folder: &Path, path: &str) -> String {
    fs::read_to_string(folder.join(path)).unwrap()
}

#[test]
fn only_what_changed_is_fetched_and_it_takes_effect_at_the_next_start() {
    let folder = home("changed");
    install(&folder, 1, &[("Apex.exe", b"old game"), ("assets/sky.hdr", b"sky")]);
    let (news, feed) = publish(2, &[("Apex.exe", b"new game", true), ("assets/sky.hdr", b"sky", false), ("assets/songs/monza.ogg", b"song", true)]);
    let mut seen = 0.0;
    assert_eq!(update::fetch(&folder, &news, &reach(&feed), &mut |share| seen = share), Ok(true));
    assert_eq!(seen, 1.0);
    assert_eq!(text(&folder, "Apex.exe"), "old game");
    assert_eq!(update::begin(&folder), Begin::Again);
    assert_eq!((text(&folder, "Apex.exe"), text(&folder, "assets/songs/monza.ogg")), ("new game".into(), "song".into()));
    assert_eq!(update::begin(&folder), Begin::Prove);
    update::settle(&folder);
    assert_eq!(update::begin(&folder), Begin::Go);
    assert_eq!(Parts::of(&folder).unwrap().number, 2);
    assert_eq!(update::fetch(&folder, &news, &reach(&feed), &mut |_| ()), Ok(false));
}

#[test]
fn a_version_that_never_comes_up_is_taken_back_and_not_fetched_again() {
    let folder = home("back");
    install(&folder, 1, &[("Apex.exe", b"old game")]);
    let (news, feed) = publish(2, &[("Apex.exe", b"broken game", true), ("assets/songs/monza.ogg", b"song", true)]);
    update::fetch(&folder, &news, &reach(&feed), &mut |_| ()).unwrap();
    assert_eq!(update::begin(&folder), Begin::Again);
    let starts = (0..10).take_while(|_| update::begin(&folder) == Begin::Prove).count();
    assert_eq!(starts, 3);
    assert_eq!(text(&folder, "Apex.exe"), "old game");
    assert!(!folder.join("assets/songs/monza.ogg").exists());
    assert_eq!(update::begin(&folder), Begin::Go);
    assert_eq!(update::fetch(&folder, &news, &reach(&feed), &mut |_| ()), Ok(false));
    let (later, feed) = publish(3, &[("Apex.exe", b"mended game", true)]);
    assert_eq!(update::fetch(&folder, &later, &reach(&feed), &mut |_| ()), Ok(true));
}

#[test]
fn a_damaged_or_cut_off_download_changes_nothing() {
    let folder = home("damaged");
    install(&folder, 1, &[("Apex.exe", b"old game")]);
    let (news, mut feed) = publish(2, &[("Apex.exe", b"new game", true)]);
    let (_, other) = publish(2, &[("Apex.exe", b"bad game", true)]);
    let name = news.parts[0].pack.clone().unwrap();
    feed.insert(name.clone(), other.into_values().next().unwrap());
    assert!(update::fetch(&folder, &news, &reach(&feed), &mut |_| ()).is_err());
    feed.remove(&name);
    assert!(update::fetch(&folder, &news, &reach(&feed), &mut |_| ()).is_err());
    assert_eq!(update::begin(&folder), Begin::Go);
    assert_eq!(text(&folder, "Apex.exe"), "old game");
}

#[test]
fn a_change_that_may_not_be_published_asks_for_the_whole_game() {
    let folder = home("whole");
    install(&folder, 1, &[("Apex.exe", b"old game"), ("assets/logos.png", b"logos")]);
    let (news, feed) = publish(2, &[("Apex.exe", b"new game", true), ("assets/logos.png", b"new logos", false)]);
    let told = update::fetch(&folder, &news, &reach(&feed), &mut |_| ()).unwrap_err();
    assert!(told.contains("https://example.com/whole"), "{told}");
    assert_eq!(update::begin(&folder), Begin::Go);
    assert_eq!(text(&folder, "Apex.exe"), "old game");
}

#[test]
fn nothing_is_written_outside_the_game_folder() {
    for path in ["../evil.exe", "/evil.exe", "C:\\evil.exe", "assets/../../evil.exe", "assets\\..\\..\\evil.exe", ""] {
        let folder = home("outside");
        install(&folder, 1, &[("Apex.exe", b"old game")]);
        let (news, feed) = publish(2, &[(path, b"evil", true)]);
        assert!(update::fetch(&folder, &news, &reach(&feed), &mut |_| ()).is_err(), "{path}");
    }
}

#[test]
fn a_folder_without_a_list_of_parts_is_left_alone() {
    let folder = home("plain");
    let (news, feed) = publish(2, &[("Apex.exe", b"new game", true)]);
    assert_eq!(update::begin(&folder), Begin::Go);
    assert_eq!(update::fetch(&folder, &news, &reach(&feed), &mut |_| ()), Ok(false));
    assert!(!folder.join("Apex.exe").exists());
}

#[test]
fn a_file_that_is_held_for_a_moment_does_not_rule_a_version_out() {
    let folder = home("held");
    install(&folder, 1, &[("Apex.exe", b"old game")]);
    let (news, feed) = publish(2, &[("Apex.exe", b"new game", true), ("assets/more/dusk.hdr", b"dusk", true)]);
    assert_eq!(update::fetch(&folder, &news, &reach(&feed), &mut |_| ()), Ok(true));
    fs::write(folder.join("assets/more"), "in the way").unwrap();
    assert_eq!(update::begin(&folder), Begin::Go);
    assert_eq!(text(&folder, "Apex.exe"), "old game");
    fs::remove_file(folder.join("assets/more")).unwrap();
    assert_eq!(update::fetch(&folder, &news, &reach(&feed), &mut |_| ()), Ok(true), "it is offered again");
    assert_eq!(update::begin(&folder), Begin::Again);
    assert_eq!((text(&folder, "Apex.exe"), text(&folder, "assets/more/dusk.hdr")), ("new game".into(), "dusk".into()));
}

#[test]
fn a_version_fetched_while_the_last_one_proves_itself_is_kept() {
    let folder = home("chained");
    install(&folder, 1, &[("Apex.exe", b"one")]);
    let (second, feed) = publish(2, &[("Apex.exe", b"two", true)]);
    update::fetch(&folder, &second, &reach(&feed), &mut |_| ()).unwrap();
    assert_eq!((update::begin(&folder), update::begin(&folder)), (Begin::Again, Begin::Prove));
    let (third, feed) = publish(3, &[("Apex.exe", b"three", true)]);
    assert_eq!(update::fetch(&folder, &third, &reach(&feed), &mut |_| ()), Ok(true));
    update::settle(&folder);
    assert_eq!(update::begin(&folder), Begin::Again);
    assert_eq!((text(&folder, "Apex.exe"), Parts::of(&folder).unwrap().number), ("three".into(), 3));
}

#[test]
fn two_broken_versions_in_a_row_still_lead_back_to_the_one_that_worked() {
    let folder = home("twice");
    install(&folder, 1, &[("Apex.exe", b"one"), ("assets/a.png", b"a")]);
    let (second, feed) = publish(2, &[("Apex.exe", b"two", true), ("assets/a.png", b"b", true)]);
    update::fetch(&folder, &second, &reach(&feed), &mut |_| ()).unwrap();
    assert_eq!((update::begin(&folder), update::begin(&folder)), (Begin::Again, Begin::Prove));
    let (third, feed) = publish(3, &[("Apex.exe", b"three", true), ("assets/a.png", b"b", true)]);
    update::fetch(&folder, &third, &reach(&feed), &mut |_| ()).unwrap();
    for _ in 0..12 {
        if update::begin(&folder) == Begin::Go {
            break;
        }
    }
    assert_eq!((text(&folder, "Apex.exe"), text(&folder, "assets/a.png")), ("one".into(), "a".into()));
    assert_eq!(update::fetch(&folder, &third, &reach(&feed), &mut |_| ()), Ok(true));
}

#[test]
fn a_power_cut_while_the_new_files_are_moved_in_never_runs_a_mix() {
    let folder = home("cut");
    let paths = ["Apex.exe", "assets/cars.bin"];
    install(&folder, 1, &paths.map(|path| (path, b"old".as_slice())));
    let before = fs::read(folder.join("assets/parts.json")).unwrap();
    let (news, feed) = publish(2, &[(paths[0], b"new one", true), (paths[1], b"new two", true)]);
    assert_eq!(update::fetch(&folder, &news, &reach(&feed), &mut |_| {}), Ok(true));
    assert_eq!(update::begin(&folder), Begin::Again);
    fs::create_dir_all(folder.join("assets/update/fresh/assets")).unwrap();
    fs::rename(folder.join(paths[1]), folder.join("assets/update/fresh/assets/cars.bin")).unwrap();
    fs::rename(folder.join("assets/update/old/assets/cars.bin"), folder.join(paths[1])).unwrap();
    fs::write(folder.join("assets/parts.json"), before).unwrap();
    if update::begin(&folder) == Begin::Again {
        update::begin(&folder);
    }
    assert_eq!(paths.map(|path| text(&folder, path).starts_with("new")), [false, false]);
}

#[test]
fn a_damaged_list_of_parts_is_made_again_from_the_files() {
    for text_found in ["", "\0\0\0\0", "{\"number\":", "[]"] {
        let folder = home("list");
        install(&folder, 1, &[("Apex.exe", b"old game"), ("assets/sky.hdr", b"sky"), ("assets/songs/spa.ogg", b"spa")]);
        fs::write(folder.join("assets/parts.json"), text_found).unwrap();
        assert_eq!(update::begin(&folder), Begin::Go);
        let (news, feed) = publish(2, &[("Apex.exe", b"new game", true), ("assets/sky.hdr", b"sky", false), ("assets/songs/spa.ogg", b"spa", true)]);
        let asked = std::cell::RefCell::new(Vec::new());
        let reach = |name: &str| {
            asked.borrow_mut().push(name.to_string());
            reach(&feed)(name)
        };
        assert_eq!(update::fetch(&folder, &news, &reach, &mut |_| ()), Ok(true), "{text_found:?}");
        assert_eq!(asked.borrow().len(), 1);
        assert_eq!(update::begin(&folder), Begin::Again);
        assert_eq!(text(&folder, "Apex.exe"), "new game");
        assert_eq!((update::begin(&folder), Parts::of(&folder).unwrap().number), (Begin::Prove, 2));
    }
}

fn receive(folder: &Path, (news, feed): &(News, Feed)) {
    let reach = |name: &str| feed.get(name).map(|bytes| Box::new(Cursor::new(bytes.clone())) as Box<dyn Read>).ok_or("no".to_string());
    assert!(update::fetch(folder, news, &reach, &mut |_| ()).unwrap());
}

#[test]
fn a_full_disk_while_going_back_does_not_leave_the_list_of_the_new_version() {
    let folder = home("full");
    install(&folder, 1, &[("Apex.exe", b"old game"), ("assets/a", b"old a")]);
    receive(&folder, &publish(2, &[("Apex.exe", b"broken game", true), ("assets/a", b"new a", true)]));
    assert_eq!(update::begin(&folder), Begin::Again);
    (0..3).for_each(|_| assert_eq!(update::begin(&folder), Begin::Prove));
    fs::create_dir(folder.join("assets/parts.new")).unwrap();
    assert_eq!(update::begin(&folder), Begin::Go);
    fs::remove_dir(folder.join("assets/parts.new")).unwrap();
    assert_eq!(text(&folder, "Apex.exe"), "old game");
    assert_eq!(update::begin(&folder), Begin::Again);
    assert_eq!((update::begin(&folder), Parts::of(&folder).unwrap().number), (Begin::Go, 1));
    receive(&folder, &publish(3, &[("Apex.exe", b"mended game", true), ("assets/a", b"new a", true)]));
    assert_eq!(update::begin(&folder), Begin::Again);
    assert_eq!((text(&folder, "Apex.exe").as_str(), text(&folder, "assets/a").as_str()), ("mended game", "new a"));
}

#[test]
fn a_newer_version_arriving_before_the_last_was_proved_goes_back_in_a_way_a_power_cut_cannot_mix() {
    let folder = home("halfway");
    install(&folder, 1, &[("Apex.exe", b"old game"), ("assets/a", b"old a")]);
    receive(&folder, &publish(2, &[("Apex.exe", b"broken game", true), ("assets/a", b"new a", true)]));
    assert_eq!(update::begin(&folder), Begin::Again);
    assert_eq!(update::begin(&folder), Begin::Prove);
    receive(&folder, &publish(3, &[("Apex.exe", b"mended game", true), ("assets/a", b"third a", true)]));
    fs::create_dir(folder.join("assets/parts.new")).unwrap();
    assert_eq!(update::begin(&folder), Begin::Go);
    fs::remove_dir(folder.join("assets/parts.new")).unwrap();
    fs::create_dir_all(folder.join("assets/update/old")).unwrap();
    fs::rename(folder.join("assets/a"), folder.join("assets/update/old/a.kept")).unwrap();
    fs::create_dir_all(folder.join("assets/update/old/assets")).unwrap();
    fs::rename(folder.join("assets/update/old/a.kept"), folder.join("assets/update/old/assets/a")).unwrap();
    fs::write(folder.join("assets/a"), b"new a").unwrap();
    assert_eq!(update::begin(&folder), Begin::Again);
    assert_eq!((text(&folder, "Apex.exe").as_str(), text(&folder, "assets/a").as_str()), ("old game", "old a"));
}

#[test]
fn a_download_that_broke_off_goes_on_with_what_is_already_there() {
    let folder = home("goes on");
    install(&folder, 1, &[("Apex.exe", b"old game")]);
    let (news, mut feed) = publish(2, &[("assets/songs/monza.ogg", b"song", true), ("Apex.exe", b"new game", true)]);
    let (song, game) = (news.parts[0].pack.clone().unwrap(), news.parts[1].pack.clone().unwrap());
    let late = feed.remove(&game).unwrap();
    assert!(update::fetch(&folder, &news, &reach(&feed), &mut |_| ()).is_err());
    feed.insert(game, late);
    feed.remove(&song);
    assert_eq!(update::fetch(&folder, &news, &reach(&feed), &mut |_| ()), Ok(true), "the song was already here");
    assert_eq!(update::begin(&folder), Begin::Again);
    assert_eq!((text(&folder, "Apex.exe"), text(&folder, "assets/songs/monza.ogg")), ("new game".into(), "song".into()));
}
