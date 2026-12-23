use apex::care::{fitting, Start, STEPS};
use apex::desktop;
use apex::menu::Settings;
use apex::render::Quality;
use apex::store::Store;
use wgpu::{Backend, DeviceType};

fn store(name: &str) -> Store {
    let folder = std::env::temp_dir().join(format!("apex care {name} {}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    Store::at(folder)
}

#[test]
fn a_shared_memory_card_starts_with_the_light_picture() {
    assert_eq!(fitting(DeviceType::IntegratedGpu), Some("low"));
    assert_eq!(fitting(DeviceType::Cpu), Some("low"));
    assert_eq!(fitting(DeviceType::DiscreteGpu), None);
}

#[test]
fn settings_from_before_this_choice_are_fitted_once() {
    let old = serde_json::json!({ "quality": "high" });
    assert!(!Settings::read(&old).fitted);
    let chosen = serde_json::json!({ "quality": "high", "fitted": true });
    let read = Settings::read(&chosen);
    assert_eq!((read.fitted, read.quality.as_str()), (true, "high"));
}

#[test]
fn a_start_that_never_ended_makes_the_next_one_lighter() {
    let store = store("ladder");
    let first = Start::begin(&store);
    assert_eq!(first.step(), STEPS[0]);
    assert!(!first.step().light && first.step().backend.is_none());
    let second = Start::begin(&store);
    assert!(second.step().light && second.step().backend.is_none());
    let third = Start::begin(&store);
    assert!(third.step().light);
    assert_eq!(third.step().backend, Some(Backend::Dx12));
    let backends: Vec<_> = (0..6).map(|_| Start::begin(&store).step().backend).collect();
    assert!(!backends.contains(&Some(Backend::Gl)) && backends.contains(&Some(Backend::Vulkan)) && backends.contains(&Some(Backend::Dx12)));
}

#[test]
fn a_start_that_worked_is_repeated() {
    let store = store("worked");
    let mut start = Start::begin(&store);
    start.settle(&store);
    assert_eq!(Start::begin(&store).step(), STEPS[0]);
    let _ = Start::begin(&store);
    let mut third = Start::begin(&store);
    let found = third.step();
    assert!(found.backend.is_some());
    third.settle(&store);
    assert_eq!(Start::begin(&store).step(), found);
}

#[test]
fn the_light_picture_is_forced_only_right_after_a_fall() {
    let store = store("fall");
    assert!(!Start::begin(&store).fell());
    let mut second = Start::begin(&store);
    assert!(second.fell());
    second.settle(&store);
    let mut third = Start::begin(&store);
    assert!(!third.fell() && third.step() == STEPS[0]);
    assert!(third.next(&store) && third.fell());
}

#[test]
fn a_failure_while_running_moves_on_until_nothing_is_left() {
    let store = store("moves");
    let mut start = Start::begin(&store);
    let mut seen = vec![start.step()];
    while start.next(&store) {
        seen.push(start.step());
    }
    assert_eq!(seen, STEPS);
}

#[test]
fn the_record_of_the_last_run_is_kept() {
    let folder = store("records").folder().to_path_buf();
    let (mut file, path) = desktop::record(&folder).unwrap();
    std::io::Write::write_all(&mut file, b"it broke here").unwrap();
    drop(file);
    let (_, again) = desktop::record(&folder).unwrap();
    assert_eq!(path, again);
    assert_eq!(std::fs::read_to_string(folder.join("log-before.txt")).unwrap(), "it broke here");
}

#[test]
fn the_light_picture_loads_smaller_sheets_and_fewer_full_cars() {
    let light = Quality::named("low");
    assert!(light.skip > 0 && light.sparing);
    for name in ["medium", "high", "ultra"] {
        assert!(Quality::named(name).skip == 0 && !Quality::named(name).sparing);
    }
}

#[test]
fn the_message_shows_where_it_broke() {
    let folder = store("tail").folder().to_path_buf();
    let (mut file, path) = desktop::record(&folder).unwrap();
    let text: String = (0..40).map(|k| format!("line {k}\n")).collect();
    std::io::Write::write_all(&mut file, text.as_bytes()).unwrap();
    let shown = desktop::message("멈췄습니다", Some(&path));
    assert!(shown.contains("line 39") && shown.contains("line 36") && !shown.contains("line 20"), "{shown}");
}

#[test]
fn only_one_copy_of_the_game_runs_at_a_time() {
    let store = store("single");
    let first = store.claim(std::time::Duration::ZERO).unwrap();
    assert!(first.is_some());
    assert!(store.claim(std::time::Duration::from_millis(50)).unwrap().is_none());
    let waited = std::thread::scope(|scope| {
        let second = scope.spawn(|| store.claim(std::time::Duration::from_secs(5)).unwrap().is_some());
        std::thread::sleep(std::time::Duration::from_millis(100));
        drop(first);
        second.join().unwrap()
    });
    assert!(waited, "a copy that takes over from another waits for it to close");
}
