use apex::{assets, plates};
use glam::Vec3;

fn spans() -> Vec<f32> {
    serde_json::from_str(include_str!("../data/trees.json")).unwrap()
}

fn seen(plate: &assets::Pixels, kind: usize, view: usize) -> (f32, f32, f32, f32) {
    let size = plate.width as usize / plates::VIEWS;
    let (mut left, mut right, mut top, mut filled) = (1.0f32, 0.0f32, 1.0f32, 0usize);
    for y in 0..size {
        for x in 0..size {
            let at = ((kind * size + y) * plate.width as usize + view * size + x) * 4;
            if plate.levels[0][at + 3] > 110 {
                let (u, v) = ((x as f32 + 0.5) / size as f32, (y as f32 + 0.5) / size as f32);
                (left, right, top) = (left.min(u), right.max(u), top.min(v));
                filled += 1;
            }
        }
    }
    (left, right, top, filled as f32 / (size * size) as f32)
}

#[test]
fn a_far_tree_has_the_outline_of_the_near_one() {
    let shapes = assets::tree_shapes().unwrap();
    let (colour, _) = plates::trees(&shapes, &spans()).unwrap();
    for (kind, (shape, span)) in shapes.iter().zip(spans()).enumerate() {
        for view in 0..plates::VIEWS {
            let turn = view as f32 / plates::VIEWS as f32 * std::f32::consts::TAU;
            let right = Vec3::new(turn.cos(), 0.0, -turn.sin());
            let points = shape.indices.iter().map(|k| Vec3::from_slice(&shape.vertices[*k as usize][..3]));
            let (mut low, mut high, mut tall) = (0.0f32, 0.0f32, 0.0f32);
            for p in points {
                (low, high, tall) = (low.min(p.dot(right)), high.max(p.dot(right)), tall.max(p.y));
            }
            assert!(low > -span * 0.5 && high < span * 0.5 && tall < span, "{kind} {view}");
            let (left, right, top, filled) = seen(&colour, kind, view);
            assert!((left - 0.5 - low / span).abs() < 0.06 && (right - 0.5 - high / span).abs() < 0.06, "{kind} {view} {left} {right}");
            assert!((1.0 - top - tall / span).abs() < 0.06, "{kind} {view} {top}");
            assert!((0.05..0.75).contains(&filled), "{kind} {view} {filled}");
        }
    }
}
