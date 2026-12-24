use apex::course::Course;
use apex::mesh::material as m;
use apex::track::Track;
use apex::world::World;

fn dry(id: &str) -> f32 {
    Course::named(id).unwrap().surroundings.dry
}

#[test]
fn desert_circuits_are_dry_and_the_northern_ones_are_not() {
    for id in ["bahrain", "lusail", "jeddah", "las_vegas", "yas_marina"] {
        assert!((0.75..=1.0).contains(&dry(id)), "{id}");
    }
    for id in ["silverstone", "spa", "spielberg", "singapore", "montreal"] {
        assert!((-0.5..0.0).contains(&dry(id)), "{id}");
    }
}

fn trees(world: &World) -> usize {
    world.trees.iter().flat_map(|p| &p.plants).filter(|p| p.kind < 6.0).count()
}

fn fronds(world: &World) -> usize {
    world.props.iter().flat_map(|c| &c.vertices).filter(|v| v.material == m::FROND).count()
}

#[test]
fn a_desert_has_palms_and_scrub_instead_of_a_forest() {
    let (lusail, bahrain, spa) = (Track::named("lusail").unwrap(), Track::named("bahrain").unwrap(), Track::named("spa").unwrap());
    let [green, sand, forest] = [&lusail, &bahrain, &spa].map(World::build);
    assert!(trees(&forest) > 5_000 && trees(&green) < 150 && trees(&sand) < 150, "{} {} {}", trees(&forest), trees(&green), trees(&sand));
    assert!(fronds(&green) > 50_000 && fronds(&sand) > 50_000 && fronds(&forest) == 0);
    let blades = |world: &World| world.grass.iter().map(|p| p.plants.len()).sum::<usize>();
    assert!(blades(&sand) < 100 && blades(&green) > 10_000, "{} {}", blades(&sand), blades(&green));
    for (track, world) in [(&lusail, &green), (&bahrain, &sand)] {
        for vertex in world.props.iter().flat_map(|c| &c.vertices).filter(|v| v.material == m::FROND) {
            let found = track.locate(vertex.pos[0], vertex.pos[2], None);
            let side = (found.d > 0.0) as usize;
            assert!(found.d.abs() > track.at(found.s).barrier[side], "{} palm over the track at {}", track.id, found.s);
        }
    }
    for plant in green.grass.iter().flat_map(|p| &p.plants) {
        let found = lusail.locate(plant.pos[0], plant.pos[2], None);
        let side = (found.d > 0.0) as usize;
        assert!(found.d.abs() < lusail.at(found.s).barrier[side] + 0.5);
    }
}

#[test]
fn spa_runs_through_a_forest_of_firs_and_open_circuits_do_not() {
    let along = |id: &str| {
        let track = Track::named(id).unwrap();
        let world = World::build(&track);
        let near: Vec<f32> = world.trees.iter().flat_map(|p| &p.plants).filter(|p| p.kind < 6.0).filter(|p| track.terrain_height(p.pos[0], p.pos[2]).1 < 140.0).map(|p| p.kind).collect();
        let firs = near.iter().filter(|kind| **kind < 3.0).count() as f32 / near.len() as f32;
        (near.len() as f32 / track.length * 1000.0, firs)
    };
    let ([spa, firs], [silverstone, _]) = (<[f32; 2]>::from(along("spa")), <[f32; 2]>::from(along("silverstone")));
    assert!(spa > 900.0 && firs > 0.55, "{spa} per km, {firs}");
    assert!(silverstone < 500.0, "{silverstone} per km");
}

#[test]
fn zandvoort_lies_in_dunes_with_scrub_and_few_trees() {
    let track = Track::named("zandvoort").unwrap();
    let world = World::build(&track);
    let scrub = world.trees.iter().flat_map(|p| &p.plants).filter(|p| p.kind >= 6.0).count();
    assert!(trees(&world) < 1500 && scrub > 6_000, "{} trees, {scrub} bushes", trees(&world));
}

#[test]
fn no_tall_wood_grows_in_the_desert() {
    let world = World::build(&Track::named("bahrain").unwrap());
    let tall = world.trees.iter().flat_map(|patch| &patch.plants).filter(|plant| plant.kind < 4.0).count();
    assert_eq!(tall, 0);
}

#[test]
fn every_open_circuit_grows_its_own_trees() {
    let mut seen = std::collections::BTreeMap::new();
    std::thread::scope(|scope| {
        let made: Vec<_> = ["monza", "silverstone", "melbourne", "austin", "interlagos", "budapest"].map(|id| (id, scope.spawn(move || {
            let track = Track::named(id).unwrap();
            let world = World::build(&track);
            let plants: Vec<_> = world.trees.iter().flat_map(|patch| &patch.plants).filter(|plant| plant.kind < 5.5).map(|plant| (plant.kind as usize, plant.size, plant.dye)).collect();
            (plants, fronds(&world))
        }))).into();
        for (id, job) in made {
            seen.insert(id, job.join().unwrap());
        }
    });
    let mut looks = Vec::new();
    for (id, (plants, fronds)) in &seen {
        let broad: Vec<_> = plants.iter().filter(|(kind, ..)| *kind > 2).collect();
        let share = |kind: usize| broad.iter().filter(|plant| plant.0 == kind).count() as f32 / broad.len() as f32;
        let colours: std::collections::BTreeSet<u32> = broad.iter().map(|plant| plant.2 as u32).collect();
        println!("{id} {} trees, kinds {:.2} {:.2} {:.2}, colours {colours:?}, fronds {fronds}", plants.len(), share(3), share(4), share(5));
        assert!(colours.len() >= 2 && !colours.contains(&0), "{id}");
        looks.extend(colours);
    }
    let all = looks.len();
    looks.sort();
    looks.dedup();
    assert_eq!(looks.len(), all, "two circuits share a leaf colour");
    let kind = |id: &str, kind: usize| seen[id].0.iter().filter(|plant| plant.0 == kind).count();
    assert!(kind("melbourne", 4) > kind("melbourne", 3) && kind("monza", 3) > kind("monza", 5) * 3);
    assert!(seen["melbourne"].1 > 100 && seen["interlagos"].1 > 100 && seen["monza"].1 == 0);
}
