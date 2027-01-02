use crate::assist::Aids;
use crate::game::Game;
use crate::input::{Action, Keys};
use crate::pads::Hold;
use crate::sim::Device;
use crate::weather::Sky;
use crate::race::{Kind, Phase};
use crate::track::Surface;
use crate::tryout::{self, Tryout};

pub const CIRCUIT: &str = "spielberg";
pub const LESSONS: usize = 4;
pub const TRYOUT: usize = 3;
pub const ORDER: [usize; LESSONS] = [0, TRYOUT, 1, 2];
pub const AFTER: [Option<usize>; LESSONS] = [Some(TRYOUT), Some(2), None, Some(1)];
const MOVING: f32 = 28.0;
const FOLLOWED: f32 = 350.0;
const FAST: f32 = 45.0;
const SLOWED: f32 = 0.65;
const TURNED: f32 = 0.8;
const BOOSTED: f32 = 1.0;
const TOUCHED: f32 = 0.05;
const OPENING: f32 = 18.0;
const CHASING: f32 = 45.0;

pub struct Plan {
    pub circuit: &'static str,
    pub cars: usize,
    pub laps: u32,
    pub level: f32,
    pub qualifying: bool,
    pub aids: Aids,
    pub sky: Sky,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step {
    Go,
    Follow,
    Slow,
    Corner,
    Boost,
    Lap,
    Done,
}

pub struct Lesson {
    pub number: usize,
    step: Step,
    amount: f32,
    lap: u32,
    steered: bool,
    pub tryout: Option<Tryout>,
}

fn ending(word: &str) -> Option<u32> {
    word.chars().last().map(|c| c as u32).filter(|c| (0xAC00..0xD7A4).contains(c)).map(|c| (c - 0xAC00) % 28)
}

pub fn object(word: &str) -> String {
    format!("{word}{}", if ending(word).is_some_and(|end| end > 0) { "을" } else { "를" })
}

pub fn with(word: &str) -> String {
    format!("{word}{}", if ending(word).is_some_and(|end| end > 0 && end != 8) { "으로" } else { "로" })
}

impl Lesson {
    pub fn new(number: usize) -> Lesson {
        Lesson { number, step: Step::Go, amount: 0.0, lap: 0, steered: false, tryout: (number == TRYOUT).then(Tryout::default) }
    }

    pub fn plan(&self) -> Plan {
        let sky = Sky::Dry;
        let aids = Aids { line: true, ..Aids::default() };
        match self.number {
            0 => Plan { circuit: CIRCUIT, cars: 1, laps: 1, level: 0.0, qualifying: false, aids: Aids { brake: false, ..aids }, sky },
            1 => Plan { circuit: CIRCUIT, cars: 4, laps: 2, level: 10.0, qualifying: false, aids, sky },
            TRYOUT => Plan { circuit: tryout::CIRCUIT, cars: 1, laps: 1, level: 60.0, qualifying: false, aids: Aids { auto: true, line: false, ..aids }, sky },
            _ => Plan { circuit: CIRCUIT, cars: 8, laps: 5, level: 20.0, qualifying: true, aids, sky },
        }
    }

    pub fn is_over(&self) -> bool {
        self.step == Step::Done
    }

    pub fn watch(&mut self, game: &Game, dt: f32) {
        if self.is_over() && self.tryout.is_none() {
            return;
        }
        if let Some(tryout) = &mut self.tryout {
            tryout.watch(&game.timer);
            if tryout.is_learnt() {
                self.step = Step::Done;
            }
            return;
        }
        if self.number > 0 {
            if game.race.as_ref().is_some_and(|race| race.kind == Kind::Race && race.phase() == Phase::Over) {
                self.step = Step::Done;
            }
            return;
        }
        let car = &game.car;
        let speed = car.velocity.length();
        let off = car.wheels.iter().filter(|wheel| matches!(wheel.surface, Surface::Grass | Surface::Gravel)).count() > 1;
        self.steered |= if car.controls.device == Device::Keys { car.controls.idle == 0.0 } else { car.controls.steer.abs() > TOUCHED };
        let next = match self.step {
            Step::Go => (speed > MOVING).then_some(Step::Follow),
            Step::Follow => {
                self.amount = if off { 0.0 } else { self.amount + speed * dt };
                (self.amount > FOLLOWED && self.steered).then_some(Step::Slow)
            }
            Step::Slow => {
                self.amount = self.amount.max(speed);
                (self.amount > FAST && speed < self.amount * SLOWED && car.controls.brake > 0.0).then_some(Step::Corner)
            }
            Step::Corner => {
                self.amount = if off { 0.0 } else { self.amount + car.spin.y * dt };
                (self.amount.abs() > TURNED && self.steered).then_some(Step::Boost)
            }
            Step::Boost => {
                self.amount += if car.controls.boost && car.controls.throttle > 0.5 { dt } else { 0.0 };
                self.lap = game.timer.lap;
                (self.amount > BOOSTED).then_some(Step::Lap)
            }
            Step::Lap => (game.timer.lap > self.lap).then_some(Step::Done),
            Step::Done => None,
        };
        if let Some(next) = next {
            (self.step, self.amount, self.steered) = (next, 0.0, false);
        }
    }

    pub fn words(&self, game: &Game, keys: &Keys, hold: Hold) -> Option<String> {
        let (pad, wheel, touch) = (hold == Hold::Pad, hold == Hold::Wheel, hold == Hold::Touch);
        let key = |action: Action| match action {
            Action::Throttle if wheel => "가속 페달".to_string(),
            Action::Brake if wheel => "브레이크 페달".to_string(),
            Action::Boost if wheel => "부스트 버튼".to_string(),
            Action::Pit if wheel => "피트 버튼".to_string(),
            Action::Throttle if pad => "오른쪽 트리거".to_string(),
            Action::Brake if pad => "왼쪽 트리거".to_string(),
            Action::Boost if pad => "A 버튼".to_string(),
            Action::Pit if pad => "X 버튼".to_string(),
            Action::Throttle if touch => "가속 단추".to_string(),
            Action::Brake if touch => "제동 단추".to_string(),
            Action::Boost if touch => "부스트 단추".to_string(),
            Action::Pit if touch => "피트 단추".to_string(),
            _ => format!("{} 키", keys.name(action)),
        };
        if self.tryout.is_some() {
            return None;
        }
        if self.number > 0 {
            return self.moment(game, &key(Action::Boost), &key(Action::Pit));
        }
        Some(match self.step {
            Step::Go if wheel => "가속 페달을 밟아 출발하세요.".into(),
            Step::Go => format!("{} 길게 눌러 출발하세요.", object(&key(Action::Throttle))),
            Step::Follow if wheel => "핸들을 돌려 도로 위의 초록 줄을 따라가세요.".into(),
            Step::Follow if pad => "왼쪽 스틱으로 도로 위의 초록 줄을 따라가세요.".into(),
            Step::Follow if touch => "왼쪽 화면을 누른 채 좌우로 밀어 도로 위의 초록 줄을 따라가세요.".into(),
            Step::Follow => format!("{} 키와 {} 키로 도로 위의 초록 줄을 따라가세요.", keys.name(Action::Left), keys.name(Action::Right)),
            Step::Slow => format!("화면에 \"브레이크\"가 뜨면 {} 속도를 줄이고, \"브레이크 놓기\"가 뜨면 떼세요.", with(&key(Action::Brake))),
            Step::Corner => "코너 안쪽을 스치듯 지나 도로 밖으로 나가지 말고 도세요.".into(),
            Step::Boost => format!("곧은 길에서 가속하면서 {} 눌러 부스트를 쓰세요.", object(&key(Action::Boost))),
            Step::Lap => "이제 배운 대로 출발선까지 한 바퀴를 달리세요.".into(),
            Step::Done if pad => "첫 연습을 마쳤습니다. A 버튼을 누르면 부품을 바꿔 보러 갑니다.".into(),
            Step::Done if touch => "첫 연습을 마쳤습니다. 화면을 누르면 부품을 바꿔 보러 갑니다.".into(),
            Step::Done => "첫 연습을 마쳤습니다. Enter를 누르면 부품을 바꿔 보러 갑니다.".into(),
        })
    }

    fn moment(&self, game: &Game, boost: &str, pit: &str) -> Option<String> {
        let race = game.race.as_ref()?;
        let racer = &race.racers[race.player?];
        let lap = racer.lap(game.track.length);
        if race.kind == Kind::Qualifying {
            return (race.phase() != Phase::Over && race.handover().is_none()).then(|| "예선입니다. 한 바퀴 기록으로 출발 순서를 정하니 도로 밖으로 나가지 마세요.".into());
        }
        if race.phase() == Phase::Grid {
            return Some(match race.waiting() {
                Some(_) if self.number > 1 => format!("{} 시작 타이어를 고르세요. 소프트는 빠르고, 하드는 오래갑니다.", with(pit)),
                _ => "빨간 불 다섯 개가 모두 꺼지면 출발합니다.".into(),
            });
        }
        if race.phase() == Phase::Over || racer.finish.is_some() {
            return None;
        }
        if self.number > 1 {
            let inside = game.track.lane.is_some_and(|lane| lane.encloses(racer.s, racer.d));
            return match (racer.stops, racer.call) {
                _ if inside && racer.stops == 0 => Some("속도는 자동으로 줄어듭니다. 내 팀 자리에 멈추면 타이어를 바꿉니다.".into()),
                (0, Some(_)) => Some("도로 옆으로 갈라지는 피트 길로 들어가세요.".into()),
                (0, None) if lap > 1 && lap < race.laps => Some(format!("{} 피트를 부르세요. 누를 때마다 바꿀 타이어가 달라집니다.", with(pit))),
                (0, None) if lap == 1 => Some("타이어는 달릴수록 느려집니다. 두 번째 바퀴에 바꿔 보겠습니다.".into()),
                _ if lap == race.laps => Some("마지막 바퀴입니다.".into()),
                _ => None,
            };
        }
        match race.clock - race.hold() {
            since if since < OPENING => Some("왼쪽 위가 순위표입니다. 노란 세모가 붙은 차가 나와 실력이 가장 비슷한 라이벌입니다.".into()),
            since if since < CHASING => Some(format!("앞차 바로 뒤에 붙으면 곧은 길에서 빨라집니다. {} 부스트를 더해 앞지르세요.", with(boost))),
            _ if lap == race.laps => Some("마지막 바퀴입니다.".into()),
            _ => None,
        }
    }
}
