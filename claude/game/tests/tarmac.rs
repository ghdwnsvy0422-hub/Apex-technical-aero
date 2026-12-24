use apex::course::BUNDLED;
use apex::tarmac::Tarmac;

#[test]
fn every_circuit_has_a_road_of_its_own() {
    let known: std::collections::HashMap<String, serde_json::Value> = serde_json::from_str(include_str!("../data/roads.json")).unwrap();
    let roads: Vec<Tarmac> = BUNDLED.iter().map(|(id, ..)| {
        assert!(known.contains_key(*id), "{id}");
        Tarmac::of(id)
    }).collect();
    for (k, road) in roads.iter().enumerate() {
        assert!((0.5..1.5).contains(&road.tone) && (-1.0..=1.0).contains(&road.warm), "{road:?}");
        assert!([road.stone, road.age, road.blotch].iter().all(|v| (0.0..=1.0).contains(v)) && road.patches < 0.5, "{road:?}");
        assert!(roads[..k].iter().all(|other| other != road), "{:?}", BUNDLED[k].0);
    }
}

#[test]
fn a_new_road_is_darker_than_an_old_one() {
    for new in ["monza", "madrid", "shanghai", "interlagos"] {
        for old in ["bahrain", "budapest", "barcelona"] {
            assert!(Tarmac::of(new).tone < Tarmac::of(old).tone * 0.7, "{new} {old}");
        }
    }
}
