use apex::rating::{artificial, change, Tier, Rating, PLACEMENTS};

#[test]
fn the_examples_of_the_design_come_out() {
    for (own, others, expected) in [(1400.0, 1500.0, [26, 8, -14]), (1600.0, 1400.0, [10, -8, -30])] {
        for (place, wanted) in [1usize, 4, 8].into_iter().zip(expected) {
            let field = [others; 7];
            assert_eq!(change(own, &field, place, PLACEMENTS).round() as i32, wanted, "{own} {place}");
        }
    }
}

#[test]
fn the_first_races_count_more() {
    let field = [1000.0; 7];
    let ratio = change(1000.0, &field, 1, 0) / change(1000.0, &field, 1, PLACEMENTS);
    assert!((ratio - 1.6).abs() < 1e-4);
    assert_eq!(change(1000.0, &[], 1, 0), 0.0);
}

#[test]
fn equal_opponents_share_the_points() {
    let total: f32 = (1..=8).map(|place| change(1200.0, &[1200.0; 7], place, 20)).sum();
    assert!(total.abs() < 1e-3);
}

#[test]
fn tiers_follow_the_rating_after_the_placements() {
    let mut rating = Rating::default();
    assert_eq!(rating.value, 1000.0);
    assert_eq!(rating.tier(), None);
    for _ in 0..PLACEMENTS {
        rating.finish(1, &[1000.0; 7]);
    }
    assert!(rating.value > 1150.0);
    assert_eq!(rating.tier(), Some(Tier::of(rating.value)));
    let peak = rating.peak;
    for _ in 0..30 {
        rating.finish(8, &[1000.0; 7]);
    }
    assert!(rating.value < 1000.0 && rating.peak == peak);
    assert_eq!(rating.tier(), Some(Tier::Bronze));
    for (value, tier) in [(999.0, Tier::Bronze), (1000.0, Tier::Silver), (1200.0, Tier::Gold), (1400.0, Tier::Platinum), (1600.0, Tier::Diamond), (1800.0, Tier::Master), (2000.0, Tier::GrandChampion)] {
        assert_eq!(Tier::of(value), tier);
    }
}

#[test]
fn harder_opponents_have_higher_ratings() {
    assert!(artificial(0.0) < 800.0 && artificial(100.0) >= 2000.0);
    assert!(artificial(60.0) > artificial(50.0));
}

#[test]
fn a_few_races_find_the_level_of_a_driver() {
    for level in [5.0, 45.0, 90.0] {
        let mut rating = Rating::default();
        for _ in 0..3 {
            rating.finish(4, &[rating.value; 7]);
            rating.learn(level);
        }
        let away = (rating.value - artificial(level)).abs();
        assert!(away < 90.0, "level {level} {away}");
    }
    let mut known = Rating { races: PLACEMENTS + 5, ..Rating::default() };
    known.learn(90.0);
    assert_eq!(known.value, 1000.0);
}
