use crate::pads::Signal;

pub enum Plugs {
    Missing,
}

impl Plugs {
    pub fn open(_: Option<&str>) -> Plugs {
        Plugs::Missing
    }

    pub fn poll(&mut self) -> Vec<Signal> {
        Vec::new()
    }

    pub fn shake(&mut self, _: f32, _: f32) {}
}
