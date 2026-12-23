use apex::probe::{costs, STAGES};
use apex::scale::{shutter, Governor, LEAST};

fn run(governor: &mut Governor, seconds: f32, frames: usize) -> usize {
    (0..frames).filter(|_| governor.watch(seconds)).count()
}

#[test]
fn a_slow_machine_draws_fewer_pixels_until_it_keeps_up() {
    let mut governor = Governor::default();
    let mut frames = 0;
    while frames < 2000 {
        governor.watch(0.004 + 0.024 * governor.share * governor.share);
        frames += 1;
    }
    assert!((0.6..0.9).contains(&governor.share), "{}", governor.share);
    let settled = governor.share;
    assert_eq!(run(&mut governor, 1.0 / 60.0, 2000), 0);
    assert_eq!(governor.share, settled);
}

#[test]
fn a_few_hitches_and_long_pauses_change_nothing() {
    let mut governor = Governor::default();
    for k in 0..2000 {
        governor.watch(if k % 10 == 0 { 0.05 } else { 1.0 / 60.0 });
    }
    assert_eq!(run(&mut governor, 3.0, 500), 0);
    assert_eq!(governor.share, 1.0);
}

#[test]
fn the_picture_never_gets_too_coarse() {
    let mut governor = Governor::default();
    run(&mut governor, 0.1, 5000);
    assert_eq!(governor.share, LEAST);
}

#[test]
fn stamps_become_milliseconds_for_each_stage() {
    let stamps: Vec<u64> = (0..=STAGES.len() as u64).map(|k| 5_000 + k * 2_000_000).collect();
    assert!(costs(&stamps, 0.5).iter().all(|cost| (cost - 1.0).abs() < 1e-4));
}

#[test]
fn moving_blur_lasts_the_same_time_on_slow_machines() {
    let quick = shutter(2, 1.0 / 60.0) / 60.0;
    let slow = shutter(2, 1.0 / 25.0) / 25.0;
    assert!((quick - slow).abs() < 1e-5 && quick > 0.0, "{quick} {slow}");
    assert!(shutter(2, 1.0 / 144.0) <= shutter(2, 1.0 / 60.0) + 1e-6);
}

#[test]
fn moving_blur_is_light_unless_asked_for_and_can_be_off() {
    let usual = apex::menu::Settings::default().blur;
    assert!(shutter(usual, 1.0 / 60.0) <= 0.2);
    assert!(shutter(0, 1.0 / 60.0) == 0.0 && shutter(2, 1.0 / 60.0) == 0.5);
}

#[test]
fn a_machine_near_fifty_frames_keeps_every_pixel() {
    let mut governor = Governor::default();
    run(&mut governor, 1.0 / 50.0, 3000);
    assert_eq!(governor.share, 1.0);
}
