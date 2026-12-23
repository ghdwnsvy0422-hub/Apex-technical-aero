use apex::mesh::material::RED_LAMP;
use apex::props;
use apex::track::Track;
use glam::Vec3;

#[test]
fn every_start_lamp_knows_its_column_and_faces_the_grid() {
    let track = Track::named("monza").unwrap();
    let chunks = props::build(&track).0;
    let line = track.at(4.0);
    let mut columns = [0; 5];
    let mut places = [0.0f32; 5];
    for v in chunks.iter().flat_map(|chunk| &chunk.vertices).filter(|v| v.material & 255 == RED_LAMP) {
        let column = (v.uv[0] / 2.0).floor() as usize;
        columns[column] += 1;
        places[column] = (Vec3::from(v.pos) - line.pos).dot(line.right);
        assert!(Vec3::from(v.normal).dot(line.tangent) < -0.9);
    }
    assert_eq!(columns, [16; 5]);
    assert!(places.windows(2).all(|pair| pair[1] > pair[0] + 0.4), "{places:?}");
}
