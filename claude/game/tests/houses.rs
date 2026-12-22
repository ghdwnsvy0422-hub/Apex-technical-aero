use apex::course::{Course, Gate, Roof, BUNDLED};
use apex::mesh::material as m;
use apex::track::Track;
use std::collections::BTreeSet;

fn dressed(floors: u32, roof: Roof, gate: Gate) -> Track {
    let mut track = Track::aurora();
    let pit = track.pit.as_mut().unwrap();
    (pit.house.floors, pit.house.roof, pit.house.gate) = (floors, roof, gate);
    track
}

fn beside(track: &Track, keep: impl Fn(u32) -> bool) -> Vec<(f32, f32, f32)> {
    let pit = track.pit.as_ref().unwrap();
    let (from, long) = (pit.building_at_m, pit.garages as f32 * apex::course::GARAGE);
    let (chunks, _) = apex::props::build(track);
    let mut seen = Vec::new();
    for vertex in chunks.iter().flat_map(|c| &c.vertices).filter(|v| keep(v.material)) {
        let found = track.locate(vertex.pos[0], vertex.pos[2], None);
        let along = (found.s - from).rem_euclid(track.length);
        if along < long {
            let side = if track.pit_side == 1 { 1.0 } else { -1.0 };
            seen.push((along, found.d * side - track.pit_wall, vertex.pos[1] - track.at(found.s).pos.y));
        }
    }
    seen
}

#[test]
fn circuits_do_not_share_one_pit_building() {
    let mut seen = BTreeSet::new();
    for (id, _) in BUNDLED {
        let house = Course::named(id).unwrap().pit.unwrap().house;
        assert!((1..=4).contains(&house.floors), "{id}");
        seen.insert(format!("{house:?}"));
    }
    assert!(seen.len() >= 18, "{} kinds of pit building", seen.len());
}

#[test]
fn every_floor_lifts_the_roof() {
    let mut last = 0.0;
    for floors in 1..=4 {
        let track = dressed(floors, Roof::Flat, Gate::Truss);
        let top = beside(&track, |kind| kind == m::GLASS).iter().filter(|(_, back, _)| (12.0..40.0).contains(back)).map(|p| p.2).fold(0.0, f32::max);
        assert!(top > last + 3.0, "{floors} floors reach {top}");
        last = top;
    }
}

#[test]
fn every_roof_has_its_own_height_and_stays_off_the_lane() {
    let mut shapes = BTreeSet::new();
    for roof in [Roof::Flat, Roof::Wave, Roof::Sail, Roof::Pitched, Roof::Blade] {
        let track = dressed(2, roof, Gate::Truss);
        let all = beside(&track, |kind| matches!(kind, m::WHITE | m::STUCCO | m::CLADDING | m::DARK));
        let above = |low: f32, high: f32| all.iter().filter(|p| (low..high).contains(&p.1) && p.2 > 11.0).map(|p| p.2).fold(0.0, f32::max);
        let (front, middle) = (above(8.0, 15.0), above(20.0, 25.0));
        assert!((12.0..22.0).contains(&middle), "{roof:?} {middle}");
        assert!(shapes.insert(((front * 10.0) as u32, (middle * 10.0) as u32)), "{roof:?}");
        let over = all.iter().filter(|p| (30.0..200.0).contains(&p.0) && (1.5..8.0).contains(&p.1) && p.2 > 9.0).count();
        assert_eq!(over, 0, "{roof:?} hangs over the lane");
    }
}

#[test]
fn every_gate_leaves_room_above_the_cars() {
    for gate in [Gate::Truss, Gate::Beam, Gate::Arch] {
        let track = dressed(2, Roof::Flat, gate);
        let (chunks, _) = apex::props::build(&track);
        let mut span = 0;
        for vertex in chunks.iter().flat_map(|c| &c.vertices) {
            let found = track.locate(vertex.pos[0], vertex.pos[2], None);
            if (1.0..7.0).contains(&found.s) && found.d.abs() < track.half_width {
                let height = vertex.pos[1] - track.at(found.s).pos.y;
                assert!(!(0.3..4.4).contains(&height), "{gate:?} {height}");
                span += (height > 5.5) as usize;
            }
        }
        assert!(span > 20, "{gate:?}");
    }
}
