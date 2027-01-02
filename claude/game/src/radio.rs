use crate::game::Game;
use crate::lesson::object;
use crate::profile::goal;
use crate::race::{Answer, Kind, Order, Phase, Race, Racer};
use crate::report::Measured;
use crate::tyres::Compound;

const SHOWN: f32 = 6.0;
const SPACING: f32 = 4.0;
const WORN: f32 = 0.25;
const TIRED: f32 = 0.5;
const EMPTY: f32 = 0.12;
const CLOSE: f32 = 1.0;
const DAMP: f32 = 0.05;
const APART: f32 = 2.0;
const HURRY: f32 = 25.0;
const STILL: f32 = 2.0;
const LOST: f32 = 3.0;
const REJOINING: f32 = 5.0;
const WARNING: f32 = 150.0;
const TOLD_APART: f32 = 0.1;
pub const UNLIKE: f32 = 3.0;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Call {
    Stuck,
    Neutral,
    Racing,
    Damaged,
    WrongTyres,
    Reordered,
    WornTyres,
    Answered,
    Boxed,
    Settled,
    Wasting,
    FlatBattery,
    RainAhead,
    RainEnding,
    LastLap,
    OneCompound,
    Attack,
    Defend,
    Compared,
    Gained,
    Lost,
    Rejoined,
    Trusted,
    Fastest,
    Flag,
}

const WITHIN: f32 = 3.0;
const UNSETTLED: f32 = 20.0;
const CALLS: usize = Call::Flag as usize + 1;

#[derive(Clone, PartialEq, Debug)]
pub struct Message {
    pub text: String,
    pub age: f32,
}

struct Bout {
    with: usize,
    ahead: bool,
    first: bool,
    stops: u32,
    since: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Verdict {
    pub code: String,
    pub ahead: bool,
    pub apart: f32,
}

#[derive(Default)]
pub struct Radio {
    pub verdict: Option<Verdict>,
    waiting: Vec<(Call, String)>,
    current: Option<Message>,
    quiet: f32,
    still: f32,
    armed: [bool; CALLS],
    place: Option<usize>,
    best: Option<f32>,
    settled: f32,
    rejoined: Option<f32>,
    drained: Option<u32>,
    compared: u32,
    due: bool,
    versus: Option<usize>,
    boxed: Option<usize>,
    answered: usize,
    urgent: bool,
    introduced: bool,
    bout: Option<Bout>,
    stage: Option<u32>,
    ordered: Option<Compound>,
}

fn gap(ahead: &Racer, behind: &Racer) -> f32 {
    (ahead.distance - behind.distance) / behind.car.velocity.length().max(HURRY)
}

fn faster(seconds: f32) -> Option<bool> {
    (seconds.abs() >= TOLD_APART).then_some(seconds < 0.0)
}

pub fn compared(own: &Measured, other: &Measured) -> Option<String> {
    let (straights, bends) = (own.straights - other.straights, own.bends - other.bends);
    if straights.abs().max(bends.abs()) > UNLIKE {
        return None;
    }
    let size = |seconds: f32| format!("{:.1}초", seconds.abs());
    let joined = |quick: bool| if quick { "빠르고" } else { "느리고" };
    let ended = |quick: bool| if quick { "빠릅니다" } else { "느립니다" };
    Some(match (faster(straights), faster(bends)) {
        (Some(a), Some(b)) if a == b => format!("직선 {}, 코너 {} 모두 {}", size(straights), size(bends), ended(a)),
        (Some(a), Some(b)) => format!("직선은 {} {}, 코너는 {} {}", size(straights), joined(a), size(bends), ended(b)),
        (Some(a), None) => format!("직선이 {} {}, 코너는 비슷합니다", size(straights), joined(a)),
        (None, Some(b)) => format!("코너가 {} {}, 직선은 비슷합니다", size(bends), joined(b)),
        (None, None) => return None,
    })
}

impl Radio {
    fn judge(&mut self, race: &Race, player: usize, slowed: bool, dt: f32, name: impl Fn(usize) -> String) {
        let order = race.order();
        let own = &race.racers[player];
        let away = Racer::is_stopping;
        let ahead = |k: usize| own.distance > race.racers[k].distance;
        let gap = |k: usize| if ahead(k) { race.gap(player, k) } else { race.gap(k, player) };
        if self.bout.is_none() && race.weather.is_dry() && !slowed && race.green() > UNSETTLED {
            let place = order.iter().position(|k| *k == player).unwrap_or(0);
            let beside = [place.checked_sub(1), Some(place + 1)].into_iter().flatten().filter_map(|at| order.get(at).copied());
            let found = beside.filter(|k| race.racers[*k].stops == own.stops && race.racers[*k].is_turning_in() != own.is_turning_in() && !race.racers[*k].served && !own.served && gap(*k) < WITHIN).min_by(|a, b| gap(*a).total_cmp(&gap(*b)));
            self.bout = found.map(|with| Bout { with, ahead: ahead(with), first: own.is_turning_in(), stops: own.stops + 1, since: 0.0 });
        }
        let Some(bout) = &mut self.bout else { return };
        let other = &race.racers[bout.with];
        let done = own.stops == bout.stops && other.stops == bout.stops && !away(own) && !away(other);
        bout.since = if done { bout.since + dt } else { 0.0 };
        let void = slowed || other.retired || other.is_broken() || own.stops > bout.stops || other.stops > bout.stops || own.stops < bout.stops && other.stops < bout.stops && !away(own) && !away(other);
        if !void && bout.since < REJOINING {
            return;
        }
        let (with, was, first) = (bout.with, bout.ahead, bout.first);
        self.bout = None;
        let (code, apart) = (name(with), gap(with));
        if !void {
            self.verdict = Some(Verdict { code: code.clone(), ahead: ahead(with), apart });
        }
        self.armed[Call::Settled as usize] = true;
        self.call(Call::Settled, !void, || {
            match (was, ahead(with)) {
                (false, true) if first => format!("언더컷 성공. {code}보다 {apart:.1}초 앞입니다"),
                (false, true) => format!("늦게 멈춘 선택이 통했습니다. {code}보다 {apart:.1}초 앞입니다"),
                (true, false) => format!("{code}에게 피트에서 자리를 내줬습니다. {apart:.1}초 뒤입니다"),
                (true, true) => format!("{code}도 멈췄습니다. 자리를 지켜 {apart:.1}초 앞입니다"),
                (false, false) => format!("{code}도 멈췄습니다. 아직 {apart:.1}초 뒤입니다"),
            }
        });
    }

    pub fn message(&self) -> Option<&Message> {
        self.current.as_ref()
    }

    pub fn linger(&mut self, seconds: f32) {
        if let Some(message) = &mut self.current {
            message.age = (message.age - seconds).max(0.0);
        }
    }

    fn call(&mut self, call: Call, now: bool, text: impl FnOnce() -> String) {
        let armed = std::mem::replace(&mut self.armed[call as usize], !now);
        let held = self.waiting.iter().any(|(known, _)| *known == call);
        self.forget(call);
        if now && (armed || held) {
            self.waiting.push((call, text()));
            self.waiting.sort_by_key(|(call, _)| *call);
        }
    }

    fn forget(&mut self, call: Call) {
        self.waiting.retain(|(known, _)| *known != call);
    }

    pub fn listen(&mut self, game: &Game, dt: f32) -> bool {
        self.quiet -= dt;
        if let Some(message) = &mut self.current {
            message.age += dt;
        }
        self.current.take_if(|message| message.age > SHOWN);
        let race = game.race.as_ref().filter(|race| race.kind == Kind::Race && race.phase() == Phase::Green);
        let Some((race, player)) = race.and_then(|race| Some((race, race.player?))).filter(|(race, player)| race.racers[*player].finish.is_none()) else {
            let done = game.race.as_ref().filter(|race| race.kind == Kind::Race && race.is_done());
            let place = done.and_then(|race| race.order().iter().position(|k| Some(*k) == race.player));
            let news = place.filter(|_| self.place.is_some()).map(|at| Message { text: format!("완주했습니다. P{}, 수고했습니다", at + 1), age: 0.0 });
            let lined = game.race.as_ref().filter(|race| race.kind == Kind::Race && race.phase() == Phase::Grid && !race.is_resting());
            let rival = lined.filter(|_| !self.introduced).and_then(|race| Some((race.nemesis()?, race)));
            let news = news.or_else(|| rival.map(|(k, race)| Message { text: match game.duel.filter(|duel| !duel.is_decided() && Some(duel.foe) == game.foe()) {
                Some(duel) => format!("라이벌은 {}, 지금 {}:{}. {}", game.code(k), duel.won, duel.lost, race.style(k).strength()),
                None => format!("라이벌은 {}. {}", game.code(k), race.style(k).strength()),
            }, age: 0.0 }));
            let aim = lined.filter(|_| !self.introduced).and_then(|race| Some(goal(&game.track.id, race.lined_up(race.player?), race.racers.len())));
            let news = match (news, aim) {
                (Some(news), Some(aim)) => Some(Message { text: format!("오늘 목표는 {aim}위입니다. {}", news.text), ..news }),
                (None, Some(aim)) => Some(Message { text: format!("오늘 목표는 {aim}위입니다"), age: 0.0 }),
                (news, None) => news,
            };
            let rung = news.is_some();
            *self = Radio { verdict: self.verdict.take().filter(|_| done.is_some()), introduced: lined.is_some(), current: news.or(self.current.take()), armed: std::array::from_fn(|call| call != Call::Racing as usize), ..Default::default() };
            return rung;
        };
        let own = &race.racers[player];
        let order = race.order();
        let place = order.iter().position(|k| *k == player).unwrap_or(0);
        let name = |at: usize| game.code(order[at]);
        let lap = own.lap(game.track.length);
        let inside = game.track.lane.is_some_and(|lane| lane.holds(own.s, own.d));
        let working = own.service.is_none() && !own.pitting && !inside;
        self.rejoined = if inside { Some(0.0) } else { self.rejoined.map(|seconds| seconds + dt) };
        if self.rejoined.is_some_and(|seconds| seconds < REJOINING) {
            [Call::Attack, Call::Defend, Call::Compared, Call::Gained, Call::Lost].into_iter().for_each(|call| self.forget(call));
            self.settled = 0.0;
        } else if self.rejoined.take().is_some() {
            self.place = Some(place);
            self.armed[Call::Rejoined as usize] = true;
            self.call(Call::Rejoined, true, || format!("P{}로 복귀했습니다", place + 1));
        }
        let fighting = working && self.rejoined.is_none();

        self.still = if working && own.car.velocity.length() < STILL { self.still + dt } else { 0.0 };
        self.call(Call::Stuck, self.still > LOST, || format!("차가 멈춰 있습니다. {} 누르면 트랙으로 돌아갑니다", object(&if game.go_key != "Enter" { format!("{} 버튼", game.reset_key) } else { format!("{} 키", game.reset_key) })));
        let slowed = race.neutral().is_some();
        let owing = race.needs_two_compounds() && own.used.iter().all(|compound| *compound == own.used[0]) && lap < race.laps;
        self.call(Call::Racing, !slowed, || "재개됐습니다. 전력으로 달리세요".into());
        self.call(Call::Neutral, slowed, || if owing { "가상 세이프티카입니다. 지금 멈추면 피트 손해가 적습니다" } else { "가상 세이프티카입니다. 속도를 줄이세요" }.into());
        let damage = own.car.damage;
        self.call(Call::Damaged, damage.is_serious(), || if race.pays(player) { "차가 파손됐습니다. 피트에서 고치세요" } else { "차가 파손됐지만 끝까지 버티는 편이 빠릅니다" }.into());
        let left = race.laps.saturating_sub(lap);
        let (sky, now) = (&race.weather, race.green().max(0.0));
        let fitted = own.call.unwrap_or(own.car.tyres.compound);
        let due = race.next_stop().filter(|stop| !sky.is_dry() && stop.lap <= lap).map(|stop| stop.compound).filter(|compound| *compound != fitted && (own.call.is_none() || compound.is_grooved() != fitted.is_grooved()));
        let wasted = race.wasted(player);
        let dry = sky.water(now) < DAMP;
        self.call(Call::WrongTyres, due.is_some() && working && left > 0, || {
            let told = match due.unwrap_or(fitted) {
                Compound::Intermediate if dry => "곧 노면이 젖습니다. 인터미디어트로 바꾸세요",
                Compound::Wet if dry => "곧 노면에 물이 많아집니다. 웨트로 바꾸세요",
                Compound::Intermediate => "노면이 젖었습니다. 인터미디어트로 바꾸세요",
                Compound::Wet => "노면에 물이 많습니다. 웨트로 바꾸세요",
                _ => "노면이 마릅니다. 마른 노면 타이어로 바꾸세요",
            };
            if wasted < 1.0 { told.into() } else { format!("{told}. 늦으면 한 바퀴에 {wasted:.0}초씩 잃습니다") }
        });
        let before = std::mem::replace(&mut self.ordered, own.call);
        if let (Some(before), Some(after), true) = (before, own.call, race.is_trusting() && working) {
            if before != after {
                self.armed[Call::Reordered as usize] = true;
                self.call(Call::Reordered, true, || format!("비 예상이 달라져 {} 타이어로 준비합니다", after.name()));
            }
        }
        let round = race.ladder.lap(1.0);
        let minutes = |seconds: f32| if seconds < round { "한 바퀴 안에".to_string() } else { format!("{:.0}바퀴쯤 뒤에", seconds / round) };
        let (coming, ending) = (sky.starts(now).filter(|_| sky.rain(now) <= 0.05), sky.stops(now).filter(|_| sky.rain(now) > 0.05));
        self.call(Call::RainAhead, coming.is_some_and(|seconds| seconds < WARNING), || format!("{} 비가 옵니다", minutes(coming.unwrap_or(0.0))));
        self.call(Call::RainEnding, ending.is_some_and(|seconds| seconds < WARNING), || format!("{} 비가 그칩니다", minutes(ending.unwrap_or(0.0))));
        self.call(Call::WornTyres, own.car.tyres.life() < WORN && left > 0, || if race.pays(player) { "타이어가 다 닳았습니다. 피트로 들어오세요" } else { "타이어가 닳았지만 끝까지 버티는 편이 빠릅니다" }.into());
        let (told, life) = (race.takes_orders().then(|| race.order_given()), own.car.tyres.life());
        self.call(Call::Wasting, told == Some(Order::Push) && life < TIRED && life > WORN && left > 1, || "타이어가 빨리 닳고 있습니다. 아낄지 정하세요".into());
        let flat = own.car.charge < EMPTY;
        if flat || self.drained != Some(lap) {
            self.call(Call::FlatBattery, flat, || "배터리가 비었습니다. 일찍 떼서 충전하세요".into());
        } else {
            self.forget(Call::FlatBattery);
        }
        self.drained = if flat { Some(lap) } else { self.drained };
        let same = own.used.iter().all(|compound| *compound == own.used[0]) && own.call.is_none_or(|compound| compound == own.used[0]);
        self.call(Call::OneCompound, race.needs_two_compounds() && same && working && left > 0 && left <= 2 && lap > 1, || "다른 종류 타이어로 바꿔야 합니다. 안 바꾸면 30초 벌칙입니다".into());
        self.call(Call::LastLap, lap == race.laps && race.laps > 1, || "마지막 바퀴입니다. 전부 쓰세요".into());
        let ahead = place.checked_sub(1).map(|at| (at, gap(&race.racers[order[at]], own)));
        let behind = Some(place + 1).filter(|at| *at < order.len()).map(|at| (at, gap(own, &race.racers[order[at]])));
        if lap > 1 && fighting {
            for (call, near) in [(Call::Attack, ahead), (Call::Defend, behind)] {
                match near {
                    Some((at, seconds)) if (0.0..CLOSE).contains(&seconds) => self.call(call, true, || match call {
                        Call::Attack if told == Some(Order::Save) || told == Some(Order::Keep) => format!("앞차 {} {seconds:.1}초. 밀어붙이면 잡을 수 있습니다", name(at)),
                        Call::Defend if told == Some(Order::Save) => format!("뒤차 {} {seconds:.1}초. 아끼다가 따라잡힙니다", name(at)),
                        Call::Attack => format!("앞차 {} {seconds:.1}초. {}", name(at), race.style(order[at]).chased()),
                        _ => format!("뒤차 {} {seconds:.1}초. {}", name(at), race.style(order[at]).chasing()),
                    }),
                    Some((_, seconds)) if seconds < APART => self.forget(call),
                    _ => self.call(call, false, String::new),
                }
            }
        }
        let stage = game.aids.stage();
        if let Some(before) = self.stage.replace(stage).filter(|before| *before != stage) {
            self.armed[Call::Trusted as usize] = true;
            self.call(Call::Trusted, true, || if stage > before { "코너를 잘 돌고 있습니다. 제동 보조를 조금 늦추겠습니다" } else { "코너를 자주 벗어납니다. 제동 보조를 조금 앞당기겠습니다" }.into());
        }
        let told: Vec<&Answer> = race.answered.iter().skip(std::mem::replace(&mut self.answered, race.answered.len())).filter(|answer| answer.to == player).collect();
        if !told.is_empty() {
            self.armed[Call::Answered as usize] = true;
            self.call(Call::Answered, true, || {
                let names = told.iter().map(|answer| game.code(answer.by)).collect::<Vec<_>>().join(", ");
                let soon = |answer: &&Answer| answer.lap <= race.racers[answer.by].lap(game.track.length);
                let when = match (told.iter().any(soon), told.iter().all(soon)) {
                    (_, true) => "바로",
                    (true, false) => "곧",
                    _ => "다음 바퀴에",
                };
                format!("{names}, 우리를 보고 {when} 들어옵니다. 나가서 전력으로 달리세요")
            });
        }
        let boxed = [ahead, behind].into_iter().flatten().filter(|(_, seconds)| *seconds < WITHIN).map(|(at, _)| order[at]).find(|k| race.racers[*k].pitting && race.racers[*k].service.is_none() && !race.racers[*k].served);
        if boxed != self.boxed {
            self.boxed = boxed;
            self.armed[Call::Boxed as usize] = true;
            let near = working && race.weather.is_dry() && !slowed && left > 0;
            self.call(Call::Boxed, near && boxed.is_some(), || {
                let k = boxed.unwrap_or(0);
                format!("{} {} 피트로 들어갑니다. {}", if race.racers[k].distance > own.distance { "앞차" } else { "뒤차" }, game.code(k), if own.stops > race.racers[k].stops { "그 사이 달아나세요" } else { "새 타이어라 빨라집니다. 우리 피트를 정하세요" })
            });
        }
        self.judge(race, player, slowed, dt, |k| game.code(k));
        if lap != self.compared {
            self.compared = lap;
            self.due = lap > 2 && lap % 2 == 1;
        }
        let (at, side) = if place > 0 { (place - 1, "앞차") } else { (1, "뒤차") };
        let rival = order.get(at).copied();
        if self.versus.is_some() && self.versus != rival {
            self.forget(Call::Compared);
            self.versus = None;
        }
        if let Some(other) = rival.map(|k| &race.racers[k].trace).filter(|other| self.due && fighting && other.laps() >= own.trace.laps()) {
            self.due = false;
            self.versus = rival;
            let said = own.trace.last().zip(other.last()).and_then(|(own, other)| compared(&own, &other));
            self.armed[Call::Compared as usize] = true;
            self.call(Call::Compared, said.is_some(), || format!("{side} {}보다 {}", name(at), said.clone().unwrap_or_default()));
        }
        self.settled = if self.place == Some(place) { 0.0 } else { self.settled + dt };
        if self.place.is_none() {
            self.place = Some(place);
        } else if self.settled > 2.0 && fighting {
            let better = self.place.is_some_and(|old| place < old);
            let call = if better { Call::Gained } else { Call::Lost };
            self.armed[call as usize] = true;
            self.forget(if better { Call::Lost } else { Call::Gained });
            if lap > 1 {
                self.call(call, true, || if better { format!("좋습니다. P{}", place + 1) } else { format!("P{} 밀렸습니다. 되찾으세요", place + 1) });
            }
            self.place = Some(place);
        }
        if own.best != self.best {
            let fastest = own.best.is_some_and(|best| race.racers.iter().enumerate().all(|(k, racer)| k == player || racer.best.is_none_or(|other| other > best)));
            self.armed[Call::Fastest as usize] = true;
            self.call(Call::Fastest, fastest && self.best.is_some(), || "이번 레이스에서 가장 빠른 바퀴입니다".into());
            self.best = own.best;
        }
        let urgent = self.waiting.first().is_some_and(|(call, _)| *call <= Call::Neutral);
        let busy = self.current.is_some() || self.quiet > 0.0;
        if self.waiting.is_empty() || busy && (!urgent || self.urgent) {
            return false;
        }
        self.urgent = urgent;
        let (_, text) = self.waiting.remove(0);
        self.current = Some(Message { text, age: 0.0 });
        self.quiet = SHOWN + SPACING;
        true
    }
}
