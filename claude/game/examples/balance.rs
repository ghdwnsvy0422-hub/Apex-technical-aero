use apex::rival::Course;
use apex::setup::Tune;
use apex::track::Track;

fn main() {
    for name in std::env::args().skip(1) {
        let course = Course::new(&Track::named(&name).expect("track"));
        let base = course.lap(&Tune::default());
        let gain = |tune: Tune| (course.lap(&tune) - base) * 70.0 / base;
        println!(
            "{name:12} lap {base:6.1} mean {:4.0} | down+5% {:+.3} drag+10% {:+.3} | thrust+4% {:+.3} thrust-4% {:+.3} | gearing+5% {:+.3} -5% {:+.3} | hold+1.5% {:+.3} -1.5% {:+.3} | straights {}",
            course.length / base * 3.6,
            gain(Tune { downforce: 1.05, ..Tune::default() }),
            gain(Tune { drag: 1.10, ..Tune::default() }),
            gain(Tune { thrust: 0.04, ..Tune::default() }),
            gain(Tune { thrust: -0.04, ..Tune::default() }),
            gain(Tune { gearing: 1.05, ..Tune::default() }),
            gain(Tune { gearing: 0.95, ..Tune::default() }),
            gain(Tune { mechanical: 0.015, ..Tune::default() }),
            gain(Tune { mechanical: -0.015, ..Tune::default() }),
            course.straights(500.0)
        );
    }
}
