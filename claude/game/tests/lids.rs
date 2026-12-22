use apex::lids::{self, Lids};
use apex::livery::{dressed, Paintwork, HEADER};
use apex::shop::{catalogue, Dress, Kind};
use apex::teams::Season;
use std::collections::HashSet;

const TRIM: usize = 5;

#[test]
fn every_driver_has_a_helmet_of_their_own() {
    let season = Season::load().unwrap();
    let lids = Lids::load().unwrap();
    let mut seen = HashSet::new();
    for driver in season.teams.iter().flat_map(|team| &team.drivers) {
        let trims = lids.of(&driver.code);
        assert!(trims.len() >= 4, "{} has {} trims", driver.name, trims.len());
        assert!(trims.iter().any(|trim| trim.text.as_deref() == Some(&driver.number.to_string())), "{} without a number", driver.name);
        assert!(seen.insert(format!("{:?}{trims:?}", driver.helmet)), "{} wears a copy", driver.name);
    }
    assert_eq!(seen.len(), 22);
    assert_eq!(lids.len(), 22);
}

#[test]
fn the_paint_points_at_the_trims_of_each_seat() {
    let season = Season::load().unwrap();
    let lids = Lids::load().unwrap();
    let paint = Paintwork::build(&season).unwrap();
    for (k, driver) in season.teams.iter().flat_map(|team| &team.drivers).enumerate() {
        let [_, _, first, count] = paint.data[k * HEADER + 2];
        assert_eq!(count as usize, lids.of(&driver.code).len() + 1, "{}", driver.name);
        assert!(first as usize >= season.teams.len() * 2 * HEADER);
        assert!(first as usize + count as usize * TRIM <= paint.data.len());
    }
}

#[test]
fn a_bought_helmet_takes_the_place_of_the_drivers_design() {
    let paint = Paintwork::build(&Season::load().unwrap()).unwrap();
    let mut dress = Dress::default();
    assert!(dressed(&paint, 0, &dress)[2][3] > 0.0);
    dress.put(catalogue().goods.iter().find(|goods| goods.kind == Kind::Helmet).unwrap());
    assert_eq!(dressed(&paint, 0, &dress)[2][3], 0.0);
}

#[test]
fn a_wrong_shape_is_named_in_the_error() {
    let error = lids::parse(r##"{"NOR":[{"kind":"blob","colour":"#ffffff"}]}"##).unwrap_err();
    assert!(error.contains("blob"), "{error}");
}
