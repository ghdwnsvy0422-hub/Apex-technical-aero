use crate::broadcast;
use crate::crew::{self, Visit, Works};
use crate::game::{standing, Game};
use crate::opening::{Air, Look, Shot, Still};
use crate::podium;
use crate::race::{Kind, Phase, Race};
use crate::render::{Camera, CarView, Glass};
use crate::sim::WHEEL_RADIUS;
use crate::sound::Source;
use crate::spray::{aged, Wash, Wet, DAMP, JETS, LINGERING, MISTY, MIST_RATE};
use crate::mesh::Particle;
use crate::track::{smoothstep, Track};
use glam::{Mat4, Vec3};
use std::collections::VecDeque;

const PACE: f32 = 0.1;
const KEPT: f32 = 14.0;
const LOOK_BACK: usize = 30;
const SETTLED: f32 = 3.0;
const FOUGHT: f32 = 26.0;
const UNRULY: f32 = 12.0;
const AGAIN: f32 = 25.0;
const MOST_PASSES: usize = 5;
const SLOW: f32 = 0.55;
const SLOWED: f32 = 0.9;
const LONGEST_STEP: f32 = 0.05;
const RAISED: Vec3 = Vec3::new(0.0, 0.5, 0.0);
const NARROWEST: f32 = 2.6;
const WIDEST: f32 = 12.0;
const DRONE: usize = usize::MAX;
const FLOWN: [f32; 2] = [1.8, 1.6];
const AWAY: f32 = 3.2;
const AHEAD: f32 = 10.0;
const FLYING: f32 = 1.35;
const OVER: f32 = 4.2;
const TIGHT: f32 = 6.0;
const EXCITED: f32 = 1.6;
const ONBOARD: usize = DRONE - 1;
const REAR: usize = DRONE - 2;
const BOX: usize = DRONE - 3;
const BESIDE: f32 = -0.25;
const ALONGSIDE: f32 = 8.0;
const HARD: f32 = 7.0;
const HIDING: f32 = 1.3;
const RUNGS: usize = 7;
const RUNG: f32 = 2.0;
const MOST_HITS: usize = 2;
const EARLY: f32 = 1.5;
const ONBOARD_EYE: Vec3 = Vec3::new(0.0, 1.04, -0.02);
const ONBOARD_LOOK: Vec3 = Vec3::new(0.0, 0.50, -4.0);
const REAR_EYE: Vec3 = Vec3::new(0.0, 1.45, 1.6);
const REAR_LOOK: Vec3 = Vec3::new(0.0, 0.55, 12.0);
const IN_FRAME: f32 = 0.38;
const ONBOARD_FIELD: f32 = 58.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Play {
    Start,
    Pass { by: usize, of: usize, place: usize, lap: u32 },
    Finish { of: usize, place: usize },
    Stop { of: usize, lap: u32, tenths: u32 },
    Crash { of: usize, lap: u32, failed: bool },
    Fastest { of: usize, lap: u32, millis: u32 },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Angle {
    Post,
    Drone,
    Onboard(usize),
    Rear(usize),
    Box(usize),
}

impl Play {
    fn span(self) -> [f32; 2] {
        match self {
            Play::Start => [2.0, 7.5],
            Play::Pass { .. } => [4.5, 3.0],
            Play::Finish { .. } => [4.0, 2.0],
            Play::Stop { .. } => [5.5, 2.5],
            Play::Crash { .. } => [3.0, 4.0],
            Play::Fastest { .. } => [9.0, 0.6],
        }
    }
}

#[derive(Clone)]
struct Seen {
    clock: f32,
    cars: Vec<(CarView, Vec3)>,
    distance: Vec<f32>,
    busy: Vec<bool>,
    visits: Vec<(usize, Visit)>,
    gone: Vec<bool>,
    tracks: Vec<usize>,
    engines: Vec<(f32, f32, usize)>,
    air: Air,
}

struct Clip {
    play: Play,
    moment: f32,
    score: f32,
    seen: Vec<Seen>,
}

impl Clip {
    fn is_beside(&self, by: usize, of: usize, clock: f32) -> bool {
        self.seen.iter().take_while(|seen| seen.clock <= clock).any(|seen| seen.distance[of] - seen.distance[by] < ALONGSIDE)
    }

    fn leader(&self) -> usize {
        let first = &self.seen[0].distance;
        (0..first.len()).max_by(|a, b| first[*a].total_cmp(&first[*b])).unwrap_or(0)
    }

    fn leading(&self) -> usize {
        let seen = self.seen.iter().find(|seen| seen.clock >= self.moment + AWAY).unwrap_or(&self.seen[0]);
        (0..seen.distance.len()).max_by(|a, b| seen.distance[*a].total_cmp(&seen.distance[*b])).unwrap_or(0)
    }

    fn washed(&self, clock: f32, eye: Vec3, water: f32) -> Vec<Particle> {
        let mut puffs = Vec::new();
        if water < DAMP {
            return puffs;
        }
        let latest = (clock * MIST_RATE) as usize;
        for born in (latest.saturating_sub((LINGERING * MIST_RATE) as usize)..=latest).rev() {
            let when = born as f32 / MIST_RATE;
            let before = (self.seen[0].clock - when).max(0.0);
            let at = self.seen.iter().rposition(|seen| seen.clock <= when).unwrap_or(0).min(self.seen.len() - 2);
            let (a, b) = (&self.seen[at], &self.seen[at + 1]);
            let seconds = b.clock - a.clock;
            for k in 0..a.cars.len() {
                let car = between(&a.cars[k], &b.cars[k], ((when - a.clock) / seconds).clamp(0.0, 1.0), seconds);
                for wheel in 2..4 {
                    let wash = Wash { contact: car.wheels[wheel].w_axis.truncate() - Vec3::Y * WHEEL_RADIUS - a.cars[k].1 * before, forward: -car.body.z_axis.truncate(), velocity: a.cars[k].1 };
                    for part in 0..wash.parts(wash.contact.distance(eye)) {
                        if puffs.len() >= MISTY {
                            return puffs;
                        }
                        let salt = (born * 64 + k * 8 + wheel * 4 + part) as f32;
                        let dice = std::array::from_fn(|n| ((salt * 12.989 + n as f32 * 3.7).sin() * 43_758.547).rem_euclid(1.0));
                        puffs.extend(aged(wash.puff(water, part % JETS != 0, 0.0, dice), clock - when));
                    }
                }
            }
        }
        puffs
    }
}

#[derive(Default)]
pub struct Tape {
    ring: VecDeque<Seen>,
    waiting: Vec<(f32, f32, Play)>,
    clips: Vec<Clip>,
    finished: Vec<bool>,
    passes: Vec<(usize, usize, f32)>,
    working: Vec<bool>,
    hit: Vec<f32>,
    lost: Vec<bool>,
    quickest: Option<f32>,
}

impl Tape {
    pub fn is_due(&self, race: &Race) -> bool {
        let unseen = race.racers.iter().zip(&self.finished).any(|(racer, seen)| racer.finish.is_some() && !racer.retired && !seen);
        race.kind == Kind::Race && self.ring.back().is_none_or(|last| race.clock >= last.clock + PACE || unseen && race.clock > last.clock) && race.clock > race.hold() - Play::Start.span()[0] - 0.5
    }

    pub fn plays(&self) -> Vec<Play> {
        self.clips.iter().map(|clip| clip.play).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.clips.is_empty()
    }

    pub fn note(&mut self, race: &Race, track: &Track, view: impl Fn(usize) -> CarView) {
        let clock = race.clock;
        let cars = (0..race.racers.len()).map(|k| (view(k), race.racers[k].car.velocity)).collect();
        let distance = race.racers.iter().map(|racer| racer.distance).collect();
        let away = |k: usize| race.racers[k].retired || track.lane.is_some_and(|lane| lane.encloses(race.racers[k].s, race.racers[k].d));
        let engines = race.racers.iter().map(|racer| (racer.car.rpm, racer.car.controls.throttle.max(racer.car.clutch), racer.car.gear)).collect();
        let gone = race.racers.iter().map(|racer| racer.retired && race.neutral().is_none()).collect();
        let tracks = race.racers.iter().map(|racer| racer.car.track_index()).collect();
        let visits = track.lane.as_ref().map_or(Vec::new(), |lane| race.racers.iter().map(Visit::from).enumerate().filter(|(_, visit)| crew::is_wanted(visit, lane)).collect());
        self.ring.push_back(Seen { visits, gone, tracks, clock, cars, distance, engines, busy: (0..race.racers.len()).map(away).collect(), air: Air { wet: Wet { water: race.weather.water(race.green().max(0.0)), rain: race.weather.rain(race.green().max(0.0)), motion: Vec3::ZERO }, lights: race.lights() } });
        while self.ring.front().is_some_and(|first| first.clock < clock - KEPT) {
            self.ring.pop_front();
        }
        self.look(race, track);
        let due: Vec<(f32, f32, Play)> = self.waiting.iter().copied().filter(|(moment, _, play)| clock >= moment + play.span()[1]).collect();
        self.waiting.retain(|wait| !due.contains(wait));
        for (moment, score, play) in due {
            self.cut(moment, score, play);
        }
    }

    pub fn close(&mut self) {
        for (moment, score, play) in std::mem::take(&mut self.waiting) {
            self.cut(moment, score, play);
        }
    }

    fn look(&mut self, race: &Race, track: &Track) {
        let clock = race.clock;
        if self.finished.len() != race.racers.len() {
            self.finished = vec![false; race.racers.len()];
            (self.working, self.lost, self.hit) = (self.finished.clone(), self.finished.clone(), vec![0.0; race.racers.len()]);
            self.waiting.push((race.hold(), 0.0, Play::Start));
        }
        let order = race.order();
        for (at, k) in order.iter().copied().enumerate() {
            let done = race.racers[k].finish.is_some() && !race.racers[k].retired;
            if done && !std::mem::replace(&mut self.finished[k], true) && (at == 0 || Some(k) == race.player) {
                self.waiting.push((clock, 0.0, Play::Finish { of: k, place: at + 1 }));
            }
        }
        self.watch(race, track, &order);
        let (Some(now), Some(then)) = (self.ring.back(), self.ring.len().checked_sub(LOOK_BACK + 1).map(|at| &self.ring[at])) else { return };
        if clock < race.hold() + UNRULY {
            return;
        }
        for (at, k) in order.iter().copied().enumerate() {
            for of in (0..order.len()).filter(|of| *of != k) {
                let (gained, was) = (now.distance[k] - now.distance[of], then.distance[of] - then.distance[k]);
                let quiet = [k, of].into_iter().all(|k| !now.busy[k] && !then.busy[k] && !self.finished[k]);
                if gained < SETTLED || was < SETTLED || was > FOUGHT || !quiet || self.passes.iter().any(|(by, passed, since)| (*by, *passed) == (k, of) && clock - since < AGAIN) {
                    continue;
                }
                let crossed = self.ring.iter().rev().find(|seen| seen.distance[k] <= seen.distance[of]).map_or(clock, |seen| seen.clock);
                let own = [k, of].into_iter().any(|k| Some(k) == race.player) as u8 as f32;
                let lap = (now.distance[k] / track.length).max(0.0) as u32 + 1;
                self.passes.push((k, of, clock));
                self.waiting.push((crossed, 10.0 * own + 8.0 / (at + 1) as f32 + 0.02 * lap as f32, Play::Pass { by: k, of, place: at + 1, lap }));
            }
        }
    }

    fn watch(&mut self, race: &Race, track: &Track, order: &[usize]) {
        let clock = race.clock;
        for (at, k) in order.iter().copied().enumerate() {
            let racer = &race.racers[k];
            let (own, lap) = (if Some(k) == race.player { 20.0 } else { 0.0 }, racer.lap(track.length));
            let working = racer.service.is_some() && !racer.served;
            if std::mem::replace(&mut self.working[k], working) && racer.served && racer.stops > 0 {
                self.waiting.push((clock, own + 6.0 / (at + 1) as f32, Play::Stop { of: k, lap, tenths: (racer.work * 10.0).round() as u32 }));
            }
            let (hit, before) = (racer.car.impact, self.hit[k]);
            self.hit[k] = hit;
            let failed = racer.is_broken() && !std::mem::replace(&mut self.lost[k], racer.is_broken());
            let score = own + hit + if failed { 12.0 } else { 0.0 };
            let known = self.waiting.iter().position(|(_, _, play)| matches!(play, Play::Crash { .. }));
            if racer.finish.is_none() && !racer.retired && (failed || hit > HARD && hit > before + 1.0) && known.is_none_or(|at| self.waiting[at].1 < score) {
                known.into_iter().for_each(|at| { self.waiting.remove(at); });
                self.waiting.push((clock, score, Play::Crash { of: k, lap, failed }));
            }
        }
        let best = race.racers.iter().enumerate().filter_map(|(k, racer)| Some((k, racer.best?))).min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((of, time)) = best.filter(|(_, time)| self.quickest.is_none_or(|known| *time < known)) {
            let racer = &race.racers[of];
            self.quickest = Some(time);
            self.waiting.push((clock, 0.0, Play::Fastest { of, lap: racer.lap(track.length).max(2) - 1, millis: (time * 1000.0).round() as u32 }));
        }
    }

    fn thin(&mut self, kind: impl Fn(&Play) -> bool, most: usize) {
        while self.clips.iter().filter(|clip| kind(&clip.play)).count() > most {
            let worst = self.clips.iter().enumerate().filter(|(_, clip)| kind(&clip.play)).min_by(|a, b| a.1.score.total_cmp(&b.1.score)).map(|(at, _)| at);
            self.clips.remove(worst.expect("a clip"));
        }
    }

    fn cut(&mut self, moment: f32, score: f32, play: Play) {
        let [before, after] = play.span();
        let seen: Vec<Seen> = self.ring.iter().filter(|seen| seen.clock >= moment - before && seen.clock <= moment + after).cloned().collect();
        if seen.len() < 10 {
            return;
        }
        self.clips.push(Clip { play, moment, score, seen });
        if matches!(play, Play::Fastest { .. }) {
            self.clips.retain(|clip| !matches!(clip.play, Play::Fastest { .. }) || clip.moment >= moment);
        }
        self.thin(|play| matches!(play, Play::Pass { .. }), MOST_PASSES);
        self.thin(|play| matches!(play, Play::Stop { .. }), 1);
        self.thin(|play| matches!(play, Play::Crash { .. }), MOST_HITS);
        self.clips.sort_by(|a, b| a.moment.total_cmp(&b.moment));
    }
}

fn framed(eye: Vec3, target: Vec3, subject: Vec3, most: f32) -> Vec3 {
    let (look, there) = (target - eye, subject - eye);
    let off = look.angle_between(there);
    if !(off > most) || off > 3.1 {
        return target;
    }
    let (from, to) = (look.normalize(), there.normalize());
    eye + (from * most.sin() + to * (off - most).sin()) / off.sin() * look.length()
}

fn carried(a: Vec3, leaving: Vec3, b: Vec3, coming: Vec3, t: f32) -> Vec3 {
    let (t2, t3) = (t * t, t * t * t);
    a * (2.0 * t3 - 3.0 * t2 + 1.0) + leaving * (t3 - 2.0 * t2 + t) + b * (3.0 * t2 - 2.0 * t3) + coming * (t3 - t2)
}

pub fn risen(eye: Vec3, subject: Vec3, others: &[Vec3]) -> Vec3 {
    let clear = |eye: Vec3| {
        let way = subject - eye;
        others.iter().all(|other| {
            let there = *other - eye;
            let along = there.dot(way) / way.length_squared().max(1e-3);
            !(0.0..1.0).contains(&along) || (there - way * along).length() > HIDING
        })
    };
    (0..=RUNGS).map(|k| eye + Vec3::Y * k as f32 * RUNG).find(|eye| clear(*eye)).unwrap_or(eye)
}

pub fn drone(track: &Track, cars: &[CarView], subject: usize, hint: usize) -> Vec3 {
    let place = |k: usize| cars[k].body.w_axis.truncate();
    let own = track.locate(place(subject).x, place(subject).z, Some(hint));
    let at = |up: f32| {
        let s = (own.s + AHEAD).rem_euclid(track.length);
        let sample = track.at(s);
        let spot = sample.pos + sample.right * own.d * 0.55;
        spot.with_y(track.ground(spot.x, spot.z, Some((s / track.step) as usize % track.samples.len())).0 + up)
    };
    let low = at(FLYING);
    let near = (0..cars.len()).map(|k| place(k).distance(low)).fold(f32::MAX, f32::min);
    at(FLYING + (OVER - FLYING) * (1.0 - smoothstep(TIGHT * 0.6, TIGHT * 1.4, near)))
}

pub(crate) fn between(a: &(CarView, Vec3), b: &(CarView, Vec3), share: f32, seconds: f32) -> CarView {
    let ((_, turn, place), (_, next, there)) = (a.0.body.to_scale_rotation_translation(), b.0.body.to_scale_rotation_translation());
    let body = if place.distance(there) > 20.0 {
        a.0.body
    } else {
        Mat4::from_rotation_translation(turn.slerp(next, share), carried(place, a.1 * seconds, there, b.1 * seconds, share))
    };
    let rolled = a.1.length() * share * seconds / WHEEL_RADIUS;
    let still = a.0.body.inverse();
    CarView { body, wheels: a.0.wheels.map(|wheel| body * still * wheel * Mat4::from_rotation_x(-rolled)), ..a.0 }
}

pub struct Heard {
    pub eye: Vec3,
    pub right: Vec3,
    pub velocity: Vec3,
    pub cars: Vec<Source>,
    pub air: Air,
    pub thrill: f32,
}

#[derive(Default)]
pub struct Replay {
    seen: Option<(Vec3, Vec3, Vec3)>,
    at: usize,
    clock: f32,
    post: Option<(usize, usize, Vec3)>,
    podium: Option<([usize; 3], [CarView; 3])>,
    honour: bool,
    places: Vec<usize>,
    paused: bool,
}

impl Replay {
    pub fn of(game: &Game) -> Replay {
        Replay { podium: game.race.as_ref().and_then(|race| Replay::winners(game, race)), places: game.race.as_ref().filter(|race| race.phase() == Phase::Over).map_or(Vec::new(), Race::order), ..Default::default() }
    }

    pub fn ceremony(game: &Game) -> Option<Replay> {
        let podium = game.race.as_ref().and_then(|race| Replay::winners(game, race).filter(|(first, _)| race.player.is_some_and(|player| first.contains(&player))))?;
        Some(Replay { at: game.tape.clips.len(), podium: Some(podium), honour: true, ..Default::default() })
    }

    fn winners(game: &Game, race: &Race) -> Option<([usize; 3], [CarView; 3])> {
        let first: [usize; 3] = race.order().get(..3)?.try_into().ok()?;
        let made = first.iter().all(|k| !race.racers[*k].retired) && race.kind == Kind::Race && !game.tape.is_empty();
        made.then(|| (first, first.map(|k| standing(&race.racers[k].car, game.seat(k), race.racers[k].car.tyres.compound.index()))))
    }

    pub fn is_over(&self, tape: &Tape) -> bool {
        self.at > tape.clips.len() || self.at == tape.clips.len() && self.podium.is_none()
    }

    pub fn is_on_podium(&self, tape: &Tape) -> bool {
        self.at == tape.clips.len() && self.podium.is_some()
    }

    pub fn is_first(&self) -> bool {
        self.at == 0 || self.honour
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn pause(&mut self) {
        self.paused = !self.paused && !self.honour;
    }

    pub fn count(&self, tape: &Tape) -> Option<(usize, usize)> {
        (!self.honour && self.at < tape.clips.len()).then(|| (self.at + 1, tape.clips.len()))
    }

    pub fn turn(&mut self, tape: &Tape, by: i32) -> bool {
        let last = tape.clips.len().saturating_sub(self.podium.is_none() as usize);
        if self.honour || by > 0 && self.at >= last {
            return false;
        }
        let at = if by > 0 { self.at + 1 } else if self.clock > EARLY { self.at } else { self.at.saturating_sub(1) };
        (self.at, self.clock, self.post) = (at, 0.0, None);
        true
    }

    pub fn is_ceremony(&self) -> bool {
        self.honour
    }

    pub fn since(&self) -> f32 {
        self.clock
    }

    pub fn play(&self, tape: &Tape) -> Option<Play> {
        tape.clips.get(self.at).map(|clip| clip.play)
    }

    pub fn words(&self, tape: &Tape, name: impl Fn(usize) -> String) -> Option<(usize, String, String)> {
        if let Some((first, _)) = self.podium.as_ref().filter(|_| self.is_on_podium(tape)) {
            let [one, two, three] = first.map(name);
            return Some((first[0], format!("{one} 우승"), format!("2위 {two}, 3위 {three}")));
        }
        Some(match self.play(tape)? {
            Play::Start => (tape.clips[self.at].leader(), "스타트".into(), "신호등이 꺼지는 순간".into()),
            Play::Pass { by, of, place, lap } => (by, format!("{}, {} 추월", name(by), name(of)), format!("{lap}번째 바퀴, {place}위로")),
            Play::Finish { of, place } => (of, format!("{} 결승선 통과", name(of)), format!("{}위", self.places.iter().position(|k| *k == of).map_or(place, |at| at + 1))),
            Play::Stop { of, lap, tenths } => (of, format!("{} 피트스톱", name(of)), format!("{lap}번째 바퀴, 멈춘 시간 {}.{}초", tenths / 10, tenths % 10)),
            Play::Crash { of, lap, failed } => (of, format!("{} {}", name(of), if failed { "고장" } else { "충돌" }), format!("{lap}번째 바퀴")),
            Play::Fastest { of, lap, millis } => (of, format!("{} 가장 빠른 바퀴", name(of)), format!("{lap}번째 바퀴, {}:{:02}.{:03}", millis / 60_000, millis / 1000 % 60, millis % 1000)),
        })
    }

    pub fn seek(&mut self, tape: &Tape, seconds: f32) {
        let mut left = seconds;
        while left > 0.0 && !self.is_over(tape) {
            self.advance(tape, left.min(LONGEST_STEP));
            left -= LONGEST_STEP;
        }
    }

    pub fn advance(&mut self, tape: &Tape, dt: f32) {
        if self.paused {
            return;
        }
        let Some(clip) = tape.clips.get(self.at) else {
            self.clock += dt.min(LONGEST_STEP);
            self.at += (self.clock >= podium::SECONDS) as usize;
            return;
        };
        let first = clip.seen[0].clock;
        let near = 1.0 - smoothstep(SLOWED * 0.6, SLOWED, (first + self.clock - clip.moment).abs());
        let slow = if matches!(clip.play, Play::Pass { .. } | Play::Finish { .. } | Play::Crash { .. }) { near } else { 0.0 };
        self.clock += dt.min(LONGEST_STEP) * (1.0 - (1.0 - SLOW) * slow);
        if first + self.clock >= clip.seen[clip.seen.len() - 1].clock {
            (self.at, self.clock, self.post) = (self.at + 1, 0.0, None);
        }
    }

    pub fn angle(&self, tape: &Tape) -> Option<Angle> {
        let clip = tape.clips.get(self.at)?;
        let since = clip.seen[0].clock + self.clock - clip.moment;
        let turn = tape.clips[..self.at].iter().filter(|clip| matches!(clip.play, Play::Pass { .. })).count() % 3;
        Some(match clip.play {
            Play::Start if since > AWAY => Angle::Drone,
            Play::Pass { by, .. } if turn == 1 && since < FLOWN[1] => Angle::Onboard(by),
            Play::Pass { by, of, .. } if turn == 2 && since < BESIDE && !clip.is_beside(by, of, since + clip.moment) => Angle::Rear(of),
            Play::Pass { .. } if turn != 1 && since > -FLOWN[0] && since < FLOWN[1] => Angle::Drone,
            Play::Stop { of, .. } => Angle::Box(of),
            Play::Fastest { of, .. } => Angle::Onboard(of),
            _ => Angle::Post,
        })
    }

    pub fn heard(&self, tape: &Tape) -> Option<Heard> {
        let (eye, right, velocity) = self.seen?;
        let Some(clip) = tape.clips.get(self.at) else {
            return self.podium.as_ref().map(|_| Heard { eye, right, velocity: Vec3::ZERO, cars: Vec::new(), air: tape.clips.last().map_or(Air::default(), |clip| clip.seen[0].air), thrill: 1.0 });
        };
        let clock = clip.seen[0].clock + self.clock;
        let at = clip.seen.iter().rposition(|seen| seen.clock <= clock).unwrap_or(0).min(clip.seen.len() - 2);
        let (a, b) = (&clip.seen[at], &clip.seen[at + 1]);
        let share = ((clock - a.clock) / (b.clock - a.clock)).clamp(0.0, 1.0);
        let cars = (0..a.cars.len()).filter(|k| !self.paused && !a.gone[*k]).map(|k| {
            let car = between(&a.cars[k], &b.cars[k], share, b.clock - a.clock);
            let ((rpm, throttle, gear), (next, ..)) = (a.engines[k], b.engines[k]);
            Source { car: Some(k), rpm: rpm + (next - rpm) * share, throttle, gear, limited: false, place: car.body.w_axis.truncate() - eye, velocity: a.cars[k].1, facing: -car.body.z_axis.truncate() }
        });
        let near = (clock - clip.moment).abs();
        Some(Heard { eye, right, velocity, cars: cars.collect(), air: a.air, thrill: 0.35 + 0.65 * (1.0 - smoothstep(EXCITED, EXCITED * 2.0, near)) })
    }

    pub fn still(&mut self, tape: &Tape, track: &Track) -> Option<Still> {
        if let Some((_, cars)) = self.podium.as_ref().filter(|_| self.is_on_podium(tape)) {
            let fresh = self.post.replace((self.at, podium::view(self.clock), Vec3::ZERO)).is_none_or(|(_, view, _)| view != podium::view(self.clock));
            let still = podium::still(track, cars, self.clock);
            self.seen = Some((still.camera.eye, (still.camera.target - still.camera.eye).cross(Vec3::Y).normalize_or(Vec3::X), Vec3::ZERO));
            return Some(Still { fresh, ..still });
        }
        let clip = tape.clips.get(self.at)?;
        let clock = clip.seen[0].clock + self.clock;
        let at = clip.seen.iter().rposition(|seen| seen.clock <= clock).unwrap_or(0).min(clip.seen.len() - 2);
        let (a, b) = (&clip.seen[at], &clip.seen[at + 1]);
        let seconds = b.clock - a.clock;
        let share = ((clock - a.clock) / seconds).clamp(0.0, 1.0);
        let mut cars: Vec<CarView> = a.cars.iter().zip(&b.cars).map(|(a, b)| between(a, b, share, seconds)).collect();
        let angle = self.angle(tape)?;
        let flies = angle == Angle::Drone;
        let visits: Vec<(usize, Visit)> = a.visits.iter().map(|(k, visit)| (*k, visit.later(cars[*k].body, (b.distance[*k] - a.distance[*k]) * share, seconds * share))).collect();
        for (k, visit) in &visits {
            crew::handle(&mut cars[*k], visit);
        }
        let spot = |k: usize| cars[k].body.w_axis.truncate() + RAISED;
        let (subject, middle, wide) = match clip.play {
            Play::Start => {
                let mut ahead: Vec<usize> = (0..cars.len()).collect();
                ahead.sort_by(|x, y| a.distance[*y].total_cmp(&a.distance[*x]));
                let pack = &ahead[..ahead.len().min(7)];
                (if flies { clip.leading() } else { ahead[0] }, pack.iter().map(|k| spot(*k)).sum::<Vec3>() / pack.len() as f32, 11.0)
            }
            Play::Pass { by, of, .. } => (by, (spot(by) + spot(of)) * 0.5, spot(by).distance(spot(of)) * 0.5 + NARROWEST),
            Play::Finish { of, .. } | Play::Fastest { of, .. } => (of, spot(of), 3.4),
            Play::Stop { of, .. } => (of, spot(of), 3.8),
            Play::Crash { of, .. } => (of, spot(of), 5.0),
        };
        let s = track.locate(middle.x, middle.z, Some(a.tracks[subject])).s;
        let segment = match angle {
            Angle::Post => broadcast::segment(track, s),
            Angle::Drone => DRONE,
            Angle::Onboard(_) => ONBOARD,
            Angle::Rear(_) => REAR,
            Angle::Box(_) => BOX,
        };
        let fresh = self.post.is_none_or(|(at, known, _)| (at, known) != (self.at, segment));
        if fresh {
            let stall = visits.iter().find(|(k, _)| *k == subject).map_or(0, |(_, visit)| visit.stall());
            self.post = Some((self.at, segment, match (angle, &track.lane) {
                (Angle::Post, _) => {
                    let eye = broadcast::post(track, segment);
                    let then = clip.seen.iter().find(|seen| seen.clock >= clip.moment.max(clock)).filter(|_| matches!(clip.play, Play::Crash { .. }));
                    then.map_or(eye, |seen| {
                        let places: Vec<Vec3> = seen.cars.iter().map(|car| car.0.body.w_axis.truncate() + RAISED).collect();
                        let others: Vec<Vec3> = (0..places.len()).filter(|k| *k != subject && !seen.gone[*k]).map(|k| places[k]).collect();
                        risen(eye, places[subject], &others)
                    })
                }
                (Angle::Box(_), Some(lane)) => broadcast::pit_post(track, lane, 0, stall),
                _ => middle,
            }));
        }
        let aboard = match angle {
            Angle::Onboard(k) => Some((k, ONBOARD_EYE, ONBOARD_LOOK)),
            Angle::Rear(k) => Some((k, REAR_EYE, REAR_LOOK)),
            _ => None,
        };
        let eye = match aboard {
            Some((k, eye, _)) => cars[k].body.transform_point3(eye),
            None if flies => drone(track, &cars, subject, a.tracks[subject]),
            None => self.post.map_or(middle, |(_, _, eye)| eye),
        };
        let target = aboard.map_or(middle, |(k, _, look)| cars[k].body.transform_point3(look));
        let pace = if let Some((k, ..)) = aboard { a.cars[k].1 } else if flies { a.cars[subject].1 } else { Vec3::ZERO };
        self.seen = Some((eye, (target - eye).cross(Vec3::Y).normalize_or(Vec3::X), pace));
        let distance = eye.distance(middle).max(1.0);
        let fov = if aboard.is_some() { ONBOARD_FIELD.to_radians() } else { (2.0 * (wide.clamp(NARROWEST, WIDEST) / distance).atan()).clamp(0.06, 1.05) };
        let up = aboard.map_or(Vec3::Y, |(k, ..)| cars[k].body.y_axis.truncate());
        let target = if aboard.is_some() { target } else { framed(eye, target, spot(subject), fov * IN_FRAME) };
        let camera = Camera { eye, target, up, fov };
        let particles = clip.washed(clock, eye, a.air.wet.water);
        let focus = if flies { eye.distance(cars[subject].body.w_axis.truncate()) } else { distance };
        let mut works = Works::default();
        if let Some(lane) = &track.lane {
            let mut near = visits;
            near.sort_by_key(|(k, visit)| (*k != subject, !visit.is_working()));
            near.iter().take(crew::MOST).for_each(|(k, visit)| crew::gang(&mut works, track, lane, visit, cars[*k].team, eye));
        }
        let mut shown = vec![cars[subject]];
        shown.extend((0..cars.len()).filter(|k| *k != subject && !a.gone[*k]).map(|k| cars[k]));
        let air = Air { wet: Wet { motion: pace, ..a.air.wet }, ..a.air };
        let glass = Glass { flare: 1.0, distance: focus, blur: if aboard.is_some() { 0.0 } else if flies { 1.6 } else { 4.0 }, drops: 0.6, ..Default::default() };
        Some(Still { shot: Shot::Grid, camera, cars: shown, look: Look::default(), glass, fresh, place: None, title: 0.0, since: self.clock, swing: 0.0, indoors: false, works, particles, air: Some(air) })
    }
}
