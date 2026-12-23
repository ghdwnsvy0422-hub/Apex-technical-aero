use apex::hall;
use apex::logos::{self, Ground, CELL};
use apex::mesh::{material as m, Vertex};
use apex::teams::Season;
use apex::track::Track;
use std::collections::BTreeSet;

fn light([r, g, b]: [f32; 3]) -> f32 {
    r * 0.2126 + g * 0.7152 + b * 0.0722
}

#[test]
fn every_team_has_a_logo_that_stands_out_on_its_ground() {
    let garages = logos::garages().unwrap();
    assert_eq!(garages.len(), Season::load().unwrap().teams.len());
    let sheet = logos::sheet().unwrap();
    assert_eq!((sheet.width, sheet.height), (CELL.0 * 2, CELL.1 * garages.len() as u32));
    for (row, garage) in garages.iter().enumerate() {
        for ground in [Ground::Dark, Ground::Light, Ground::Wall] {
            let column = logos::column(garage, ground) as u32;
            let back = light(logos::tone(garage, ground));
            let (mut drawn, mut apart) = (0u32, 0u32);
            for y in 0..CELL.1 {
                for x in 0..CELL.0 {
                    let k = (((row as u32 * CELL.1 + y) * sheet.width + column * CELL.0 + x) * 4) as usize;
                    let texel = &sheet.levels[0][k..k + 4];
                    let edge = x < 16 || y < 16 || x >= CELL.0 - 16 || y >= CELL.1 - 16;
                    assert!(!edge || texel[3] == 0, "{} spills over at {x} {y}", garage.logo);
                    if texel[3] > 128 {
                        drawn += 1;
                        let own = light([0, 1, 2].map(|c| apex::canvas::linear(texel[c] as f32 / 255.0)));
                        apart += ((own.max(back) + 0.05) / (own.min(back) + 0.05) > 1.5) as u32;
                    }
                }
            }
            assert!(drawn > 20_000, "{} {ground:?} {drawn}", garage.logo);
            assert!(apart * 3 > drawn, "{} {ground:?} {apart} of {drawn}", garage.logo);
        }
    }
}

fn lettered(vertex: &Vertex) -> bool {
    vertex.material == m::TEAM && vertex.uv[0] < 1.5
}

fn shown(vertex: &Vertex) -> Option<usize> {
    (vertex.material == m::EMBLEM).then(|| logos::read(vertex.uv)).filter(|seen| seen.1.abs() < 10.0).map(|seen| seen.0)
}

#[test]
fn the_home_garage_shows_logos_and_no_lettering() {
    let (chunk, _) = hall::build(&Track::aurora());
    assert!(!chunk.vertices.iter().any(lettered));
    let corners = chunk.vertices.iter().filter_map(shown).filter(|team| *team == hall::OWN_TEAM as usize).count();
    assert!(corners >= 4 * 4, "{corners}");
}

#[test]
fn every_pit_garage_shows_its_own_logo_and_no_lettering() {
    let track = Track::aurora();
    let world = apex::world::World::build(&track);
    let vertices = || world.props.iter().flat_map(|chunk| &chunk.vertices);
    let teams: BTreeSet<usize> = vertices().filter_map(shown).collect();
    assert_eq!(teams, (0..Season::load().unwrap().teams.len()).collect());
    assert!(!vertices().any(lettered));
}

#[test]
fn no_logo_is_seen_from_behind() {
    use glam::Vec3;
    let track = Track::aurora();
    let (chunk, _) = hall::build(&track);
    let frame = hall::frame(&track);
    let own = |v: Vec3| Vec3::new(v.dot(frame.right), v.y, v.dot(frame.back));
    let mut walls = 0;
    for vertex in chunk.vertices.iter().filter(|v| shown(v).is_some()) {
        let (place, normal) = (own(Vec3::from(vertex.pos) - frame.origin), own(vertex.normal.into()));
        let inward = [(place.x - hall::LOW.x, Vec3::X), (hall::HIGH.x - place.x, Vec3::NEG_X), (hall::HIGH.z - place.z, Vec3::NEG_Z)];
        for (_, inward) in inward.into_iter().filter(|(away, inward)| *away < 0.5 && normal.dot(*inward).abs() > 0.9) {
            walls += 1;
            assert!(normal.dot(inward) > 0.9, "{place} {normal}");
        }
    }
    assert!(walls > 20, "{walls}");
    let world = apex::world::World::build(&track);
    let worn = |chunk: &apex::world::Chunk<Vertex>| chunk.vertices.iter().all(|v| matches!(v.material, m::PERSON | m::EMBLEM));
    for vertex in world.props.iter().filter(|chunk| !worn(chunk)).flat_map(|chunk| &chunk.vertices).filter(|v| shown(v).is_some()) {
        let place = Vec3::from(vertex.pos);
        let road = track.samples.iter().map(|sample| sample.pos).min_by(|a, b| a.distance(place).total_cmp(&b.distance(place))).unwrap();
        let toward = ((road - place) * Vec3::new(1.0, 0.0, 1.0)).normalize();
        assert!(Vec3::from(vertex.normal).dot(toward) > -0.9 || road.distance(place) > 45.0 || road.distance(place) < 19.0, "{place} {}", road.distance(place));
    }
}
