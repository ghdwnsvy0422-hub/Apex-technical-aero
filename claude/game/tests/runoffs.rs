use apex::course::{Coat, Course, Kerb, BUNDLED};
use apex::track::{Surface, Track};
use std::collections::BTreeSet;

fn past_the_kerb(track: &Track) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    for sample in &track.samples {
        for (side, sign) in [(0, -1.0), (1, 1.0)] {
            if sample.runoff[side] > 0.9 && track.pit_share(sample, side) == 0.0 && sample.barrier[side] > 20.0 {
                seen.insert(format!("{:?}", track.profile(sample, sign * (sample.barrier[side] - 3.0)).1));
            }
        }
    }
    seen
}

#[test]
fn a_paved_circuit_has_no_gravel_and_the_others_do() {
    for (id, _) in BUNDLED {
        let track = Track::named(id).unwrap();
        if track.street {
            continue;
        }
        let wanted = if track.surroundings.runoff.paved { Surface::Asphalt } else { Surface::Gravel };
        assert_eq!(past_the_kerb(&track), BTreeSet::from([format!("{wanted:?}")]), "{id}");
    }
}

#[test]
fn circuits_are_painted_in_their_own_colours() {
    let of = |id: &str| Course::named(id).unwrap().surroundings.runoff;
    assert!(of("yas_marina").paved && of("austin").paved && of("bahrain").paved);
    assert!(!of("zandvoort").paved && !of("suzuka").paved && !of("spa").paved);
    assert_eq!((of("yas_marina").coat, of("yas_marina").kerb), (Coat::Blue, Kerb::BlueWhite));
    assert_eq!((of("austin").coat, of("austin").kerb), (Coat::Stripes, Kerb::RedWhiteBlue));
    assert_eq!((of("miami").coat, of("spa").kerb), (Coat::Aqua, Kerb::RedYellow));
}

#[test]
fn asphalt_runs_from_the_white_line_to_the_paved_run_off_without_a_strip_of_grass() {
    for (id, _) in BUNDLED {
        let track = Track::named(id).unwrap();
        for sample in track.samples.iter().filter(|_| !track.street) {
            for (side, sign) in [(0, -1.0), (1, 1.0)] {
                if sample.runoff[side] < 0.4 || track.pit_share(sample, side) > 0.0 {
                    continue;
                }
                for past in [0.1, 0.7, 1.4] {
                    let surface = track.profile(sample, sign * (track.half_width + past)).1;
                    assert!(matches!(surface, Surface::Asphalt | Surface::Kerb), "{id} {past} {surface:?}");
                }
            }
        }
    }
}
