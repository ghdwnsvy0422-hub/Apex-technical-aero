use crate::game::{portrait, Game, View};
use crate::crew::Works;
use crate::menu::circuit;
use crate::mesh::Particle;
use crate::props::stand_reach;
use crate::race::{slot, Kind, Phase};
use crate::render::{Camera, CarView, Glass};
use crate::sim::{Car, WHEEL_RADIUS};
use crate::sound::Tune;
use crate::spray::Wet;
use crate::track::{mix, smoothstep, Track};
use glam::{Mat4, Quat, Vec3};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::LazyLock;

const SWING_SECONDS: f32 = 0.16;
const SWING_TURN: f32 = 0.85;
const BLACKOUT: f32 = 0.5;
const WAKING: f32 = 0.7;
const WHEELBASE: f32 = 3.4;
const SPEEDS: (f32, f32) = (24.0, 88.0);
const FOLLOWING: f32 = 9.0;
const EDGE: f32 = 0.6;
const OVER_WALLS: f32 = 2.4;
const CLEAR_OF_GROUND: f32 = 0.28;
const PASS_ROOM: f32 = 2.3;
const PASS_LENS: (f32, f32) = (0.36, 1.15);
const PEEKS: usize = 24;
const SWOOPS: [f32; 6] = [1.0, -1.0, 0.6, -0.6, 0.3, -0.3];
const PIT_WALK: f32 = 5.2;

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Shot {
    Sight,
    Grid,
    Garage,
    Crowd,
    Pass,
    Chase,
    Lead,
    Roll,
    Wheel,
    Tail,
    Helmet,
    Top,
    Home,
}

impl Shot {
    pub fn is_of_a_car(self) -> bool {
        matches!(self, Shot::Chase | Shot::Lead | Shot::Roll | Shot::Wheel | Shot::Tail | Shot::Helmet | Shot::Top | Shot::Home)
    }

    fn names_the_place(self) -> bool {
        matches!(self, Shot::Sight | Shot::Pass | Shot::Chase | Shot::Top)
    }
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
enum Trick {
    None,
    Black,
    Flash,
    Ramp,
    Slow,
    Whip,
}

#[derive(Deserialize, Clone)]
struct RawCut(Shot, f32, usize, Trick);

#[derive(Deserialize)]
struct Spot(f32, String);

#[derive(Deserialize)]
struct Sight {
    name: String,
    eye: [f32; 3],
    drift: [f32; 3],
    look: [f32; 3],
    fov: f32,
    #[serde(default)]
    straight: bool,
}

#[derive(Deserialize)]
struct Reel {
    title: String,
    edit: String,
    spots: Vec<Spot>,
    #[serde(default)]
    sights: Vec<Sight>,
}

#[derive(Deserialize)]
struct Reels {
    edits: HashMap<String, Vec<RawCut>>,
    circuits: HashMap<String, Reel>,
}

#[derive(Deserialize)]
struct Bars {
    intro: f32,
    drop: f32,
    slow: f32,
    rush: f32,
}

#[derive(Deserialize)]
struct Song {
    bpm: f32,
}

#[derive(Deserialize)]
struct Songs {
    bars: Bars,
    circuits: HashMap<String, Song>,
}

static REELS: LazyLock<Reels> = LazyLock::new(|| serde_json::from_str(include_str!("../data/openings.json")).expect("bundled openings are valid"));
static SONGS: LazyLock<Songs> = LazyLock::new(|| serde_json::from_str(include_str!("../data/anthems.json")).expect("bundled songs are valid"));

pub const SKIP: [&str; 2] = ["PRESS ANY KEY TO SKIP", "PRESS ANY BUTTON TO SKIP"];

#[derive(Clone, Debug)]
pub struct Caption {
    pub title: String,
    pub line: String,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Look {
    pub flash: f32,
    pub split: f32,
    pub dark: f32,
    pub grey: f32,
}

pub struct Still {
    pub shot: Shot,
    pub camera: Camera,
    pub cars: Vec<CarView>,
    pub look: Look,
    pub glass: Glass,
    pub fresh: bool,
    pub place: Option<String>,
    pub title: f32,
    pub since: f32,
    pub swing: f32,
    pub indoors: bool,
    pub works: Works,
    pub particles: Vec<Particle>,
    pub air: Option<Air>,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Air {
    pub wet: Wet,
    pub lights: f32,
}

struct Cut {
    shot: Shot,
    from: f32,
    beats: f32,
    pick: usize,
    trick: Trick,
}

struct Framing {
    eye: Vec3,
    target: Vec3,
    up: Vec3,
    fov: f32,
    blur: f32,
    cars: Vec<CarView>,
    indoors: bool,
}

pub struct Opening {
    tune: Tune,
    caption: Caption,
    reel: &'static Reel,
    beat: f32,
    cuts: Vec<Cut>,
    sections: [f32; 3],
    clock: f32,
    told: Option<usize>,
    skipped: bool,
}

fn place(track: &Track, s: f32, d: f32, height: f32) -> Vec3 {
    let sample = track.at(s);
    sample.pos + sample.right * d + Vec3::Y * height
}

fn ramp(a: f32, b: f32, u: f32) -> f32 {
    a * u + (b - a) * (u.powi(3) - u.powi(4) * 0.5)
}

fn racing_line(track: &Track, s: f32) -> f32 {
    let room = track.half_width - 1.4;
    track.at(s).line.clamp(-room, room)
}

fn running(track: &Track, seat: (usize, usize), tyre: usize, s: f32, aside: f32, speed: f32) -> CarView {
    let s = s.rem_euclid(track.length);
    let room = track.half_width - 1.2;
    let line = (racing_line(track, s) + aside).clamp(-room, room);
    let slope = (racing_line(track, s + 4.0) - racing_line(track, s - 4.0)) / 8.0;
    let mut car = Car::on_grid(track, s, line);
    car.rotation = Quat::from_axis_angle(car.up(), -slope.atan()) * car.rotation;
    car.velocity = car.forward() * speed;
    let steer = (track.at(s).curvature * WHEELBASE).atan().clamp(-0.3, 0.3);
    for (k, wheel) in car.wheels.iter_mut().enumerate() {
        wheel.steer = if k < 2 { steer } else { 0.0 };
        wheel.spin = speed / WHEEL_RADIUS;
        wheel.angle = (s / WHEEL_RADIUS).rem_euclid(std::f32::consts::TAU);
    }
    portrait(&car, seat, tyre)
}

fn inside(track: &Track, eye: Vec3) -> Vec3 {
    let (ground, _, _, at) = track.ground(eye.x, eye.z, None);
    let sample = track.at(at.s);
    let wall = sample.barrier[(at.d > 0.0) as usize] - EDGE;
    let eye = if at.d.abs() > wall && eye.y < ground + OVER_WALLS { eye - sample.right * (at.d - wall * at.d.signum()) } else { eye };
    let ground = track.ground(eye.x, eye.z, None).0;
    eye.with_y(eye.y.max(ground + CLEAR_OF_GROUND))
}

fn high(track: &Track, eye: Vec3) -> Vec3 {
    eye.with_y(eye.y.max(track.terrain_height(eye.x, eye.z).0 + OVER_WALLS))
}

impl Reel {
    fn spot(&self, pick: usize) -> &Spot {
        &self.spots[pick % self.spots.len()]
    }

    fn view(&self, track: &Track, pick: usize, share: f32) -> (Vec3, Vec3, f32, f32) {
        match self.sights.get(pick) {
            Some(Sight { eye, drift, look, fov, straight, .. }) => {
                let [s, d, h] = std::array::from_fn(|k| eye[k] + drift[k] * share);
                (high(track, if *straight { place(track, look[0], d, h) + track.at(look[0]).tangent * (s - look[0]) } else { place(track, s, d, h) }), place(track, look[0], look[1], look[2]), *fov, look[0])
            }
            None => {
                let s = self.spot([1, 3, 6][pick % 3]).0;
                let away = if track.street { 0.0 } else { if track.at(s).curvature > 0.0 { -1.0 } else { 1.0 } };
                let eye = place(track, s - 125.0 + 45.0 * share, away * 16.0, 44.0 - 16.0 * share);
                (high(track, eye), place(track, s + 8.0, 0.0, 0.0), 46.0, s)
            }
        }
    }
}

pub fn views(track: &Track) -> Vec<(Vec3, Vec3, f32)> {
    let moments = || (0..3).flat_map(|pick| (0..=8).map(move |k| (pick, k as f32 / 8.0)));
    REELS.circuits.get(&track.id).map_or(Vec::new(), |reel| {
        moments().map(|(pick, share)| reel.view(track, pick, share)).map(|(eye, target, fov, _)| (eye, target, fov.to_radians())).collect()
    })
}

impl Opening {
    pub fn new(game: &Game) -> Option<Opening> {
        let race = game.race.as_ref()?;
        if race.kind != Kind::Race || race.phase() != Phase::Grid {
            return None;
        }
        let id = game.track.id.as_str();
        let (tune, reel, song) = (Tune::opening(id)?, REELS.circuits.get(id)?, SONGS.circuits.get(id)?);
        let mut from = 0.0;
        let cuts = REELS.edits.get(&reel.edit)?.iter().map(|RawCut(shot, beats, pick, trick)| {
            let cut = Cut { shot: *shot, from, beats: *beats, pick: *pick, trick: *trick };
            from += beats;
            cut
        });
        let Bars { intro, drop, slow, .. } = SONGS.bars;
        let sections = [intro * 4.0, (intro + drop) * 4.0, (intro + drop + slow) * 4.0];
        let circuit = circuit(id);
        let line = format!("{}   {:.2} KM   {} LAPS", circuit.name.to_uppercase(), circuit.length / 1000.0, circuit.laps);
        let caption = Caption { title: reel.title.clone(), line };
        Some(Opening { tune, caption, reel, beat: 60.0 / tune.bpm().unwrap_or(song.bpm), cuts: cuts.collect(), sections, clock: 0.0, told: None, skipped: false })
    }

    pub fn tune(&self) -> Tune {
        self.tune
    }

    pub fn caption(&self) -> &Caption {
        &self.caption
    }

    pub fn seconds(&self) -> f32 {
        let Bars { intro, drop, slow, rush } = SONGS.bars;
        (intro + drop + slow + rush) * 4.0 * self.beat
    }

    pub fn beats(&self) -> Vec<f32> {
        self.cuts.iter().map(|cut| cut.from).collect()
    }

    pub fn clock(&self) -> f32 {
        self.clock
    }

    pub fn is_over(&self) -> bool {
        self.skipped || self.clock >= self.seconds()
    }

    pub fn is_skipped(&self) -> bool {
        self.skipped
    }

    pub fn skip(&mut self) {
        self.skipped = !self.is_over() || self.skipped;
    }

    pub fn advance(&mut self, dt: f32) {
        if !self.skipped {
            self.clock += dt;
        }
    }

    pub fn echo(&self) -> Look {
        let since = self.clock - self.seconds();
        let flash = if self.skipped || since < 0.0 { 0.0 } else { 0.85 * (-since * 5.0).exp() };
        Look { flash: if flash < 0.01 { 0.0 } else { flash }, ..Default::default() }
    }

    pub fn still(&mut self, game: &Game) -> Still {
        let beat = (self.clock / self.beat).min(self.seconds() / self.beat - 1e-3);
        let number = self.cuts.iter().rposition(|cut| cut.from <= beat).unwrap_or(0);
        let cut = &self.cuts[number];
        let length = cut.beats * self.beat;
        let since = (beat - cut.from) * self.beat;
        let left = length - since;
        let share = since / length;
        let view = self.view(game, number, cut, share, length);
        let (lively, kick) = (game.shake, (-beat.fract() * self.beat * 8.0).exp());
        let [drop, slow, rush] = self.sections;
        let hot = (drop..slow).contains(&beat) || beat >= rush;
        let next = self.cuts.get(number + 1);
        let leaving = if next.is_some_and(|next| next.trick == Trick::Whip) { (1.0 - left / SWING_SECONDS).clamp(0.0, 1.0).powi(2) } else { 0.0 };
        let arriving = if cut.trick == Trick::Whip { -(1.0 - since / SWING_SECONDS).clamp(0.0, 1.0).powi(2) } else { 0.0 };
        let swing = if lively { (leaving + arriving) * SWING_TURN } else { 0.0 };
        let punch = if lively && hot { 0.16 * (-since * 9.0).exp() + 0.035 * kick } else { 0.0 };
        let ahead = view.target - view.eye;
        let mut target = view.eye + Quat::from_rotation_y(swing) * ahead;
        if lively && hot && cut.shot != Shot::Home {
            let trembling = Vec3::new((self.clock * 83.0).sin(), (self.clock * 101.0).sin(), (self.clock * 67.0).sin());
            target += trembling * ahead.length() * 0.008 * kick;
        }
        let struck = cut.trick == Trick::Flash;
        let flash = match () {
            _ if !lively => 0.0,
            _ if struck => 0.80 * (-since * 9.0).exp(),
            _ if hot && cut.beats >= 1.0 => 0.10 * (-since * 11.0).exp(),
            _ => 0.0,
        };
        let split = if lively && hot { (if struck { 0.35 } else { 0.15 }) * (-since * 8.0).exp() + 0.06 * kick } else { 0.0 };
        let black = cut.trick == Trick::Black && cut.beats - (beat - cut.from) <= BLACKOUT;
        let dark = if black { 1.0 } else { 1.0 - smoothstep(0.0, WAKING, self.clock) };
        let grey = if (slow..rush).contains(&beat) { 0.6 } else if beat < drop { 0.35 } else if hot && !matches!(cut.shot, Shot::Home) { -1.0 } else { 0.0 };
        let home = cut.shot == Shot::Home;
        let sharp = if cut.shot == Shot::Chase { view.eye.distance(view.cars[0].body.w_axis.truncate()) } else { view.eye.distance(target) };
        let place = cut.shot.names_the_place().then(|| self.name(cut)).filter(|name| cut.beats >= 1.0 && dark < 0.5 && !self.cuts[..number].iter().any(|past| past.shot.names_the_place() && past.beats >= 1.0 && self.name(past) == *name));
        Still {
            shot: cut.shot,
            camera: Camera { eye: view.eye, target, up: view.up, fov: view.fov * (1.0 + punch) },
            cars: view.cars,
            look: Look { flash, split, dark, grey },
            glass: Glass { flare: 0.7, distance: sharp, blur: if home { 0.0 } else { view.blur }, ..Default::default() },
            fresh: self.told.replace(number) != Some(number),
            place,
            title: if number == 0 { smoothstep(0.0, 0.35, since) * smoothstep(0.0, 0.25, left) } else { 0.0 },
            since,
            swing,
            indoors: view.indoors,
            works: Works::default(),
            particles: Vec::new(),
            air: None,
        }
    }

    fn name(&self, cut: &Cut) -> String {
        match (cut.shot, self.reel.sights.get(cut.pick)) {
            (Shot::Sight, Some(sight)) => sight.name.clone(),
            (Shot::Sight, None) => self.reel.spot([1, 3, 6][cut.pick % 3]).1.clone(),
            _ => self.reel.spot(cut.pick).1.clone(),
        }
    }

    fn view(&self, game: &Game, number: usize, cut: &Cut, share: f32, length: f32) -> Framing {
        match cut.shot {
            Shot::Sight => self.sight(game, cut.pick, share),
            Shot::Grid => grid(game, share),
            Shot::Garage => garage(game, share),
            Shot::Crowd => crowd(game, cut.pick, share).unwrap_or_else(|| self.sight(game, cut.pick, share)),
            Shot::Home => home(game, share),
            _ => self.drive(game, number, cut, share, length),
        }
    }

    fn sight(&self, game: &Game, pick: usize, share: f32) -> Framing {
        let track = &game.track;
        let speed = |s: f32| track.at(s).speed.clamp(SPEEDS.0, SPEEDS.1);
        let (eye, target, fov, s) = self.reel.view(track, pick, share);
        let own = seats(game);
        let cars = (0..own.len().min(6)).map(|k| running(track, own[k].0, own[k].1, s - 40.0 - 19.0 * k as f32 + speed(s) * share * 1.6, 0.0, speed(s))).collect();
        Framing { eye, target, up: Vec3::Y, fov: fov.to_radians(), blur: 0.0, cars, indoors: false }
    }

    fn drive(&self, game: &Game, number: usize, cut: &Cut, share: f32, length: f32) -> Framing {
        let track = &game.track;
        let at = self.reel.spot(cut.pick).0;
        let sample = track.at(at);
        let speed = sample.speed.clamp(SPEEDS.0, SPEEDS.1);
        let pace = match cut.trick {
            Trick::Ramp => (1.6, 0.35),
            Trick::Slow => (0.13, 0.13),
            Trick::Flash => (1.15, 1.15),
            _ => (1.0, 1.0),
        };
        let gone = |u: f32| ramp(pace.0, pace.1, u) * speed * length;
        let own = pace.0 < 0.2 || number % 2 == 0;
        let mut seats = seats(game);
        if !own {
            let turn = (1 + number % (seats.len() - 1).max(1)) % seats.len();
            seats.rotate_left(turn);
        }
        let passing = cut.shot == Shot::Pass;
        let meeting = gone(if passing { 0.55 } else { 0.5 });
        let s = at + gone(share) - meeting;
        let (count, gap) = match cut.shot {
            Shot::Pass => (5, 13.0),
            Shot::Top => (3, 11.0),
            Shot::Roll => (2, 10.0),
            _ => (4, FOLLOWING),
        };
        let behind = !matches!(cut.shot, Shot::Chase | Shot::Tail);
        let shown = speed * mix(pace.0, pace.1, smoothstep(0.0, 1.0, share));
        let cars: Vec<CarView> = (0..count.min(seats.len()))
            .map(|k| {
                let (seat, tyre) = seats[k];
                let back = k as f32 * gap * if behind { -1.0 } else { 1.0 };
                let aside = if k == 0 { 0.0 } else { [0.0, 2.6, -2.2][k % 3] };
                running(track, seat, tyre, s + back, aside, shown)
            })
            .collect();
        if passing {
            return self.pass(track, at, cars, share);
        }
        let body = cars[0].body;
        let d = racing_line(track, s);
        let here = track.at(s);
        let room = [here.barrier[0] + d, here.barrier[1] - d];
        let side = if room[1] > room[0] { 1.0 } else { -1.0 };
        let slide = mix(-0.5, 0.5, share);
        let wide = (room[(side > 0.0) as usize] - 0.9).clamp(2.6, 6.4);
        let (eye, look, fov, blur) = match cut.shot {
            Shot::Chase => ([side * 0.7, 0.62 + 0.2 * slide, 5.0 - 0.9 * slide], [0.0, 0.62, -7.0], 74.0, 1.5),
            Shot::Lead => ([side * (0.9 + 0.8 * slide), 0.38, -5.6 + 0.9 * slide], [0.0, 0.55, -0.6], 50.0, 4.0),
            Shot::Roll => ([side * wide, 0.75, -0.6 - 2.6 * slide], [0.0, 0.42, -0.5 - 0.5 * slide], 46.0 * 5.0 / wide.max(4.0), 4.0),
            Shot::Wheel => ([side * 2.15, 0.52 + 0.1 * slide, -3.1 + 0.8 * slide], [side * 0.7, 0.36, -1.75], 44.0, 6.0),
            Shot::Tail => ([side * (0.75 - 0.4 * slide), 0.55, 4.6 - 0.5 * slide], [0.0, 0.48, 1.6], 40.0, 5.0),
            Shot::Helmet => ([side * 1.55, 1.18 + 0.1 * slide, -2.3 + 0.7 * slide], [0.0, 0.72, -0.1], 38.0, 6.0),
            _ => ([0.0, 13.0 - 3.0 * slide, 0.5], [0.0, 0.0, -1.6], 44.0, 0.0),
        };
        let eye = body.transform_point3(Vec3::from(eye));
        let up = if cut.shot == Shot::Top { body.transform_vector3(Vec3::NEG_Z) } else { Vec3::Y };
        Framing { eye: inside(track, eye), target: body.transform_point3(Vec3::from(look)), up, fov: f32::to_radians(fov), blur, cars, indoors: false }
    }

    fn pass(&self, track: &Track, at: f32, cars: Vec<CarView>, share: f32) -> Framing {
        let sample = track.at(at);
        let side = (racing_line(track, at) > 0.0) as usize;
        let sign = if side == 0 { -1.0 } else { 1.0 };
        let d = sign * (track.half_width + 2.4).min(sample.barrier[side] - EDGE);
        let eye = inside(track, place(track, at, d, 0.5));
        let hero = cars[0].body.transform_point3(Vec3::new(0.0, 0.5, -0.4));
        let rest = place(track, at + 30.0, 0.0, 0.6);
        let away = smoothstep(0.62, 1.0, share);
        let target = eye + ((hero - eye).normalize() * (1.0 - away) + (rest - eye).normalize() * away).normalize_or(Vec3::X) * hero.distance(eye).max(3.0);
        Framing { eye, target, up: Vec3::Y, fov: (2.0 * (PASS_ROOM / hero.distance(eye)).atan()).clamp(PASS_LENS.0, PASS_LENS.1), blur: 1.5, cars, indoors: false }
    }
}

fn seats(game: &Game) -> Vec<((usize, usize), usize)> {
    let cars = game.views();
    cars.iter().map(|car| ((car.team, car.driver), car.compound as usize)).collect()
}

fn grid(game: &Game, share: f32) -> Framing {
    let track = &game.track;
    let front = slot(track, 0).0;
    let eye = place(track, front + 9.0 - 26.0 * share, 0.0, 0.42 + 0.5 * share);
    let target = place(track, front - 14.0 - 26.0 * share, track.grid_offset() * 0.4, 0.5);
    Framing { eye: inside(track, eye), target, up: Vec3::Y, fov: 58f32.to_radians(), blur: 3.0, cars: game.views(), indoors: false }
}

fn garage(game: &Game, share: f32) -> Framing {
    let track = &game.track;
    let Some(lane) = track.lane else { return grid(game, share) };
    let (along, _) = lane.stall(game.team * 2);
    let s = lane.at(along);
    let door = lane.wall + crate::track::GARAGE_DOOR;
    let eye = place(track, s - 5.0 + 4.0 * share, lane.sign() * (door - PIT_WALK), 1.35);
    let target = place(track, s + 0.5, lane.sign() * (door + 3.0), 1.0);
    Framing { eye, target, up: Vec3::Y, fov: 52f32.to_radians(), blur: 2.0, cars: game.views(), indoors: true }
}

fn crowd(game: &Game, pick: usize, share: f32) -> Option<Framing> {
    let track = &game.track;
    let mut stands: Vec<_> = track.surroundings.stands.iter().collect();
    stands.sort_by(|a, b| (b.length_m * b.rows as f32).total_cmp(&(a.length_m * a.rows as f32)));
    let stand = stands.get(pick).or(stands.first())?;
    let side = stand.side.index();
    let sign = if side == 1 { 1.0 } else { -1.0 };
    let reach = stand_reach(track, stand.at_m, stand.length_m, side, stand.gap_m);
    let straight = |s: &f32| [-9.0, 0.0, 9.0].map(|by| track.at(s + by).curvature.abs()).into_iter().fold(0.0, f32::max);
    let along = (1..10).map(|k| stand.at_m + 6.0 + (stand.length_m - 12.0) * k as f32 / 10.0);
    let s = along.min_by(|a, b| straight(a).total_cmp(&straight(b)))?;
    let floor = track.profile(&track.at(s), sign * reach).0 - track.at(s).pos.y;
    let eye = place(track, s - 5.0 + 3.0 * share, sign * (reach - 1.4), floor + 3.9);
    let target = place(track, s + 2.0, sign * (reach + 4.5), floor + 4.2);
    Some(Framing { eye, target, up: Vec3::Y, fov: 42f32.to_radians(), blur: 3.0, cars: game.views(), indoors: true })
}

fn home(game: &Game, share: f32) -> Framing {
    let body: Mat4 = game.car_view().body;
    let seen = body.transform_point3(Vec3::new(0.0, 0.7, 0.0));
    let blocked = |by: &f32| {
        let Some(screens) = game.track.screens.get() else { return 0 };
        (0..=PEEKS).map(|k| swoop(game, body, k as f32 / PEEKS as f32, *by).eye).filter(|eye| screens.crowd(*eye, 1.0) || screens.hide(*eye, seen)).count()
    };
    let by = SWOOPS.into_iter().min_by_key(blocked).unwrap_or(1.0);
    let camera = swoop(game, body, share, by);
    Framing { eye: camera.eye, target: camera.target, up: camera.up, fov: camera.fov, blur: 0.0, cars: game.views(), indoors: false }
}

fn swoop(game: &Game, body: Mat4, share: f32, by: f32) -> Camera {
    let race = game.camera();
    let swept = 1.0 - (1.0 - share).powi(3);
    let near = matches!(game.view, View::Chase);
    let yaw = mix(168.0, if near { 0.0 } else { 28.0 }, swept).to_radians();
    let distance = mix(34.0, 5.4, swept);
    let height = mix(5.0, 1.7, swept) + (yaw.sin() * 1.1).max(0.0);
    let eye = body.transform_point3(Vec3::new(yaw.sin() * by * distance.min(7.0), height, yaw.cos() * distance));
    let target = body.transform_point3(Vec3::new(0.0, 0.5, -0.3));
    let landed = if near { smoothstep(0.35, 0.96, share) } else { 0.0 };
    Camera { eye: eye.lerp(race.eye, landed), target: target.lerp(race.target, landed), up: Vec3::Y, fov: mix(52f32.to_radians(), race.fov, landed) }
}
