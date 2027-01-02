use apex::input::Command;
use apex::sim::Device;
use apex::touch::{Pad, Touch};
use glam::Vec2;

const PHONES: [Vec2; 3] = [Vec2::new(2532.0, 1170.0), Vec2::new(2340.0, 1080.0), Vec2::new(1334.0, 750.0)];

#[test]
fn a_thumb_steers_from_wherever_it_lands() {
    for size in PHONES {
        for start in [Vec2::new(0.1, 0.5), Vec2::new(0.3, 0.8)] {
            let mut touch = Touch::default();
            touch.press(1, start * size, size);
            assert_eq!(touch.controls(size).steer, 0.0);
            touch.slide(1, start * size + Vec2::X * size.y * 0.5);
            assert_eq!(touch.controls(size).steer, 1.0);
            touch.press(1, start * size, size);
            touch.slide(1, start * size - Vec2::X * size.y * 0.06);
            let soft = touch.controls(size).steer;
            assert!(soft < -0.1 && soft > -0.6, "{soft}");
            touch.lift(1);
            assert_eq!(touch.controls(size).steer, 0.0);
        }
    }
}

#[test]
fn a_thumb_that_went_past_full_lock_answers_at_once_on_the_way_back() {
    let size = PHONES[0];
    let mut touch = Touch::default();
    touch.press(1, size * Vec2::new(0.2, 0.6), size);
    touch.slide(1, size * Vec2::new(0.2, 0.6) + Vec2::X * size.y * 0.6);
    touch.slide(1, size * Vec2::new(0.2, 0.6) + Vec2::X * size.y * 0.56);
    assert!(touch.controls(size).steer < 1.0);
}

#[test]
fn steering_and_both_pedals_work_at_the_same_time() {
    for size in PHONES {
        let mut touch = Touch::default();
        touch.press(1, size * Vec2::new(0.2, 0.7), size);
        touch.slide(1, size * Vec2::new(0.2, 0.7) + Vec2::X * size.y * 0.5);
        touch.press(2, Pad::Throttle.area(size).middle(), size);
        let held = touch.controls(size);
        assert_eq!((held.steer, held.throttle, held.brake, held.device), (1.0, 1.0, 0.0, Device::Stick));
        touch.press(3, Pad::Brake.area(size).middle(), size);
        assert_eq!(touch.controls(size).brake, 1.0);
        touch.lift(2);
        assert_eq!((touch.controls(size).throttle, touch.controls(size).brake), (0.0, 1.0));
    }
}

#[test]
fn a_thumb_rolls_from_one_pedal_to_the_other() {
    let size = PHONES[1];
    let mut touch = Touch::default();
    touch.press(1, Pad::Throttle.area(size).middle(), size);
    touch.slide(1, Pad::Brake.area(size).middle());
    assert_eq!((touch.controls(size).throttle, touch.controls(size).brake), (0.0, 1.0));
}

#[test]
fn buttons_answer_once_and_boost_is_held() {
    for size in PHONES {
        let mut touch = Touch::default();
        assert_eq!(touch.press(1, Pad::Pause.area(size).middle(), size), Some(Command::Pause));
        assert_eq!(touch.press(2, Pad::Pit.area(size).middle(), size), Some(Command::Pit));
        assert_eq!(touch.press(3, Pad::View.area(size).middle(), size), Some(Command::NextView));
        assert_eq!(touch.press(4, Pad::Boost.area(size).middle(), size), None);
        assert!(touch.controls(size).boost);
        touch.release_all();
        assert!(!touch.controls(size).boost);
    }
}

#[test]
fn pads_fit_the_screen_and_never_overlap() {
    for size in PHONES {
        let areas = Pad::ALL.map(|pad| pad.area(size));
        for (k, area) in areas.iter().enumerate() {
            assert!(area.x >= 0.0 && area.y >= 0.0 && area.x + area.w <= size.x && area.y + area.h <= size.y);
            assert!(area.w.min(area.h) >= size.y * 0.1, "{:?} is too small for a thumb", Pad::ALL[k]);
            assert!(areas[k + 1..].iter().all(|other| !area.meets(other)), "{:?} overlaps", Pad::ALL[k]);
        }
    }
}
