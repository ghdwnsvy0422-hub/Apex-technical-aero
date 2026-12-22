use apex::sim::cornering;
use apex::track::Track;

fn main() {
    let mut words = std::env::args().skip(1);
    let track = Track::named(&words.next().unwrap()).unwrap();
    let from: f32 = words.next().unwrap().parse().unwrap();
    let to: f32 = words.next().unwrap().parse().unwrap();
    let mut s = from;
    while s < to {
        let sample = track.at(s);
        let (a, b, c) = (track.at(s - 6.0).line_pos, sample.line_pos, track.at(s + 6.0).line_pos);
        let (u, v) = (b - a, c - b);
        let k = 2.0 * (u.x * v.z - u.z * v.x) / (u.length() * v.length() * (c - a).length());
        let road = sample.curvature;
        println!("s {s:.0} line {:5.1} line radius {:7.0} road radius {:7.0} speed {:.0} grip at 45 {:.1}", sample.line, 1.0 / k, 1.0 / road, sample.speed * 3.6, cornering(45.0, &apex::setup::Tune::default()));
        s += 10.0;
    }
}
