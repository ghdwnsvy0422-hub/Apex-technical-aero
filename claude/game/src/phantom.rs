use crate::render::CarView;
use crate::sim::WHEEL_RADIUS;
use glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};

const PACE: f32 = 0.1;

#[derive(Default)]
pub struct Phantom {
    trace: Vec<CarView>,
    record: Vec<CarView>,
}

pub type Pose = [f32; 7];

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Reference {
    pub length: f32,
    pub marks: Vec<f32>,
    pub trail: Vec<Pose>,
    pub wheels: Vec<Pose>,
}

fn packed(matrix: Mat4) -> Pose {
    let (_, turn, place) = matrix.to_scale_rotation_translation();
    [place.x, place.y, place.z, turn.x, turn.y, turn.z, turn.w]
}

fn unpacked([x, y, z, a, b, c, d]: Pose) -> Mat4 {
    Mat4::from_rotation_translation(Quat::from_xyzw(a, b, c, d).normalize(), Vec3::new(x, y, z))
}

fn blend(a: Mat4, b: Mat4, share: f32) -> Mat4 {
    let ((_, turn, place), (_, next, there)) = (a.to_scale_rotation_translation(), b.to_scale_rotation_translation());
    Mat4::from_rotation_translation(turn.slerp(next, share), place.lerp(there, share))
}

impl Phantom {
    pub fn due(&self, seconds: f32) -> bool {
        self.trace.len() as f32 * PACE <= seconds
    }

    pub fn note(&mut self, view: CarView) {
        self.trace.push(CarView { ghost: true, ..view });
    }

    pub fn finish(&mut self, best: bool) {
        let lap = std::mem::take(&mut self.trace);
        if best {
            self.record = lap;
        }
    }

    pub fn saved(&self) -> (Vec<Pose>, Vec<Pose>) {
        let wheels = self.record.first().map_or(Vec::new(), |view| view.wheels.iter().map(|wheel| packed(view.body.inverse() * *wheel)).collect());
        (self.record.iter().map(|view| packed(view.body)).collect(), wheels)
    }

    pub fn recall(&mut self, trail: &[Pose], wheels: &[Pose], view: CarView) {
        let Ok(wheels) = <[Pose; 4]>::try_from(wheels) else { return };
        let wheels = wheels.map(unpacked);
        let mut rolled = 0.0;
        let mut last: Option<Vec3> = None;
        self.record = trail
            .iter()
            .map(|pose| {
                let body = unpacked(*pose);
                let place = body.transform_point3(Vec3::ZERO);
                rolled += last.map_or(0.0, |last| last.distance(place));
                last = Some(place);
                CarView { ghost: true, body, wheels: wheels.map(|wheel| body * wheel * Mat4::from_rotation_x(-rolled / WHEEL_RADIUS)), ..view }
            })
            .collect();
    }

    pub fn at(&self, seconds: f32) -> Option<CarView> {
        let place = seconds / PACE;
        let k = place as usize;
        let (a, b) = (self.record.get(k)?, self.record.get(k + 1)?);
        let share = place.fract();
        Some(CarView {
            body: blend(a.body, b.body, share),
            wheels: std::array::from_fn(|k| blend(a.wheels[k], b.wheels[k], share)),
            ..*a
        })
    }
}
