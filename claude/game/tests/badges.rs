use apex::badges::{draw, find, NAMES};
use apex::livery::Paintwork;
use apex::teams::Season;

const SIZE: usize = 96;

fn ink(name: &str) -> (usize, Vec<u8>) {
    let badge = find(name).unwrap();
    draw(badge, SIZE)
}

fn crossings(row: &[u8]) -> usize {
    row.windows(2).filter(|w| w[0] < 128 && w[1] >= 128).count() + (row[0] >= 128) as usize
}

#[test]
fn every_badge_fills_its_height_and_leaves_gaps() {
    for name in NAMES {
        let (width, pixels) = ink(name);
        assert_eq!(pixels.len(), width * SIZE, "{name}");
        let filled = pixels.iter().filter(|p| **p > 128).count() as f32 / pixels.len() as f32;
        assert!((0.08..0.85).contains(&filled), "{name} covers {filled}");
        let rows: Vec<usize> = (0..SIZE).filter(|y| pixels[y * width..(y + 1) * width].iter().any(|p| *p > 128)).collect();
        assert!(rows.len() > SIZE / 3, "{name}");
        let smooth = pixels.iter().filter(|p| (20..235).contains(*p)).count();
        assert!(smooth > 40, "{name} has hard edges");
    }
}

#[test]
fn the_rings_are_four_and_linked() {
    let (width, pixels) = ink("rings");
    let middle = &pixels[SIZE / 2 * width..(SIZE / 2 + 1) * width];
    assert_eq!(crossings(middle), 8);
}

#[test]
fn the_star_has_three_arms_inside_a_ring() {
    let (width, pixels) = ink("star");
    let around: Vec<u8> = (0..720)
        .map(|k| {
            let (s, c) = (k as f32 * 0.5).to_radians().sin_cos();
            let reach = SIZE as f32 * 0.5 * 0.45;
            pixels[(SIZE as f32 * 0.5 - s * reach) as usize * width + (width as f32 * 0.5 + c * reach) as usize]
        })
        .collect();
    assert_eq!(crossings(&around), if around[0] >= 128 && around[719] >= 128 { 4 } else { 3 });
}

#[test]
fn an_unknown_badge_is_named_in_the_error() {
    let mut season = Season::load().unwrap();
    season.teams[0].paint.decals[0].text = "@nothing".into();
    let error = Paintwork::build(&season).err().unwrap();
    assert!(error.contains("nothing"), "{error}");
}

#[test]
fn logos_do_not_run_under_the_nose() {
    for team in Season::load().unwrap().teams {
        for stamp in team.paint.decals.iter().filter(|s| s.view == "top" && s.at[0].abs() > 0.2 && s.at[1] < -2.3) {
            let width = apex::livery::span(stamp).unwrap();
            assert!(stamp.at[0].abs() - width * 0.5 > 0.175, "{} {} reaches {}", team.name, stamp.text, stamp.at[0].abs() - width * 0.5);
            assert!(stamp.at[0].abs() + width * 0.5 < 0.625, "{} {}", team.name, stamp.text);
        }
    }
}
