use crate::pads::Hold;
use crate::assist::STAGES;
use crate::championship::Championship;
use crate::canvas::{hex, Area, Canvas, Colour, Face};
use crate::flow::{ease, Flow};
use crate::game::{parade, Game};
use crate::weather::chance;
use crate::testing::Shelter;
use crate::growth::{Project, PRICES};
use crate::guess::{rough, symptom, Guess, Symptom};
use crate::hall::{self, Look};
use crate::hud::{clock, rubber};
use crate::input::Action;
use crate::logos;
use crate::menu::{action_name, circuits, Circuit, Item, Menu, Mode, Page, Press, Table, PRESETS};
use crate::race::Turn;
use crate::opening::{Caption, Shot, Still, SKIP};
use crate::pair::Pair;
use crate::profile::{goal, passing, Duel, Past, Profile, Summary, DECIDING};
use crate::tyres::Compound;
use crate::track::smoothstep;
use crate::shop::Kind;
use crate::rating::{artificial, PLACEMENTS};
use crate::render::{Camera, CarView};
use crate::report::{Behind, Loss, Tip};
use crate::rival::Forecast;
use crate::setup::{Change, Lost, Setup, Step};
use crate::tarmac::Tarmac;
use crate::teams::Season;
use crate::tryout::{Stage, Tryout, CHOICES};
use crate::weather::Sky;
use glam::{Vec2, Vec3};
use std::cmp::Ordering;
use std::f32::consts::TAU;

const WHITE: u32 = 0xf4f6f8;
const SOFT: u32 = 0xa9b1bb;
const NIGHT: u32 = 0x050505;
const SKIES: [&str; 4] = ["맑음", "비", "변덕", "예보대로"];
const TYRES: [(&str, u32); 5] = [("소프트", 0xe8262a), ("미디엄", 0xf2c81e), ("하드", 0xeef0f2), ("인터미디어트", 0x35b34a), ("웨트", 0x2f7bff)];
const TIMES: [(&str, &str); 3] = [("day", "낮"), ("sunset", "노을"), ("night", "밤")];
const QUALITIES: [(&str, &str); 4] = [("low", "낮음"), ("medium", "보통"), ("high", "높음"), ("ultra", "최고")];

const PARTS: [[&str; 3]; 4] = [
    ["저항 줄임", "균형", "다운포스"],
    ["가속", "균형", "최고 속도"],
    ["민첩함", "균형", "안정감"],
    ["출력", "균형", "회생"],
];
const AREAS: [(&str, [(&str, &str); crate::growth::KINDS]); crate::growth::AREAS] = [
    ("공력", [("코너용", "날개가 더 세게 누릅니다"), ("직선용", "공기 저항이 줄어듭니다")]),
    ("엔진", [("가속용", "코너를 나올 때 더 세게 밉니다"), ("고속용", "높은 속도에서 더 세게 밉니다")]),
    ("차체", [("민첩함", "느린 코너에서 더 잘 돕니다"), ("타이어용", "타이어가 천천히 닳습니다")]),
    ("에너지", [("부스트용", "부스트가 세집니다"), ("회생용", "배터리가 더 빨리 찹니다")]),
];
const AEROS: [&str; 3] = ["곧은 길이 빠르고 코너가 느림", "치우치지 않음", "코너가 빠르고 곧은 길이 느림"];
const BARELY: f32 = 0.03;
const FITTED: [&str; 4] = ["공력을", "변속기를", "서스펜션을", "에너지를"];
type Row = (&'static str, fn(&Forecast) -> f32, fn(f32) -> String);
type Line = (String, [Option<String>; 2], Option<bool>);
const ROWS: [Row; 7] = [
    ("한 바퀴", |told| told.lap, |lap| clock(lap)[..7].to_string()),
    ("레이스 평균", Forecast::race, |lap| clock(lap)[..7].to_string()),
    ("최고 속도", |told| told.top, |top| format!("{:.0}", top * 3.6)),
    ("느린 코너", |told| told.corners[0], spent),
    ("중간 코너", |told| told.corners[1], spent),
    ("빠른 코너", |told| told.corners[2], spent),
    ("직선", |told| told.straights, spent),
];
const FEELS: [(&str, usize, Item); 2] = [("안정감", 3, Item::Suspension), ("타이어 절약", 4, Item::Energy)];
const RANKS: [&str; 7] = ["브론즈", "실버", "골드", "플래티넘", "다이아몬드", "마스터", "그랜드 챔피언"];
const KINDS: [&str; 7] = ["차체 도색", "헬멧", "레이싱 슈트", "휠", "불꽃", "타이어 연기", "피트 크루"];
const SWITCH: [&str; 2] = ["끔", "켬"];
const GOOD: u32 = 0x4fd08a;
const BAD: u32 = 0xff7a70;

const FRAME: Vec2 = Vec2::new(1920.0, 1080.0);
const COVER: f32 = 1.0;
const PANEL: f32 = 0.99;
const WALL: f32 = 0.0016;
const SHARDS: [f32; 6] = [0.0, 0.55, 0.2, 0.9, 0.35, 1.0];
const LATEST: f32 = 0.34;
const HEAD: f32 = 0.05;
const LEAD: f32 = 0.018;
const PUNCH: f32 = 0.13;
const READABLE: f32 = 4.6;
const CLEAR: f32 = 800.0;
const FOOT: f32 = 772.0;
const LEAN: f32 = 0.21;
const ROOM: f32 = 926.0;
const BEVEL: f32 = 26.0;
const NUDGE: f32 = 14.0;
const MARGIN: f32 = 72.0;
const FULL_TABLE: f32 = 1800.0;
const VERSUS: f32 = 796.0;
const CLOSE_UP: f32 = 0.05;
const LOSSES: usize = 4;
const RIVALS: &str = "결정을 누르면 지난 세팅의 차와 나란히 달리는 장면을 봅니다.";
const BESIDE: &str = "이전 세팅의 차와 지금 세팅의 차가 가장 크게 갈린 코너를 함께 달립니다.";
const NEAR: usize = 12;
const SLOW_LAP: f32 = 1.06;
const PLAIN: f32 = 0.05;
const FASTEST: u32 = 0xB45CFF;
const ROW: f32 = 672.0;
const LABEL: f32 = 190.0;
const ARROW: f32 = 52.0;
const MIDDLE_YAW: f32 = 108.0;
const SWING: f32 = 84.0;
const SWING_SECONDS: f32 = 100.0;
const FIRST_SWING: f32 = 0.45;
const LIFT: f32 = 1.75;
const WIDEST: f32 = 0.85;
const ELBOW: f32 = 0.8;
const EMBLEM: f32 = 226.0;
const REEL_BAR: f32 = 0.09;

pub struct Slot {
    pub item: Item,
    pub area: Area,
    pub arrows: Option<[Area; 2]>,
}

#[derive(Clone, Copy, Debug)]
pub struct Standing {
    pub place: Option<(usize, usize)>,
    pub lap: u32,
    pub laps: Option<u32>,
    pub current: f32,
    pub best: Option<f32>,
}

impl Standing {
    pub fn of(game: &Game) -> Standing {
        let board = game.board();
        let place = board.as_ref().and_then(|b| b.rows.iter().position(|row| row.player).map(|at| (at + 1, b.rows.len())));
        Standing {
            place,
            lap: game.timer.lap.max(1),
            laps: board.map(|b| b.laps),
            current: game.timer.current,
            best: game.timer.best,
        }
    }
}

struct Fitted {
    points: Vec<Vec2>,
}

impl Fitted {
    fn new(outline: &[Vec2], room: Area) -> Fitted {
        let (low, high) = outline.iter().fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(low, high), p| (low.min(*p), high.max(*p)));
        let scale = (Vec2::new(room.w, room.h) / (high - low)).min_element();
        Fitted { points: outline.iter().map(|p| room.middle() + (*p - (low + high) * 0.5) * scale).collect() }
    }

    fn along(&self, share: f32) -> Vec2 {
        let n = self.points.len();
        let at = share.rem_euclid(1.0) * n as f32;
        self.points[at as usize % n].lerp(self.points[(at as usize + 1) % n], at.fract())
    }
}

#[derive(Clone, Copy)]
struct Grid {
    unit: f32,
    top: f32,
    size: Vec2,
}

impl Grid {
    fn new(size: Vec2) -> Grid {
        let unit = (size / FRAME).min_element();
        Grid { unit, top: ((size.y - FRAME.y * unit) * 0.5).floor(), size }
    }

    fn at(&self, x: f32, y: f32) -> Vec2 {
        Vec2::new(x * self.unit, self.top + y * self.unit)
    }

    fn area(&self, x: f32, y: f32, w: f32, h: f32) -> Area {
        let at = self.at(x, y);
        Area::new(at.x, at.y, w * self.unit, h * self.unit)
    }

    fn from_right(&self, x: f32) -> f32 {
        self.size.x / self.unit - x
    }
}

pub fn rim(page: Page) -> f32 {
    match page {
        Page::Records | Page::Prepare | Page::Season | Page::Founding | Page::Develop | Page::Garage | Page::Result => 862.0,
        _ => FOOT + FRAME.y * LEAN,
    }
}

fn light([r, g, b, _]: Colour) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn mixed(a: Colour, b: Colour, share: f32) -> Colour {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * share)
}

fn colour_of(k: usize, tint: Colour) -> Colour {
    if k % 2 == 0 { hex(WHITE, 1.0) } else { tint }
}

fn faint([r, g, b, _]: Colour, alpha: f32) -> Colour {
    [r, g, b, alpha]
}

pub fn wall(alpha: f32) -> Colour {
    [WALL, WALL, WALL, alpha]
}

pub fn clear(tint: Colour) -> Colour {
    let (wanted, own) = (READABLE * (WALL + 0.05) - 0.05, light(tint));
    if own >= wanted { tint } else { mixed(tint, [1.0; 4], (wanted - own) / (1.0 - own)) }
}

pub fn ink(tint: Colour) -> Colour {
    let (white, night) = (hex(WHITE, 1.0), hex(NIGHT, 1.0));
    let against = |colour: Colour| {
        let (a, b) = (light(colour), light(tint));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    };
    if against(white) * 1.6 >= against(night) { white } else { night }
}

fn heading(page: Page, mode: Mode) -> &'static str {
    match page {
        Page::Main => "APEX",
        Page::Race => "레이스",
        Page::Free => "자유 주행",
        Page::Settings => "설정",
        Page::Garage => "차 세팅",
        Page::Prepare => "경쟁전 준비",
        Page::Shop => "상점",
        Page::Confirm => "구매 확인",
        Page::Credits => "크레딧 충전",
        Page::Keys => "키 바꾸기",
        Page::Pads => "패드와 휠",
        Page::School => "연습",
        Page::Season => "시즌",
        Page::Founding => "새 시즌",
        Page::Develop => "차 개발",
        Page::Sound => "소리",
        Page::Aids => "운전 보조",
        Page::Records => "기록",
        Page::Result => "레이스 결과",
        Page::Pause if mode.is_alone() => "주행 멈춤",
        Page::Pause => "레이스 멈춤",
    }
}

fn label(item: Item, mode: Mode, page: Page) -> &'static str {
    match item {
        Item::Next => "",
        Item::Develop => "차 개발",
        Item::Area(area) => AREAS[area].0,
        Item::Race => "레이스",
        Item::Free => "자유 주행",
        Item::Settings => "설정",
        Item::Renew => "새 버전으로 바꾸기",
        Item::Quit => "게임 끝내기",
        Item::Circuit => "서킷",
        Item::Team => "팀",
        Item::Driver => "드라이버",
        Item::Tyre => "타이어",
        Item::Level => "상대 실력",
        Item::Cars => "참가 차량",
        Item::Laps => "바퀴 수",
        Item::Time => "시간대",
        Item::Weather => "날씨",
        Item::Go if page == Page::Season => "다음 그랑프리 출발",
        Item::Go if page == Page::Founding => "시즌 시작",
        Item::Season if page == Page::Result => "시즌 순위",
        Item::Season => "시즌",
        Item::Rounds => "경기 수",
        Item::Distance => "레이스 거리",
        Item::Fresh => "새 시즌 시작",
        Item::Go => "출발",
        Item::Back => "뒤로",
        Item::Quality => "그래픽 품질",
        Item::Volume => "전체",
        Item::Music => "음악",
        Item::Mute => "소리 켜기",
        Item::Units => "속도 단위",
        Item::Frames => "FPS 표시",
        Item::Resume => "계속 달리기",
        Item::Restart => "처음부터 다시",
        Item::Change if mode == Mode::Free => "주행 바꾸기",
        Item::Change => "레이스 바꾸기",
        Item::Leave => "메인 화면으로",
        Item::Qualifying => "예선",
        Item::Garage => "차 세팅",
        Item::Slot => "세팅",
        Item::Past => "지난 레이스 세팅",
        Item::Aero => "공력",
        Item::Gearbox => "변속기",
        Item::Suspension => "서스펜션",
        Item::Energy => "에너지",
        Item::Wing => "날개 각도",
        Item::Ratio => "기어비",
        Item::Balance => "제동 균형",
        Item::Height => "차 높이",
        Item::Pressure => "타이어 압력",
        Item::Trial => "시험 주행",
        Item::Advise if page == Page::Garage => "엔지니어 말대로 바꾸기",
        Item::Advise => "엔지니어 추천 쓰기",
        Item::Sound => "소리",
        Item::Aids => "운전 보조",
        Item::Engine => "내 엔진",
        Item::Others => "다른 차",
        Item::Effects => "효과음",
        Item::Crowd => "관중",
        Item::Preset => "프리셋",
        Item::Brake => "제동 보조",
        Item::Steer => "조향 보조",
        Item::Grip => "미끄럼 방지",
        Item::Follow => "상대 실력 맞추기",
        Item::Line => "주행선 표시",
        Item::Gears => "변속",
        Item::Records => "기록",
        Item::Again => "다시 레이스",
        Item::Ranked if page == Page::Result => "다음 경쟁전",
        Item::Ranked => "경쟁전",
        Item::Ready => "준비 끝",
        Item::Shop => "상점",
        Item::Kind => "종류",
        Item::Goods => "상품",
        Item::Deal => "구매",
        Item::Pay => "구매",
        Item::Credits => "크레딧 충전",
        Item::Pack => "묶음",
        Item::Order => "시험 결제하기",
        Item::Full => "화면",
        Item::Field => "시야각",
        Item::Shake => "화면 움직임",
        Item::Blur => "모션 블러",
        Item::Typed => "키보드·패드 보정",
        Item::Pits => "피트 자동",
        Item::Auto => "자동 운전",
        Item::Opening => "레이스 오프닝",
        Item::Pillar => "헤일로 기둥",
        Item::Scale => "그리는 크기",
        Item::Detail => "자세한 성능",
        Item::Compare => "오른쪽 표",
        Item::Method => "개발 방식",
        Item::Replay => "다시보기",
        Item::Force => "진동과 휠 힘",
        Item::Pads => "패드와 휠",
        Item::Dead => "스틱 빈 구간",
        Item::Curve => "스틱 반응",
        Item::Flipped => "휠 힘 방향",
        Item::Wheel => "휠 민감도",
        Item::Keys => "키 바꾸기",
        Item::Key(action) => action_name(action),
        Item::Usual => "처음 키로 되돌리기",
        Item::School if page == Page::Result => "다른 연습 고르기",
        Item::School => "연습",
        Item::Lesson(0) => "1. 운전 익히기",
        Item::Lesson(1) => "3. 짧은 레이스",
        Item::Lesson(2) => "4. 예선과 피트",
        Item::Lesson(_) => "2. 부품 바꿔 보기",
    }
}

fn advice(item: Item, mode: Mode, page: Page) -> &'static str {
    match item {
        Item::Develop => "그랑프리에서 받은 개발 점수로 차를 빠르게 만듭니다.",
        Item::Area(_) => "←→로 부품의 성격을 고르고 Enter로 개발합니다. 서킷마다 이득이 다릅니다.",
        Item::Race => "서킷과 상대를 골라 순위를 겨룹니다.",
        Item::Free => "혼자서 원하는 만큼 달립니다.",
        Item::Settings => "화면, 소리, 표시 방식을 바꿉니다.",
        Item::Renew => "게임을 닫았다가 새 버전으로 바로 다시 엽니다.",
        Item::Quit => "고른 것은 저장되어 다음에도 그대로입니다.",
        Item::Circuit => "실제 서킷 24곳과 가상 서킷 1곳이 있습니다.",
        Item::Team => "차체와 도색이 팀마다 다릅니다.",
        Item::Driver => "헬멧과 차 번호가 바뀝니다.",
        Item::Tyre if page == Page::Free => "소프트가 가장 빠릅니다. 자유 주행에서는 닳지 않습니다.",
        Item::Tyre => "소프트는 빠르지만 빨리 닳고, 하드는 느리지만 오래갑니다.",
        Item::Level => "숫자가 클수록 상대가 빠릅니다.",
        Item::Cars => "내 차까지 더한 수입니다. 예선이 없으면 세팅이 맞을수록 앞에서 출발합니다.",
        Item::Laps => "이 서킷의 실제 레이스 거리까지 고를 수 있습니다.",
        Item::Time => "하늘과 조명이 바뀝니다.",
        Item::Weather => "변덕은 도중에 바뀌고, 예보대로는 그 서킷에 비가 올 확률을 따릅니다.",
        Item::Go if page == Page::Founding => "실제 일정 순서로 달리며 점수를 모읍니다.",
        Item::Season if page == Page::Result => "점수를 보고 다음 그랑프리로 갑니다.",
        Item::Season => "그랑프리를 차례로 달려 챔피언을 가립니다.",
        Item::Rounds => "24경기는 실제 시즌 전체입니다.",
        Item::Distance => "실제 그랑프리 거리에 대한 비율입니다. 시즌 동안 바꿀 수 없습니다.",
        Item::Fresh => "지금 시즌의 점수는 지워집니다.",
        Item::Go => "이대로 달리기 시작합니다.",
        Item::Back => "이전 화면으로 돌아갑니다.",
        Item::Quality => "높을수록 선명하고 느립니다. 이 화면을 나갈 때 바뀝니다.",
        Item::Volume => "모든 소리를 함께 조절합니다.",
        Item::Music => "메뉴와 출발 직전에 흐르는 배경음악입니다.",
        Item::Mute => "달리는 중에는 K 키로도 바꿀 수 있습니다.",
        Item::Units => "계기판의 속도를 표시하는 단위입니다.",
        Item::Frames => "오른쪽 위에 초당 화면 수를 보여 줍니다.",
        Item::Resume => "멈춘 곳에서 이어 달립니다.",
        Item::Restart if mode.is_alone() => "출발선에서 다시 달립니다.",
        Item::Restart if mode == Mode::Season => "이번 그랑프리를 다시 시작합니다. 나가기까지 더해 두 번까지입니다.",
        Item::Leave if mode == Mode::Season && page == Page::Pause => "나가면 다시 시작한 것으로 셉니다. 남은 횟수가 없으면 꼴찌로 끝납니다.",
        Item::Restart => "레이스를 처음부터 다시 시작합니다.",
        Item::Change => "서킷, 팀, 타이어를 다시 고릅니다.",
        Item::Leave if page == Page::Result => "결과는 저장되었습니다.",
        Item::Leave if mode == Mode::Season => "이 그랑프리는 나중에 처음부터 다시 달립니다.",
        Item::Leave if mode == Mode::Ranked => "지금 그만두면 꼴찌로 기록됩니다.",
        Item::Leave => "지금 달리던 것은 기록되지 않습니다.",
        Item::Qualifying => "한 바퀴 기록으로 출발 순서를 정합니다.",
        Item::Garage => "부품과 세부 조정을 고릅니다.",
        Item::Slot => "세 가지를 만들어 두고 서킷마다 골라 씁니다.",
        Item::Past => "이 서킷에서 달린 레이스를 보고, 결정을 누르면 그때 세팅으로 바꿉니다.",
        Item::Aero => "다운포스는 코너가, 저항 줄임은 직선이 빠릅니다.",
        Item::Gearbox => "코너 탈출이 많으면 가속, 직선이 길면 최고 속도입니다.",
        Item::Suspension => "민첩하면 느린 코너가, 안정되면 연석과 타이어가 편합니다.",
        Item::Energy => "출력은 부스트가 세고, 회생은 배터리를 더 채웁니다.",
        Item::Wing => "+는 코너, -는 직선에서 빨라집니다.",
        Item::Ratio => "+는 최고 속도, -는 가속이 좋아집니다.",
        Item::Height => "낮추면 잘 붙지만, 거친 노면과 빗길에서 바닥이 긁힙니다.",
        Item::Pressure => "+는 타이어가 식고 오래갑니다. -는 뜨거워지고 잘 붙습니다.",
        Item::Balance => "+는 앞바퀴로 더 멈춰 빠른 코너가, -는 느린 코너가 좋아집니다.",
        Item::Trial => "지금 세팅으로 빈 트랙을 달려 기록을 잽니다. 시즌에서는 그랑프리마다 여섯 번까지입니다.",
        Item::Advise if page == Page::Garage => "가장 먼저 고칠 한 가지를 바꾸고 시험 주행까지 합니다.",
        Item::Advise => "세 세팅 가운데 맞는 것을 고르고, 다시 누르면 한 가지씩 고칩니다.",
        Item::Sound => "엔진, 다른 차, 관중 소리를 따로 조절합니다.",
        Item::Aids => "브레이크와 핸들을 도와주는 기능입니다.",
        Item::Engine => "내 차의 엔진, 변속, 터보 소리입니다.",
        Item::Others => "주변을 달리는 차의 소리입니다.",
        Item::Effects => "타이어, 바람, 충돌, 신호 소리입니다.",
        Item::Crowd => "관중석의 함성입니다.",
        Item::Preset => "보조 기능을 한꺼번에 고릅니다.",
        Item::Brake => "코너 앞에서 대신 줄입니다. 잘 달리면 숫자가 오르고 점점 늦게 밟아 빨라집니다.",
        Item::Steer => "주행선을 따라가도록 핸들을 도와줍니다. 제동 보조도 켜면 피트까지 대신 들어갑니다.",
        Item::Follow => "하위권이 이어지면 상대가 조금 느려지고, 우승하면 조금 빨라집니다. 시즌에도 쓰입니다.",
        Item::Grip => "바퀴가 헛돌거나 잠기지 않게 합니다. 키보드로 몰 때는 꺼도 늘 도와줍니다.",
        Item::Line => "빠른 길을 도로 위에 보여 주고, 밟을 때를 화면에 알려 줍니다.",
        Item::Gears => "수동이면 직접 기어를 바꿉니다. 게임패드는 LB와 RB입니다.",
        Item::Scale => "작을수록 빠르고 흐립니다. 자동은 느려질 때 낮추고 여유가 생기면 되돌립니다.",
        Item::Replay => "출발, 추월, 결승 장면을 중계 카메라로 봅니다.",
        Item::Method => "안전하게는 한 경기 뒤에 약속만큼, 과감하게는 두 경기 뒤에 절반도 두 배도 될 수 있습니다.",
        Item::Compare => "순위, 두 차의 가장 빠른 바퀴, 바퀴마다 닳은 타이어를 봅니다.",
        Item::Detail => "그래픽 카드가 단계마다 쓰는 시간을 보여 줍니다.",
        Item::Force => "패드 진동과 레이싱 휠 힘의 세기입니다.",
        Item::Wheel => "레이싱 휠을 조금만 돌려도 많이 꺾이게 하려면 높이세요.",
        Item::Pads => "진동 세기, 스틱과 휠의 민감도를 고릅니다.",
        Item::Dead => "손을 떼도 차가 한쪽으로 쏠리면 높이고, 조금 밀어도 꺾이게 하려면 낮추세요.",
        Item::Curve => "부드러움은 가운데가 둔해서 고속에서 편하고, 예민함은 바로 꺾입니다.",
        Item::Flipped => "휠이 가운데가 아니라 바깥으로 돌면 바꾸세요.",
        Item::Full => "전체 화면이나 창으로 바꿉니다. 달리는 중에는 F11을 누르세요.",
        Item::Field => "운전석 시점의 시야각입니다. 다른 시점도 같은 비율로 넓어집니다.",
        Item::Blur => "빠르게 달릴 때 흐려지는 정도입니다. 끄면 가장 또렷합니다.",
        Item::Auto => "켜면 차가 스스로 달립니다. 달리는 동안 변속 키로 페이스를, 좌우 키로 배속을 정하고 Enter로 다음 사건까지 건너뜁니다. 경쟁전 점수와 랩 기록에는 넣지 않습니다.",
        Item::Pits => "피트를 부르면 들어가서 서고 나올 때까지 차가 스스로 달립니다.",
        Item::Typed => "키보드로 코너를 돌 때 돕는 정도입니다. 강하게는 손을 떼도 길을 따라갑니다. 패드는 흔들림을 잡아 줍니다.",
        Item::Shake => "끄면 카메라 떨림과 화면 전환 효과가 사라집니다.",
        Item::Pillar => "운전석 앞 가운데 기둥입니다. 비치게 하면 직선에서 라인과 앞차가 보입니다.",
        Item::Opening => "레이스를 시작할 때 서킷을 음악과 함께 보여 줍니다. 아무 키나 누르면 건너뜁니다.",
        Item::Keys => "키보드로 달릴 때 쓰는 키를 고릅니다.",
        Item::Key(Action::Throttle | Action::Brake | Action::Left | Action::Right) => "화살표 키는 언제나 함께 쓸 수 있습니다.",
        Item::Key(_) => "Enter를 누른 뒤 새 키를 누르면 바뀝니다.",
        Item::School => "화면의 안내를 따라 하나씩 배웁니다.",
        Item::Lesson(0) => "혼자 달리며 출발, 코너, 부스트를 배웁니다.",
        Item::Lesson(1) => "느린 상대 세 대와 두 바퀴를 겨룹니다.",
        Item::Lesson(2) => "예선부터 타이어 교체까지 한 판을 모두 해 봅니다.",
        Item::Lesson(_) => "운전은 자동입니다. 부품 하나로 기록이 얼마나 달라지는지 봅니다.",
        Item::Usual => "모든 키를 처음 상태로 되돌립니다.",
        Item::Records => "등급 점수와 서킷마다 가장 빠른 기록입니다.",
        Item::Next => "지금 하면 좋은 일입니다. 다른 것은 아래에서 고르세요.",
        Item::Ranked => "모르는 서킷에서 비슷한 상대와 점수를 겁니다.",
        Item::Ready => "바로 예선을 시작합니다.",
        Item::Shop => "차와 드라이버를 꾸밉니다. 빨라지지는 않습니다.",
        Item::Kind => "내 차에 바로 입혀서 보여 줍니다.",
        Item::Goods => "불꽃과 연기는 달릴 때 나타납니다.",
        Item::Deal => "산 상품은 쓰거나 벗을 수 있습니다.",
        Item::Pay => "크레딧이 바로 빠집니다.",
        Item::Credits => "레이스를 마쳐도 크레딧을 받습니다.",
        Item::Pack => "담긴 크레딧과 값을 모두 보여 줍니다.",
        Item::Order => "시험 결제라서 실제 돈은 나가지 않습니다. 하루에 한 번만 충전할 수 있습니다.",
        Item::Again => "같은 서킷에서 새 레이스를 시작합니다.",
    }
}

fn row(item: Item, page: Page) -> (f32, f32) {
    match page {
        Page::Main if item == Item::Next => (110.0, 44.0),
        Page::Main => (42.0, 27.0),
        Page::Pause => (84.0, 40.0),
        Page::Result => (62.0, 36.0),
        Page::Race if item == Item::Go => (62.0, 31.0),
        Page::Race => (49.0, 26.0),
        Page::Settings => (52.0, 27.0),
        Page::Keys => (52.0, 27.0),
        Page::Aids => (57.0, 27.0),
        Page::Garage => (48.0, 26.0),
        _ if matches!(item, Item::Go | Item::Ready) => (78.0, 34.0),
        _ => (66.0, 30.0),
    }
}

fn first_row(page: Page) -> f32 {
    match page {
        Page::Main => 334.0,
        Page::Pause | Page::Result => 300.0,
        Page::Records => 850.0,
        Page::Settings | Page::Race | Page::Aids => 164.0,
        _ => 190.0,
    }
}

pub fn slots(size: Vec2, menu: &Menu) -> Vec<Slot> {
    let Some(page) = menu.page() else { return Vec::new() };
    let grid = Grid::new(size);
    let mut y = first_row(page);
    let mut made = Vec::new();
    for &item in menu.items() {
        if matches!(item, Item::Go | Item::Ready) || (item == Item::Back && matches!(page, Page::Settings | Page::Sound | Page::Aids | Page::Pads | Page::Shop | Page::Credits | Page::School)) || matches!(item, Item::Deal | Item::Trial | Item::Usual) || (item == Item::Advise && page == Page::Prepare) {
            y += 22.0;
        }
        let height = row(item, page).0;
        let start = MARGIN + LABEL;
        let arrows = item.is_choice().then(|| [grid.area(start, y, ARROW, height), grid.area(MARGIN + ROW - ARROW, y, ARROW, height)]);
        made.push(Slot { item, area: grid.area(MARGIN, y, ROW, height), arrows });
        y += height + if matches!(item, Item::Go | Item::Ready) { 8.0 } else if item == Item::Next { 14.0 } else { 0.0 };
    }
    made
}

pub fn back_area(size: Vec2, page: Page) -> Option<Area> {
    (page != Page::Main).then(|| Grid::new(size).area(MARGIN, 966.0, 190.0, 72.0))
}

pub fn hit(size: Vec2, menu: &Menu, at: Vec2) -> Option<(Item, Option<Press>)> {
    let slot = slots(size, menu).into_iter().find(|slot| slot.area.holds(at))?;
    let press = match slot.arrows {
        Some([left, _]) if left.holds(at) => Some(Press::Left),
        Some([_, right]) if right.holds(at) => Some(Press::Right),
        Some(_) if !matches!(slot.item, Item::Area(_) | Item::Past) => None,
        _ => Some(Press::Accept),
    };
    Some((slot.item, press))
}

fn leaves(menu: &Menu, grid: Grid) -> Option<[f32; 4]> {
    let races = menu.races().len();
    let tall = 60.0 + races as f32 * LEAF;
    (menu.page() == Some(Page::Garage) && menu.item() == Some(Item::Past) && races > 0).then(|| [grid.from_right(MARGIN + 924.0), 1080.0 - MARGIN - tall, 924.0, tall])
}

pub fn leaf_at(size: Vec2, menu: &Menu, at: Vec2) -> Option<usize> {
    let grid = Grid::new(size);
    let [x, top, w, _] = leaves(menu, grid)?;
    (0..menu.races().len()).find(|k| grid.area(x, top + 46.0 + *k as f32 * LEAF, w, LEAF).holds(at))
}

pub fn is_reaching(size: Vec2, menu: &Menu, from: Vec2, to: Vec2) -> bool {
    let grid = Grid::new(size);
    let Some([x, top, w, tall]) = leaves(menu, grid) else { return false };
    let area = grid.area(x, top, w, tall);
    let way = to - from;
    if way.length() < PERCHED * grid.unit {
        return true;
    }
    let spare = SPARED * grid.unit;
    let height = |x: f32| from.y + way.y * (x - from.x) / way.x;
    way.x > 0.0 && (height(area.x) < area.y + area.h + spare) && (height(area.x + area.w) > area.y - spare)
}

fn speed(top: f32) -> String {
    format!("{:.0}km/h", top * 3.6)
}

const NUDGES: [[&str; 3]; 5] = [["한 칸 낮춤", "지금", "한 칸 세움"], ["한 칸 짧게", "지금", "한 칸 길게"], ["한 칸 뒤로", "지금", "한 칸 앞으로"], ["한 칸 낮춤", "지금", "한 칸 높임"], ["한 칸 낮춤", "지금", "한 칸 높임"]];

const NOTED: f32 = 0.04;

fn ailment(symptom: Symptom) -> &'static str {
    match symptom {
        Symptom::Slow => "느린 코너에서 시간을 가장 많이 잃습니다.",
        Symptom::Middle => "중간 속도 코너에서 차가 늦게 돌아가 시간을 잃습니다.",
        Symptom::Fast => "빠른 코너에서 차가 바깥으로 흘러 시간을 잃습니다.",
        Symptom::Exit => "코너를 나온 뒤 속도가 늦게 붙습니다.",
        Symptom::Top => "긴 직선 끝에서 속도가 모자랍니다.",
        Symptom::Tyres => "한 바퀴는 빠르지만 타이어가 오래가지 못합니다.",
        Symptom::Fine => "크게 모자란 곳이 없습니다.",
    }
}

pub fn suited(own: &Forecast, right: &Forecast) -> String {
    let slower = [own.corners[0] - right.corners[0], own.corners[1] - right.corners[1], own.corners[2] - right.corners[2], own.straights - right.straights, own.tyres - right.tyres];
    let places = ["느린 코너에서", "중간 속도 코너에서", "빠른 코너에서", "직선에서", "타이어로"];
    let most = |sign: f32| (0..places.len()).filter(|k| slower[*k] * sign > NOTED).max_by(|a, b| (slower[*a] * sign).total_cmp(&(slower[*b] * sign))).map(|k| places[k]);
    match (most(1.0), most(-1.0)) {
        (Some(loses), Some(wins)) => format!("{loses} 잃는 시간을 {wins} 되찾습니다."),
        (Some(loses), None) => format!("{loses} 조금 잃지만 전체로는 가장 빠른 편입니다."),
        _ => ailment(Symptom::Fine).into(),
    }
}

fn comfort(heat: f32) -> Ordering {
    let [low, high] = Compound::Soft.comfort();
    if heat < low { Ordering::Less } else if heat > high { Ordering::Greater } else { Ordering::Equal }
}

pub fn counsel(menu: &Menu) -> (String, Vec<String>) {
    let (title, mut lines) = advised(menu);
    let words = menu.sheet().own.filter(|_| !menu.is_trying()).and_then(|own| match comfort(own.heat) {
        Ordering::Less => Some("타이어가 차가워 덜 붙습니다."),
        Ordering::Greater => Some("타이어가 너무 뜨거워 덜 붙습니다."),
        Ordering::Equal => None,
    });
    lines.extend(words.map(String::from));
    (title, lines)
}

fn advised(menu: &Menu) -> (String, Vec<String>) {
    if menu.is_trying() {
        return ("엔지니어: 시험 주행 중".into(), vec![format!("지금 세팅으로 {}을 달리고 있습니다.", menu.proving())]);
    }
    if menu.advice().is_none() {
        return ("엔지니어: 서킷을 살펴보는 중".into(), Vec::new());
    }
    let (Some(advice), Some((own, right)), Some(_)) = (menu.advice(), menu.outlook(), menu.sheet().own) else {
        let tip = match menu.driven().len() {
            0 => "이 서킷에서 아직 달려 보지 않았습니다.",
            _ => "아직 달려 보지 않은 세팅입니다.",
        };
        return ("엔지니어: 시험 주행을 해 보세요".into(), vec![tip.into(), "아래 표의 차이는 짐작입니다. 비슷한 세팅을 달려 볼수록 좁아집니다.".into()]);
    };
    let felt = ailment(symptom(&own, &right)).to_string();
    if let Some((done, all)) = menu.progress() {
        return (format!("엔지니어: 시험 주행 중 {done}/{all}"), vec![felt, format!("하나씩 바꾼 세팅으로 {}을 달리고 있습니다.", menu.proving())]);
    }
    match advice.step {
        Some(step) => {
            (format!("엔지니어: {}", hint(&step, menu.settings.setup())[0]), vec![felt, format!("잘 맞으면 한 바퀴에 {} 빨라집니다.", about(step.gain))])
        }
        None if own.race() - right.race() > 0.05 => {
            let both = apart(menu.settings.setup(), &advice.setup);
            ("엔지니어: 함께 바꿔 보세요".into(), vec![felt, if both.is_empty() { "하나만 바꿔서는 더 빨라지지 않습니다.".into() } else { format!("하나씩으로는 안 됩니다. 같이 바꿀 것: {}.", both.join(", ")) }])
        }
        None => ("엔지니어: 이 서킷에 잘 맞습니다".into(), vec![suited(&own, &right), "이대로 레이스에 나가도 좋습니다.".into()]),
    }
}

pub fn outcome(guess: &Guess) -> String {
    let (low, high) = guess.apart;
    if guess.driven { format!("{:+.2}", low + 0.0) } else { format!("{:+.2} ~ {:+.2}", low + 0.0, high + 0.0) }
}

fn spent(seconds: f32) -> String {
    if seconds == 0.0 { "없음".into() } else { format!("{seconds:.2}s") }
}

fn compared(own: &Forecast, right: &Forecast) -> [(&'static str, [String; 2], Option<bool>); 5] {
    let row = |name, texts: [String; 2], gain: f32| {
        let better = (texts[0] != texts[1]).then_some(gain > 0.0);
        (name, texts, better)
    };
    [
        row("한 바퀴", [own.lap, right.lap].map(|lap| clock(lap)[..7].to_string()), right.lap - own.lap),
        row("레이스 평균", [own.race(), right.race()].map(|lap| clock(lap)[..7].to_string()), right.race() - own.race()),
        row("최고 속도", [own.top, right.top].map(|top| format!("{:.0}", top * 3.6)), own.top - right.top),
        row("코너에서", [own.bends, right.bends].map(spent), right.bends - own.bends),
        row("직선에서", [own.straights, right.straights].map(spent), right.straights - own.straights),
    ]
}

fn balance([bends, straights, tyres]: [f32; 3]) -> (String, String) {
    let side = |place: &str, won: f32| {
        let won = (won * 100.0).round() / 100.0;
        (won != 0.0).then(|| (won, format!("{place} {:.2}초", won.abs())))
    };
    let (mut won, mut lost) = (Vec::new(), Vec::new());
    for (gain, words) in [side("코너에서", bends), side("직선에서", straights), side("타이어로", tyres)].into_iter().flatten() {
        if gain > 0.0 { &mut won } else { &mut lost }.push(words);
    }
    match (won.join(", "), lost.join(", ")) {
        (won, lost) if lost.is_empty() => (format!("{won} 벌어"), format!("{won} 빨라집니다.")),
        (won, lost) if won.is_empty() => (format!("{lost} 잃어"), format!("{lost} 느려집니다.")),
        (won, lost) => (format!("{won} 벌고 {lost} 잃어"), format!("{won} 벌고 {lost} 잃습니다.")),
    }
}

fn folded(canvas: &mut Canvas, words: &str, size: f32, room: f32) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in words.split(' ') {
        let last = lines.last_mut().expect("a line");
        let longer = if last.is_empty() { word.to_string() } else { format!("{last} {word}") };
        if last.is_empty() || canvas.width(&longer, Face::Text, size) <= room {
            *last = longer;
        } else {
            lines.push(word.to_string());
        }
    }
    lines
}

pub fn lost_to(summary: &Summary, behind: &Behind) -> Vec<(&'static str, f32)> {
    let setup = summary.step.filter(|_| !summary.testing).map_or(0.0, |step| step.gain * behind.clear as f32).clamp(0.0, behind.pace.max(0.0));
    let mut rows = vec![("출발과 첫 바퀴", behind.start), ("앞차에 막힘", behind.traffic), ("피트와 벌점", behind.pits), ("사고", behind.mishap), ("가상 세이프티카", behind.neutral), ("타이어 마모", behind.tyres), ("타이어 선택", behind.choice), ("세팅", setup), (if summary.carried { "차 속도" } else { "운전" }, behind.pace - setup)];
    rows.retain(|(_, lost)| lost.abs() >= 0.05);
    let mut rest = behind.gap - rows.iter().map(|(_, lost)| lost).sum::<f32>();
    while rows.len() > LOSSES || rows.len() == LOSSES && rest.abs() >= 0.05 {
        let least = (0..rows.len()).min_by(|a, b| rows[*a].1.abs().total_cmp(&rows[*b].1.abs())).unwrap_or(0);
        rest += rows.remove(least).1;
    }
    if rest.abs() >= 0.05 {
        rows.push(("그 밖", rest));
    }
    rows
}

pub fn swapped(before: &Setup, now: &Setup) -> String {
    let parts = (0..PARTS.len()).filter(|part| before.get(*part) != now.get(*part)).map(|part| {
        let [was, is] = [before, now].map(|setup| PARTS[part][setup.get(part)]);
        format!("{} {was} → {is}", FITTED[part].trim_end_matches(['을', '를']))
    });
    let click = |value: f32| match (value * 4.0).round() as i32 {
        steps if steps > 0 => format!("+{steps}"),
        steps => steps.to_string(),
    };
    let trims = [("날개 각도", before.wing, now.wing), ("기어비", before.ratio, now.ratio), ("제동 균형", before.balance, now.balance), ("차 높이", before.height, now.height), ("타이어 압력", before.pressure, now.pressure)];
    parts.chain(trims.into_iter().filter(|(_, was, is)| was != is).map(|(name, was, is)| format!("{name} {} → {}", click(was), click(is)))).collect::<Vec<_>>().join(", ")
}

fn that_race(races: usize) -> String {
    if races == 0 { ago(races) } else { format!("{} 레이스", ago(races)) }
}

pub fn briefly(before: &Setup, now: &Setup) -> String {
    let changed = apart(before, now);
    match changed.len() {
        0 => "없음".into(),
        1 | 2 => swapped(before, now),
        3 => changed.join(", "),
        more => format!("{} 외 {}", changed[..3].join(", "), more - 3),
    }
}

const LEAF: f32 = 46.0;
const PERCHED: f32 = 12.0;
const SPARED: f32 = 40.0;

pub fn ago(races: usize) -> String {
    if races == 0 { "마지막 레이스".into() } else { format!("{races}번 전") }
}

fn apart(own: &Setup, right: &Setup) -> Vec<&'static str> {
    let parts = (0..PARTS.len()).filter(|part| own.get(*part) != right.get(*part)).map(|part| FITTED[part].trim_end_matches(['을', '를']));
    let trims = [("날개 각도", own.wing, right.wing), ("기어비", own.ratio, right.ratio), ("제동 균형", own.balance, right.balance), ("차 높이", own.height, right.height), ("타이어 압력", own.pressure, right.pressure)];
    parts.chain(trims.into_iter().filter(|(_, own, right)| (own - right).abs() > 0.01).map(|(name, ..)| name)).collect()
}

pub fn sheltered(told: &Shelter) -> [String; 2] {
    let turns = told.turns;
    let when = if turns.from == turns.to { format!("{}바퀴째", turns.from) } else { format!("{}~{}바퀴째", turns.from, turns.to) };
    [format!("마른 출발 {:.0}%, 비는 보통 {when}부터", turns.dry * 100.0), format!("피트 {:.0}초, 빗길 슬릭 바퀴당 {:.0}초", told.stop, told.soaked)]
}

fn is_on_other_tyres(summary: &Summary, past: &Past) -> bool {
    summary.now.is_some_and(|now| now.tyre != past.tyre)
}

fn has_changed_tyres(summary: &Summary, past: &Past) -> bool {
    past.tyre.is_some() && is_on_other_tyres(summary, past)
}

pub fn kept(summary: &Summary) -> Option<f32> {
    let (own, old) = (summary.report.own.as_ref()?, summary.past.filter(|past| summary.alike && !is_on_other_tyres(summary, past))?.measured?);
    Some(old.bends + old.straights - own.bends - own.straights)
}

pub fn effect(summary: &Summary) -> Option<[String; 3]> {
    let now = summary.now?;
    let changed = summary.past.filter(|past| past.setup != now.setup);
    let title = changed.map_or("이번 세팅".to_string(), |past| swapped(&past.setup, &now.setup));
    if summary.testing {
        return Some([title, "이번 세팅으로 빈 트랙을 시험 주행하고 있습니다.".into(), String::new()]);
    }
    let helped = summary.past.and_then(|past| now.helped(&past)).map_or(String::new(), |how| format!(" {how}"));
    if changed.is_some() {
        let won = (summary.hoped * -100.0).round() / 100.0;
        let whole = (summary.hoped + summary.sides[2]) * -(summary.day.laps as f32);
        let race = if whole.abs() < 0.05 { String::new() } else { format!("{}바퀴에 {:.1}초 {}", summary.day.laps, whole.abs(), if whole > 0.0 { "이득" } else { "손해" }) };
        let empty = if summary.day.water > 0.0 { "젖은 노면에서는" } else { "빈 트랙에서는" };
        let sides = summary.sides.map(|side| -side);
        let hidden = !helped.is_empty() || sides.iter().all(|side| side.abs() < 0.005);
        let said = match won {
            0.0 => format!("{empty} 기록이 같습니다."),
            won if hidden => format!("{empty} 한 바퀴 {:.2}초 {}.", won.abs(), if won > 0.0 { "빨라졌습니다" } else { "느려졌습니다" }),
            won => format!("{}{} 한 바퀴 {:.2}초 {}.", if summary.day.water > 0.0 { "젖은 노면 기준, " } else { "" }, balance(sides).0, won.abs(), if won > 0.0 { "빨라졌습니다" } else { "느려졌습니다" }),
        };
        let said = match kept(summary) {
            Some(real) if real.abs() < 0.005 => format!("{said} 레이스에서는 {}와 같았습니다.{helped}", that_race(summary.ago)),
            Some(real) => format!("{said} 레이스에서는 {}보다 {:.2}초 {}.{helped}", that_race(summary.ago), real.abs(), if real > 0.0 { "빨랐습니다" } else { "느렸습니다" }),
            None => match changed.and_then(|past| now.unlike(&past).or(has_changed_tyres(summary, &past).then_some("타이어가"))) {
                Some(what) => format!("{said} 레이스 기록은 {what} 달라 비교하지 않았습니다."),
                None => said,
            },
        };
        return Some([title, said, race]);
    }
    let Some(past) = summary.past.filter(|_| summary.alike) else { return Some([title, format!("{}에서 {}, 이번 레이스에서는 {}{}입니다.", if summary.day.water > 0.0 { "평균만큼 젖은 빈 트랙" } else { "빈 트랙" }, clock(summary.told), clock(now.lap), if now.strayed { "(트랙 이탈 포함)" } else { "" }), String::new()]) };
    let won = ((past.lap - now.lap) * 100.0).round() / 100.0;
    let tyres = if has_changed_tyres(summary, &past) { " 타이어는 달랐습니다." } else { "" };
    let said = match won {
        0.0 => format!("{}와 같은 세팅, 같은 기록입니다.", that_race(summary.ago)),
        won => format!("{}와 같은 세팅으로 {:.2}초 {}.", that_race(summary.ago), won.abs(), if won > 0.0 { "빨랐습니다" } else { "느렸습니다" }),
    };
    Some([title, said + tyres + &helped, String::new()])
}

pub fn lesson(summary: &Summary) -> Option<String> {
    let loss = summary.report.worst.as_ref()?;
    Some(match loss.tip {
        Tip::Traffic => loss.tip.text().into(),
        _ if summary.carried => slower(loss),
        Tip::BrakeLater if summary.aided => "제동 보조가 일찍 줄인 곳입니다.".into(),
        tip => tip.text().into(),
    })
}

pub fn called(words: &str, hold: Hold) -> String {
    match hold {
        Hold::Pad => words.replace("Enter", "A"),
        Hold::Touch => words.replace("Enter로", "눌러서").replace("Enter를 누른 뒤", "누른 뒤").replace("Enter", "터치").replace("←→", "화살표"),
        _ => words.to_string(),
    }
}

pub fn onward(summary: &Summary) -> [String; 2] {
    if summary.testing {
        return ["엔지니어가 더 빠른 세팅을 찾고 있습니다.".into(), "부품을 하나씩 바꿔 빈 트랙을 달려 봅니다.".into()];
    }
    let wet = summary.day.water > 0.0;
    let Some(step) = summary.step else {
        let first = if wet { "이런 비에는 한 가지만 바꿔서 더 빨라지지 않습니다." } else { "한 가지만 바꿔서는 더 빨라지지 않습니다." };
        return [first.into(), "이대로 달리거나 차고에서 두 가지를 함께 바꿔 보세요.".into()];
    };
    let [change, reason] = hint(&step, &summary.now.map_or(Setup::default(), |now| now.setup));
    let reason = match summary.lost() {
        Some(lost) if lost.won_by(&step) < 0.02 => format!("{} 손해보다 여기서 벌 시간이 더 큽니다. 한 바퀴에 {}.", if lost == Lost::Bends { "코너" } else { "직선" }, about(step.gain)),
        _ => reason,
    };
    [format!("{} {change}.", if wet { "또 비가 오면" } else { "다음에는" }), reason]
}

pub fn hint(step: &Step, own: &Setup) -> [String; 2] {
    let way = |up: bool, ways: [&str; 2]| ways[up as usize].to_string();
    let title = match step.change {
        Change::Part(part, _) => format!("{} 다시 골라 보세요", FITTED[part]),
        Change::Wing(wing) => way(wing > own.wing, ["날개 각도를 더 낮춰 보세요", "날개 각도를 더 세워 보세요"]),
        Change::Ratio(ratio) => way(ratio > own.ratio, ["기어비를 더 짧게 해 보세요", "기어비를 더 길게 해 보세요"]),
        Change::Balance(balance) => way(balance > own.balance, ["제동 균형을 뒤로 옮겨 보세요", "제동 균형을 앞으로 옮겨 보세요"]),
        Change::Height(height) => way(height > own.height, ["차를 더 낮춰 보세요", "차를 더 높여 보세요"]),
        Change::Pressure(pressure) => way(pressure > own.pressure, ["타이어 압력을 낮춰 보세요", "타이어 압력을 높여 보세요"]),
    };
    let mut parts = [("코너", step.bends), ("직선", step.straights), ("타이어", step.tyres)];
    parts.sort_by(|a, b| b.1.total_cmp(&a.1));
    let side = |sign: f32| parts.iter().filter(|(_, won)| won * sign >= 0.02).map(|(name, _)| *name).fold(String::new(), |said, name| if said.is_empty() { name.into() } else { format!("{said}{} {name}", if said.ends_with("직선") { "과" } else { "와" }) });
    let sides = match [side(1.0), side(-1.0)].map(|names| Some(names).filter(|names| !names.is_empty())) {
        [Some(won), Some(lost)] => format!(" {won}에서 벌고 {lost}에서 잃습니다."),
        [Some(won), None] => format!(" {won}에서 법니다."),
        _ => String::new(),
    };
    [title, format!("한 바퀴에 {} 빨라질 듯합니다.{sides}", about(step.gain))]
}

pub fn remedy(step: &Step, own: &Setup) -> String {
    match step.change {
        Change::Part(..) => format!("\"엔지니어 추천 쓰기\"로 바꾸면 한 바퀴에 {} 빨라질 듯합니다.", about(step.gain)),
        _ => hint(step, own)[1].clone(),
    }
}

fn about(gain: f32) -> String {
    let (low, high) = rough(gain);
    if low > 0.0 { format!("{low:.1}~{high:.1}초쯤") } else { format!("{high:.1}초 안쪽으로") }
}

fn slower(loss: &Loss) -> String {
    let late = loss.slower * 3.6;
    if late >= 1.0 { format!("코너 속도가 {late:.0}km/h 낮았습니다.") } else { "코너를 늦게 빠져나왔습니다.".into() }
}

pub fn framing(size: Vec2, yaw: f32, distance: f32, fov: f32) -> Vec3 {
    let clear = CLEAR * Grid::new(size).unit / size.x;
    let (sin, cos) = yaw.to_radians().sin_cos();
    Vec3::new(-cos, 0.0, sin) * clear * distance * (fov.to_radians() * 0.5).tan() * size.x / size.y
}

pub fn scene(game: &Game, menu: &Menu, size: Vec2, seconds: f32, grid: usize, look: Look) -> (Camera, Vec<CarView>) {
    if menu.page().is_some_and(Page::is_indoors) {
        return (hall::camera(&game.track, size, seconds, look), vec![hall::park(&game.track, &game.car_view(), look)]);
    }
    (stage(game, size, seconds), parade(game, grid))
}

pub fn stage(game: &Game, size: Vec2, seconds: f32) -> Camera {
    let yaw = open_side(game) * (MIDDLE_YAW + SWING * (FIRST_SWING + seconds * TAU / SWING_SECONDS).sin());
    let (pitch, distance, fov) = (9.0f32, 8.2f32, 42.0f32);
    let half = (fov.to_radians() * 0.5).tan();
    let left = framing(size, yaw, distance, fov);
    let mut camera = game.orbit(yaw, pitch, distance, left + Vec3::new(0.0, LIFT, 0.0), fov);
    let share = inside(game, camera.target, camera.eye);
    camera.eye = camera.target + (camera.eye - camera.target) * share;
    camera.fov = 2.0 * (half / share).min(WIDEST).atan();
    camera
}

fn open_side(game: &Game) -> f32 {
    let track = &game.track;
    let place = track.locate(game.car.position.x, game.car.position.z, Some(game.car.track_index()));
    let [left, right] = track.at(place.s).barrier;
    if right - place.d >= left + place.d { 1.0 } else { -1.0 }
}

fn inside(game: &Game, from: Vec3, to: Vec3) -> f32 {
    let track = &game.track;
    let near = track.locate(from.x, from.z, Some(game.car.track_index()));
    let far = track.locate(to.x, to.z, Some(game.car.track_index()));
    let wall = track.at(far.s).barrier[(far.d > 0.0) as usize] - ELBOW;
    let sway = (far.d - near.d).abs();
    if far.d.abs() <= wall || sway < 0.1 {
        return 1.0;
    }
    (1.0 - (far.d.abs() - wall) / sway).clamp(0.4, 1.0)
}

fn grouped(value: u32) -> String {
    let digits = value.to_string();
    let mut shown = String::new();
    for (k, digit) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k) % 3 == 0 {
            shown.push(',');
        }
        shown.push(digit);
    }
    shown
}

pub fn quality_name(quality: &str) -> &'static str {
    named(&QUALITIES, quality)
}

fn named<'a>(list: &[(&str, &'a str)], name: &str) -> &'a str {
    list.iter().find(|(known, _)| *known == name).map_or("", |(_, shown)| shown)
}

pub struct View<'a> {
    pub size: Vec2,
    pub hold: Hold,
    pub standing: Option<&'a Standing>,
    pub season: &'a Season,
    pub profile: &'a Profile,
    pub summary: Option<&'a Summary>,
    pub flow: &'a Flow,
}

impl View<'_> {
    fn tint(&self, menu: &Menu) -> Colour {
        let [r, g, b] = self.season.teams[menu.seat().0].tint();
        [r, g, b, 1.0]
    }

    fn wall(&self, canvas: &mut Canvas, page: Page, grid: Grid, tint: Colour, number: &str) {
        let u = grid.unit;
        let (head, foot) = (self.flow.rim(page) * u, FOOT * u);
        let tall = self.size.y;
        let edge = |from: f32, wide: f32, high: Colour, low: Colour, canvas: &mut Canvas| {
            canvas.poly(&[Vec2::new(head + from, 0.0), Vec2::new(head + from + wide, 0.0), Vec2::new(foot + from + wide, tall), Vec2::new(foot + from, tall)], &[high, high, low, low]);
        };
        canvas.poly(&[Vec2::new(-4.0, 0.0), Vec2::new(head, 0.0), Vec2::new(foot, tall), Vec2::new(-4.0, tall)], &[wall(COVER)]);
        canvas.lean = LEAN;
        canvas.ghost(number, Vec2::new(foot - 60.0 * u, tall + 40.0 * u), Face::Number, 760.0 * u, 1.0, faint(tint, 0.07 * (0.16 / light(tint)).min(1.0)));
        canvas.lean = 0.0;
        edge(0.0, 14.0 * u, tint, tint, canvas);
        edge(22.0 * u, 5.0 * u, hex(WHITE, 0.9), hex(WHITE, 0.9), canvas);
    }

    fn arrive(&self, canvas: &mut Canvas, order: usize) {
        let (_, seen) = self.flow.enter(order);
        canvas.shift = Vec2::X * ((1.0 - seen) * 110.0 * Grid::new(self.size).unit).round();
        canvas.seen = seen;
    }

    fn card(&self, canvas: &mut Canvas, area: Area) {
        let cut = (BEVEL * Grid::new(self.size).unit).min(area.h * 0.4);
        let Area { x, y, w, h } = area;
        let points = [Vec2::new(x, y), Vec2::new(x + w, y), Vec2::new(x + w, y + h - cut), Vec2::new(x + w - cut * LEAN * 4.0, y + h), Vec2::new(x, y + h)];
        canvas.poly(&points, &[hex(NIGHT, PANEL)]);
    }

    pub fn draw(&self, canvas: &mut Canvas, menu: &Menu) {
        let (Some(page), Some(focus)) = (menu.page(), menu.item()) else { return };
        let grid = Grid::new(self.size);
        let u = grid.unit;
        let (white, soft) = (hex(WHITE, 1.0), hex(SOFT, 1.0));
        let tint = self.tint(menu);
        if menu.is_paused() && !menu.is_staged() {
            let (_, seen) = self.flow.enter(0);
            canvas.fill(Area::new(0.0, 0.0, self.size.x, self.size.y), hex(NIGHT, 0.6 * seen));
        }
        let (team, driver) = menu.seat();
        let number = self.season.teams[team].drivers[driver].number.to_string();
        self.wall(canvas, page, grid, tint, &number);
        let crowned = page == Page::Founding && self.profile.championship.as_ref().is_some_and(Championship::is_over);
        let title = if crowned { "시즌 종료" } else { heading(page, menu.mode()) };
        let (aside, seen) = self.flow.enter(0);
        (canvas.shift, canvas.seen) = (Vec2::X * (aside * 90.0 * u).round(), seen);
        match page {
            Page::Main => {
                canvas.lean = LEAN;
                canvas.text(title, grid.at(MARGIN - 8.0, 300.0), Face::Number, 240.0 * u, 0.0, white);
                canvas.lean = 0.0;
            }
            Page::Pause | Page::Result => {
                canvas.text(title, grid.at(MARGIN, 220.0), Face::Title, 72.0 * u, 0.0, white);
            }
            _ => {
                canvas.text(title, grid.at(MARGIN, 140.0), Face::Title, 72.0 * u, 0.0, white);
            }
        }
        canvas.rest();
        let slots = slots(self.size, menu);
        let bar = slots.iter().find(|slot| slot.item == focus).map(|slot| self.flow.focus(slot.area));
        let mut on = ink(tint);
        if let Some(bar) = bar {
            let (_, seen) = self.flow.enter(2);
            let jolt = self.flow.jolt();
            let blow = self.flow.blow().map_or(0.0, |(_, age)| (-age * 16.0).exp());
            let swell = bar.h * PUNCH * jolt.max(blow * 1.4);
            let wide = (MARGIN + ROW + 14.0) * u * seen + swell * 2.2;
            let lit = mixed(tint, hex(WHITE, 1.0), (jolt * 0.55).max(blow));
            on = ink(lit);
            canvas.slant(Area::new(-40.0 * u, bar.y - swell, wide + 40.0 * u, bar.h + swell * 2.0), LEAN, [lit, lit]);
        }
        for (k, slot) in slots.iter().enumerate() {
            let (aside, seen) = self.flow.enter(k + 1);
            (canvas.shift, canvas.seen) = (Vec2::X * (aside * 90.0 * u).round(), seen);
            let near = bar.map_or(0.0, |bar| 1.0 - ((bar.y - slot.area.y).abs() / slot.area.h).min(1.0));
            self.slot(canvas, menu, slot, near, [tint, on], page);
        }
        canvas.rest();
        self.burst(canvas, tint);
        let asked = menu.asking().map(|action| format!("'{}'에 쓸 키를 누르세요. Esc를 누르면 그만둡니다.", action_name(action)));
        let playing = page == Page::Garage && menu.is_weighed() && self.flow.fought() < 1.0;
        let advice = menu.said().filter(|_| !playing).or(asked.as_deref()).unwrap_or(match focus {
            Item::Trial if menu.is_comparable() => BESIDE,
            Item::Compare if menu.watchable => RIVALS,
            _ => advice(focus, menu.mode(), page),
        });
        let advice = called(advice, self.hold);
        let advice = advice.as_str();
        let mut lines = folded(canvas, advice, 24.0 * u, 690.0 * u);
        let mut size = 24.0 * u;
        let taken = slots.last().map_or(0.0, |slot| slot.area.y + slot.area.h);
        let crowded = page == Page::Result && self.summary.is_some_and(|summary| effect(summary).is_some());
        if lines.len() > 1 && (crowded || taken > grid.at(0.0, 930.0 - 33.0 * (lines.len() - 1) as f32).y) {
            size = canvas.fit(advice, Face::Text, size, 720.0 * u);
            lines = vec![advice.to_string()];
        }
        for (k, line) in lines.iter().enumerate() {
            canvas.text(line, grid.at(MARGIN, 960.0 - 33.0 * (lines.len() - 1 - k) as f32), Face::Text, size, 0.0, white);
        }
        self.hints(canvas, page, grid, soft);
        self.arrive(canvas, 2);
        match page {
            Page::Main | Page::Settings | Page::Sound | Page::Aids | Page::Pads | Page::Keys | Page::School => self.entry(canvas, menu, grid, tint),
            Page::Garage => {
                self.garage(canvas, menu, grid, tint);
                self.options(canvas, menu, grid, tint);
                self.notebook(canvas, menu, grid, tint);
                self.shift(canvas, menu, grid, tint);
            }
            Page::Prepare => self.prepare(canvas, menu, grid, tint),
            Page::Records => self.records(canvas, grid, tint),
            Page::Season | Page::Founding => match self.profile.championship.as_ref().filter(|season| page == Page::Season || season.is_over()) {
                Some(season) => self.championship(canvas, season, grid, tint),
                None => self.entry(canvas, menu, grid, tint),
            },
            Page::Develop => {
                if let Some(season) = &self.profile.championship {
                    self.develop(canvas, season, menu, grid, tint);
                }
            }
            Page::Shop | Page::Confirm => self.shop(canvas, menu, grid),
            Page::Credits => self.credits(canvas, menu, grid),
            Page::Result => {
                if let Some(summary) = self.summary {
                    self.result(canvas, summary, menu.table(), grid, tint);
                    self.arrive(canvas, 4);
                    self.verdict(canvas, summary, grid);
                }
            }
            Page::Race | Page::Free => {
                self.circuit(canvas, menu.circuit(), page == Page::Race, grid, tint);
                if let Some(duel) = self.profile.duel.filter(|duel| page == Page::Race && !duel.is_decided()) {
                    self.duel(canvas, duel, menu.seat(), grid, tint);
                }
            }
            Page::Pause => {
                if let Some(standing) = self.standing {
                    self.status(canvas, standing, grid);
                }
            }
        }
        canvas.rest();
    }

    fn burst(&self, canvas: &mut Canvas, tint: Colour) {
        let Some((area, age)) = self.flow.blow() else { return };
        let u = Grid::new(self.size).unit;
        for (late, grow, thick, colour) in [(0.0, 64.0, 9.0, hex(WHITE, 1.0)), (0.05, 110.0, 5.0, tint)] {
            let share = ((age - late) / 0.34).clamp(0.0, 1.0);
            if share <= 0.0 || share >= 1.0 {
                continue;
            }
            let out = ease(share) * grow * u;
            let (low, high) = (area.y - out, area.y + area.h + out);
            let (left, right) = (area.x - MARGIN * u - out, area.x + area.w + 14.0 * u + out);
            let over = (high - low) * LEAN;
            let ring = [Vec2::new(left + over, low), Vec2::new(right + over, low), Vec2::new(right, high), Vec2::new(left, high)];
            canvas.ribbon(&ring, thick * u * (1.0 - share), faint(colour, 1.0 - share * share));
        }
        let share = (age / 0.24).clamp(0.0, 1.0);
        if share < 1.0 {
            let middle = area.middle().y;
            for (k, up) in [-0.9_f32, -0.35, 0.2, 0.75].into_iter().enumerate() {
                let from = area.x + area.w + (30.0 + ease(share) * (170.0 + 60.0 * (k % 2) as f32)) * u;
                let long = (150.0 - 40.0 * (k % 3) as f32) * u * (1.0 - share);
                canvas.slant(Area::new(from, middle + up * area.h, long, 5.0 * u), LEAN, [faint(colour_of(k, tint), 0.0), colour_of(k, tint)]);
            }
        }
    }

    fn hints(&self, canvas: &mut Canvas, page: Page, grid: Grid, colour: Colour) {
        if self.hold == Hold::Touch {
            if let Some(area) = back_area(self.size, page) {
                canvas.slant(area, LEAN, [hex(WHITE, 0.16); 2]);
                canvas.text(if page == Page::Pause { "계속" } else if page == Page::Result { "닫기" } else { "뒤로" }, Vec2::new(area.middle().x + 4.0 * grid.unit, area.middle().y + 11.0 * grid.unit), Face::Title, 30.0 * grid.unit, 0.5, hex(WHITE, 1.0));
            }
            return;
        }
        let keys = if self.hold == Hold::Pad { ["↑↓", "←→", "A", "B"] } else { ["↑↓", "←→", "Enter", "Esc"] };
        let change = !matches!(page, Page::Main | Page::Pause | Page::Result | Page::Records | Page::Keys | Page::Confirm | Page::School);
        let back = if page == Page::Pause { "계속" } else if page == Page::Result { "닫기" } else { "뒤로" };
        let u = grid.unit;
        let mut x = MARGIN * u;
        let baseline = grid.at(0.0, 1012.0).y;
        for (key, meaning) in keys.into_iter().zip(["이동", "바꾸기", "결정", back]) {
            if (meaning == "바꾸기" && !change) || (key == "Esc" || key == "B") && page == Page::Main {
                continue;
            }
            let cap = canvas.width(key, Face::Title, 19.0 * u) + 20.0 * u;
            canvas.slant(Area::new(x, baseline - 23.0 * u, cap, 32.0 * u), LEAN, [hex(WHITE, 0.16); 2]);
            canvas.text(key, Vec2::new(x + cap * 0.5 + 3.0 * u, baseline), Face::Title, 19.0 * u, 0.5, hex(WHITE, 1.0));
            x += cap + 16.0 * u;
            x += canvas.text(meaning, Vec2::new(x, baseline), Face::Text, 21.0 * u, 0.0, colour) + 30.0 * u;
        }
    }

    fn quest(&self, canvas: &mut Canvas, menu: &Menu, area: Area, near: f32, on: Colour) {
        let u = Grid::new(self.size).unit;
        let season = self.profile.championship.as_ref();
        let name = season.and_then(Championship::next).map_or("", |id| crate::menu::circuit(id).name.as_str());
        let (white, soft) = (hex(WHITE, 1.0), hex(SOFT, 1.0));
        if near < 1.0 {
            let over = area.h * LEAN;
            canvas.slant(Area::new(-over, area.y, area.x + area.w + over + 14.0 * u, area.h), LEAN, [hex(WHITE, 0.13 * (1.0 - near)); 2]);
        }
        let x = area.x + (near * NUDGE * u).round();
        canvas.text(menu.quest().title(), Vec2::new(x, area.y + 53.0 * u), Face::Title, 44.0 * u, 0.0, mixed(white, on, near));
        let detail = menu.quest().detail(season, name);
        let size = canvas.fit(&detail, Face::Text, 25.0 * u, area.w - 40.0 * u);
        canvas.text(&detail, Vec2::new(x, area.y + 89.0 * u), Face::Text, size, 0.0, mixed(soft, on, near));
    }

    pub fn tryout(&self, canvas: &mut Canvas, tryout: &Tryout, [r, g, b]: [f32; 3]) {
        let grid = Grid::new(self.size);
        let u = grid.unit;
        let (white, soft) = (hex(WHITE, 1.0), hex(SOFT, 1.0));
        let tint = clear([r, g, b, 1.0]);
        let middle = self.size.x * 0.5;
        if tryout.stage == Stage::Driving {
            let area = Area::new(middle - 520.0 * u, 150.0 * u, 1040.0 * u, 118.0 * u);
            self.card(canvas, area);
            let words = format!("{} 부품으로 한 바퀴를 달립니다", PARTS[0][tryout.chosen]);
            canvas.text(&words, Vec2::new(middle, area.y + 52.0 * u), Face::Title, 36.0 * u, 0.5, white);
            canvas.text(&called("운전은 자동, 화면은 4배 빠르게     Enter 결과 바로 보기", self.hold), Vec2::new(middle, area.y + 92.0 * u), Face::Text, 24.0 * u, 0.5, soft);
            return;
        }
        let (w, h) = (1240.0 * u, 560.0 * u);
        let panel = Area::new(middle - w * 0.5, (self.size.y - h) * 0.5, w, h);
        canvas.fill(Area::new(0.0, 0.0, self.size.x, self.size.y), hex(NIGHT, 0.45));
        self.card(canvas, panel);
        let left = panel.x + 56.0 * u;
        let quickest = tryout.quickest();
        let title = match (tryout.before, quickest.filter(|_| tryout.is_learnt())) {
            (Some(_), Some((k, best))) => format!("{} 부품이 {:.1}초 더 빠릅니다", PARTS[0][k], tryout.laps[0].unwrap_or(best) - best),
            (Some(_), None) => "이번에는 더 빨라지지 않았습니다".into(),
            _ => "부품 하나를 바꿔 보세요".into(),
        };
        canvas.text(&title, Vec2::new(left, panel.y + 84.0 * u), Face::Title, 52.0 * u, 0.0, white);
        let told = if tryout.is_learnt() { "서킷마다 빠른 부품이 다릅니다. 차 세팅에서 네 부품을 모두 고를 수 있습니다." } else { "헝가로링은 곧은 길이 짧고 코너가 많습니다. 어떤 공력 부품이 빠를까요?" };
        canvas.text(told, Vec2::new(left, panel.y + 130.0 * u), Face::Text, 27.0 * u, 0.0, soft);
        let (wide, gap) = (360.0 * u, 24.0 * u);
        for k in 0..CHOICES {
            let on = k == tryout.chosen;
            let tile = Area::new(left + k as f32 * (wide + gap), panel.y + 172.0 * u, wide, 250.0 * u);
            canvas.fill(tile, hex(WHITE, if on { 0.075 } else { 0.022 }));
            if on {
                canvas.fill(Area::new(tile.x, tile.y, tile.w, 8.0 * u), tint);
            }
            let inside = tile.x + 26.0 * u;
            canvas.text(PARTS[0][k], Vec2::new(inside, tile.y + 62.0 * u), Face::Title, 36.0 * u, 0.0, if on { white } else { soft });
            canvas.text(AEROS[k], Vec2::new(inside, tile.y + 104.0 * u), Face::Text, 24.0 * u, 0.0, soft);
            let fastest = quickest.is_some_and(|(at, _)| at == k) && tryout.laps.iter().flatten().count() > 1;
            let time = tryout.laps[k].map_or("-:--.---".into(), clock);
            canvas.text(&time, Vec2::new(inside, tile.y + 182.0 * u), Face::Title, 50.0 * u, 0.0, if fastest { hex(GOOD, 1.0) } else if tryout.laps[k].is_some() { white } else { hex(SOFT, 0.5) });
            let note = if fastest { "가장 빠름" } else if tryout.laps[k].is_some() { "달려 봄" } else { "아직 안 달림" };
            canvas.text(note, Vec2::new(inside, tile.y + 222.0 * u), Face::Text, 22.0 * u, 0.0, soft);
        }
        let go = match (tryout.laps[tryout.chosen].is_some(), tryout.is_learnt()) {
            (false, _) => "Enter 이 부품으로 달리기",
            (true, true) => "Enter 마치고 메인 화면으로",
            (true, false) => "다른 부품을 고르세요",
        };
        canvas.text(&called(&format!("←→ 고르기     {go}"), self.hold), Vec2::new(left, panel.y + 494.0 * u), Face::Title, 32.0 * u, 0.0, white);
    }

    fn slot(&self, canvas: &mut Canvas, menu: &Menu, slot: &Slot, near: f32, [tint, on]: [Colour; 2], page: Page) {
        let u = Grid::new(self.size).unit;
        let area = slot.area;
        let (_, height) = row(slot.item, page);
        let baseline = area.middle().y + height * u * 0.36;
        let inset = 24.0 * u;
        let (white, soft) = (hex(WHITE, 1.0), hex(SOFT, 1.0));
        let face = if slot.item.is_choice() && near < 0.5 { Face::Text } else { Face::Title };
        let colour = mixed(if slot.item.is_choice() { soft } else { white }, on, near);
        let shown = if slot.item.is_choice() { height * (0.92 + 0.08 * near) } else { height };
        if slot.item == Item::Next {
            return self.quest(canvas, menu, area, near, on);
        }
        let words = if slot.item == Item::Deal { self.deal(menu) } else if slot.item == Item::Trial && menu.is_comparable() { "코너에서 나란히 보기" } else { label(slot.item, menu.mode(), page) };
        canvas.text(words, Vec2::new(area.x + (near * NUDGE * u).round(), baseline), face, shown * u, 0.0, colour);
        if let Item::Key(action) = slot.item {
            let waiting = menu.asking() == Some(action);
            let name = if waiting { "..." } else { menu.settings.keys.name(action) };
            canvas.text(name, Vec2::new(area.x + area.w - inset, baseline), Face::Title, height * u, 1.0, mixed(white, on, near));
        }
        let points = self.profile.championship.as_ref().filter(|season| slot.item == Item::Develop && season.growth.points > 0).map(|season| format!("{}점", season.growth.points));
        let tests = menu.tests_left().map(|left| format!("시험 {left}번 남음"));
        let tag = match slot.item {
            Item::Develop => points.as_deref().map(|points| (points, if self.profile.championship.as_ref().is_some_and(|season| season.growth.is_ready()) { hex(GOOD, 1.0) } else { soft })),
            Item::Garage | Item::Trial => tests.as_deref().map(|words| (words, soft)),
            Item::Lesson(number) if self.profile.lessons.contains(&number) => Some(("마침", hex(GOOD, 1.0))),
            _ => None,
        };
        if let Some((words, colour)) = tag {
            canvas.text(words, Vec2::new(area.x + area.w - inset, area.middle().y + 24.0 * u * 0.36), Face::Text, 24.0 * u, 1.0, mixed(colour, on, near));
        }
        let Some([left, right]) = slot.arrows else { return };
        for (at, sign) in [(left, -1.0), (right, 1.0)] {
            let (middle, reach) = (at.middle(), height * 0.24 * u);
            let tip = middle + Vec2::X * sign * reach * 0.6;
            let points = [tip + Vec2::new(-sign * reach * 1.1, -reach), tip, tip + Vec2::new(-sign * reach * 1.1, reach)];
            canvas.trail(&points, 3.6 * u, &|_| mixed(hex(SOFT, 0.45), on, near));
        }
        let room = Area::new(left.x + left.w, area.y, right.x - left.x - left.w, area.h);
        self.value(canvas, menu, slot.item, room, baseline, height * u, mixed(clear(tint), on, near), mixed(white, on, near));
    }

    fn value(&self, canvas: &mut Canvas, menu: &Menu, item: Item, room: Area, baseline: f32, size: f32, tint: Colour, white: Colour) {
        let chosen = &menu.settings;
        let seat = menu.seat();
        let team = &self.season.teams[seat.0];
        let middle = room.middle();
        let mut plain = |text: &str| {
            let size = canvas.fit(text, Face::Title, size, room.w - 8.0);
            canvas.text(text, Vec2::new(middle.x, baseline), Face::Title, size, 0.5, white);
        };
        match item {
            Item::Circuit => plain(&chosen.circuit().name),
            Item::Cars => plain(&format!("{}대", chosen.cars)),
            Item::Laps => plain(&format!("{}바퀴", chosen.laps.min(menu.circuit().laps))),
            Item::Rounds => plain(&format!("{}경기", chosen.rounds)),
            Item::Distance => plain(&format!("{}%", chosen.distance)),
            Item::Time => plain(named(&TIMES, &chosen.time)),
            Item::Weather => plain(SKIES[Sky::ALL.iter().position(|sky| *sky == chosen.weather).unwrap_or(0)]),
            Item::Quality => plain(named(&QUALITIES, &chosen.quality)),
            Item::Area(area) => plain(AREAS[area].1[menu.version(area)].0),
            Item::Method => plain(["안전하게", "과감하게"][menu.is_bold() as usize]),
            Item::Compare => plain(["순위", "바퀴 비교", "타이어"][menu.table() as usize]),
            Item::Detail => plain(SWITCH[chosen.detail as usize]),
            Item::Force => plain(&if chosen.force == 0 { "끔".into() } else { format!("{}%", chosen.force) }),
            Item::Wheel => plain(&format!("{}%", chosen.wheel)),
            Item::Dead => plain(&format!("{}%", chosen.dead)),
            Item::Curve => plain(["부드러움", "보통", "예민함"][chosen.curve]),
            Item::Flipped => plain(["기본", "반대"][chosen.flipped as usize]),
            Item::Scale => plain(&if chosen.scale == 0 { "자동".into() } else { format!("{}%", chosen.scale) }),
            Item::Full => plain(["창", "전체 화면"][chosen.full as usize]),
            Item::Field => plain(&format!("{}도", chosen.field)),
            Item::Shake => plain(SWITCH[chosen.shake as usize]),
            Item::Blur => plain(["끔", "약하게", "강하게"][chosen.blur as usize]),
            Item::Pits => plain(SWITCH[chosen.aids.pits as usize]),
            Item::Typed => plain(["약하게", "보통", "강하게"].get(chosen.aids.lead as usize).filter(|_| chosen.aids.keys).unwrap_or(&SWITCH[0])),
            Item::Auto => plain(SWITCH[chosen.aids.auto as usize]),
            Item::Pillar => plain(["보임", "비침", "숨김"][chosen.pillar]),
            Item::Opening => plain(SWITCH[chosen.opening as usize]),
            Item::Mute => plain(SWITCH[!chosen.muted as usize]),
            Item::Qualifying => plain(SWITCH[chosen.qualifying as usize]),
            Item::Brake if chosen.aids.brake => plain(&format!("켬 {}/{STAGES}", chosen.aids.stage())),
            Item::Brake => plain(SWITCH[0]),
            Item::Steer => plain(SWITCH[chosen.aids.steer as usize]),
            Item::Grip => plain(SWITCH[chosen.aids.grip as usize]),
            Item::Follow => plain(SWITCH[chosen.follow as usize]),
            Item::Line => plain(SWITCH[chosen.aids.line as usize]),
            Item::Gears => plain(["수동", "자동"][chosen.aids.gears as usize]),
            Item::Preset => plain(PRESETS.iter().find(|(_, aids)| chosen.aids.is_like(&aids())).map_or("직접 고름", |(name, _)| name)),
            Item::Slot => plain(&format!("{}번", chosen.slot + 1)),
            Item::Past => plain(&if menu.races().is_empty() { "아직 없음".into() } else { ago(menu.leaf()) }),
            Item::Kind => plain(KINDS[Kind::ALL.iter().position(|kind| *kind == menu.kind()).unwrap_or(0)]),
            Item::Goods => plain(menu.goods().map_or("", |goods| &goods.name)),
            Item::Pack => plain(&menu.pack().name),
            Item::Aero => plain(PARTS[0][chosen.setup().aero]),
            Item::Gearbox => plain(PARTS[1][chosen.setup().gearbox]),
            Item::Suspension => plain(PARTS[2][chosen.setup().suspension]),
            Item::Energy => plain(PARTS[3][chosen.setup().energy]),
            Item::Units => plain(if chosen.miles { "mph" } else { "km/h" }),
            Item::Frames => plain(SWITCH[chosen.frames as usize]),
            Item::Team | Item::Driver | Item::Tyre => {
                let driver = &team.drivers[seat.1];
                let (text, lead) = match item {
                    Item::Team => (team.short.as_str(), size * 2.5),
                    Item::Driver => (driver.name.as_str(), size * 1.5),
                    _ => (TYRES[chosen.tyre].0, size * 1.1),
                };
                let gap = size * 0.45;
                let wide = canvas.width(text, Face::Title, size) + lead + gap;
                let x = middle.x - wide * 0.5;
                match item {
                    Item::Team => {
                        let area = Area::new(x, middle.y - lead * 0.25, lead, lead * 0.5);
                        canvas.slant(Area::new(area.x - size * 0.2, area.y - size * 0.1, area.w + size * 0.2, area.h + size * 0.2), LEAN, [wall(1.0); 2]);
                        canvas.picture(area, logos::dark(seat.0), 1.0);
                    }
                    Item::Driver => {
                        canvas.text(&driver.number.to_string(), Vec2::new(x + lead, baseline), Face::Number, size * 1.25, 1.0, tint);
                    }
                    _ => canvas.disc(Vec2::new(x + lead * 0.5, baseline - size * 0.36), size * 0.40, size * 0.24, hex(TYRES[chosen.tyre].1, 1.0)),
                }
                canvas.text(text, Vec2::new(x + lead + gap, baseline), Face::Title, size, 0.0, white);
            }
            Item::Wing | Item::Ratio | Item::Balance | Item::Height | Item::Pressure => {
                let setup = chosen.setup();
                let value = match item {
                    Item::Wing => setup.wing,
                    Item::Ratio => setup.ratio,
                    Item::Height => setup.height,
                    Item::Pressure => setup.pressure,
                    _ => setup.balance,
                };
                let value = self.flow.glide(item, value);
                let number = size * 2.0;
                let half = (room.w - number) * 0.5 - size * 0.4;
                let centre = room.x + size * 0.4 + half;
                canvas.fill(Area::new(centre - half, middle.y - size * 0.16, half * 2.0, size * 0.32), faint(white, 0.22));
                if value != 0.0 {
                    canvas.fill(Area::new(centre + (value * half).min(0.0), middle.y - size * 0.16, value.abs() * half, size * 0.32), tint);
                }
                canvas.fill(Area::new(centre - 1.0, middle.y - size * 0.36, 2.0, size * 0.72), white);
                let steps = (value * 4.0).round() as i32;
                let shown = if steps > 0 { format!("+{steps}") } else { steps.to_string() };
                canvas.text(&shown, Vec2::new(room.x + room.w - size * 0.3, baseline), Face::Number, size * 1.2, 1.0, white);
            }
            Item::Level | Item::Volume | Item::Music | Item::Engine | Item::Others | Item::Effects | Item::Crowd => {
                let value = match item {
                    Item::Level => chosen.level,
                    Item::Volume => chosen.volume as f32,
                    Item::Music => chosen.music as f32,
                    Item::Engine => chosen.engine as f32,
                    Item::Others => chosen.others as f32,
                    Item::Effects => chosen.effects as f32,
                    _ => chosen.crowd as f32,
                };
                let goal = value;
                let value = self.flow.glide(item, value);
                let number = size * 2.4;
                let bar = Area::new(room.x + size * 0.4, middle.y - size * 0.16, room.w - number - size * 0.4, size * 0.32);
                canvas.fill(bar, faint(white, 0.22));
                if value > 0.0 {
                    canvas.fill(Area { w: bar.w * value / 100.0, ..bar }, tint);
                }
                canvas.text(&format!("{goal:.0}"), Vec2::new(room.x + room.w - size * 0.3, baseline), Face::Number, size * 1.2, 1.0, white);
            }
            _ => {}
        }
    }

    fn outline(&self, canvas: &mut Canvas, circuit: &Circuit, room: Area, unit: f32, tint: Colour) {
        let fitted = Fitted::new(&circuit.outline, room);
        let (points, n) = (&fitted.points, fitted.points.len());
        let along = |share: f32| fitted.along(share);
        canvas.ribbon(points, 13.0 * unit, hex(NIGHT, 0.9));
        canvas.ribbon(points, 5.5 * unit, hex(WHITE, 0.16));
        let traced = self.flow.traced();
        if traced >= 1.0 {
            canvas.ribbon(points, 5.5 * unit, hex(WHITE, 1.0));
        } else {
            let mut line: Vec<Vec2> = points[..(traced * n as f32) as usize].to_vec();
            line.push(along(traced));
            if line.len() > 1 {
                canvas.trail(&line, 5.5 * unit, &|_| hex(WHITE, 1.0));
            }
        }
        let across = (points[1] - points[0]).normalize_or(Vec2::X).perp() * 13.0 * unit;
        canvas.trail(&[points[0] - across, points[0] + across], 6.0 * unit, &|_| tint);
        if traced >= 1.0 {
            let head = self.flow.lapped();
            let tail: Vec<Vec2> = (0..=24).map(|k| along(head - 0.10 + 0.10 * k as f32 / 24.0)).collect();
            canvas.trail(&tail, 8.0 * unit, &|share| faint(tint, share * share));
            canvas.disc(along(head), 4.5 * unit, 9.0 * unit, tint);
            canvas.disc(along(head), 10.0 * unit, 2.5 * unit, hex(WHITE, 1.0));
        }
    }

    fn circuit(&self, canvas: &mut Canvas, circuit: &Circuit, racing: bool, grid: Grid, tint: Colour) {
        let u = grid.unit;
        let (w, h) = (600.0, 500.0);
        let x = grid.from_right(MARGIN + w);
        self.card(canvas, grid.area(x, 44.0, w, h));
        self.outline(canvas, circuit, grid.area(x + 60.0, 78.0, w - 120.0, 272.0), u, tint);
        let inset = x + 36.0;
        let size = canvas.fit(&circuit.name, Face::Title, 34.0 * u, (w - 72.0) * u);
        canvas.text(&circuit.name, grid.at(inset, 418.0), Face::Title, size, 0.0, hex(WHITE, 1.0));
        let place = match passing(&circuit.id) {
            Some(passing) if racing => format!("{}, {passing}", circuit.place),
            _ => circuit.place.to_string(),
        };
        let size = canvas.fit(&place, Face::Text, 23.0 * u, (w - 72.0) * u);
        canvas.text(&place, grid.at(inset, 454.0), Face::Text, size, 0.0, hex(SOFT, 1.0));
        let facts = [(format!("{:.2}", circuit.length / 1000.0), "km"), (circuit.laps.to_string(), "바퀴까지")];
        let mut pen = grid.at(inset, 516.0);
        for (value, meaning) in facts {
            pen.x += canvas.text(&value, pen, Face::Number, 46.0 * u, 0.0, hex(WHITE, 1.0)) + 9.0 * u;
            pen.x += canvas.text(meaning, pen, Face::Text, 23.0 * u, 0.0, hex(SOFT, 1.0)) + 40.0 * u;
        }
        let at = circuits().iter().position(|c| c.id == circuit.id).unwrap_or(0) + 1;
        let end = grid.at(x + w - 36.0, 516.0);
        canvas.text(&format!("{at} / {}", circuits().len()), end, Face::Number, 28.0 * u, 1.0, hex(SOFT, 1.0));
    }

    fn duel(&self, canvas: &mut Canvas, duel: Duel, own: (usize, usize), grid: Grid, tint: Colour) {
        let u = grid.unit;
        let seat = (duel.foe / 2, duel.foe % 2);
        let Some(foe) = self.season.teams.get(seat.0).filter(|_| seat != own).and_then(|team| team.drivers.get(seat.1)) else { return };
        let w = 600.0;
        let x = grid.from_right(MARGIN + w);
        self.card(canvas, grid.area(x, 556.0, w, 104.0));
        let inset = x + 36.0;
        canvas.text(&format!("라이벌전, 먼저 {DECIDING}승"), grid.at(inset, 590.0), Face::Text, 21.0 * u, 0.0, hex(SOFT, 1.0));
        let size = canvas.fit(&foe.name, Face::Title, 28.0 * u, (w - 240.0) * u);
        canvas.text(&foe.name, grid.at(inset, 624.0), Face::Title, size, 0.0, hex(WHITE, 1.0));
        canvas.text(&format!("{}:{}", duel.won, duel.lost), grid.at(x + w - 36.0, 622.0), Face::Number, 54.0 * u, 1.0, hex(WHITE, 1.0));
        let [r, g, b] = self.season.teams[seat.0].tint();
        let theirs = clear([r, g, b, 1.0]);
        for (k, (from, count, colour)) in [(inset, duel.won, tint), (inset + 276.0, duel.lost, theirs)].into_iter().enumerate() {
            for at in 0..DECIDING {
                let full = if k == 0 { at < count } else { at >= DECIDING - count };
                canvas.slant(grid.area(from + at as f32 * 84.0, 638.0, 72.0, 9.0), LEAN, [if full { colour } else { hex(WHITE, 0.14) }; 2]);
            }
        }
    }

    fn entry(&self, canvas: &mut Canvas, menu: &Menu, grid: Grid, tint: Colour) {
        let u = grid.unit;
        let seat = menu.seat();
        let team = &self.season.teams[seat.0];
        let driver = &team.drivers[seat.1];
        let right = grid.from_right(MARGIN);
        let number = driver.number.to_string();
        let digits = canvas.width(&number, Face::Number, 128.0 * u) / u + 64.0;
        let words = canvas.width(&driver.name, Face::Title, 44.0 * u).max(canvas.width(&team.short, Face::Text, 26.0 * u)) / u + 84.0 + EMBLEM;
        let (top, high) = (858.0, 134.0);
        canvas.slant(grid.area(right - digits - words - 40.0, top, words + 20.0, high), LEAN, [hex(NIGHT, PANEL); 2]);
        canvas.slant(grid.area(right - digits - 28.0, top, digits, high), LEAN, [tint; 2]);
        canvas.lean = LEAN;
        canvas.text(&number, grid.at(right - 54.0, top + 113.0), Face::Number, 128.0 * u, 1.0, ink(tint));
        canvas.lean = 0.0;
        let edge = right - digits - words + 8.0 + EMBLEM;
        canvas.picture(grid.area(edge - EMBLEM + 4.0, top + (high - EMBLEM * 0.42) * 0.5, EMBLEM * 0.84, EMBLEM * 0.42), logos::dark(seat.0), 1.0);
        canvas.text(&driver.name, grid.at(edge, top + 64.0), Face::Title, 44.0 * u, 0.0, hex(WHITE, 1.0));
        canvas.text(&team.short, grid.at(edge, top + 104.0), Face::Text, 26.0 * u, 0.0, hex(SOFT, 1.0));
    }

    fn status(&self, canvas: &mut Canvas, standing: &Standing, grid: Grid) {
        let u = grid.unit;
        let mut lines = Vec::new();
        if let Some((place, count)) = standing.place {
            lines.push(("순위", format!("{place} / {count}")));
        }
        lines.push(("바퀴", standing.laps.map_or(standing.lap.to_string(), |laps| format!("{} / {laps}", standing.lap.min(laps)))));
        lines.push(("이번 바퀴", clock(standing.current)));
        lines.push(("가장 빠른 바퀴", standing.best.map_or("-:--.---".into(), clock)));
        let w = 600.0;
        let x = grid.from_right(MARGIN + w);
        self.card(canvas, grid.area(x, 236.0, w, 40.0 + lines.len() as f32 * 74.0));
        for (k, (name, value)) in lines.into_iter().enumerate() {
            let y = 306.0 + k as f32 * 74.0;
            canvas.text(name, grid.at(x + 36.0, y), Face::Text, 25.0 * u, 0.0, hex(SOFT, 1.0));
            canvas.text(&value, grid.at(x + w - 36.0, y + 3.0), Face::Number, 48.0 * u, 1.0, hex(WHITE, 1.0));
        }
    }

    fn deal(&self, menu: &Menu) -> &'static str {
        let wallet = &self.profile.wallet;
        match menu.goods() {
            Some(goods) if wallet.wears(&goods.id) => "벗기",
            Some(goods) if wallet.owns(&goods.id) => "쓰기",
            _ => "구매",
        }
    }

    fn purse(&self, canvas: &mut Canvas, grid: Grid) {
        let u = grid.unit;
        let right = grid.from_right(MARGIN);
        self.card(canvas, grid.area(right - 330.0, 72.0, 330.0, 92.0));
        canvas.text("크레딧", grid.at(right - 302.0, 128.0), Face::Text, 24.0 * u, 0.0, hex(SOFT, 1.0));
        canvas.text(&grouped(self.profile.wallet.credits), grid.at(right - 28.0, 132.0), Face::Number, 44.0 * u, 1.0, hex(WHITE, 1.0));
    }

    fn shop(&self, canvas: &mut Canvas, menu: &Menu, grid: Grid) {
        let u = grid.unit;
        self.purse(canvas, grid);
        let Some(goods) = menu.goods() else { return };
        let wallet = &self.profile.wallet;
        let (white, soft) = (hex(WHITE, 1.0), hex(SOFT, 1.0));
        let y = if menu.page() == Some(Page::Confirm) { 400.0 } else { 620.0 };
        canvas.text(&goods.name, grid.at(MARGIN, y), Face::Title, 44.0 * u, 0.0, white);
        for (k, colour) in goods.colours.iter().enumerate() {
            let [r, g, b] = crate::livery::colour(colour).unwrap_or([0.5; 3]);
            let x = MARGIN + ROW - 50.0 * (goods.colours.len() - k) as f32;
            canvas.slant(grid.area(x - 2.0, y - 38.0, 40.0, 42.0), LEAN, [hex(WHITE, 0.55); 2]);
            canvas.slant(grid.area(x, y - 36.0, 36.0, 38.0), LEAN, [[r, g, b, 1.0]; 2]);
        }
        let (words, tone) = if wallet.wears(&goods.id) {
            ("지금 쓰는 중".to_string(), hex(GOOD, 1.0))
        } else if wallet.owns(&goods.id) {
            ("가지고 있음".to_string(), white)
        } else {
            (format!("{} 크레딧", grouped(goods.price)), if wallet.credits < goods.price { hex(BAD, 1.0) } else { white })
        };
        canvas.text(&words, grid.at(MARGIN, y + 58.0), Face::Title, 32.0 * u, 0.0, tone);
        if !wallet.owns(&goods.id) {
            let left = wallet.credits as i64 - goods.price as i64;
            let words = if left < 0 { format!("{} 크레딧이 모자랍니다", grouped(-left as u32)) } else { format!("사고 나면 {} 크레딧이 남습니다", grouped(left as u32)) };
            canvas.text(&words, grid.at(MARGIN, y + 104.0), Face::Text, 24.0 * u, 0.0, soft);
        }
    }

    fn credits(&self, canvas: &mut Canvas, menu: &Menu, grid: Grid) {
        let u = grid.unit;
        self.purse(canvas, grid);
        let pack = menu.pack();
        let (white, soft) = (hex(WHITE, 1.0), hex(SOFT, 1.0));
        canvas.text(&grouped(pack.credits), grid.at(MARGIN, 640.0), Face::Number, 100.0 * u, 0.0, white);
        let wide = canvas.width(&grouped(pack.credits), Face::Number, 100.0 * u) / u;
        canvas.text("크레딧", grid.at(MARGIN + wide + 16.0, 636.0), Face::Text, 28.0 * u, 0.0, soft);
        canvas.text(&format!("{}원", grouped(pack.won)), grid.at(MARGIN, 700.0), Face::Title, 38.0 * u, 0.0, white);
        canvas.text("시험용 상점입니다. 카드나 계좌와 연결되어 있지 않습니다.", grid.at(MARGIN, 756.0), Face::Text, 24.0 * u, 0.0, soft);
    }

    fn prepare(&self, canvas: &mut Canvas, menu: &Menu, grid: Grid, tint: Colour) {
        let u = grid.unit;
        self.picks(canvas, menu, grid, tint);
        let (w, h, top) = (924.0, 168.0, 422.0);
        let x = grid.from_right(MARGIN + w);
        self.card(canvas, grid.area(x, top, w, h));
        let circuit = menu.circuit();
        let (white, soft) = (hex(WHITE, 1.0), hex(SOFT, 1.0));
        self.outline(canvas, circuit, grid.area(x + 24.0, top + 20.0, 150.0, h - 40.0), u, tint);
        let inset = x + 200.0;
        let size = canvas.fit(&circuit.name, Face::Title, 32.0 * u, 340.0 * u);
        canvas.text(&circuit.name, grid.at(inset, top + 78.0), Face::Title, size, 0.0, white);
        canvas.text(&format!("{} · {:.2}km", circuit.place, circuit.length / 1000.0), grid.at(inset, top + 118.0), Face::Text, 23.0 * u, 0.0, soft);
        let left = menu.left().unwrap_or(0.0).max(0.0).ceil();
        let clock = x + 650.0;
        canvas.text("남은 시간", grid.at(clock, top + 48.0), Face::Text, 23.0 * u, 0.5, soft);
        canvas.text(&format!("{left:.0}"), grid.at(clock, top + 134.0), Face::Number, 92.0 * u, 0.5, if left <= 10.0 { hex(BAD, 1.0) } else { white });
        let edge = x + w - 28.0;
        canvas.text("상대", grid.at(edge, top + 48.0), Face::Text, 23.0 * u, 1.0, soft);
        canvas.text(&format!("{:.0}", artificial(self.profile.level())), grid.at(edge, top + 100.0), Face::Number, 48.0 * u, 1.0, white);
        canvas.text(&format!("내 점수 {:.0}", self.profile.rating.value), grid.at(edge, top + 138.0), Face::Text, 23.0 * u, 1.0, soft);
    }

    fn garage(&self, canvas: &mut Canvas, menu: &Menu, grid: Grid, tint: Colour) {
        let u = grid.unit;
        let (white, soft) = (hex(WHITE, 1.0), hex(SOFT, 1.0));
        let (whole, told, top, h) = (924.0, 368.0, 56.0, 236.0);
        let x = grid.from_right(MARGIN + whole) + told + 12.0;
        let w = whole - told - 12.0;
        self.card(canvas, grid.area(x, top, w, h));
        let sheet = menu.sheet();
        let columns = [sheet.own, sheet.best];
        let mut rows: Vec<Line> = ROWS
            .iter()
            .map(|(name, value, show)| {
                let texts = columns.map(|told| told.map(|told| show(value(&told))));
                let better = sheet.own.zip(sheet.best).filter(|_| texts[0] != texts[1]).map(|(own, best)| (value(&own) < value(&best)) != (*name == "최고 속도"));
                (name.to_string(), texts, better)
            })
            .collect();
        rows.push(("타이어 온도".into(), columns.map(|told| told.map(|told| format!("{:.0}°C", told.heat))), sheet.own.map(|own| comfort(own.heat) == Ordering::Equal)));
        if sheet.odds >= 0.05 && (sheet.odds < 1.0 || menu.may_turn()) {
            let better = sheet.wet[0].zip(sheet.wet[1]).filter(|(own, best)| (own - best).abs() > 0.005).map(|(own, best)| own < best);
            rows.push((format!("비 {:.0}%", sheet.odds * 100.0), sheet.wet.map(|told| told.map(|lap| clock(lap)[..7].to_string())), better));
        }
        for (k, (name, [own, best], better)) in rows.into_iter().enumerate() {
            let (y, end) = (top + 32.0 + (k / 5) as f32 * 82.0, x + w - 20.0 - (4 - k % 5) as f32 * 96.0);
            if k % 5 == 0 {
                canvas.text("지금", grid.at(x + 20.0, y + 27.0), Face::Text, 18.0 * u, 0.0, soft);
                canvas.text("최고", grid.at(x + 20.0, y + 51.0), Face::Text, 18.0 * u, 0.0, soft);
            }
            let size = canvas.fit(&name, Face::Text, 18.0 * u, 88.0 * u);
            canvas.text(&name, grid.at(end, y), Face::Text, size, 1.0, soft);
            let colour = match better {
                Some(true) => hex(GOOD, 1.0),
                Some(false) => hex(BAD, 1.0),
                None => white,
            };
            canvas.text(own.as_deref().unwrap_or("?"), grid.at(end, y + 28.0), Face::Number, 26.0 * u, 1.0, if own.is_some() { colour } else { soft });
            canvas.text(best.as_deref().unwrap_or("?"), grid.at(end, y + 52.0), Face::Number, 21.0 * u, 1.0, soft);
        }
        for k in 0..FEELS.len() {
            self.feel(canvas, menu, grid, tint, k, [x + 20.0 + k as f32 * 262.0, 242.0, top + h - 22.0, 20.0]);
        }
        let x = grid.from_right(MARGIN + whole);
        let (w, inset) = (told, x + 24.0);
        self.card(canvas, grid.area(x, top, w, h));
        let (title, lines) = counsel(menu);
        let size = canvas.fit(&title, Face::Title, 27.0 * u, (w - 48.0) * u);
        canvas.text(&title, grid.at(inset, top + 40.0), Face::Title, size, 0.0, white);
        let road = match Tarmac::of(&menu.circuit().id).rough {
            rough if rough > 0.65 => "거친 노면",
            rough if rough > 0.35 => "보통 노면",
            _ => "매끈한 노면",
        };
        let place = match menu.advice().map(|advice| advice.straights) {
            Some(0) => format!("{}, {road}, 긴 직선 없음", menu.circuit().place),
            Some(count) => format!("{}, {road}, 긴 직선 {count}개", menu.circuit().place),
            None => format!("{}, {road}", menu.circuit().place),
        };
        canvas.text(&place, grid.at(MARGIN, 178.0), Face::Text, 24.0 * u, 0.0, soft);
        let mut y = top + 74.0;
        for words in lines {
            for line in folded(canvas, &words, 21.0 * u, (w - 48.0) * u) {
                canvas.text(&line, grid.at(inset, y), Face::Text, 21.0 * u, 0.0, white);
                y += 26.0;
            }
            y += 4.0;
        }
        let mut at = inset;
        let line = top + h - 18.0;
        if menu.may_turn() {
            if let Some(told) = menu.shelter() {
                for (k, words) in sheltered(&told).iter().enumerate() {
                    let size = canvas.fit(words, Face::Text, 20.0 * u, (w - 48.0) * u);
                    canvas.text(words, grid.at(at, line - 26.0 * (1 - k) as f32), Face::Text, size, 0.0, if k == 0 { white } else { soft });
                }
            }
            return;
        }
        let Some(stops) = menu.stops() else { return };
        let rainy = sheet.odds >= 0.05;
        let name = if rainy { "맑으면" } else if stops.len() > 1 { "피트 계획" } else { "교체 없이" };
        canvas.text(name, grid.at(at, line), Face::Text, 20.0 * u, 0.0, soft);
        at += if rainy { 66.0 } else { 92.0 };
        if rainy {
            if let Some(told) = menu.shelter().filter(|_| y <= line - 26.0) {
                canvas.text(&sheltered(&told)[1], grid.at(inset, line - 28.0), Face::Text, 20.0 * u, 0.0, white);
            }
            let ring = |canvas: &mut Canvas, at: f32, tyre: Compound| canvas.disc(grid.at(at, line - 7.0), 10.0 * u, 6.0 * u, hex(TYRES[tyre.index()].1, 1.0));
            for (tyre, laps) in stops {
                ring(canvas, at + 11.0, tyre);
                at += 27.0 + canvas.text(&laps.to_string(), grid.at(at + 27.0, line), Face::Number, 22.0 * u, 0.0, white) / u + 12.0;
            }
            let at = inset + w - 48.0;
            ring(canvas, at - 11.0, Compound::Intermediate);
            ring(canvas, at - 38.0, Compound::Wet);
            canvas.text("비 오면", grid.at(at - 56.0, line), Face::Text, 20.0 * u, 1.0, soft);
            return;
        }
        for (tyre, laps) in stops {
            canvas.disc(grid.at(at + 11.0, line - 7.0), 10.0 * u, 6.0 * u, hex(TYRES[tyre.index()].1, 1.0));
            let words = format!("{laps}바퀴");
            canvas.text(&words, grid.at(at + 27.0, line), Face::Text, 20.0 * u, 0.0, white);
            at += 27.0 + canvas.width(&words, Face::Text, 20.0 * u) / u + 14.0;
        }
    }

    fn feel(&self, canvas: &mut Canvas, menu: &Menu, grid: Grid, tint: Colour, k: usize, [x, w, y, size]: [f32; 4]) {
        let u = grid.unit;
        let (name, stat, item) = FEELS[k];
        let label = size * 6.0;
        canvas.text(name, grid.at(x, y), Face::Text, size * u, 0.0, hex(SOFT, 1.0));
        let bar = grid.area(x + label, y - size * 0.68, w - label, size * 0.58);
        canvas.fill(bar, hex(WHITE, 0.16));
        let value = self.flow.glide(item, menu.settings.setup().stats()[stat].clamp(0.02, 1.0));
        canvas.fill(Area { w: bar.w * value, ..bar }, tint);
        canvas.fill(Area::new(bar.middle().x - 1.0, bar.y - 5.0 * u, 2.0, bar.h + 10.0 * u), hex(WHITE, 1.0));
    }

    fn picks(&self, canvas: &mut Canvas, menu: &Menu, grid: Grid, tint: Colour) {
        let u = grid.unit;
        let (white, soft) = (hex(WHITE, 1.0), hex(SOFT, 1.0));
        let (w, h) = (452.0, 330.0);
        let x = grid.from_right(MARGIN + w * 2.0 + 20.0);
        let inset = x + 28.0;
        self.card(canvas, grid.area(x, 72.0, w, h));
        let outlook = menu.outlook();
        if let Some((own, right)) = outlook {
            let other = menu.advice().filter(|advice| advice.setup != *menu.settings.setup()).map(|advice| format!("{}번", advice.pick + 1));
            let theirs = x + w - 28.0;
            let mine = if other.is_some() { x + w - 156.0 } else { theirs };
            canvas.text("지금", grid.at(mine, 112.0), Face::Text, 22.0 * u, 1.0, soft);
            if let Some(other) = &other {
                canvas.text(other, grid.at(theirs, 112.0), Face::Text, 22.0 * u, 1.0, soft);
            }
            for (k, (name, [own, right], better)) in compared(&own, &right).into_iter().enumerate() {
                let y = 150.0 + k as f32 * 36.0;
                canvas.text(name, grid.at(inset, y - 1.0), Face::Text, 24.0 * u, 0.0, soft);
                let colour = match better {
                    Some(true) => hex(GOOD, 1.0),
                    Some(false) => hex(BAD, 1.0),
                    None => white,
                };
                canvas.text(&own, grid.at(mine, y), Face::Number, 30.0 * u, 1.0, colour);
                if other.is_some() {
                    canvas.text(&right, grid.at(theirs, y), Face::Number, 30.0 * u, 1.0, soft);
                }
            }
        }
        for k in 0..FEELS.len() {
            self.feel(canvas, menu, grid, tint, k, [inset, w - 56.0, 334.0 + k as f32 * 42.0, 24.0]);
        }
        let x = x + w + 20.0;
        let inset = x + 28.0;
        self.card(canvas, grid.area(x, 72.0, w, h));
        let Some(advice) = menu.advice() else {
            canvas.text("엔지니어: 서킷을 살펴보는 중", grid.at(inset, 132.0), Face::Title, 32.0 * u, 0.0, white);
            return;
        };
        let gain = outlook.map_or(0.0, |(own, right)| own.race() - right.race());
        let elsewhere = advice.setup != *menu.settings.setup();
        let testing = menu.progress().filter(|_| !elsewhere);
        let title = match advice.step.filter(|_| !elsewhere) {
            _ if elsewhere => format!("엔지니어: {}번 세팅을 추천합니다", advice.pick + 1),
            _ if testing.is_some() => testing.map(|(done, all)| format!("엔지니어: 시험 주행 중 {done}/{all}")).unwrap_or_default(),
            Some(step) => format!("엔지니어: {}", hint(&step, menu.settings.setup())[0]),
            None => "엔지니어: 이 서킷에 잘 맞습니다".to_string(),
        };
        let size = canvas.fit(&title, Face::Title, 32.0 * u, (w - 56.0) * u);
        canvas.text(&title, grid.at(inset, 132.0), Face::Title, size, 0.0, white);
        let straights = if advice.straights == 0 { "긴 직선 없음".to_string() } else { format!("긴 직선 {}개", advice.straights) };
        let reason = match advice.step {
            _ if elsewhere && gain > 0.005 => format!("그 세팅으로 바꾸면 한 바퀴에 {} 빨라질 듯합니다.", about(gain)),
            _ if elsewhere => "그 세팅이 이 서킷에 더 맞습니다.".to_string(),
            _ if testing.is_some() => "부품을 하나씩 바꿔 빈 트랙을 달려 봅니다.".to_string(),
            Some(step) => remedy(&step, menu.settings.setup()),
            None => "한 가지만 바꿔서는 더 빨라지지 않습니다.".to_string(),
        };
        let sky = match menu.odds() {
            odds if odds < 0.05 => "비는 오지 않을 듯합니다.".to_string(),
            odds => format!("비 올 확률 {:.0}%. 젖은 노면에서는 낮은 차가 불리합니다.{}", odds * 100.0, menu.shelter().map_or(String::new(), |told| format!(" {}.", sheltered(&told)[1]))),
        };
        let place = format!("{}, {straights}", menu.circuit().place);
        let size = canvas.fit(&place, Face::Text, 24.0 * u, (w - 56.0) * u);
        canvas.text(&place, grid.at(inset, 184.0), Face::Text, size, 0.0, soft);
        let mut y = 232.0;
        for (words, size, step) in [(reason, 26.0, 36.0), (sky, 22.0, 30.0)] {
            for line in folded(canvas, &words, size * u, (w - 56.0) * u) {
                canvas.text(&line, grid.at(inset, y), Face::Text, size * u, 0.0, white);
                y += step;
            }
            y += 10.0;
        }
    }

    pub fn ruler(&self, canvas: &mut Canvas, menu: &Menu, game: &Game, seconds: f32, look: Look) {
        if menu.page() != Some(Page::Garage) || menu.item() != Some(Item::Height) {
            return;
        }
        let (camera, cars) = scene(game, menu, self.size, seconds, 0, look);
        let ([floor, ground], gap) = hall::gap(&camera, &cars[0], self.size);
        let u = Grid::new(self.size).unit;
        let white = hex(WHITE, 1.0);
        for y in [floor.y, ground.y] {
            canvas.fill(Area::new(floor.x - 34.0 * u, y - 1.5 * u, 68.0 * u, 3.0 * u), white);
        }
        canvas.fill(Area::new(floor.x - 1.5 * u, floor.y, 3.0 * u, ground.y - floor.y), white);
        let text = format!("바닥 틈 {:.0} mm", gap * 1000.0);
        let wide = canvas.width(&text, Face::Title, 34.0 * u);
        self.card(canvas, Area::new(floor.x + 46.0 * u, (floor.y + ground.y) * 0.5 - 28.0 * u, wide + 36.0 * u, 56.0 * u));
        canvas.text(&text, Vec2::new(floor.x + 64.0 * u, (floor.y + ground.y) * 0.5 + 12.0 * u), Face::Title, 34.0 * u, 0.0, white);
    }

    fn shift(&self, canvas: &mut Canvas, menu: &Menu, grid: Grid, tint: Colour) {
        let Some((own, before, duel)) = menu.shift() else { return };
        let u = grid.unit;
        let (white, soft) = (hex(WHITE, 1.0), hex(SOFT, 1.0));
        let (w, h, top) = (924.0, 176.0, 304.0);
        let x = grid.from_right(MARGIN + w);
        let (inset, wide, count) = (x + 236.0, 386.0, duel.gaps.len() - 1);
        let (side, end) = (x + 652.0, x + w - 24.0);
        let gone = self.flow.fought();
        let place = gone * count as f32;
        let here = (place as usize).min(count - 1);
        let gap = duel.gaps[here] + (duel.gaps[here + 1] - duel.gaps[here]) * (place - here as f32);
        let tone = |gap: f32| hex(if gap < 0.0 { GOOD } else { BAD }, 1.0);
        self.card(canvas, grid.area(x, top, w, h));
        let words = swapped(before, own);
        let size = canvas.fit(&words, Face::Title, 23.0 * u, wide * u);
        canvas.text(&words, grid.at(inset, top + 38.0), Face::Title, size, 0.0, white);
        canvas.text("견준 결과", grid.at(side, top + 40.0), Face::Text, 21.0 * u, 0.0, soft);
        canvas.text(&format!("{gap:+.2}"), grid.at(end, top + 46.0), Face::Number, 42.0 * u, 1.0, if gap.abs() < 0.005 { white } else { clear(tone(gap)) });
        let map = Fitted::new(&menu.circuit().outline, grid.area(x + 28.0, top + 24.0, 176.0, h - 48.0));
        let near = |share: f32| {
            let k = (share * count as f32) as usize;
            let (from, to) = (k.saturating_sub(NEAR / 2), (k + NEAR / 2).min(count));
            ((duel.gaps[to] - duel.gaps[from]) / BARELY).clamp(-1.0, 1.0)
        };
        let whole: Vec<Vec2> = (0..=count).map(|k| map.along(k as f32 / count as f32)).collect();
        canvas.trail(&whole, 6.0 * u, &|share| {
            let won = near(share);
            if share > gone { hex(WHITE, 0.22) } else { mixed(hex(WHITE, 0.6), tone(won), won.abs()) }
        });
        if gone < 1.0 {
            canvas.disc(map.along(gone), 5.0 * u, 10.0 * u, tint);
        }
        let most = duel.gaps.iter().fold(0.05_f32, |most, gap| most.max(gap.abs()));
        let (middle, half) = (top + 138.0, 24.0);
        let key = duel.key().filter(|_| gone >= 1.0);
        let (first, last, room) = key.map_or((0, here + 1, wide / count as f32), |(_, share, _)| {
            let first = ((share - CLOSE_UP) * count as f32).max(0.0) as usize;
            let last = (first + (CLOSE_UP * 2.0 * count as f32) as usize).min(count);
            (first, last, (wide - 74.0) / (last - first) as f32)
        });
        let (slowest, fastest) = duel.speeds[first..=last].iter().flatten().fold((f32::MAX, 0.0_f32), |(low, high), speed| (low.min(*speed), high.max(*speed)));
        for (which, colour) in [(1, hex(WHITE, 0.42)), (0, if key.is_some() { clear(tint) } else { white })] {
            let line: Vec<Vec2> = (first..=last).map(|k| grid.at(inset + room * (k - first) as f32, top + 106.0 - 52.0 * (duel.speeds[k][which] - slowest) / (fastest - slowest).max(1.0))).collect();
            canvas.trail(&line, 2.5 * u, &|_| colour);
        }
        if let Some((number, ..)) = key {
            canvas.text(&format!("{number}번 코너"), grid.at(inset + wide, top + 72.0), Face::Text, 17.0 * u, 1.0, white);
            canvas.text("속도", grid.at(inset + wide, top + 94.0), Face::Text, 17.0 * u, 1.0, soft);
        }
        let line: Vec<Vec2> = (0..=here + 1).map(|k| grid.at(inset + wide * k as f32 / count as f32, middle + duel.gaps[k] / most * half)).collect();
        canvas.under(&line, grid.at(0.0, middle).y, &|k| hex(if duel.gaps[k] + duel.gaps[k + 1] < 0.0 { GOOD } else { BAD }, 0.42));
        canvas.fill(grid.area(inset, middle, wide, 1.5), hex(WHITE, 0.4));
        canvas.trail(&line, 2.5 * u, &|_| white);
        for (k, (name, won)) in [("번 곳", true), ("잃은 곳", false)].into_iter().enumerate() {
            let y = top + 98.0 + k as f32 * 42.0;
            canvas.text(name, grid.at(side, y), Face::Text, 21.0 * u, 0.0, soft);
            let Some((number, share, gap)) = duel.most(won).filter(|_| gone >= 1.0) else {
                canvas.text(if gone < 1.0 { "?" } else { "없음" }, grid.at(end, y), Face::Text, 22.0 * u, 1.0, soft);
                continue;
            };
            let left = end - canvas.text(&format!("{gap:+.2}"), grid.at(end, y + 1.0), Face::Number, 25.0 * u, 1.0, clear(tone(gap))) / u;
            canvas.text(&format!("{number}번 코너"), grid.at(left - 10.0, y), Face::Text, 21.0 * u, 1.0, white);
            canvas.disc(map.along(share), 5.0 * u, 10.0 * u, tone(gap));
        }
    }

    fn notebook(&self, canvas: &mut Canvas, menu: &Menu, grid: Grid, tint: Colour) {
        let Some([x, top, w, tall]) = leaves(menu, grid) else { return };
        let (races, high) = (menu.races(), LEAF);
        let u = grid.unit;
        let (white, soft) = (hex(WHITE, 1.0), hex(SOFT, 1.0));
        self.card(canvas, grid.area(x, top, w, tall));
        let ends = [x + 590.0, x + 660.0, x + 784.0, x + w - 24.0];
        canvas.text("지금 세팅에서 바뀌는 것", grid.at(x + 220.0, top + 34.0), Face::Text, 21.0 * u, 0.0, soft);
        for (name, end) in ["바퀴", "순위", "레이스에서", "빈 트랙에서"].into_iter().zip(ends) {
            canvas.text(name, grid.at(end, top + 34.0), Face::Text, 21.0 * u, 1.0, soft);
        }
        for (k, past) in races.iter().enumerate() {
            let y = top + 78.0 + k as f32 * high;
            let shade = if k == menu.leaf() { white } else { soft };
            if k == menu.leaf() {
                canvas.fill(grid.area(x, y - 32.0, w, high), hex(WHITE, 0.10));
                canvas.fill(grid.area(x, y - 32.0, 8.0, high), tint);
            }
            let when = [Some(ago(k)), (past.water > 0.0).then(|| "비".into()), past.carried.then(|| "자동".into()), past.strayed.then(|| "이탈".into())].into_iter().flatten().collect::<Vec<String>>().join(", ");
            let size = canvas.fit(&when, Face::Text, 24.0 * u, 184.0 * u);
            canvas.text(&when, grid.at(x + 24.0, y), Face::Text, size, 0.0, shade);
            let words = briefly(menu.settings.setup(), &past.setup);
            let size = canvas.fit(&words, Face::Text, 22.0 * u, 304.0 * u);
            canvas.text(&words, grid.at(x + 220.0, y), Face::Text, size, 0.0, shade);
            let place = if past.place > 0 { format!("{}/{}", past.place, past.cars) } else { "-".into() };
            for (text, end) in [past.laps.to_string(), place, clock(past.lap)].iter().zip(ends) {
                canvas.text(text, grid.at(end, y + 1.0), Face::Number, 28.0 * u, 1.0, shade);
            }
            match menu.proved(&past.setup) {
                Some(told) => canvas.text(&clock(told.lap), grid.at(ends[3], y + 1.0), Face::Number, 28.0 * u, 1.0, shade),
                None => canvas.text("시험 중", grid.at(ends[3], y), Face::Text, 22.0 * u, 1.0, soft),
            };
        }
    }

    fn options(&self, canvas: &mut Canvas, menu: &Menu, grid: Grid, tint: Colour) {
        let Some((own, choices)) = menu.options() else { return };
        let u = grid.unit;
        let (white, soft) = (hex(WHITE, 1.0), hex(SOFT, 1.0));
        let (w, high) = (924.0, 46.0);
        let (x, top) = (grid.from_right(MARGIN + w), 1080.0 - MARGIN - 196.0);
        self.card(canvas, grid.area(x, top, w, 196.0));
        let names = match menu.item() {
            Some(Item::Aero) => PARTS[0],
            Some(Item::Gearbox) => PARTS[1],
            Some(Item::Suspension) => PARTS[2],
            Some(Item::Energy) => PARTS[3],
            Some(Item::Wing) => NUDGES[0],
            Some(Item::Ratio) => NUDGES[1],
            Some(Item::Height) => NUDGES[3],
            Some(Item::Pressure) => NUDGES[4],
            _ => NUDGES[2],
        };
        let ends = [x + 396.0, x + 520.0, x + 636.0, x + w - 28.0];
        for (name, end) in ["한 바퀴", "최고 속도", "마모", "레이스 한 바퀴 차이"].into_iter().zip(ends) {
            canvas.text(name, grid.at(end, top + 34.0), Face::Text, 21.0 * u, 1.0, soft);
        }
        for (choice, name) in names.into_iter().enumerate() {
            let y = top + 78.0 + choice as f32 * high;
            if choice == own {
                canvas.fill(grid.area(x, y - 32.0, w, high), hex(WHITE, 0.10));
                canvas.fill(grid.area(x, y - 32.0, 8.0, high), tint);
            }
            canvas.text(name, grid.at(x + 28.0, y), Face::Text, 26.0 * u, 0.0, if choice == own { white } else { soft });
            let Some(option) = choices[choice] else {
                canvas.text("더 바꿀 수 없음", grid.at(ends[3], y), Face::Text, 22.0 * u, 1.0, soft);
                continue;
            };
            let Some(guess) = option.guess else {
                canvas.text("계산하는 중", grid.at(ends[3], y), Face::Text, 22.0 * u, 1.0, soft);
                continue;
            };
            let told = guess.told;
            let texts = if guess.driven { [clock(told.lap)[..7].to_string(), format!("{:.0}", told.top * 3.6), format!("{:+.0}%", (told.used - 1.0) * 100.0 + 0.0)] } else { ["?", "?", "?"].map(String::from) };
            for (text, end) in texts.iter().zip(ends) {
                canvas.text(text, grid.at(end, y + 1.0), Face::Number, 30.0 * u, 1.0, if guess.driven { white } else { soft });
            }
            if choice == own {
                canvas.text(if guess.driven { "기준" } else { "기준 (안 달려 봄)" }, grid.at(ends[3], y), Face::Text, 22.0 * u, 1.0, soft);
                continue;
            }
            let shade = match guess.apart {
                (_, high) if high < -0.004 => hex(GOOD, 1.0),
                (low, _) if low > 0.004 => hex(BAD, 1.0),
                _ => white,
            };
            canvas.text(&outcome(&guess), grid.at(ends[3], y + 1.0), Face::Number, 30.0 * u, 1.0, shade);
        }
    }

    fn develop(&self, canvas: &mut Canvas, season: &Championship, menu: &Menu, grid: Grid, tint: Colour) {
        let u = grid.unit;
        let (white, soft, good) = (hex(WHITE, 1.0), hex(SOFT, 1.0), hex(GOOD, 1.0));
        let (w, tall) = (900.0, 150.0);
        let x = grid.from_right(MARGIN + w);
        let end = x + w - 36.0;
        let next = season.next().map(crate::menu::circuit);
        let growth = &season.growth;
        self.card(canvas, grid.area(x, 72.0, w, tall));
        canvas.text("개발 점수", grid.at(x + 36.0, 120.0), Face::Text, 24.0 * u, 0.0, soft);
        canvas.text(&growth.points.to_string(), grid.at(x + 36.0, 194.0), Face::Number, 84.0 * u, 0.0, if growth.is_ready() { good } else { white });
        if let Some(next) = next {
            canvas.text(next.place, grid.at(end, 120.0), Face::Text, 24.0 * u, 1.0, soft);
            let field = season.rivals();
            let ahead = season.teams().into_iter().map(|(team, _)| team).find(|team| *team != season.team);
            let rival = ahead.map(|team| (self.season.teams[team].short.as_str(), field.styled(self.season.teams[team].style).gain(&next.id)));
            for (k, (name, gain)) in [("내 차", growth.gain(&next.id))].into_iter().chain(rival).enumerate() {
                let y = 158.0 + k as f32 * 38.0;
                canvas.text(name, grid.at(end - 260.0, y - 2.0), Face::Text, 24.0 * u, 1.0, soft);
                canvas.text(&format!("한 바퀴 {gain:.2}초 단축"), grid.at(end, y - 2.0), Face::Text, 24.0 * u, 1.0, white);
            }
        }
        for (area, (name, versions)) in AREAS.into_iter().enumerate() {
            let kind = menu.version(area);
            let told = versions[kind].1;
            let top = 72.0 + (area + 1) as f32 * (tall + 14.0);
            let on = menu.item() == Some(Item::Area(area));
            self.arrive(canvas, 3 + area);
            self.card(canvas, grid.area(x, top, w, tall));
            if on {
                canvas.fill(grid.area(x, top, w, tall - 22.0), hex(WHITE, 0.08));
                canvas.fill(grid.area(x, top, 8.0, tall), tint);
            }
            let heading = format!("{name}, {}", versions[kind].0);
            canvas.text(&heading, grid.at(x + 36.0, top + 52.0), Face::Title, 36.0 * u, 0.0, if on { white } else { soft });
            let size = canvas.fit(told, Face::Text, 24.0 * u, 480.0 * u);
            canvas.text(told, grid.at(x + 36.0, top + 86.0), Face::Text, size, 0.0, soft);
            let second = growth.powers()[area * crate::growth::KINDS + 1] as f32 / growth.total(area).max(1) as f32;
            let firsts = growth.levels[area] - (growth.levels[area] as f32 * second).round() as usize;
            for step in 0..PRICES.len() {
                let bar = grid.area(x + 36.0 + step as f32 * 82.0, top + 106.0, 74.0, 16.0);
                let colour = if step < firsts { clear(tint) } else if step < growth.levels[area] { white } else { hex(WHITE, 0.14) };
                canvas.slant(bar, LEAN, [colour, colour]);
            }
            let Some(price) = growth.price(area) else {
                canvas.text("개발 끝", grid.at(end, top + 88.0), Face::Title, 34.0 * u, 1.0, good);
                continue;
            };
            if growth.fresh[area] > 0 && growth.coming[area].is_none() {
                let luck = growth.fresh[area];
                canvas.text(&format!("새 부품 도착, 기대의 {luck}%"), grid.at(x + 480.0, top + 120.0), Face::Text, 22.0 * u, 0.0, if luck >= 100 { good } else if luck >= 85 { soft } else { hex(BAD, 1.0) });
            }
            if let Some(project) = growth.coming[area] {
                canvas.text("만드는 중", grid.at(end, top + 52.0), Face::Text, 26.0 * u, 1.0, soft);
                canvas.text(&format!("{}경기 뒤 도착", project.left), grid.at(end, top + 104.0), Face::Title, 34.0 * u, 1.0, white);
                continue;
            }
            if let Some(next) = next {
                let at = area * crate::growth::KINDS;
                let gain = crate::growth::worth(&next.id)[at + kind].max(0.0);
                let ahead = season.ahead();
                let better = ahead.iter().filter(|id| crate::growth::worth(id)[at + kind] > crate::growth::worth(id)[at + 1 - kind]).count();
                canvas.text(&format!("남은 {}곳 중 {better}곳에서 {}보다 빠름", ahead.len(), versions[1 - kind].0), grid.at(end, top + 76.0), Face::Text, 22.0 * u, 1.0, soft);
                let (low, high) = Project::range(menu.is_bold());
                let [least, most] = [low, high].map(|share| format!("{:.2}", gain * share as f32 * 0.01));
                let range = if least == most { least } else { format!("{least}~{most}") };
                let words = if gain < 0.005 { "여기서는 빨라지지 않음".to_string() } else { format!("한 바퀴 {range}초 단축") };
                canvas.text(&words, grid.at(end, top + 44.0), Face::Text, 26.0 * u, 1.0, white);
            }
            canvas.text(&format!("{price}점"), grid.at(end, top + 116.0), Face::Title, 34.0 * u, 1.0, if growth.can(area) { good } else { soft });
        }
        canvas.rest();
    }

    fn championship(&self, canvas: &mut Canvas, season: &Championship, grid: Grid, tint: Colour) {
        let u = grid.unit;
        let (white, soft) = (hex(WHITE, 1.0), hex(SOFT, 1.0));
        let (w, high) = (440.0, 36.0);
        let left = grid.from_right(MARGIN + w * 2.0 + 20.0);
        let right = left + w + 20.0;
        let drivers = season.drivers();
        self.card(canvas, grid.area(left, 72.0, w, 40.0 + drivers.len() as f32 * high));
        for (k, (seat, points)) in drivers.into_iter().enumerate() {
            let y = 117.0 + k as f32 * high;
            self.arrive(canvas, 2 + k / 2);
            let driver = &self.season.teams[seat / 2].drivers[seat % 2];
            if seat == season.own() {
                canvas.fill(grid.area(left, y - 27.0, w, high), hex(WHITE, 0.12));
            }
            canvas.text(&(k + 1).to_string(), grid.at(left + 58.0, y), Face::Number, 27.0 * u, 1.0, if k == 0 { clear(tint) } else { white });
            canvas.picture(grid.area(left + 72.0, y - 20.0, 44.0, 22.0), logos::dark(seat / 2), 1.0);
            let size = canvas.fit(&driver.name, Face::Text, 22.0 * u, 220.0 * u);
            canvas.text(&driver.name, grid.at(left + 130.0, y - 1.0), Face::Text, size, 0.0, white);
            canvas.text(&points.to_string(), grid.at(left + w - 28.0, y), Face::Number, 27.0 * u, 1.0, white);
        }
        let teams = season.teams();
        let tall = 40.0 + teams.len() as f32 * high;
        self.arrive(canvas, 3);
        self.card(canvas, grid.area(right, 72.0, w, tall));
        for (k, (team, points)) in teams.into_iter().enumerate() {
            let y = 117.0 + k as f32 * high;
            canvas.text(&(k + 1).to_string(), grid.at(right + 58.0, y), Face::Number, 27.0 * u, 1.0, white);
            canvas.picture(grid.area(right + 72.0, y - 20.0, 44.0, 22.0), logos::dark(team), 1.0);
            canvas.text(&self.season.teams[team].short, grid.at(right + 130.0, y - 1.0), Face::Text, 22.0 * u, 0.0, white);
            canvas.text(&points.to_string(), grid.at(right + w - 28.0, y), Face::Number, 27.0 * u, 1.0, white);
        }
        self.arrive(canvas, 5);
        let mut top = 72.0 + tall + 20.0;
        if let Some(seat) = season.champion() {
            let driver = &self.season.teams[seat / 2].drivers[seat % 2];
            canvas.slant(grid.area(right, top, w, 132.0), LEAN * 0.4, [tint, tint]);
            let on = ink(tint);
            canvas.text("챔피언", grid.at(right + 34.0, top + 38.0), Face::Text, 24.0 * u, 0.0, on);
            let size = canvas.fit(&driver.name, Face::Title, 42.0 * u, (w - 76.0) * u);
            canvas.text(&driver.name, grid.at(right + 34.0, top + 82.0), Face::Title, size, 0.0, on);
            let own = match season.prize() {
                0 => format!("내 순위 {}위", season.standing()),
                prize => format!("내 순위 {}위, 시즌 상금 {prize} 크레딧", season.standing()),
            };
            canvas.text(&own, grid.at(right + 34.0, top + 114.0), Face::Text, 24.0 * u, 0.0, on);
            top += 152.0;
        }
        let fits = (((ROOM - top - 40.0) / high) as usize).min(season.circuits.len());
        let first = (season.done() + 1).saturating_sub(fits / 2 + 1).min(season.circuits.len() - fits);
        self.card(canvas, grid.area(right, top, w, 40.0 + fits as f32 * high));
        for (row, k) in (first..first + fits).enumerate() {
            let y = top + 45.0 + row as f32 * high;
            let next = k == season.done();
            if next {
                canvas.fill(grid.area(right, y - 27.0, w, high), tint);
            }
            let colour = if next { ink(tint) } else if k < season.done() { white } else { soft };
            let place = circuits().iter().find(|circuit| circuit.id == season.circuits[k]).map_or("", |circuit| circuit.place);
            canvas.text(&(k + 1).to_string(), grid.at(right + 58.0, y), Face::Number, 27.0 * u, 1.0, colour);
            let size = canvas.fit(place, Face::Text, 22.0 * u, 250.0 * u);
            canvas.text(place, grid.at(right + 76.0, y - 1.0), Face::Text, size, 0.0, colour);
            let coming = k >= season.done();
            let words = if coming { format!("비 {:.0}%", chance(&season.circuits[k]) * 100.0) } else { season.place(k).map_or(String::new(), |place| format!("P{place}")) };
            let (face, tall) = if coming { (Face::Text, 22.0) } else { (Face::Number, 27.0) };
            canvas.text(&words, grid.at(right + w - 28.0, y), face, tall * u, 1.0, colour);
        }
        canvas.rest();
    }

    fn records(&self, canvas: &mut Canvas, grid: Grid, tint: Colour) {
        let u = grid.unit;
        let (white, soft) = (hex(WHITE, 1.0), hex(SOFT, 1.0));
        let rating = &self.profile.rating;
        let tier = rating.tier().map_or(format!("등급까지 {}번", PLACEMENTS.saturating_sub(rating.races)), |tier| RANKS[tier as usize].to_string());
        canvas.text("등급 점수", grid.at(MARGIN, 232.0), Face::Text, 25.0 * u, 0.0, soft);
        canvas.text(&format!("{:.0}", rating.value * self.flow.grow() as f32), grid.at(MARGIN, 356.0), Face::Number, 130.0 * u, 0.0, white);
        canvas.text(&tier, grid.at(MARGIN + ROW, 352.0), Face::Title, 44.0 * u, 1.0, clear(tint));
        let podiums = self.profile.podiums;
        for (k, (name, value)) in [("레이스", self.profile.races), ("우승", self.profile.wins), ("3위 안", podiums)].into_iter().enumerate() {
            let y = 456.0 + k as f32 * 74.0;
            canvas.text(name, grid.at(MARGIN, y), Face::Text, 27.0 * u, 0.0, soft);
            canvas.text(&value.to_string(), grid.at(MARGIN + ROW, y + 3.0), Face::Number, 48.0 * u, 1.0, white);
        }
        let w = 900.0;
        let x = grid.from_right(MARGIN + w);
        let high = 34.0;
        self.card(canvas, grid.area(x, 72.0, w, 84.0 + circuits().len() as f32 * high));
        for (name, at, align) in [("서킷", 28.0, 0.0), ("가장 빠른 바퀴", 690.0, 1.0), ("가장 높은 순위", w - 28.0, 1.0)] {
            canvas.text(name, grid.at(x + at, 112.0), Face::Text, 20.0 * u, align, soft);
        }
        for (k, circuit) in circuits().iter().enumerate() {
            let y = 150.0 + k as f32 * high;
            self.arrive(canvas, 2 + k / 2);
            let record = self.profile.circuits.get(&circuit.id).copied().unwrap_or_default();
            let colour = if record.lap.is_some() || record.place.is_some() { white } else { hex(SOFT, 0.55) };
            let size = canvas.fit(circuit.place, Face::Text, 21.0 * u, 470.0 * u);
            canvas.text(circuit.place, grid.at(x + 28.0, y), Face::Text, size, 0.0, colour);
            canvas.text(&record.lap.map_or("-:--.---".into(), clock), grid.at(x + 690.0, y), Face::Number, 27.0 * u, 1.0, colour);
            canvas.text(&record.place.map_or("-".into(), |place| format!("{place}위")), grid.at(x + w - 28.0, y), Face::Title, 21.0 * u, 1.0, colour);
        }
    }

    fn result(&self, canvas: &mut Canvas, summary: &Summary, shown: Table, grid: Grid, tint: Colour) {
        let u = grid.unit;
        let (white, soft) = (hex(WHITE, 1.0), hex(SOFT, 1.0));
        let report = &summary.report;
        let full = grid.from_right(0.0) > FULL_TABLE;
        let (w, table) = if full { (372.0, 560.0) } else { (500.0, 420.0) };
        let x = grid.from_right(MARGIN + table);
        let high = 38.0;
        if shown == Table::Laps {
            self.versus(canvas, summary, grid, [x, table], tint);
        } else if shown == Table::Tyres {
            self.wear(canvas, summary, grid, [x, table], tint);
        } else {
            self.card(canvas, grid.area(x, 72.0, table, 36.0 + summary.rows.len() as f32 * high));
        }
        for (k, row) in summary.rows.iter().enumerate().filter(|_| shown == Table::Order) {
            let y = 116.0 + k as f32 * high;
            self.arrive(canvas, 2 + k);
            if row.player {
                canvas.fill(grid.area(x, y - 28.0, table, high), hex(WHITE, 0.12));
            }
            canvas.text(&(k + 1).to_string(), grid.at(x + 60.0, y), Face::Number, 28.0 * u, 1.0, white);
            let [r, g, b] = row.colour;
            let code = if full {
                canvas.picture(grid.area(x + 70.0, y - 20.0, 44.0, 22.0), logos::dark(row.team), 1.0);
                122.0
            } else {
                canvas.fill(grid.area(x + 76.0, y - 21.0, 6.0, 23.0), [r, g, b, 1.0]);
                98.0
            };
            canvas.text(&row.code, grid.at(x + code, y), Face::Number, 28.0 * u, 0.0, white);
            let (face, size) = if row.time.is_ascii() { (Face::Number, 28.0) } else { (Face::Title, 22.0) };
            canvas.text(&row.time, grid.at(x + table - 24.0, y), face, size * u, 1.0, if row.player { white } else { soft });
            if !full {
                continue;
            }
            for (at, compound) in row.tyres.iter().rev().take(3).rev().enumerate() {
                canvas.disc(grid.at(x + 196.0 + at as f32 * 20.0, y - 9.5), 8.0 * u, 3.6 * u, rubber(*compound));
            }
            let best = row.best.map_or("-".into(), clock);
            let colour = if row.quickest { hex(FASTEST, 1.0) } else { soft };
            canvas.text(&best, grid.at(x + 346.0, y), Face::Number, 25.0 * u, 1.0, colour);
            if row.penalty > 0.0 {
                canvas.text(&format!("+{:.0}s", row.penalty), grid.at(x + 400.0, y), Face::Number, 24.0 * u, 1.0, hex(BAD, 1.0));
            }
        }
        self.arrive(canvas, 3);
        let x = x - 20.0 - w;
        let inset = x + 32.0;
        let room = (w - 64.0) * u;
        self.card(canvas, grid.area(x, 72.0, w, 236.0));
        let wide = canvas.text(&report.place.to_string(), grid.at(inset, 210.0), Face::Number, 150.0 * u, 0.0, tint) / u;
        canvas.text(&format!("위 / {}대", report.of), grid.at(inset + wide + 14.0, 206.0), Face::Title, 34.0 * u, 0.0, white);
        canvas.text("가장 빠른 바퀴", grid.at(inset, 274.0), Face::Text, 23.0 * u, 0.0, soft);
        let best = report.best.map_or("-:--.---".into(), clock);
        canvas.text(&best, grid.at(x + w - 32.0, 276.0), Face::Number, 38.0 * u, 1.0, if summary.record { hex(GOOD, 1.0) } else { white });
        let from = format!("출발 {}위", report.from);
        canvas.text(&from, grid.at(x + w - 32.0, 120.0), Face::Text, 23.0 * u, 1.0, soft);
        let (good, bad) = (hex(GOOD, 1.0), hex(BAD, 1.0));
        let aim = goal(&summary.circuit, report.from, report.of);
        let (aimed, colour) = if report.place <= aim { (format!("목표 {aim}위 달성"), good) } else { (format!("목표 {aim}위"), soft) };
        canvas.text(&aimed, grid.at(x + w - 32.0, 156.0), Face::Title, 25.0 * u, 1.0, colour);
        let mut told: Vec<(&str, String, Colour)> = Vec::new();
        if let Some([was, now]) = summary.moved {
            told.push(("다음 상대 실력", format!("{was:.0} → {now:.0}"), white));
        }
        if let Some(gained) = summary.gained {
            told.push(("등급 점수", format!("{:.0} ({gained:+.0})", self.profile.rating.value), if gained < 0.0 { bad } else { good }));
        }
        if let (Some(beaten), Some(rival)) = (summary.beaten, summary.rows.iter().find(|row| row.nemesis)) {
            let words = match summary.duel {
                Some(duel) if duel.is_decided() => format!("{} {}:{} {}", rival.code, duel.won, duel.lost, if beaten { "승리" } else { "패배" }),
                Some(duel) => format!("{}보다 {}, {}:{}", rival.code, if beaten { "앞" } else { "뒤" }, duel.won, duel.lost),
                None => format!("{}보다 {}", rival.code, if beaten { "앞" } else { "뒤" }),
            };
            told.push(("라이벌", words, if beaten { good } else { bad }));
        }
        if summary.grown > 0 {
            told.push(("받은 개발 점수", format!("+{}", summary.grown), good));
        }
        if summary.eased && told.len() < 4 {
            told.push(("추천", if summary.aided { "조향 보조 켜기" } else { "제동 보조 켜기" }.into(), white));
        }
        if let Some([was, now]) = summary.trusted.filter(|_| told.len() < 4) {
            told.push(("제동 보조", format!("{was} → {now}단계, {}", if now > was { "더 늦게" } else { "더 일찍" }), white));
        }
        if let Some(stopped) = summary.stopped.as_ref().filter(|_| told.len() < 4) {
            told.push(("피트 대결", format!("{}보다 {:.1}초 {}", stopped.code, stopped.apart, if stopped.ahead { "앞" } else { "뒤" }), if stopped.ahead { good } else { bad }));
        }
        told.push(("받은 크레딧", format!("+{}", grouped((summary.credits as f32 * self.flow.grow()).round() as u32)), white));
        let mut y = 322.0;
        let pitch = (148.0 / told.len() as f32).min(40.0);
        let tall = 26.0 + told.len() as f32 * pitch;
        self.card(canvas, grid.area(x, y, w, tall));
        for (k, (name, value, colour)) in told.into_iter().enumerate() {
            let line = y + 2.0 + (k + 1) as f32 * pitch;
            let named = canvas.text(name, grid.at(inset, line), Face::Text, (pitch * 0.7).min(23.0) * u, 0.0, soft);
            let end = grid.at(x + w - 32.0, line);
            let size = canvas.fit(&value, Face::Title, (pitch * 0.8).min(27.0) * u, end.x - grid.at(inset, line).x - named - 14.0 * u);
            canvas.text(&value, end, Face::Title, size, 1.0, colour);
        }
        y += tall + 14.0;
        if let Some(behind) = &report.behind {
            let rows = lost_to(summary, behind);
            self.card(canvas, grid.area(x, y, w, 226.0));
            canvas.text(&format!("{}보다 {:.1}초 뒤", summary.ahead.as_deref().unwrap_or("앞차"), behind.gap), grid.at(inset, y + 48.0), Face::Title, 29.0 * u, 0.0, white);
            let most = rows.iter().map(|(_, lost)| lost.abs()).fold(0.1, f32::max);
            let worst = rows.iter().map(|(_, lost)| *lost).fold(0.05, f32::max);
            for (k, (name, lost)) in rows.into_iter().enumerate() {
                let line = y + 90.0 + k as f32 * 37.0;
                let main = lost == worst;
                canvas.text(name, grid.at(inset, line), Face::Text, 23.0 * u, 0.0, if main { white } else { soft });
                canvas.fill(grid.area(inset + 138.0, line - 14.0, (w - 312.0) * (lost.abs() / most), 12.0), if lost < 0.0 { good } else if main { bad } else { hex(WHITE, 0.4) });
                let words = if lost.abs() < 0.05 { "0.0초".to_string() } else { format!("{:+.1}초", lost) };
                canvas.text(&words, grid.at(x + w - 32.0, line), Face::Title, 25.0 * u, 1.0, if lost < -0.05 { good } else if main { bad } else { white });
            }
            y += 240.0;
        }
        let floor = if effect(summary).is_some() { 930.0 } else { 1056.0 };
        let map = (floor - y - 200.0).min(136.0);
        self.card(canvas, grid.area(x, y, w, if report.worst.is_some() && map >= 70.0 { map + 210.0 } else { (floor - y).clamp(176.0, 196.0) }));
        let ahead = summary.ahead.as_deref().unwrap_or("-");
        let lines = match &report.worst {
            Some(loss) => {
                if map >= 70.0 {
                    self.lost(canvas, crate::menu::circuit(&summary.circuit), grid.area(inset, y + 180.0, w - 64.0, map), u, loss.place);
                }
                [format!("가장 손해 본 코너: {}번", loss.number), format!("{ahead}보다 바퀴마다 {:.2}초 손해", loss.seconds), lesson(summary).unwrap_or_default()]
            }
            None if report.best.is_none() => ["코너 비교".to_string(), "깨끗하게 달린 바퀴가 없어".to_string(), "비교할 기록이 없습니다.".to_string()],
            None => ["손해 본 코너가 없습니다".to_string(), format!("{ahead}보다 느린 곳이 없었습니다."), if summary.carried { "세팅이 잘 맞았습니다." } else { "이대로 달리세요." }.to_string()],
        };
        for (k, line) in lines.iter().enumerate() {
            let (face, size) = if k == 0 { (Face::Title, 29.0) } else { (Face::Text, 24.0) };
            let size = canvas.fit(line, face, size * u, room);
            canvas.text(line, grid.at(inset, y + 56.0 + k as f32 * 50.0), face, size, 0.0, white);
        }
        if let Some([title, said, race]) = effect(summary) {
            let wide = w + 20.0 + table;
            self.card(canvas, grid.area(x, 944.0, wide, 114.0));
            let won = hex(if race.ends_with("이득") { GOOD } else { BAD }, 1.0);
            let taken = canvas.text(&race, grid.at(x + wide - 32.0, 985.0), Face::Title, 29.0 * u, 1.0, won) / u;
            let size = canvas.fit(&title, Face::Title, 25.0 * u, (wide - 94.0 - taken) * u);
            canvas.text(&title, grid.at(inset, 983.0), Face::Title, size, 0.0, clear(tint));
            let mut size = 24.0;
            let mut lines = folded(canvas, &said, size * u, (wide - 64.0) * u);
            while lines.len() > 2 && size > 12.0 {
                size -= 1.0;
                lines = folded(canvas, &said, size * u, (wide - 64.0) * u);
            }
            let start = if lines.len() > 1 { 1015.0 } else { 1029.0 };
            for (k, line) in lines.iter().enumerate() {
                canvas.text(line, grid.at(inset, start + k as f32 * 30.0), Face::Text, size * u, 0.0, white);
            }
        }
    }

    fn versus(&self, canvas: &mut Canvas, summary: &Summary, grid: Grid, [x, w]: [f32; 2], tint: Colour) {
        let u = grid.unit;
        let (white, soft, rule) = (hex(WHITE, 1.0), hex(SOFT, 1.0), hex(WHITE, 0.13));
        self.arrive(canvas, 2);
        self.card(canvas, grid.area(x, 72.0, w, VERSUS));
        let inset = x + 32.0;
        canvas.text("가장 빠른 바퀴 비교", grid.at(inset, 118.0), Face::Title, 29.0 * u, 0.0, white);
        let (Some([own, other]), Some(ahead)) = (&summary.report.laps, &summary.ahead) else {
            let words = "두 차 모두 끝까지 달린 바퀴가 있어야 합니다.";
            let size = canvas.fit(words, Face::Text, 24.0 * u, (w - 64.0) * u);
            canvas.text(words, grid.at(inset, 166.0), Face::Text, size, 0.0, white);
            return;
        };
        let (mine, theirs) = (clear(tint), hex(SOFT, 0.95));
        let mut pen = inset;
        for (name, colour, lap) in [("내 차", mine, own), (ahead.as_str(), theirs, other)] {
            canvas.fill(grid.area(pen, 149.0, 26.0, 5.0), colour);
            pen += 36.0 + canvas.text(name, grid.at(pen + 36.0, 160.0), Face::Text, 22.0 * u, 0.0, white) / u;
            pen += 12.0 + canvas.text(&lap.last().map_or(String::new(), |end| clock(end[1])), grid.at(pen + 12.0, 161.0), Face::Number, 25.0 * u, 0.0, soft) / u + 30.0;
        }
        let (left, wide) = (inset + 52.0, w - 116.0);
        let count = own.len().min(other.len());
        let along = |k: usize| left + wide * k as f32 / (count - 1) as f32;
        let (top, tall) = (212.0, 220.0);
        let fastest = own.iter().chain(other).map(|point| point[0] * 3.6).fold(200.0, f32::max).max(300.0) * 1.03;
        canvas.text("속도 km/h", grid.at(inset, top - 12.0), Face::Text, 20.0 * u, 0.0, soft);
        let level = |kph: f32| top + tall * (1.0 - kph / fastest);
        for kph in [0.0, 100.0, 200.0, 300.0] {
            canvas.fill(grid.area(left, level(kph), wide, 1.5), rule);
            canvas.text(&format!("{kph:.0}"), grid.at(left - 10.0, level(kph) + 7.0), Face::Number, 20.0 * u, 1.0, soft);
        }
        let gone = self.flow.traced().clamp(0.0, 1.0);
        let shown = ((count as f32 * gone) as usize).clamp(2, count);
        for (line, colour, thick) in [(other, theirs, 2.5), (own, mine, 3.5)] {
            let points: Vec<Vec2> = (0..shown).map(|k| grid.at(along(k), level(line[k][0] * 3.6))).collect();
            canvas.trail(&points, thick * u, &|_| colour);
        }
        let gap: Vec<f32> = (0..count).map(|k| other[k][1] - own[k][1]).collect();
        let most = (gap.iter().fold(0.1_f32, |most, gap| most.max(gap.abs())) * 10.5).ceil() / 10.0;
        let (middle, half) = (552.0, 74.0);
        let end = gap[count - 1];
        canvas.text("벌어진 시간", grid.at(inset, middle - half - 12.0), Face::Text, 20.0 * u, 0.0, soft);
        let said = if end.abs() < 0.005 { format!("{ahead}와 같음") } else { format!("{ahead}보다 {:.2}초 {}", end.abs(), if end > 0.0 { "빠름" } else { "느림" }) };
        canvas.text(&said, grid.at(x + w - 32.0, middle - half - 12.0), Face::Title, 24.0 * u, 1.0, white);
        let at = |k: usize| grid.at(along(k), middle - gap[k] / most * half);
        let line: Vec<Vec2> = (0..shown).map(at).collect();
        canvas.under(&line, grid.at(0.0, middle).y, &|k| hex(if gap[k] + gap[k + 1] > 0.0 { GOOD } else { BAD }, 0.42));
        canvas.fill(grid.area(left, middle, wide, 1.5), hex(WHITE, 0.4));
        canvas.trail(&line, 2.5 * u, &|_| white);
        for (value, y, tone) in [(most, middle - half + 14.0, GOOD), (-most, middle + half, BAD)] {
            canvas.text(&format!("{value:+.1}"), grid.at(left - 10.0, y), Face::Number, 20.0 * u, 1.0, clear(hex(tone, 1.0)));
        }
        canvas.text("코너", grid.at(inset, middle + half + 26.0), Face::Text, 18.0 * u, 0.0, soft);
        let mut free = left;
        for (number, share) in &summary.report.bends {
            let (words, place) = (number.to_string(), left + wide * share);
            let size = canvas.width(&words, Face::Number, 18.0 * u) / u;
            if place - size * 0.5 >= free && place + size * 0.5 <= left + wide {
                canvas.fill(grid.area(place - 0.75, middle + half + 2.0, 1.5, 7.0), soft);
                canvas.text(&words, grid.at(place, middle + half + 27.0), Face::Number, 18.0 * u, 0.5, soft);
                free = place + size * 0.5 + 8.0;
            }
        }
        let circuit = crate::menu::circuit(&summary.circuit);
        let map = Fitted::new(&circuit.outline, grid.area(inset + 10.0, 676.0, w - 230.0, 170.0));
        let near = |share: f32| {
            let k = (share * count as f32) as usize;
            let (from, to) = (k.saturating_sub(NEAR), (k + NEAR).min(count - 1));
            ((gap[to] - gap[from]) / PLAIN).clamp(-1.0, 1.0)
        };
        canvas.trail(&(0..=count).map(|k| map.along(k as f32 / count as f32)).collect::<Vec<_>>(), 7.0 * u, &|share| {
            let won = near(share);
            mixed(hex(WHITE, 0.55), hex(if won > 0.0 { GOOD } else { BAD }, 1.0), won.abs())
        });
        let across = (map.points[1] - map.points[0]).normalize_or(Vec2::X).perp() * 11.0 * u;
        canvas.trail(&[map.points[0] - across, map.points[0] + across], 3.5 * u, &|_| white);
        for (k, (words, colour)) in [("번 곳", GOOD), ("잃은 곳", BAD)].into_iter().enumerate() {
            let y = 744.0 + k as f32 * 38.0;
            canvas.fill(grid.area(x + w - 158.0, y - 9.0, 26.0, 7.0), hex(colour, 1.0));
            canvas.text(words, grid.at(x + w - 122.0, y), Face::Text, 22.0 * u, 0.0, white);
        }
    }

    fn wear(&self, canvas: &mut Canvas, summary: &Summary, grid: Grid, [x, w]: [f32; 2], tint: Colour) {
        let u = grid.unit;
        let (white, soft, rule) = (hex(WHITE, 1.0), hex(SOFT, 1.0), hex(WHITE, 0.13));
        self.arrive(canvas, 2);
        self.card(canvas, grid.area(x, 72.0, w, VERSUS));
        let inset = x + 32.0;
        canvas.text("바퀴마다 타이어", grid.at(inset, 118.0), Face::Title, 29.0 * u, 0.0, white);
        let [own, other] = &summary.report.turns;
        if own.len() < 2 {
            let words = "두 바퀴 이상 달려야 보입니다.";
            canvas.text(words, grid.at(inset, 166.0), Face::Text, 24.0 * u, 0.0, white);
            return;
        }
        let (left, wide) = (inset + 62.0, w - 126.0);
        let count = own.len().max(other.len());
        let along = |k: usize| left + wide * (k as f32 + 0.5) / count as f32;
        let gone = self.flow.traced().clamp(0.0, 1.0);
        let shown = |turns: &[Turn]| ((turns.len() as f32 * gone).ceil() as usize).min(turns.len());
        let (mine, theirs) = (clear(tint), hex(SOFT, 0.95));
        let mut pen = inset;
        for (name, colour) in [("내 차", mine), (summary.ahead.as_deref().unwrap_or(""), theirs)].into_iter().take(if other.len() > 1 { 2 } else { 1 }) {
            canvas.fill(grid.area(pen, 149.0, 26.0, 5.0), colour);
            pen += 66.0 + canvas.text(name, grid.at(pen + 36.0, 160.0), Face::Text, 22.0 * u, 0.0, white) / u;
        }

        let fastest = own.iter().chain(other).map(|turn| turn.time).fold(f32::MAX, f32::min);
        let usual = |turn: &&Turn| turn.time < fastest * SLOW_LAP;
        let slowest = own.iter().chain(other).filter(usual).map(|turn| turn.time).fold(fastest, f32::max);
        let spread = (slowest - fastest).max(0.5) * 1.15;
        let (top, tall) = (214.0, 176.0);
        let height = |time: f32| top + tall * ((time - fastest) / spread).min(1.0);
        canvas.text("바퀴 기록, 가장 빠른 바퀴와의 차이", grid.at(inset, top - 14.0), Face::Text, 20.0 * u, 0.0, soft);
        for share in [0.0, 0.5, 1.0] {
            canvas.fill(grid.area(left, top + tall * share, wide, 1.5), rule);
            canvas.text(&if share == 0.0 { "0".into() } else { format!("+{:.1}", spread * share) }, grid.at(left - 10.0, top + tall * share + 7.0), Face::Number, 20.0 * u, 1.0, soft);
        }
        for (turns, colour, thick) in [(other, theirs, 2.5), (own, mine, 3.5)] {
            let seen = &turns[..shown(turns)];
            for run in seen.iter().enumerate().collect::<Vec<_>>().split(|(_, turn)| !usual(turn)) {
                let points: Vec<Vec2> = run.iter().map(|(k, turn)| grid.at(along(*k), height(turn.time))).collect();
                if points.len() > 1 {
                    canvas.trail(&points, thick * u, &|_| colour);
                }
                points.iter().for_each(|spot| canvas.disc(*spot, (thick * 0.6 + 0.6) * u, (thick * 1.2 + 1.2) * u, colour));
            }
        }

        let (top, tall) = (460.0, 150.0);
        canvas.text("내 타이어 남은 양 %", grid.at(inset, top - 14.0), Face::Text, 20.0 * u, 0.0, soft);
        for share in [0.0, 0.5, 1.0] {
            canvas.fill(grid.area(left, top + tall * share, wide, 1.5), rule);
            canvas.text(&format!("{:.0}", 100.0 * (1.0 - share)), grid.at(left - 10.0, top + tall * share + 7.0), Face::Number, 20.0 * u, 1.0, soft);
        }
        let seen = &own[..shown(own)];
        let slot = wide / count as f32;
        for (k, turn) in seen.iter().enumerate() {
            let part = tall * turn.life.clamp(0.0, 1.0);
            canvas.fill(grid.area(along(k) - (slot * 0.5 - 1.0).min(17.0), top + tall - part, (slot - 2.0).min(34.0), part), rubber(turn.compound));
        }
        for k in (1..seen.len()).filter(|k| seen[*k].stops > seen[*k - 1].stops) {
            let place = (along(k - 1) + along(k)) * 0.5;
            canvas.fill(grid.area(place - 1.0, top - 8.0, 2.0, tall + 8.0), hex(WHITE, 0.45));
            if place - left > 48.0 {
                canvas.text("피트", grid.at(place - 7.0, top + 20.0), Face::Text, 18.0 * u, 1.0, white);
            }
        }

        let (top, tall) = (674.0, 112.0);
        let ends = own.iter().map(|turn| turn.heat).chain(seen.iter().flat_map(|turn| turn.compound.comfort())).fold((60.0_f32, 120.0_f32), |(low, high), heat| (low.min(heat), high.max(heat)));
        let level = |heat: f32| top + tall * (1.0 - (heat - ends.0) / (ends.1 - ends.0));
        canvas.text("내 타이어 온도 °C", grid.at(inset, top - 14.0), Face::Text, 20.0 * u, 0.0, soft);
        let each = wide / count as f32;
        for (k, turn) in seen.iter().enumerate() {
            let [low, high] = turn.compound.comfort();
            canvas.fill(grid.area(left + k as f32 * each, level(high), each, level(low) - level(high)), hex(GOOD, 0.20));
        }
        for heat in own[0].compound.comfort() {
            canvas.text(&format!("{heat:.0}"), grid.at(left - 10.0, level(heat) + 7.0), Face::Number, 20.0 * u, 1.0, soft);
        }
        canvas.text("알맞은 온도", grid.at(left + wide - 10.0, level(own[own.len() - 1].compound.comfort()[1]) + 22.0), Face::Text, 18.0 * u, 1.0, soft);
        let points: Vec<Vec2> = seen.iter().enumerate().map(|(k, turn)| grid.at(along(k), level(turn.heat))).collect();
        canvas.trail(&points, 3.5 * u, &|_| white);
        let every = (count / 12).max(1);
        for k in (0..count).filter(|k| (k + 1) % every == 0 || count <= 12) {
            canvas.text(&(k + 1).to_string(), grid.at(along(k), top + tall + 26.0), Face::Number, 19.0 * u, 0.5, soft);
        }
        canvas.text("바퀴", grid.at(inset, top + tall + 26.0), Face::Text, 18.0 * u, 0.0, soft);

        let (first, last) = (own.iter().take_while(|turn| turn.stops == own[0].stops).next().unwrap(), own.last().unwrap());
        let stint: Vec<&Turn> = own.iter().filter(|turn| turn.stops == last.stops).collect();
        let warm = own.iter().filter(|turn| turn.heat > turn.compound.comfort()[1]).count();
        let cold = own.iter().filter(|turn| turn.heat < turn.compound.comfort()[0]).count();
        let words = if warm * 3 > own.len() {
            "타이어가 자주 과열됐습니다. 뜨거우면 덜 붙고 빨리 닳습니다."
        } else if cold * 3 > own.len() {
            "타이어가 자주 차가웠습니다. 차가우면 덜 붙습니다."
        } else if own.iter().any(|turn| turn.life < 0.08 && turn.stops < last.stops) {
            "타이어를 끝까지 다 써서 피트 전에 느려졌습니다."
        } else if last.life < 0.2 && first.life > 0.2 {
            "마지막 타이어를 거의 다 썼습니다."
        } else if last.life > 0.6 && stint.len() > 3 {
            "타이어가 많이 남았습니다. 더 밀어붙일 수 있었습니다."
        } else {
            "타이어를 알맞게 썼습니다."
        };
        let size = canvas.fit(words, Face::Text, 24.0 * u, (w - 64.0) * u);
        canvas.text(words, grid.at(inset, 850.0), Face::Text, size, 0.0, white);
    }

    fn lost(&self, canvas: &mut Canvas, circuit: &Circuit, room: Area, unit: f32, [from, to]: [f32; 2]) {
        let line = Fitted::new(&circuit.outline, room);
        canvas.ribbon(&line.points, 4.0 * unit, hex(WHITE, 0.55));
        let across = (line.points[1] - line.points[0]).normalize_or(Vec2::X).perp() * 9.0 * unit;
        canvas.trail(&[line.points[0] - across, line.points[0] + across], 3.0 * unit, &|_| hex(WHITE, 1.0));
        let wide = (to - from).rem_euclid(1.0);
        let marked: Vec<Vec2> = (0..=32).map(|k| line.along(from + wide * k as f32 / 32.0)).collect();
        canvas.trail(&marked, 9.0 * unit, &|_| hex(BAD, 1.0));
    }

    fn verdict(&self, canvas: &mut Canvas, summary: &Summary, grid: Grid) {
        let u = grid.unit;
        let (white, soft) = (hex(WHITE, 1.0), hex(SOFT, 1.0));
        let (mine, theirs, before) = (MARGIN + 290.0, MARGIN + 450.0, MARGIN + 610.0);
        if let Some(own) = &summary.report.own {
            let other = summary.report.other.as_ref();
            canvas.text("내 차", grid.at(mine, 712.0), Face::Text, 22.0 * u, 1.0, soft);
            if let (Some(_), Some(ahead)) = (other, &summary.ahead) {
                let wide = canvas.text(summary.style.name(), grid.at(theirs, 712.0), Face::Text, 22.0 * u, 1.0, soft) / u;
                canvas.text(ahead, grid.at(theirs - wide - 8.0, 713.0), Face::Number, 27.0 * u, 1.0, soft);
            }
            let past = summary.past.filter(|_| summary.alike).and_then(|past| past.measured);
            if past.is_some() {
                canvas.text(&ago(summary.ago), grid.at(before, 712.0), Face::Text, 22.0 * u, 1.0, soft);
            }
            let old = past.unwrap_or(*own);
            let against = other.unwrap_or(own);
            let rows = [("최고 속도", [own.top, against.top, old.top].map(speed), own.top - against.top), ("코너에서", [own.bends, against.bends, old.bends].map(spent), against.bends - own.bends), ("직선에서", [own.straights, against.straights, old.straights].map(spent), against.straights - own.straights)];
            for (k, (name, [own, right, old], better)) in rows.into_iter().enumerate() {
                let y = 752.0 + k as f32 * 39.0;
                canvas.text(name, grid.at(MARGIN, y - 1.0), Face::Text, 24.0 * u, 0.0, soft);
                let colour = if own == right { white } else { hex(if better > 0.0 { GOOD } else { BAD }, 1.0) };
                canvas.text(&own, grid.at(mine, y), Face::Number, 32.0 * u, 1.0, colour);
                if other.is_some() {
                    canvas.text(&right, grid.at(theirs, y), Face::Number, 32.0 * u, 1.0, soft);
                }
                if past.is_some() {
                    canvas.text(&old, grid.at(before, y), Face::Number, 32.0 * u, 1.0, soft);
                }
            }
        }
        for (words, y) in onward(summary).into_iter().zip([878.0, 916.0]) {
            let size = canvas.fit(&words, Face::Title, 27.0 * u, 640.0 * u);
            canvas.text(&words, grid.at(MARGIN, y), Face::Title, size, 0.0, white);
        }
    }

    pub fn teach(&self, canvas: &mut Canvas, words: &str) {
        let grid = Grid::new(self.size);
        let u = grid.unit;
        let size = canvas.fit(words, Face::Title, 34.0 * u, self.size.x * 0.6 - 72.0 * u);
        let wide = canvas.width(words, Face::Title, size) + 72.0 * u;
        let area = Area::new((self.size.x - wide) * 0.5, 160.0 * u, wide, 84.0 * u);
        self.card(canvas, area);
        canvas.text(words, Vec2::new(area.middle().x, area.middle().y + size * 0.36), Face::Title, size, 0.5, hex(WHITE, 1.0));
    }

    pub fn reel(&self, canvas: &mut Canvas, caption: &Caption, still: &Still) {
        let grid = Grid::new(self.size);
        let u = grid.unit;
        let Vec2 { x: wide, y: tall } = self.size;
        let [r, g, b] = self.season.teams[still.cars[0].team].tint();
        let tint = [r, g, b, 1.0];
        let landing = if still.shot == Shot::Home { smoothstep(0.6, 1.5, still.since) } else { 0.0 };
        let bar = tall * REEL_BAR * (1.0 - landing);
        if bar > 0.5 {
            canvas.fill(Area::new(0.0, 0.0, wide, bar), wall(1.0));
            canvas.fill(Area::new(0.0, tall - bar, wide, bar), wall(1.0));
        }
        if still.title > 0.0 {
            let (middle, shown) = (wide * 0.5, still.title);
            let size = canvas.fit(&caption.title, Face::Title, 190.0 * u, wide * 0.86) * (1.0 + 0.10 * (-still.since * 5.0).exp() + 0.015 * still.since);
            let line = tall * (1.0 - REEL_BAR) - 130.0 * u;
            canvas.text(&caption.title, Vec2::new(middle, line), Face::Title, size, 0.5, hex(WHITE, shown));
            let below = smoothstep(0.45, 0.75, still.since) * shown;
            canvas.text(&caption.line, Vec2::new(middle, line + 78.0 * u), Face::Title, 42.0 * u, 0.5, hex(WHITE, below));
        }
        if let Some(name) = still.place.as_ref().filter(|_| still.title == 0.0) {
            let slide = (1.0 - (-still.since * 16.0).exp()).min(1.0);
            let size = 58.0 * u;
            let room = canvas.width(name, Face::Title, size) + 64.0 * u;
            let (left, foot) = (70.0 * u, tall - tall * REEL_BAR - 40.0 * u);
            canvas.slant(Area::new(left, foot - 78.0 * u, 12.0 * u, 78.0 * u), LEAN, [tint; 2]);
            canvas.slant(Area::new(left + 18.0 * u, foot - 78.0 * u, room * slide, 78.0 * u), LEAN, [wall(0.82); 2]);
            canvas.text(name, Vec2::new(left + 58.0 * u, foot - 20.0 * u), Face::Title, size, 0.0, hex(WHITE, smoothstep(0.90, 1.0, slide)));
        }
    }

    pub fn recap(&self, canvas: &mut Canvas, seat: (usize, usize), tag: &str, title: &str, line: &str, since: f32) {
        let u = Grid::new(self.size).unit;
        let team = &self.season.teams[seat.0];
        let [r, g, b] = team.tint();
        let slide = (1.0 - (-since * 9.0).exp()).min(1.0);
        let name = tag;
        let tag = Area::new(64.0 * u, 56.0 * u, 92.0 * u + canvas.width(name, Face::Title, 28.0 * u), 56.0 * u);
        canvas.slant(tag, LEAN, [wall(0.86); 2]);
        canvas.disc(Vec2::new(tag.x + 40.0 * u, tag.middle().y), 5.0 * u, 10.0 * u, hex(BAD, 0.55 + 0.45 * (since * 5.0).sin().abs()));
        canvas.text(name, Vec2::new(tag.x + 64.0 * u, tag.middle().y + 10.0 * u), Face::Title, 28.0 * u, 0.0, hex(WHITE, 1.0));
        let room = canvas.width(title, Face::Title, 46.0 * u).max(canvas.width(line, Face::Text, 28.0 * u)) + 130.0 * u;
        let (left, foot) = (64.0 * u, self.size.y - 72.0 * u);
        canvas.slant(Area::new(left, foot - 116.0 * u, 12.0 * u, 116.0 * u), LEAN * 0.6, [[r, g, b, 1.0]; 2]);
        canvas.slant(Area::new(left + 18.0 * u, foot - 116.0 * u, room * slide, 116.0 * u), LEAN * 0.6, [wall(0.86); 2]);
        let shown = smoothstep(0.85, 1.0, slide);
        canvas.text(title, Vec2::new(left + 62.0 * u, foot - 58.0 * u), Face::Title, 46.0 * u, 0.0, hex(WHITE, shown));
        canvas.text(line, Vec2::new(left + 62.0 * u, foot - 20.0 * u), Face::Text, 28.0 * u, 0.0, hex(SOFT, shown));
    }

    pub fn pair(&self, canvas: &mut Canvas, pair: &Pair, team: usize, words: &str) {
        let grid = Grid::new(self.size);
        let u = grid.unit;
        let (white, soft) = (hex(WHITE, 1.0), hex(SOFT, 1.0));
        let [r, g, b] = self.season.teams[team].tint();
        let told = pair.told();
        let (w, h) = (1240.0, 148.0);
        let (x, top) = (self.size.x / u * 0.5 - w * 0.5, 1080.0 - MARGIN - h);
        self.card(canvas, grid.area(x, top, w, h));
        canvas.text(&pair.place.name(), grid.at(x + 32.0, top + 62.0), Face::Title, 44.0 * u, 0.0, white);
        let size = canvas.fit(words, Face::Text, 25.0 * u, 470.0 * u);
        canvas.text(words, grid.at(x + 32.0, top + 110.0), Face::Text, size, 0.0, soft);
        for (k, (name, pace, colour)) in [("지금 세팅", told.speeds[0], [r, g, b, 1.0]), ("이전 세팅 (회색 차)", told.speeds[1], hex(WHITE, 0.45))].into_iter().enumerate() {
            let y = top + 58.0 + k as f32 * 50.0;
            canvas.fill(grid.area(x + 540.0, y - 26.0, 8.0, 32.0), colour);
            canvas.text(name, grid.at(x + 562.0, y), Face::Text, 25.0 * u, 0.0, if k == 0 { white } else { soft });
            canvas.text(&format!("{:.0}", pace * 3.6), grid.at(x + 916.0, y + 1.0), Face::Number, 34.0 * u, 1.0, if k == 0 { white } else { soft });
        }
        canvas.text("km/h", grid.at(x + 926.0, top + 58.0), Face::Text, 20.0 * u, 0.0, soft);
        let shown = (told.gap * 100.0).round() / 100.0 + 0.0;
        let (word, colour) = match shown {
            gap if gap < 0.0 => ("앞섬", hex(GOOD, 1.0)),
            gap if gap > 0.0 => ("뒤짐", hex(BAD, 1.0)),
            _ => ("같음", white),
        };
        canvas.text(word, grid.at(x + w - 32.0, top + 44.0), Face::Text, 25.0 * u, 1.0, soft);
        canvas.text(&format!("{:.2}", shown.abs()), grid.at(x + w - 32.0, top + 108.0), Face::Number, 66.0 * u, 1.0, clear(colour));
    }

    pub fn skippable(&self, canvas: &mut Canvas, clock: f32) {
        let shown = smoothstep(0.8, 1.2, clock) * (1.0 - smoothstep(4.0, 4.6, clock));
        if shown > 0.0 {
            let u = Grid::new(self.size).unit;
            canvas.text(match self.hold { Hold::Pad => SKIP[1], Hold::Touch => "화면 터치 건너뛰기", _ => SKIP[0] }, Vec2::new(self.size.x - 60.0 * u, self.size.y * (1.0 - REEL_BAR * 0.36)), Face::Text, 26.0 * u, 1.0, hex(WHITE, 0.7 * shown));
        }
    }

    pub fn repeatable(&self, canvas: &mut Canvas) {
        let u = Grid::new(self.size).unit;
        let words = format!("< 처음부터     {} 닫기", called("Enter", self.hold));
        canvas.text(&words, Vec2::new(self.size.x - 60.0 * u, 60.0 * u), Face::Text, 26.0 * u, 1.0, hex(WHITE, 0.8));
    }

    pub fn steered(&self, canvas: &mut Canvas, key: &str, count: Option<(usize, usize)>, paused: bool) {
        let u = Grid::new(self.size).unit;
        let (halt, close) = match self.hold { Hold::Pad => ("X", "A"), _ => (key, "Enter") };
        let at = count.map_or(String::new(), |(at, all)| format!("{at} / {all}     "));
        let words = match self.hold {
            Hold::Touch => format!("{at}왼쪽·오른쪽 터치 장면     가운데 터치 닫기"),
            _ => format!("{at}< > 장면     {halt} {}     {close} 닫기", if paused { "이어 보기" } else { "멈춤" }),
        };
        canvas.text(&words, Vec2::new(self.size.x - 60.0 * u, self.size.y * (1.0 - REEL_BAR * 0.36)), Face::Text, 26.0 * u, 1.0, hex(WHITE, if paused { 0.95 } else { 0.62 }));
    }

    pub fn awaiting(&self, canvas: &mut Canvas, menu: &Menu, seconds: f32, stage: &str) {
        let grid = Grid::new(self.size);
        let u = grid.unit;
        let tint = self.tint(menu);
        let words = format!("차고를 불러오는 중  {stage}");
        let words = words.trim_end();
        let wide = canvas.width(words, Face::Title, 34.0 * u).max(420.0 * u);
        let middle = (FOOT * u + 200.0 * u + self.size.x) * 0.5;
        let place = Area::new(middle - wide * 0.5 - 40.0 * u, grid.at(0.0, 380.0).y, wide + 80.0 * u, 120.0 * u);
        if canvas.written.iter().any(|(area, _)| area.meets(&place)) {
            return;
        }
        let y = grid.at(0.0, 460.0).y;
        canvas.text(words, Vec2::new(middle, grid.at(0.0, 430.0).y), Face::Title, 34.0 * u, 0.5, hex(WHITE, 0.9));
        self.sway(canvas, Area::new(middle - 210.0 * u, y, 420.0 * u, 9.0 * u), seconds, tint);
    }

    fn sway(&self, canvas: &mut Canvas, track: Area, seconds: f32, tint: Colour) {
        let part = track.w * 0.26;
        let share = 0.5 - 0.5 * (seconds * 2.2).cos();
        canvas.slant(track, LEAN, [hex(WHITE, 0.16); 2]);
        canvas.slant(Area::new(track.x + (track.w - part) * share, track.y, part, track.h), LEAN, [tint; 2]);
    }

    pub fn loading(&self, canvas: &mut Canvas, menu: &Menu, seconds: f32, stage: &str) {
        let grid = Grid::new(self.size);
        let u = grid.unit;
        let circuit = menu.circuit();
        let tint = self.tint(menu);
        let Vec2 { x: wide, y: tall } = self.size;
        canvas.shade(Area::new(0.0, 0.0, wide, tall), [wall(1.0); 4]);
        for (at, band, alpha) in [(0.60, 210.0, 0.10), (0.755, 60.0, 0.16), (0.81, 18.0, 0.55)] {
            let drift = (seconds * 0.35 + at * 9.0).sin() * 24.0 * u;
            canvas.slant(Area::new(wide * at - tall * LEAN * 0.5 + drift, -2.0, band * u, tall + 4.0), LEAN, [faint(tint, alpha); 2]);
        }
        let middle = wide * 0.5;
        let room = Area::new(middle - 330.0 * u, grid.at(0.0, 200.0).y, 660.0 * u, 440.0 * u);
        self.outline(canvas, circuit, room, u * 1.3, tint);
        let line = |y: f32| Vec2::new(middle, grid.at(0.0, y).y);
        let size = canvas.fit(&circuit.name, Face::Title, 64.0 * u, wide * 0.9);
        canvas.text(&circuit.name, line(770.0), Face::Title, size, 0.5, hex(WHITE, 1.0));
        canvas.text(&format!("{:.2}km, {}바퀴", circuit.length / 1000.0, circuit.laps), line(824.0), Face::Text, 28.0 * u, 0.5, hex(WHITE, 0.75));
        self.sway(canvas, Area::new(middle - 210.0 * u, grid.at(0.0, 868.0).y, 420.0 * u, 9.0 * u), seconds, tint);
        canvas.text(format!("불러오는 중  {stage}").trim_end(), line(924.0), Face::Text, 26.0 * u, 0.5, hex(WHITE, 0.75));
    }

    pub fn wipe(&self, canvas: &mut Canvas, menu: &Menu, phase: f32, side: f32) {
        let tint = self.tint(menu);
        let Vec2 { x: wide, y: tall } = self.size;
        let over = tall * LEAN;
        let (reach, high) = (wide + over + (LEAD + HEAD) * wide, tall / SHARDS.len() as f32);
        let (closing, share) = if phase < 1.0 { (true, phase) } else { (false, phase - 1.0) };
        for (k, late) in SHARDS.into_iter().enumerate() {
            let y = high * k as f32;
            let part = ((share - late * LATEST) / (1.0 - LATEST)).clamp(0.0, 1.0);
            let front = if closing { 1.0 - (1.0 - part).powi(2) } else { part * part } * reach;
            let foot = -over + (tall - y - high) * LEAN;
            let mut band = |from: f32, to: f32, colour: Colour| {
                let (from, to) = if side > 0.0 { (from, to) } else { (wide - over - to, wide - over - from) };
                canvas.slant(Area::new(from + foot + over, y - 1.0, to - from, high + 2.0), LEAN, [colour; 2]);
            };
            let start = -over;
            let front = start + front - (LEAD + HEAD) * wide * closing as u32 as f32;
            if closing {
                band(front, front + HEAD * wide, tint);
                band(front + HEAD * wide, front + (HEAD + LEAD) * wide, hex(WHITE, 1.0));
                if part > 0.0 {
                    band(start - over, front, wall(1.0));
                }
            } else {
                band(front - HEAD * wide, front, tint);
                band(front - (HEAD + LEAD) * wide, front - HEAD * wide, hex(WHITE, 1.0));
                if part < 1.0 {
                    band(front, start + reach + over * 2.0, wall(1.0));
                }
            }
        }
        let shown = (1.0 - (phase - 1.0).abs() * 2.4).clamp(0.0, 1.0);
        if shown > 0.0 {
            let h = tall * 0.34 * (1.0 + (1.0 - shown) * 0.12);
            canvas.picture(Area::new(wide * 0.5 - h, tall * 0.5 - h * 0.5, h * 2.0, h), logos::dark(menu.seat().0), shown);
        }
    }
}
