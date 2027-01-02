use apex::track::Track;
use apex::world::{Chunk, World};
use bytemuck::Pod;

fn same<V: Pod>(made: &[Chunk<V>], read: &[Chunk<V>]) {
    assert_eq!(made.len(), read.len());
    for (a, b) in made.iter().zip(read) {
        assert!(bytemuck::cast_slice::<V, u8>(&a.vertices) == bytemuck::cast_slice::<V, u8>(&b.vertices), "the corners differ");
        assert!(a.indices == b.indices, "the triangles differ");
        assert_eq!((a.bounds.low, a.bounds.high, a.from, a.reach, a.after_dark), (b.bounds.low, b.bounds.high, b.from, b.reach, b.after_dark));
    }
}

#[test]
fn a_kept_circuit_reads_back_as_it_was_built() {
    for id in ["spielberg", "monaco"] {
        let track = Track::named(id).unwrap();
        let made = World::build(&track);
        let kept = made.pack(&track);
        let fresh = Track::named(id).unwrap();
        let read = World::unpack(&kept, &fresh).expect("the kept circuit is readable");
        same(&made.ground, &read.ground);
        same(&made.props, &read.props);
        same(std::slice::from_ref(&made.hall.0), std::slice::from_ref(&read.hall.0));
        for (a, b) in [(&made.trees, &read.trees), (&made.grass, &read.grass)] {
            assert_eq!(a.len(), b.len());
            assert!(a.iter().zip(b).all(|(a, b)| bytemuck::cast_slice::<_, u8>(&a.plants) == bytemuck::cast_slice::<_, u8>(&b.plants) && a.bounds.low == b.bounds.low && a.bounds.high == b.bounds.high));
        }
        assert!(bytemuck::cast_slice::<_, u8>(&made.people) == bytemuck::cast_slice::<_, u8>(&read.people));
        assert!(bytemuck::cast_slice::<_, u8>(&made.lamps) == bytemuck::cast_slice::<_, u8>(&read.lamps));
        assert!(bytemuck::cast_slice::<_, u8>(&made.hall.1) == bytemuck::cast_slice::<_, u8>(&read.hall.1));
        assert!(made.marks.layers == read.marks.layers && made.marks.data == read.marks.data);
        assert_eq!(made.berths.len(), read.berths.len());
        assert_eq!(made.bays.len(), read.bays.len());
        for (a, b) in made.bays.iter().zip(&read.bays) {
            assert_eq!((a.body, a.wheels, a.team, a.driver, a.compound), (b.body, b.wheels, b.team, b.driver, b.compound));
        }
        assert_eq!(track.screens.get().unwrap().len(), fresh.screens.get().unwrap().len());
    }
}

#[test]
fn a_broken_or_foreign_file_is_refused() {
    let track = Track::named("spielberg").unwrap();
    let kept = World::build(&track).pack(&track);
    assert!(World::unpack(&kept[..kept.len() / 2], &track).is_none());
    assert!(World::unpack(&kept, &Track::named("monza").unwrap()).is_none());
    assert!(World::unpack(&[], &track).is_none());
}
