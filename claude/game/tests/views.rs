use apex::broadcast::{post, segment, sees};
use apex::game::{Game, View};
use apex::track::Track;
use apex::world::World;
use glam::Vec3;

const FRAME: f32 = 1.0 / 60.0;
const VIEWS: [View; 4] = [View::Chase, View::Overhead, View::Cockpit, View::Trackside];

#[derive(Debug, Default)]
struct Look {
    jolt: f32,
    turn: f32,
    under: f32,
    outside: f32,
    hidden: f32,
}

fn tour(name: &str) -> [Look; 4] {
    let mut game = Game::on(if name == "aurora" { Track::aurora() } else { Track::named(name).unwrap() }, None);
    game.autopilot = true;
    let mut looks: [Look; 4] = Default::default();
    let mut past: [Vec<(Vec3, Vec3)>; 4] = Default::default();
    let frames = 60 * 75;
    for _ in 0..frames {
        game.advance(Default::default(), FRAME);
        for (k, view) in VIEWS.into_iter().enumerate() {
            game.view = view;
            let camera = game.camera();
            let look = &mut looks[k];
            let gaze = (camera.target - camera.eye).normalize();
            let (height, _, _, at) = game.track.ground(camera.eye.x, camera.eye.z, Some(game.car.track_index()).filter(|_| view != View::Trackside));
            let side = (at.d > 0.0) as usize;
            look.under = look.under.max(height + 0.25 - camera.eye.y);
            look.outside = look.outside.max(at.d.abs() - game.track.at(at.s).barrier[side]);
            let seen = &mut past[k];
            seen.push((camera.eye, gaze));
            if let [.., (a, u), (b, v), (c, w)] = seen[..] {
                let moved = (c - b).length().max((b - a).length());
                if moved < 4.0 {
                    look.jolt = look.jolt.max((c - 2.0 * b + a).length());
                    look.turn = look.turn.max((w - 2.0 * v + u).length().to_degrees());
                }
            }
            let there = game.car.position + Vec3::Y * 0.6;
            look.hidden += (view == View::Trackside && !sees(&game.track, camera.eye, there)) as u8 as f32 / frames as f32;
        }
    }
    looks
}

#[test]
fn no_view_shakes_hides_the_car_or_leaves_the_circuit() {
    for name in ["monaco", "spa", "spielberg", "suzuka", "baku", "singapore", "zandvoort", "budapest", "aurora"] {
        for (view, look) in VIEWS.into_iter().zip(tour(name)) {
            assert!(look.under <= 0.0 && look.outside <= 0.0, "{name} {view:?} {look:?}");
            assert!(look.jolt < 0.03 && look.turn < if view == View::Trackside { 3.0 } else { 0.35 }, "{name} {view:?} {look:?}");
            assert!(look.hidden < 0.06, "{name} {view:?} {look:?}");
        }
    }
}

#[test]
fn every_television_camera_sees_the_wheels_of_the_cars() {
    for name in ["spa", "silverstone", "spielberg", "suzuka", "austin", "monaco", "zandvoort", "budapest"] {
        let track = Track::named(name).unwrap();
        let posts = segment(&track, track.length - 50.0) + 1;
        let (mut seen, mut asked, mut worst) = (0, 0, (0, 0));
        for k in 0..posts {
            let eye = post(&track, k);
            let mut lost = 0;
            for step in 0..34 {
                let sample = track.at(k as f32 * 170.0 - 40.0 + step as f32 * 5.0);
                let there = sample.pos + sample.right * sample.line + Vec3::Y * 0.25;
                let clear = sees(&track, eye, there);
                lost += !clear as usize;
                seen += clear as usize;
                asked += 1;
            }
            worst = worst.max((lost, k));
        }
        println!("{name} {:.3} worst {worst:?}", seen as f32 / asked as f32);
        assert!(seen as f32 > asked as f32 * 0.96 && worst.0 < 8, "{name} {seen} of {asked}, worst {worst:?}");
    }
}

#[test]
fn nothing_beside_the_track_stands_before_a_television_camera() {
    for name in ["monza", "monaco", "spa", "singapore"] {
        let track = Track::named(name).unwrap();
        World::build(&track);
        let screens = track.screens.get().unwrap();
        let posts = segment(&track, track.length - 50.0) + 1;
        let (mut lost, mut asked, mut worst) = (0, 0, (0, 0));
        for k in 0..posts {
            let eye = post(&track, k);
            let hidden = (0..34)
                .filter(|step| {
                    let sample = track.at(k as f32 * 170.0 - 40.0 + *step as f32 * 5.0);
                    screens.hide(eye, sample.pos + sample.right * sample.line + Vec3::Y * 0.6)
                })
                .count();
            (lost, asked, worst) = (lost + hidden, asked + 34, worst.max((hidden, k)));
        }
        println!("{name} cells {} lost {lost} of {asked} worst {worst:?}", screens.len());
        assert!((lost as f32) < asked as f32 * 0.04 && worst.0 < 9, "{name} lost {lost} of {asked}, worst {worst:?}");
    }
}

#[test]
fn the_television_camera_follows_a_car_through_the_pit_lane() {
    let names = ["barcelona", "monaco", "spa", "singapore", "monza", "suzuka"];
    let work = |name: &str| {
        let track = Track::named(name).unwrap();
        World::build(&track);
        let mut game = Game::on(track, None);
        game.begin(3, 60.0, 5, 0, false);
        game.view = View::Trackside;
        let lane = game.track.lane.unwrap();
        let screens = game.track.screens.get().unwrap().clone();
        let (mut asked, mut lost, mut cuts, mut before) = (0, 0, 0, None::<Vec3>);
        for stall in [0, 9, 21] {
            let race = game.race.as_mut().unwrap();
            let k = race.player.unwrap();
            race.racers[k].stall = stall;
            let (from, to) = lane.walled;
            for step in 0..((to - from) / 4.0) as usize {
                let along = from + 2.0 + step as f32 * 4.0;
                let d = lane.path(along, 0.0, game.track.half_width, Some(stall));
                game.put(lane.at(along), d, 0.0);
                let camera = game.camera();
                let car = game.shown().transform_point3(Vec3::Y * 0.6);
                cuts += before.is_some_and(|eye| eye.distance(camera.eye) > 0.5) as usize;
                before = Some(camera.eye);
                asked += 1;
                lost += screens.hide(camera.eye, car) as usize;
                let at_work = (along - lane.stall(stall).0).abs() < 3.0;
                assert!(!at_work || !screens.hide(camera.eye, car) && camera.eye.distance(car) < 20.0, "{name} stall {stall} {:?} {car:?}", camera.eye);
                assert!(!screens.crowd(camera.eye, 0.45), "{name} stall {stall} along {along} camera inside something");
            }
        }
        println!("{name} lost {lost} of {asked}, cuts {cuts}");
        assert!((lost as f32) < asked as f32 * 0.05 && cuts as f32 <= asked as f32 * 4.0 / 90.0 + 9.0, "{name} lost {lost} of {asked}, cuts {cuts}");
    };
    std::thread::scope(|scope| names.chunks(2).for_each(|names| drop(scope.spawn(move || names.iter().for_each(|name| work(name))))));
}
