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
    let mut swaps = 0;
    for _ in 0..60 * 60 * 10 {
        swaps += governor.watch(0.004 + 0.024 * governor.share * governor.share) as usize;
    }
    assert!((0.6..0.9).contains(&governor.share) && swaps < 14, "{} {swaps}", governor.share);
}

#[test]
fn the_picture_sharpens_again_once_the_machine_has_time_to_spare() {
    let mut governor = Governor::default();
    run(&mut governor, 0.1, 5000);
    assert_eq!(governor.share, LEAST);
    run(&mut governor, 1.0 / 60.0, 60 * 60);
    assert_eq!(governor.share, 1.0);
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

#[test]
fn the_farthest_shadows_rest_between_drawings_but_never_leave_the_view() {
    use apex::scale::{Distant, SLACK};
    use glam::{Mat4, Vec3};
    let mut distant = Distant::default();
    let sun = Vec3::Y;
    let mut drawn = 0;
    let mut shown = Vec3::ZERO;
    for frame in 0..240 {
        let centre = Vec3::X * frame as f32 * 1.5;
        let mut matrix = Mat4::from_translation(centre);
        let redrawn = distant.settle(centre, sun, &mut matrix);
        drawn += redrawn as u32;
        if redrawn {
            shown = centre;
        }
        assert_eq!(matrix, Mat4::from_translation(shown), "the picture and the matrix must belong together");
        assert!(shown.distance(centre) < SLACK);
    }
    assert_eq!(drawn, 60);
    assert!(distant.settle(Vec3::Z * 900.0, sun, &mut Mat4::IDENTITY.clone()));
    assert!(distant.settle(Vec3::Z * 900.0, Vec3::X, &mut Mat4::IDENTITY.clone()));
}

#[test]
fn a_machine_that_is_slow_at_the_coarsest_picture_is_told_apart() {
    let mut governor = Governor::default();
    run(&mut governor, 1.0 / 30.0, 90 * 4);
    assert!(!governor.is_strained(), "there is still something to give");
    run(&mut governor, 1.0 / 30.0, 90 * 10);
    assert!(governor.is_strained());
    run(&mut governor, 1.0 / 60.0, 90 * 12);
    assert!(!governor.is_strained());
}

#[test]
fn a_display_of_fifty_or_thirty_pictures_a_second_is_judged_by_its_own_rate() {
    for rate in [50, 30] {
        let mut governor = Governor::beside(Some(rate * 1000));
        run(&mut governor, 0.1, 5000);
        assert_eq!(governor.share, LEAST);
        run(&mut governor, 1.0 / rate as f32, 60 * 60 * 5);
        assert_eq!((governor.share, governor.is_strained()), (1.0, false), "{rate}");
    }
}
