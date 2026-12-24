use apex::rival::Course;
use apex::setup::{advise, Kit};
use apex::track::Track;
use std::time::Instant;

fn main() {
    for name in std::env::args().skip(1) {
        let started = Instant::now();
        let track = Track::named(&name).expect("track");
        let made = started.elapsed();
        let advice = advise(&Course::new(&track), &Kit::default(), None);
        println!("{name}: track {made:?}, advice {:?} {:?}", started.elapsed() - made, advice.setup);
    }
}
