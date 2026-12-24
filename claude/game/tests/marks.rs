use apex::marks::{Marks, COLUMNS, GUARD, ROWS};
use apex::track::Track;
use std::sync::OnceLock;

fn aurora() -> &'static (Track, Marks) {
    static MADE: OnceLock<(Track, Marks)> = OnceLock::new();
    MADE.get_or_init(|| {
        let track = Track::aurora();
        let marks = Marks::build(&track);
        (track, marks)
    })
}

fn mean(values: impl Iterator<Item = f32>) -> f32 {
    let (total, count) = values.fold((0.0, 0), |(t, n), v| (t + v, n + 1));
    total / count as f32
}

#[test]
fn rubber_builds_up_on_the_racing_line() {
    let (track, marks) = aurora();
    let places = || (0..400).map(|k| k as f32 * track.length / 400.0);
    let on = mean(places().map(|s| marks.rubber(s, track.at(s).line)));
    let off = mean(places().map(|s| {
        let line = track.at(s).line;
        marks.rubber(s, if line > 0.0 { line - 6.0 } else { line + 6.0 })
    }));
    assert!(on > off * 3.0, "on the line {on}, off it {off}");
}

#[test]
fn braking_zones_are_darker_than_full_throttle() {
    let (track, marks) = aurora();
    let share = |hard: bool| {
        mean((0..4000).map(|k| k as f32 * track.length / 4000.0).filter(|s| {
            let braking = track.at(*s).braking;
            if hard { braking > 0.6 } else { braking < 0.01 && track.at(*s).speed > 70.0 }
        }).map(|s| marks.rubber(s, track.at(s).line)))
    };
    assert!(share(true) > share(false) * 1.3, "braking {}, flat out {}", share(true), share(false));
}

#[test]
fn dust_gathers_off_the_line() {
    let (track, marks) = aurora();
    let places = || (0..400).map(|k| k as f32 * track.length / 400.0);
    let on = mean(places().map(|s| marks.dust(s, track.at(s).line)));
    let edge = mean(places().map(|s| marks.dust(s, if track.at(s).line > 0.0 { -6.8 } else { 6.8 })));
    assert!(edge > on * 3.0, "edge {edge}, line {on}");
}

#[test]
fn launches_leave_two_stripes_from_each_grid_slot() {
    let (track, marks) = aurora();
    let s = track.length - 6.0;
    let stripe = mean([-3.2 - 0.8, -3.2 + 0.8].into_iter().map(|d| (0..20).map(|k| marks.rubber(s + k as f32 * 0.25, d)).sum::<f32>() / 20.0));
    let between = mean((0..20).map(|k| marks.rubber(s + k as f32 * 0.25, -3.2)));
    assert!(stripe > between + 0.15, "stripe {stripe}, between {between}");
}

#[test]
fn neighbouring_layers_meet_without_a_seam() {
    let (_, marks) = aurora();
    let row = |layer: usize, r: usize| {
        let start = (layer * ROWS + r) * COLUMNS * 2;
        &marks.data[start..start + COLUMNS * 2]
    };
    for layer in 0..marks.layers {
        let next = (layer + 1) % marks.layers;
        assert_eq!(row(layer, ROWS - 2 * GUARD), row(next, 0), "layer {layer}");
        assert_eq!(row(layer, ROWS - 1), row(next, 2 * GUARD - 1), "layer {layer}");
    }
}

#[test]
fn a_spin_leaves_a_smooth_curve() {
    let (_, marks) = aurora();
    let bytes = COLUMNS * 2;
    let mut steps = 0;
    for layer in 0..marks.layers {
        for row in GUARD..ROWS - GUARD {
            let at = |row: usize, column: usize| marks.data[(layer * ROWS + row) * bytes + column * 2] as i32;
            steps += (0..COLUMNS).filter(|c| (at(row, *c) - at(row + 1, *c)).abs() > 110).count();
        }
    }
    println!("steps {steps}");
    assert!(steps < 2500, "{steps}");
}
