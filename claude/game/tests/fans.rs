use apex::course::BUNDLED;
use apex::fans::Fans;

#[test]
fn every_home_crowd_belongs_to_a_circuit_and_wears_something_real() {
    for (circuit, fans) in Fans::known() {
        assert!(BUNDLED.iter().any(|(name, _)| name == circuit), "{circuit}");
        assert!(fans.team.is_some() != fans.colour.is_some(), "{circuit}");
        assert!(fans.team.is_none_or(|team| team < 11) && (0.1..0.8).contains(&fans.share), "{circuit}");
        let packed = Fans::packed(circuit);
        assert!(packed.w != 0.0 && (packed.w < 0.0) == fans.team.is_some(), "{circuit} {packed}");
    }
}

#[test]
fn the_famous_crowds_look_different_from_each_other() {
    let seen: Vec<_> = ["monza", "zandvoort", "silverstone", "interlagos", "las_vegas"].map(Fans::packed).to_vec();
    for (k, one) in seen.iter().enumerate() {
        assert!(seen[k + 1..].iter().all(|other| one.distance(*other) > 0.2), "{one}");
    }
    assert_eq!(Fans::packed("nowhere").w, 0.0);
}
