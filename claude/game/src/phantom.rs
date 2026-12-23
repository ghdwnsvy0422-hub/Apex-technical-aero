use crate::render::CarView;
use glam::Mat4;

const PACE: f32 = 0.1;

#[derive(Default)]
pub struct Phantom {
    trace: Vec<CarView>,
    record: Vec<CarView>,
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
