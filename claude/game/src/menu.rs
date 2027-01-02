use crate::course::{Course, BUNDLED, SPACING};
use crate::assist::Aids;
use crate::scale::BLURS;
use crate::championship::{Championship, Terms, LENGTHS, SHARES};
use crate::cockpit::FIELD;
use crate::growth::{AREAS, KINDS as VERSIONS, POWERS};
use crate::guess::{guess, keep, Guess};
use crate::input::{key_name, Action, Bound, Keys};
use crate::lesson::{Lesson, ORDER, TRYOUT};
use crate::quest::Quest;
use crate::light::hours;
use crate::profile::Past;
use crate::rival::{Course as Road, Forecast, HARDEST};
use crate::race::ranked_laps;
use crate::setup::{advise, changes, choices, fit, Lost, outlook, proven_at, tested, step, Advice, Change, Kit, Setup, Tune};
use crate::testing::{chosen, Bench, Day, Shelter, Shift};
use crate::shop::{catalogue, Dress, Goods, Kind, Pack};
use crate::store::Store;
use crate::track::Track;
use crate::tyres::Compound;
use crate::weather::{chance, Sky, Weather};
use glam::Vec2;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, LazyLock, Mutex};
use winit::keyboard::KeyCode;

pub const FILE: &str = "settings.json";
pub const QUALITIES: [&str; 4] = ["low", "medium", "high", "ultra"];
pub const TEAMS: usize = 11;
pub const TYRES: usize = Compound::EVERY.len();
pub const CARS: (usize, usize) = (2, 22);
pub const SCALES: [u32; 7] = [0, 50, 60, 70, 80, 90, 100];
pub const PILLARS: [f32; 3] = [0.0, 0.5, 1.0];
const STEP: f32 = 5.0;
const FIELD_STEP: i32 = 5;
const FIELDS: (usize, usize) = (FIELD as usize - 10, FIELD as usize + 20);
const TRIM: f32 = 0.25;
const RECENT: usize = 6;
const UNLIKELY: f32 = 0.05;
const SETTLED: f32 = 0.05;
const PREPARING: f32 = 55.0;
const LOUDEST: u32 = 100;
const OUTLINE_STEP: usize = 5;
const FIRST_WAIT: f32 = 0.42;
const NEXT_WAIT: f32 = 0.085;

const PLACES: [(&str, &str); 25] = [
    ("aurora_speedway", "가상 서킷"),
    ("melbourne", "호주 멜버른"),
    ("shanghai", "중국 상하이"),
    ("suzuka", "일본 스즈카"),
    ("bahrain", "바레인 사키르"),
    ("jeddah", "사우디아라비아 제다"),
    ("miami", "미국 마이애미"),
    ("montreal", "캐나다 몬트리올"),
    ("monaco", "모나코"),
    ("barcelona", "스페인 바르셀로나"),
    ("spielberg", "오스트리아 슈필베르크"),
    ("silverstone", "영국 실버스톤"),
    ("spa", "벨기에 스파"),
    ("budapest", "헝가리 부다페스트"),
    ("zandvoort", "네덜란드 잔드보르트"),
    ("monza", "이탈리아 몬차"),
    ("madrid", "스페인 마드리드"),
    ("baku", "아제르바이잔 바쿠"),
    ("singapore", "싱가포르"),
    ("austin", "미국 오스틴"),
    ("mexico", "멕시코 멕시코시티"),
    ("interlagos", "브라질 상파울루"),
    ("las_vegas", "미국 라스베이거스"),
    ("lusail", "카타르 루사일"),
    ("yas_marina", "아랍에미리트 아부다비"),
];

const HOURS: [(&str, &str); 6] = [("bahrain", "night"), ("jeddah", "night"), ("singapore", "night"), ("las_vegas", "night"), ("lusail", "night"), ("yas_marina", "sunset")];

fn race_hour(circuit: &str) -> &'static str {
    HOURS.iter().find(|(id, _)| *id == circuit).map_or("day", |(_, hour)| hour)
}

pub struct Circuit {
    pub id: String,
    pub name: String,
    pub place: &'static str,
    pub laps: u32,
    pub length: f32,
    pub outline: Vec<Vec2>,
}

impl Circuit {
    fn read(id: &str) -> Option<Circuit> {
        let course = Course::named(id).ok()?;
        let points = course.walk().points;
        Some(Circuit {
            place: PLACES.iter().find(|(known, _)| *known == id).map_or("", |(_, place)| place),
            laps: course.race_laps,
            length: course.official_m.unwrap_or(points.len() as f32 * SPACING),
            outline: points.iter().step_by(OUTLINE_STEP).map(|p| Vec2::new(p.x, p.z)).collect(),
            id: course.id,
            name: course.name,
        })
    }
}

pub fn circuit(id: &str) -> &'static Circuit {
    circuits().iter().find(|circuit| circuit.id == id).unwrap_or(&circuits()[0])
}

pub fn circuits() -> &'static [Circuit] {
    static ALL: LazyLock<Vec<Circuit>> = LazyLock::new(|| BUNDLED.iter().filter_map(|(id, _)| Circuit::read(id)).collect());
    &ALL
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Settings {
    #[serde(skip)]
    pub unread: bool,
    pub level: f32,
    pub follow: bool,
    pub circuit: String,
    pub team: usize,
    pub driver: usize,
    pub tyre: usize,
    pub cars: usize,
    pub laps: u32,
    pub rounds: u32,
    pub distance: u32,
    pub time: String,
    pub weather: Sky,
    pub quality: String,
    pub fitted: bool,
    pub qualifying: bool,
    pub kit: Kit,
    pub slot: usize,
    pub aids: Aids,
    pub force: u32,
    pub flipped: bool,
    pub wheel: u32,
    pub dead: u32,
    pub curve: usize,
    pub volume: u32,
    pub engine: u32,
    pub others: u32,
    pub effects: u32,
    pub crowd: u32,
    pub music: u32,
    pub muted: bool,
    pub miles: bool,
    pub frames: bool,
    pub shake: bool,
    pub blur: u32,
    pub opening: bool,
    pub detail: bool,
    pub full: bool,
    pub field: u32,
    pub pillar: usize,
    pub scale: u32,
    pub keys: Keys,
    pub eased: bool,
    pub driven: BTreeMap<String, Vec<Setup>>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            unread: false,
            level: 15.0,
            follow: true,
            circuit: BUNDLED[0].0.into(),
            team: 0,
            driver: 0,
            tyre: 0,
            cars: 8,
            laps: 5,
            rounds: LENGTHS[1],
            distance: SHARES[0],
            time: "day".into(),
            weather: Sky::Dry,
            quality: if cfg!(target_arch = "wasm32") { "low" } else { "high" }.into(),
            fitted: false,
            qualifying: true,
            kit: Kit::default(),
            slot: 0,
            aids: Aids::default(),
            force: 60,
            dead: 15,
            curve: 1,
            flipped: false,
            wheel: 100,
            volume: 80,
            engine: LOUDEST,
            others: LOUDEST,
            effects: LOUDEST,
            crowd: LOUDEST,
            music: 70,
            muted: false,
            miles: false,
            frames: true,
            shake: true,
            blur: 1,
            opening: true,
            detail: false,
            full: false,
            field: FIELD as u32,
            pillar: 1,
            scale: 0,
            keys: Keys::default(),
            eased: true,
            driven: BTreeMap::new(),
        }
    }
}

impl Settings {
    pub fn read(kept: &Value) -> Settings {
        let mut all = serde_json::to_value(Settings::default()).expect("settings are plain values");
        for (name, value) in kept.as_object().into_iter().flatten() {
            if let Some(before) = all.get(name).cloned() {
                all[name] = if value.is_number() && before.is_u64() { value.as_f64().map_or(before.clone(), whole) } else { value.clone() };
                if serde_json::from_value::<Settings>(all.clone()).is_err() {
                    all[name] = before;
                }
            }
        }
        let mut read: Settings = serde_json::from_value(all).map(Settings::sane).unwrap_or_default();
        let auto = read.aids.auto;
        if kept.get("eased").is_none() && read.aids == (Aids { brake: false, line: false, auto, trust: read.aids.trust, ..Aids::default() }) {
            read.aids = Aids { auto, ..Aids::default() };
        }
        read
    }

    pub fn load(store: &Store) -> Settings {
        match store.load::<Map<String, Value>>(FILE) {
            Ok(kept) => kept.map_or_else(Settings::default, |kept| Settings::read(&Value::Object(kept))),
            Err(error) => {
                eprintln!("설정을 읽을 수 없어 기본값으로 시작합니다: {error}");
                Settings { unread: crate::host::fs::exists(store.folder().join(FILE)).unwrap_or(false), ..Settings::default() }
            }
        }
    }

    pub fn save(&self, store: &Store) -> Result<(), String> {
        if self.unread {
            return Err("설정 파일을 읽지 못해 덮어쓰지 않습니다".into());
        }
        store.save(FILE, self)
    }

    pub fn circuit(&self) -> &'static Circuit {
        circuit(&self.circuit)
    }

    pub fn setup(&self) -> &Setup {
        &self.kit.setups[self.slot]
    }

    fn setup_mut(&mut self) -> &mut Setup {
        &mut self.kit.setups[self.slot]
    }

    pub fn forget_the_season(&mut self) {
        self.driven.retain(|id, _| !id.starts_with(SEASONAL));
    }

    pub fn know(&mut self, circuit: &str, setup: Setup) {
        keep(self.driven.entry(circuit.into()).or_default(), setup);
    }

    pub fn sane(mut self) -> Settings {
        self.driven.retain(|id, _| circuits().iter().any(|circuit| circuit.id == id.trim_start_matches(SEASONAL)));
        self.driven.values_mut().flatten().for_each(|setup| *setup = setup.sane());
        let usual = Settings::default();
        self.level = if self.level.is_finite() { self.level.round().clamp(0.0, HARDEST) } else { usual.level };
        self.circuit = self.circuit().id.clone();
        self.team = if self.team < TEAMS { self.team } else { usual.team };
        self.driver = if self.driver < 2 { self.driver } else { usual.driver };
        self.tyre = if self.tyre < TYRES { self.tyre } else { usual.tyre };
        self.cars = self.cars.clamp(CARS.0, CARS.1);
        self.laps = self.laps.clamp(1, self.circuit().laps);
        self.time = if hours().iter().any(|t| t.name == self.time) { self.time } else { usual.time };
        self.quality = if QUALITIES.contains(&self.quality.as_str()) { self.quality } else { usual.quality };
        for part in [&mut self.volume, &mut self.engine, &mut self.others, &mut self.effects, &mut self.crowd, &mut self.music] {
            *part = (*part).min(LOUDEST);
        }
        self.blur = self.blur.min(BLURS.len() as u32 - 1);
        self.scale = if SCALES.contains(&self.scale) { self.scale } else { usual.scale };
        self.force = self.force.min(100);
        self.wheel = self.wheel.clamp(50, 300);
        self.field = stepped(self.field as usize, 0, FIELDS) as u32;
        self.pillar = self.pillar.min(PILLARS.len() - 1);
        (self.dead, self.curve) = (self.dead.min(40), self.curve.min(2));
        self.slot = if self.slot < self.kit.setups.len() { self.slot } else { usual.slot };
        self.kit.setups = self.kit.setups.map(|setup| setup.sane());
        self
    }
}

fn whole(value: f64) -> Value {
    if value >= 0.0 { Value::from(value.min(u32::MAX as f64) as u64) } else { Value::from(value as i64) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press {
    Up,
    Down,
    Left,
    Right,
    Accept,
    Back,
}

#[derive(Default)]
pub struct Repeat {
    held: Option<Press>,
    stale: Option<Press>,
    wait: f32,
}

impl Repeat {
    pub fn rest(&mut self, held: Option<Press>) {
        (self.held, self.stale) = (None, held);
    }

    pub fn advance(&mut self, held: Option<Press>, dt: f32) -> Option<Press> {
        self.stale = self.stale.filter(|_| held == self.stale);
        let held = held.filter(|_| held != self.stale);
        let held = held.filter(|press| !matches!(press, Press::Accept | Press::Back));
        if held != self.held {
            self.held = held;
            self.wait = FIRST_WAIT;
            return None;
        }
        self.wait -= dt;
        if held.is_none() || self.wait > 0.0 {
            return None;
        }
        self.wait = NEXT_WAIT;
        held
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Ranked,
    Race,
    Free,
    Season,
    School(usize),
}

impl Mode {
    pub fn is_alone(self) -> bool {
        matches!(self, Mode::Free | Mode::School(0 | TRYOUT))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Main,
    Race,
    Free,
    Settings,
    Pause,
    Garage,
    Sound,
    Aids,
    Records,
    Result,
    Prepare,
    Shop,
    Confirm,
    Credits,
    Keys,
    Pads,
    School,
    Season,
    Founding,
    Develop,
}

const MAIN: [Item; 11] = [Item::Next, Item::Ranked, Item::Season, Item::Race, Item::Free, Item::Garage, Item::School, Item::Shop, Item::Records, Item::Settings, Item::Quit];
const MAIN_RENEWED: [Item; 12] = [Item::Next, Item::Ranked, Item::Season, Item::Race, Item::Free, Item::Garage, Item::School, Item::Shop, Item::Records, Item::Settings, Item::Renew, Item::Quit];

impl Page {
    pub fn is_indoors(self) -> bool {
        !matches!(self, Page::Race | Page::Free | Page::Prepare | Page::Pause | Page::Result | Page::Season | Page::Develop)
    }

    pub fn named(name: &str) -> Result<Page, String> {
        match name {
            "" | "main" => Ok(Page::Main),
            "race" => Ok(Page::Race),
            "free" => Ok(Page::Free),
            "settings" => Ok(Page::Settings),
            "pause" => Ok(Page::Pause),
            "garage" => Ok(Page::Garage),
            "sound" => Ok(Page::Sound),
            "aids" => Ok(Page::Aids),
            "records" => Ok(Page::Records),
            "result" => Ok(Page::Result),
            "prepare" => Ok(Page::Prepare),
            "shop" => Ok(Page::Shop),
            "confirm" => Ok(Page::Confirm),
            "credits" => Ok(Page::Credits),
            "keys" => Ok(Page::Keys),
            "pads" => Ok(Page::Pads),
            "school" => Ok(Page::School),
            "season" => Ok(Page::Season),
            "founding" => Ok(Page::Founding),
            "develop" => Ok(Page::Develop),
            _ => Err(format!("{name} 화면이 없습니다. 고를 수 있는 화면: main, race, free, settings, pause, garage, sound, aids, records, result, prepare, shop, confirm, credits, keys, pads, school, season, founding, develop")),
        }
    }

    fn items(self, mode: Mode) -> &'static [Item] {
        match self {
            Page::Pause if mode == Mode::Ranked => &[Item::Resume, Item::Auto, Item::Settings, Item::Leave],
            Page::Result if mode == Mode::Ranked => &[Item::Ranked, Item::Garage, Item::Compare, Item::Replay, Item::Leave],
            Page::Pause if matches!(mode, Mode::School(_)) => &[Item::Resume, Item::Restart, Item::Settings, Item::Leave],
            Page::Pause if mode == Mode::Season => &[Item::Resume, Item::Restart, Item::Auto, Item::Settings, Item::Leave],
            Page::Result if mode == Mode::Season => &[Item::Season, Item::Garage, Item::Compare, Item::Replay, Item::Leave],
            Page::Season => &[Item::Team, Item::Driver, Item::Qualifying, Item::Tyre, Item::Garage, Item::Develop, Item::Auto, Item::Go, Item::Fresh, Item::Back],
            Page::Develop => &[Item::Area(0), Item::Area(1), Item::Area(2), Item::Area(3), Item::Method, Item::Back],
            Page::Founding => &[Item::Team, Item::Driver, Item::Level, Item::Cars, Item::Rounds, Item::Distance, Item::Go, Item::Back],
            Page::Result if matches!(mode, Mode::School(_)) => &[Item::Again, Item::School, Item::Compare, Item::Leave],
            Page::School => &[Item::Lesson(ORDER[0]), Item::Lesson(ORDER[1]), Item::Lesson(ORDER[2]), Item::Lesson(ORDER[3]), Item::Back],
            Page::Prepare => &[Item::Slot, Item::Wing, Item::Ratio, Item::Balance, Item::Height, Item::Pressure, Item::Advise, Item::Auto, Item::Ready, Item::Back],
            Page::Main => &MAIN,
            Page::Shop => &[Item::Kind, Item::Goods, Item::Deal, Item::Credits, Item::Back],
            Page::Confirm => &[Item::Back, Item::Pay],
            Page::Credits => &[Item::Pack, Item::Order, Item::Back],
            Page::Race => &[
                Item::Circuit, Item::Team, Item::Driver, Item::Tyre, Item::Level, Item::Cars, Item::Laps, Item::Time, Item::Weather, Item::Qualifying,
                Item::Garage, Item::Auto, Item::Go, Item::Back,
            ],
            Page::Free => &[Item::Circuit, Item::Team, Item::Driver, Item::Tyre, Item::Time, Item::Weather, Item::Garage, Item::Auto, Item::Go, Item::Back],
            Page::Settings => &[Item::Full, Item::Quality, Item::Scale, Item::Field, Item::Units, Item::Frames, Item::Detail, Item::Shake, Item::Blur, Item::Opening, Item::Sound, Item::Aids, Item::Keys, Item::Back],
            Page::Keys => &KEY_ROWS,
            Page::Pause => &[Item::Resume, Item::Restart, Item::Change, Item::Auto, Item::Settings, Item::Leave],
            Page::Garage => &[
                Item::Slot, Item::Past, Item::Aero, Item::Gearbox, Item::Suspension, Item::Energy, Item::Wing, Item::Ratio, Item::Balance, Item::Height, Item::Pressure, Item::Trial, Item::Advise, Item::Back,
            ],
            Page::Sound => &[Item::Volume, Item::Music, Item::Engine, Item::Others, Item::Effects, Item::Crowd, Item::Mute, Item::Back],
            Page::Aids => &[Item::Preset, Item::Brake, Item::Steer, Item::Grip, Item::Line, Item::Pillar, Item::Typed, Item::Pits, Item::Gears, Item::Follow, Item::Pads, Item::Back],
            Page::Pads => &[Item::Force, Item::Dead, Item::Curve, Item::Flipped, Item::Wheel, Item::Back],
            Page::Records => &[Item::Back],
            Page::Result => &[Item::Again, Item::Garage, Item::Compare, Item::Replay, Item::Change, Item::Leave],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Item {
    Follow,
    Next,
    Develop,
    Area(usize),
    Method,
    Replay,
    Race,
    Free,
    Settings,
    Renew,
    Quit,
    Circuit,
    Team,
    Driver,
    Tyre,
    Level,
    Cars,
    Laps,
    Time,
    Weather,
    Go,
    Back,
    Quality,
    Volume,
    Music,
    Mute,
    Units,
    Frames,
    Resume,
    Restart,
    Change,
    Leave,
    Qualifying,
    Garage,
    Slot,
    Past,
    Aero,
    Gearbox,
    Suspension,
    Energy,
    Wing,
    Ratio,
    Balance,
    Height,
    Pressure,
    Trial,
    Advise,
    Sound,
    Aids,
    Engine,
    Others,
    Effects,
    Crowd,
    Preset,
    Brake,
    Steer,
    Grip,
    Line,
    Gears,
    Records,
    Again,
    Ranked,
    Ready,
    Shop,
    Kind,
    Goods,
    Deal,
    Pay,
    Credits,
    Pack,
    Order,
    Shake,
    Blur,
    Typed,
    Pits,
    Auto,
    Opening,
    Pillar,
    Keys,
    Pads,
    Dead,
    Curve,
    Key(Action),
    Usual,
    School,
    Lesson(usize),
    Scale,
    Detail,
    Full,
    Field,
    Force,
    Flipped,
    Wheel,
    Season,
    Rounds,
    Distance,
    Fresh,
    Compare,
}

const KEY_ROWS: [Item; Action::ALL.len() + 2] = {
    let mut rows = [Item::Usual; Action::ALL.len() + 2];
    let mut k = 0;
    while k < Action::ALL.len() {
        rows[k] = Item::Key(Action::ALL[k]);
        k += 1;
    }
    rows[k + 1] = Item::Back;
    rows
};

pub fn action_name(action: Action) -> &'static str {
    match action {
        Action::Throttle => "가속",
        Action::Brake => "브레이크",
        Action::Left => "왼쪽",
        Action::Right => "오른쪽",
        Action::Boost => "부스트",
        Action::GearUp => "기어 올리기",
        Action::GearDown => "기어 내리기",
        Action::Pit => "피트 부르기",
        Action::View => "시점 바꾸기",
        Action::Behind => "뒤 보기",
        Action::Reset => "트랙으로 돌아오기",
    }
}

impl Item {
    pub fn of(change: Change) -> Item {
        match change {
            Change::Part(part, _) => [Item::Aero, Item::Gearbox, Item::Suspension, Item::Energy][part],
            Change::Wing(_) => Item::Wing,
            Change::Ratio(_) => Item::Ratio,
            Change::Balance(_) => Item::Balance,
            Change::Height(_) => Item::Height,
            Change::Pressure(_) => Item::Pressure,
        }
    }

    pub fn is_choice(self) -> bool {
        use Item::*;
        matches!(
            self,
            Circuit | Team | Driver | Tyre | Level | Cars | Laps | Time | Weather | Quality | Volume | Music | Mute | Units | Frames | Qualifying | Slot | Past | Aero | Gearbox | Suspension | Energy | Wing | Ratio | Balance | Height | Pressure | Engine | Others | Effects | Crowd | Preset | Brake | Steer | Grip | Line | Gears | Kind | Goods | Pack | Shake | Blur | Typed | Pits | Auto | Opening | Pillar | Scale | Detail | Full | Field | Force | Dead | Curve | Flipped | Wheel | Rounds | Distance | Compare | Follow | Method | Area(_)
        )
    }

    fn is_option(self) -> bool {
        use Item::*;
        self.is_choice() && !matches!(self, Circuit | Team | Driver | Tyre | Level | Cars | Laps | Time | Weather | Qualifying | Kind | Goods | Pack | Rounds | Distance | Area(_))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Match,
    Found,
    Develop(usize, bool, usize),
    Replay,
    Trial,
    Pair,
    Deal(&'static str),
    Buy(&'static str),
    Order(&'static str),
    Start(Mode),
    Resume,
    Restart,
    Leave,
    Renew,
    Quit,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Table {
    Order,
    Laps,
    Tyres,
}

pub const TABLES: [Table; 3] = [Table::Order, Table::Laps, Table::Tyres];

#[derive(Clone)]
pub struct Menu {
    quest: Quest,
    pub settings: Settings,
    mode: Mode,
    pages: Vec<(Page, usize)>,
    aside: Vec<(Page, usize)>,
    sure: Option<Item>,
    pub finished: bool,
    pub notebook: BTreeMap<String, Vec<Past>>,
    leaf: usize,
    refitted: Option<(usize, Setup, Setup)>,
    pub watchable: bool,
    weighed: bool,
    advice: Option<Advice>,
    urged: Option<Change>,
    slower: Option<(String, Lost)>,
    outlook: Option<(Forecast, Forecast)>,
    matched: Option<Match>,
    kind: usize,
    shelves: [usize; Kind::ALL.len()],
    pack: usize,
    asking: Option<Action>,
    said: Option<String>,
    terms: Option<Terms>,
    season: Option<String>,
    ready: bool,
    seat: Option<(usize, usize)>,
    stood: Option<(usize, usize)>,
    renewed: bool,
    bench: Option<Arc<Bench>>,
    wishes: Vec<(Setup, Day)>,
    heard: usize,
    since: Option<Setup>,
    trying: bool,
    shift: Option<(Setup, Setup, Shift)>,
    growth: [u32; POWERS],
    bold: bool,
    versions: [usize; AREAS],
    tests: Option<u32>,
    studying: bool,
    table: Table,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Choice {
    pub setup: Setup,
    pub guess: Option<Guess>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sheet {
    pub own: Option<Forecast>,
    pub best: Option<Forecast>,
    pub wet: [Option<f32>; 2],
    pub odds: f32,
}

#[derive(Clone)]
struct Match {
    circuit: String,
    left: f32,
    level: f32,
    day: Option<Day>,
}

pub const PRESETS: [(&str, fn() -> Aids); 3] = [("입문", Aids::all), ("일반", Aids::default), ("숙련", Aids::expert)];

pub fn level_after(level: f32, by: i32) -> f32 {
    ((if by > 0 { (level / STEP).floor() } else { (level / STEP).ceil() } + by as f32) * STEP).clamp(0.0, HARDEST)
}

fn survey(circuit: &str) -> Option<Arc<Road>> {
    static KNOWN: LazyLock<Mutex<HashMap<String, Arc<Road>>>> = LazyLock::new(Default::default);
    if let Some(course) = KNOWN.lock().ok()?.get(circuit) {
        return Some(course.clone());
    }
    let course = Arc::new(Road::new(&Track::named(circuit).ok()?));
    KNOWN.lock().ok()?.insert(circuit.into(), course.clone());
    Some(course)
}

const SEASONAL: &str = "season ";

pub fn noted(circuit: &str, season: bool) -> String {
    if season { format!("{SEASONAL}{circuit}") } else { circuit.into() }
}

type Study = (String, bool);

fn studied(circuit: &str, fitted: bool) -> bool {
    static KNOWN: LazyLock<Mutex<HashMap<Study, bool>>> = LazyLock::new(Default::default);
    let known = || KNOWN.lock().unwrap_or_else(|broken| broken.into_inner());
    let study = (circuit.to_string(), fitted);
    if let Some(done) = known().get(&study) {
        return *done;
    }
    known().insert(study.clone(), false);
    crate::host::thread::spawn(move || {
        let _ = std::panic::catch_unwind(|| {
            let Some(course) = survey(&study.0) else { return };
            if !fitted {
                fit(&course, &Kit::default(), 0);
            }
        });
        known().insert(study, true);
    });
    false
}

fn turned(at: usize, count: usize, by: i32) -> usize {
    (at as i32 + by).rem_euclid(count as i32) as usize
}

fn stepped(value: usize, by: i32, (low, high): (usize, usize)) -> usize {
    (value as i32 + by).clamp(low as i32, high as i32) as usize
}

impl Menu {
    pub fn new(settings: Settings) -> Menu {
        Menu { mode: Mode::Race, pages: vec![(Page::Main, 0)], ..Menu::driving(settings, Mode::Race) }
    }

    pub fn driving(settings: Settings, mode: Mode) -> Menu {
        Menu { settings, mode, pages: Vec::new(), aside: Vec::new(), sure: None, finished: false, notebook: Default::default(), leaf: 0, refitted: None, watchable: false, weighed: false, advice: None, urged: None, slower: None, outlook: None, matched: None, kind: 0, shelves: Default::default(), pack: 0, asking: None, said: None, terms: None, season: None, ready: false, seat: None, stood: None, renewed: false, bench: None, wishes: Vec::new(), heard: 0, since: None, trying: false, shift: None, growth: [0; POWERS], bold: false, versions: [0; AREAS], tests: None, studying: false, table: Table::Order, quest: Quest::default() }
    }

    pub fn seat(&self) -> (usize, usize) {
        self.seat.filter(|_| self.is_in_season() || !self.is_open() && self.mode == Mode::Season).unwrap_or((self.settings.team, self.settings.driver))
    }

    fn is_in_season(&self) -> bool {
        self.pages.iter().any(|(page, _)| *page == Page::Season) || self.is_paused() && self.mode == Mode::Season
    }

    pub fn depth(&self) -> usize {
        self.pages.len()
    }

    pub fn page(&self) -> Option<Page> {
        self.pages.last().map(|(page, _)| *page)
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn heading(&self) -> Mode {
        let holds = |wanted: Page| self.pages.iter().any(|(page, _)| *page == wanted);
        match () {
            _ if self.is_paused() || !self.is_open() => self.mode,
            _ if self.is_in_season() => Mode::Season,
            _ if holds(Page::Prepare) => Mode::Ranked,
            _ if holds(Page::Free) => Mode::Free,
            _ => Mode::Race,
        }
    }

    pub fn is_open(&self) -> bool {
        !self.pages.is_empty()
    }

    pub fn is_staged(&self) -> bool {
        self.is_open() && (!self.is_paused() || self.page() == Some(Page::Garage))
    }

    pub fn is_midrace(&self) -> bool {
        self.mode != Mode::Free && self.pages.first().is_some_and(|(page, _)| *page == Page::Pause)
    }

    pub fn is_halted(&self) -> bool {
        self.pages.first().is_some_and(|(page, _)| *page == Page::Pause)
    }

    pub fn is_paused(&self) -> bool {
        self.pages.first().is_some_and(|(page, _)| matches!(page, Page::Pause | Page::Result))
    }

    fn rows(&self, page: Page) -> &'static [Item] {
        if page == Page::Main && self.renewed { &MAIN_RENEWED } else { page.items(self.mode) }
    }

    pub fn offer_renewal(&mut self) {
        let item = self.pages.first().map(|(page, at)| self.rows(*page)[*at]);
        self.renewed = true;
        if let (Some(item), Some((page, _))) = (item, self.pages.first().copied()) {
            self.pages[0].1 = self.rows(page).iter().position(|known| *known == item).unwrap_or(0);
        }
        self.tell("새 버전을 다 받았습니다. 메인 메뉴의 \"새 버전으로 바꾸기\"를 누르면 바로 바뀝니다.".into());
    }

    pub fn items(&self) -> &'static [Item] {
        self.page().map_or(&[], |page| self.rows(page))
    }

    pub fn item(&self) -> Option<Item> {
        self.pages.last().map(|(page, at)| self.rows(*page)[*at])
    }

    pub fn open(&mut self, page: Page) {
        if page == Page::Result {
            self.table = Table::Order;
        }
        match page {
            Page::Main | Page::Pause | Page::Result => self.pages = vec![(page, 0)],
            _ => self.pages.push((page, 0)),
        }
        if matches!(page, Page::Garage | Page::Prepare) {
            (self.since, self.trying, self.outlook, self.shift, self.leaf) = (None, false, None, None, 0);
            self.consult();
        }
    }

    pub fn kind(&self) -> Kind {
        Kind::ALL[self.kind]
    }

    pub fn goods(&self) -> Option<&'static Goods> {
        catalogue().of(self.kind()).nth(self.shelves[self.kind])
    }

    pub fn pack(&self) -> &'static Pack {
        &catalogue().packs[self.pack]
    }

    pub fn trying(&self, worn: &Dress) -> Dress {
        let mut dress = worn.clone();
        if let Some(goods) = self.goods().filter(|_| matches!(self.page(), Some(Page::Shop | Page::Confirm))) {
            dress.put(goods);
        }
        dress
    }

    pub fn reveal(&mut self, circuit: &str, level: f32) {
        let laps = survey(circuit).map_or(self.settings.laps, |road| ranked_laps(&Arc::new(road.ladder(&Tune::default()))));
        self.matched = Some(Match { circuit: circuit.into(), left: PREPARING, level, day: Some(Day::dry(level, laps)) });
        self.mode = Mode::Ranked;
        self.open(Page::Main);
        self.open(Page::Prepare);
    }

    pub fn aim(&mut self, quest: Quest) {
        self.quest = quest;
    }

    pub fn quest(&self) -> Quest {
        self.quest
    }

    pub fn teach(&mut self, number: usize) {
        self.matched = Some(Match { circuit: Lesson::new(number).plan().circuit.into(), left: PREPARING, level: 0.0, day: None });
        self.mode = Mode::School(number);
        self.pages.clear();
    }

    pub fn follow(&mut self, season: Option<&Championship>) {
        self.season = season.and_then(Championship::next).map(String::from);
        self.seat = season.map(|season| (season.team, season.driver));
        self.terms = season.map(|season| season.terms);
        self.growth = season.map_or([0; POWERS], |season| season.growth.powers());
        self.tests = season.map(Championship::tests_left);
        self.ready = season.is_some_and(|season| !season.is_over() && season.growth.is_ready());
    }

    pub fn found(&self) -> Championship {
        let (team, driver) = self.seat();
        let chosen = &self.settings;
        Championship::new(team, driver, chosen.cars, chosen.rounds, Terms { level: chosen.level, share: chosen.distance })
    }

    pub fn show_season(&mut self) {
        self.open(Page::Main);
        self.point(Item::Season);
        let Some(circuit) = self.season.clone() else {
            self.matched = None;
            return self.open(Page::Founding);
        };
        self.matched = Some(Match { circuit, left: PREPARING, level: 0.0, day: None });
        self.mode = Mode::Season;
        self.open(Page::Season);
        self.point(Item::Go);
    }

    pub fn left(&self) -> Option<f32> {
        self.matched.as_ref().filter(|_| self.page() == Some(Page::Prepare)).map(|found| found.left)
    }

    pub fn hire(&mut self, bench: Arc<Bench>) {
        self.bench = Some(bench);
    }

    pub fn is_comparing(&self) -> bool {
        self.table == Table::Laps
    }

    pub fn table(&self) -> Table {
        self.table
    }

    pub fn progress(&self) -> Option<(usize, usize)> {
        let (bench, circuit) = (self.bench.as_ref()?, &self.circuit().id);
        if self.studying {
            return Some((0, 1));
        }
        let done = self.wishes.iter().filter(|(setup, day)| bench.has_tried(circuit, setup, day)).count();
        (done < self.wishes.len()).then_some((done, self.wishes.len()))
    }

    fn listen(&mut self) {
        if self.studying {
            return self.consult();
        }
        let tried = self.bench.as_ref().map_or(0, |bench| bench.tried());
        if tried != self.heard && matches!(self.page(), Some(Page::Garage | Page::Prepare)) {
            self.heard = tried;
            self.weigh();
        }
    }

    fn ranked(&self) -> Option<Day> {
        self.matched.as_ref().and_then(|found| found.day)
    }

    fn level(&self) -> f32 {
        if let Some(found) = self.matched.as_ref().filter(|found| found.day.is_some()) {
            return found.level;
        }
        self.terms.filter(|_| self.is_in_season()).map_or(self.settings.level, |terms| terms.level)
    }

    fn tested(&self) -> f32 {
        tested(self.level(), self.settings.aids.auto)
    }

    pub fn day(&self) -> Day {
        if let Some(day) = self.ranked() {
            return Day { level: self.tested(), ..day };
        }
        let settings = &self.settings;
        let water = if settings.weather == Sky::Rain && !self.is_in_season() { Weather::sample(Sky::Rain).water(0.0) } else { 0.0 };
        let laps = self.terms.filter(|_| self.is_in_season()).map_or(settings.laps, |terms| terms.laps(self.circuit().laps));
        let growth = if self.is_in_season() { self.growth } else { [0; POWERS] };
        Day { level: self.tested(), laps, water, growth }
    }

    pub fn proving(&self) -> &'static str {
        if self.day().water > 0.0 { "비에 젖은 빈 트랙" } else { "빈 트랙" }
    }

    pub fn odds(&self) -> f32 {
        match self.settings.weather {
            _ if self.ranked().is_some() => chance(&self.circuit().id),
            _ if self.is_in_season() => chance(&self.circuit().id),
            Sky::Forecast => chance(&self.circuit().id),
            Sky::Rain | Sky::Changing => 1.0,
            Sky::Dry => 0.0,
        }
    }

    pub fn may_turn(&self) -> bool {
        self.settings.weather == Sky::Changing && self.ranked().is_none() && !self.is_in_season()
    }

    fn wet(&self) -> Option<Day> {
        (self.odds() >= UNLIKELY && self.day().water == 0.0).then(|| Day { water: Weather::sample(Sky::Rain).water(0.0), ..self.day() })
    }

    fn notes(&self) -> String {
        noted(&self.circuit().id, self.is_in_season())
    }

    pub fn driven(&self) -> &[Setup] {
        self.settings.driven.get(&self.notes()).map_or(&[], |driven| driven)
    }

    pub fn tests_left(&self) -> Option<u32> {
        self.tests.filter(|_| self.is_in_season() && self.pages.first().is_none_or(|(page, _)| *page != Page::Result))
    }

    pub fn version(&self, area: usize) -> usize {
        self.versions[area]
    }

    pub fn is_bold(&self) -> bool {
        self.bold
    }

    pub fn shift(&self) -> Option<&(Setup, Setup, Shift)> {
        self.shift.as_ref().filter(|_| !self.trying)
    }

    pub fn is_comparable(&self) -> bool {
        self.page() == Some(Page::Garage) && self.shift().is_some_and(|(own, ..)| own == self.settings.setup())
    }

    pub fn step_aside(&mut self) {
        self.aside = std::mem::take(&mut self.pages);
    }

    pub fn step_back(&mut self) {
        self.pages = std::mem::take(&mut self.aside);
    }

    pub fn is_trying(&self) -> bool {
        self.trying
    }

    pub fn urge(&mut self, change: Option<Change>, slower: Option<(String, Lost)>) {
        (self.urged, self.slower) = (change, slower);
    }

    fn heed(&mut self) -> Option<Act> {
        let own = *self.settings.setup();
        let next = self.advice.as_ref().and_then(|advice| advice.step).map(|step| step.change.on(own)).or(self.together());
        let Some(next) = next else {
            self.tell(if self.advice.is_none() || self.progress().is_some() { "엔지니어가 아직 계산하고 있습니다. 잠시 뒤에 다시 눌러 주세요." } else { "엔지니어도 이 세팅에서 더 고칠 한 가지를 찾지 못했습니다." }.into());
            return None;
        };
        let racing = self.is_midrace();
        if !racing && self.tests_left() == Some(0) {
            self.tell("이번 그랑프리의 시험 주행을 모두 썼습니다. 이제 직접 골라야 합니다.".into());
            return None;
        }
        *self.settings.setup_mut() = next;
        self.weigh_against(own);
        if racing {
            return None;
        }
        if self.driven().contains(self.settings.setup()) {
            self.tell("엔지니어 말대로 바꿨습니다. 이미 시험해 본 세팅입니다.".into());
            return None;
        }
        self.try_out()
    }

    pub fn together(&self) -> Option<Setup> {
        let (own, right) = self.outlook?;
        let advice = self.advice.as_ref().filter(|advice| advice.step.is_none() && self.progress().is_none())?;
        (own.race() - right.race() > SETTLED && advice.setup != *self.settings.setup()).then_some(advice.setup)
    }

    fn nearest(&self, setup: &Setup) -> Option<Setup> {
        self.driven().iter().rev().min_by_key(|driven| driven.unlike(setup)).copied()
    }

    pub fn races(&self) -> &[Past] {
        self.notebook.get(&self.circuit().id).map_or(&[], |races| races)
    }

    pub fn leaf(&self) -> usize {
        self.leaf.min(self.races().len().saturating_sub(1))
    }

    pub fn proved(&self, setup: &Setup) -> Option<Forecast> {
        self.bench.as_ref().filter(|_| self.driven().contains(setup) || self.races().iter().any(|past| past.setup == *setup))?.told(&self.circuit().id, setup, &self.day())
    }

    pub fn turn_to(&mut self, leaf: usize) {
        if self.leaf() == leaf {
            self.refit();
        } else {
            self.leaf = leaf;
        }
    }

    fn refit(&mut self) {
        let Some(past) = self.races().get(self.leaf()).copied() else {
            return self.tell("이 서킷에서 레이스를 마치면 그때 세팅과 기록이 여기에 남습니다.".into());
        };
        let was = *self.settings.setup();
        let slot = self.settings.slot;
        let undone = self.refitted.take().filter(|(at, _, now)| *at == slot && *now == was && past.setup == was).map(|(_, before, _)| before);
        if past.setup == was && undone.is_none() {
            return self.tell("지금 세팅과 같습니다.".into());
        }
        *self.settings.setup_mut() = undone.unwrap_or(past.setup);
        self.weigh_against(was);
        let when = if self.is_midrace() { " 다음 레이스부터 적용됩니다." } else { "" };
        if undone.is_some() {
            return self.tell(format!("바꾸기 전 세팅으로 되돌렸습니다.{when}"));
        }
        self.refitted = Some((slot, was, past.setup));
        self.tell(format!("{}번 세팅을 바꿨습니다.{when} 한 번 더 누르면 되돌립니다.", slot + 1));
    }

    fn try_out(&mut self) -> Option<Act> {
        let setup = *self.settings.setup();
        if self.is_comparable() {
            return Some(Act::Pair);
        }
        if self.driven().contains(&setup) {
            self.tell("이미 시험한 세팅입니다. 부품이나 조정을 바꾸고 다시 달려 보세요.".into());
            return None;
        }
        if self.tests_left() == Some(0) {
            self.tell("이번 그랑프리의 시험 주행을 모두 썼습니다. 남은 것은 짐작으로 골라야 합니다.".into());
            return None;
        }
        self.since = self.nearest(&setup);
        let notes = self.notes();
        self.settings.know(&notes, setup);
        self.trying = true;
        self.tell(format!("{}에서 시험 주행하고 있습니다.", self.proving()));
        self.consult();
        self.tests_left().map(|_| Act::Trial)
    }

    pub fn shelter(&self) -> Option<Shelter> {
        self.bench.as_ref().filter(|_| self.may_turn() || self.wet().is_some())?;
        crate::testing::shelter(&self.circuit().id, &self.day())
    }

    pub fn stops(&self) -> Option<Vec<(Compound, u32)>> {
        let start = Compound::EVERY[self.settings.tyre.min(TYRES - 1)];
        let day = self.day();
        if start.is_grooved() || day.water > 0.0 || self.may_turn() || self.bench.is_none() {
            return None;
        }
        let stops = crate::testing::stops(&self.circuit().id, &day, self.settings.setup(), start)?;
        let ends = stops.iter().map(|(lap, _)| *lap).chain([day.laps]);
        let begins = std::iter::once(0).chain(stops.iter().map(|(lap, _)| *lap));
        let worn = std::iter::once(start).chain(stops.iter().map(|(_, next)| *next));
        Some(worn.zip(begins.zip(ends)).map(|(tyre, (from, to))| (tyre, to - from)).collect())
    }

    pub fn sheet(&self) -> Sheet {
        let (bench, circuit, day) = (self.bench.as_ref(), &self.circuit().id, self.day());
        let told = |setup: &Setup, day: &Day| bench.and_then(|bench| bench.told(circuit, setup, day));
        let own = *self.settings.setup();
        let known = |setup: &Setup| told(setup, &day).or(self.outlook.filter(|_| *setup == own).map(|(own, _)| own));
        let best = self.recent().filter_map(|setup| Some((setup, known(&setup)?))).min_by(|a, b| a.1.race().total_cmp(&b.1.race()));
        let wet = |setup: Option<Setup>| self.wet().zip(setup).and_then(|(day, setup)| told(&setup, &day)).map(|told| told.race());
        let mine = Some(own).filter(|own| self.driven().contains(own));
        Sheet { own: mine.and_then(|own| known(&own)), best: best.map(|(_, told)| told), wet: [wet(mine), wet(best.map(|(setup, _)| setup))], odds: self.odds() }
    }

    fn recent(&self) -> impl Iterator<Item = Setup> + '_ {
        self.driven().iter().rev().take(RECENT).copied()
    }

    fn choices(&self) -> Option<(usize, [Option<Setup>; 3])> {
        let own = *self.settings.setup();
        let item = self.item()?;
        if let Some(part) = [Item::Aero, Item::Gearbox, Item::Suspension, Item::Energy].into_iter().position(|known| known == item) {
            return Some((own.get(part), std::array::from_fn(|choice| Some(Change::Part(part, choice).on(own)))));
        }
        let (value, change): (f32, fn(f32) -> Change) = match item {
            Item::Wing => (own.wing, Change::Wing),
            Item::Ratio => (own.ratio, Change::Ratio),
            Item::Balance => (own.balance, Change::Balance),
            Item::Height => (own.height, Change::Height),
            Item::Pressure => (own.pressure, Change::Pressure),
            _ => return None,
        };
        Some((1, [-TRIM, 0.0, TRIM].map(|by| Some(value + by).filter(|value| value.abs() <= 1.0).map(|value| change(value).on(own)))))
    }

    pub fn advance(&mut self, dt: f32) -> Option<Act> {
        self.listen();
        self.left()?;
        let found = self.matched.as_mut()?;
        found.left -= dt;
        if found.left > 0.0 { None } else { self.close(Act::Start(Mode::Ranked)) }
    }

    pub fn circuit(&self) -> &'static Circuit {
        let chosen = self.matched.as_ref().map_or(&self.settings.circuit, |found| &found.circuit);
        circuits().iter().find(|c| c.id == *chosen).unwrap_or(&circuits()[0])
    }

    pub fn hour(&self) -> &str {
        match &self.matched {
            Some(found) => race_hour(&found.circuit),
            None => &self.settings.time,
        }
    }

    pub fn advice(&self) -> Option<&Advice> {
        self.advice.as_ref()
    }

    pub fn outlook(&self) -> Option<(Forecast, Forecast)> {
        self.outlook
    }

    pub fn options(&self) -> Option<(usize, [Option<Choice>; 3])> {
        let bench = self.bench.as_ref().filter(|_| self.page() == Some(Page::Garage))?;
        let (own, choices) = self.choices()?;
        let (circuit, day) = (&self.circuit().id, self.day());
        let now = bench.told(circuit, self.settings.setup(), &day);
        let guessed = |setup: Setup| Some(guess(circuit, &setup, self.driven(), bench.told(circuit, &setup, &day)?, now?));
        Some((own, choices.map(|setup| setup.map(|setup| Choice { setup, guess: guessed(setup) }))))
    }

    fn consult(&mut self) {
        let fitted = self.page() == Some(Page::Prepare);
        let shown = matches!(self.page(), Some(Page::Garage | Page::Prepare));
        self.studying = shown && self.bench.is_some() && !studied(&self.circuit().id, fitted);
        if self.studying {
            (self.advice, self.outlook) = (None, None);
            return;
        }
        if !shown && self.bench.is_some() {
            return;
        }
        let (kit, slot) = (&self.settings.kit, self.settings.slot);
        let right = proven_at(&self.circuit().id, self.level());
        self.advice = survey(&self.circuit().id).map(|course| if fitted { advise(&course, kit) } else { fit(&course, kit, slot) });
        if let (Some(advice), Some(right)) = (&mut self.advice, right.filter(|_| !fitted)) {
            advice.setup = right;
        }
        self.outlook = self.outlook.filter(|_| self.since.is_some());
        self.weigh();
    }

    fn weigh(&mut self) {
        let course = survey(&self.circuit().id);
        let (level, day) = (self.tested(), self.day());
        let fitted = self.page() == Some(Page::Prepare);
        let own = *self.settings.setup();
        let slower = self.slower.as_ref().filter(|(circuit, _)| !fitted && *circuit == self.circuit().id).map(|(_, lost)| *lost);
        let recent: Vec<Setup> = if fitted { Vec::new() } else { self.recent().collect() };
        let nudged: Vec<Setup> = if fitted { Vec::new() } else { [-TRIM, TRIM].into_iter().flat_map(|by| [Change::Wing(own.wing + by), Change::Ratio(own.ratio + by), Change::Balance(own.balance + by), Change::Height(own.height + by), Change::Pressure(own.pressure + by)]).map(|change| change.on(own)).filter(|setup| setup.sane() == *setup).collect() };
        let rainy: Vec<(Setup, Day)> = self.wet().filter(|_| !fitted).map_or(Vec::new(), |day| recent.iter().filter(|setup| **setup == own).chain(&recent).map(|setup| (*setup, day)).collect());
        if let (Some(bench), Some(_), Some(advice)) = (self.bench.clone(), &course, &mut self.advice) {
            let circuit = &self.matched.as_ref().map_or(&self.settings.circuit, |found| &found.circuit).clone();
            let base = if fitted { advice.setup } else { own };
            let nearby: Vec<Setup> = changes(&base).into_iter().map(|change| change.on(base)).collect();
            let others: Vec<(usize, Setup)> = if fitted { choices(&self.settings.kit) } else { nearby.iter().map(|setup| (advice.pick, *setup)).collect() };
            self.wishes = [own, advice.setup].into_iter().chain(self.since).chain(others.iter().map(|other| other.1)).chain(nearby.iter().copied()).chain(recent).chain(nudged).map(|setup| (setup, day)).chain(rainy).collect();
            let raced: Vec<(Setup, Day)> = self.notebook.get(circuit).filter(|_| !fitted).map_or(Vec::new(), |races| races.iter().map(|past| (past.setup, day)).collect());
            bench.want_each(circuit, self.wishes.iter().chain(&raced).copied());
            let lap = |setup: &Setup| bench.told(circuit, setup, &day).map(|told| told.race());
            let best = Some(advice.setup).filter(|_| !fitted).into_iter().chain([own]).chain(others.iter().map(|other| other.1)).filter_map(|setup| Some((setup, lap(&setup)?))).min_by(|a, b| a.1.total_cmp(&b.1));
            let done = others.iter().all(|(_, setup)| bench.has_tried(circuit, setup, &day));
            let mut around = nearby;
            if let Some((setup, _)) = best.filter(|_| done) {
                advice.pick = others.iter().find(|other| other.1 == setup).map_or(advice.pick, |other| other.0);
                advice.setup = setup;
                if fitted && setup == own {
                    around = changes(&own).into_iter().map(|change| change.on(own)).collect();
                    self.wishes.extend(around.iter().map(|setup| (*setup, day)));
                    bench.want_each(circuit, self.wishes.iter().copied());
                }
            }
            if let (Some(mine), Some(right)) = (bench.told(circuit, &own, &day), bench.told(circuit, &advice.setup, &day)) {
                advice.step = if (!fitted || own == advice.setup) && around.iter().all(|setup| bench.has_tried(circuit, setup, &day)) { chosen(bench.steps(circuit, &own, &day), slower) } else { None };
                self.outlook = Some((mine, right));
                let since = self.since.filter(|since| bench.told(circuit, since, &day).is_some() || !bench.has_tried(circuit, since, &day));
                let before = since.and_then(|since| bench.told(circuit, &since, &day));
                if since.is_none() || before.is_some() {
                    self.report(before);
                }
                return;
            }
            if [own, advice.setup].iter().all(|setup| lap(setup).is_some() || !bench.has_tried(circuit, setup, &day)) {
                advice.step = None;
                return;
            }
        }
        self.outlook = course.zip(self.advice.as_mut()).map(|(course, advice)| {
            advice.step = step(&course, &own, level).filter(|_| fitted == (advice.setup == own));
            outlook(&course, &own, &advice.setup, level)
        });
        let before = self.since.zip(survey(&self.circuit().id)).map(|(since, course)| course.forecast(&since.tune(), level));
        self.report(before);
    }

    fn report(&mut self, before: Option<Forecast>) {
        if std::mem::take(&mut self.trying) {
            let own = *self.settings.setup();
            self.shift = self.since.zip(self.bench.as_ref()).and_then(|(since, bench)| Some((own, since, bench.shift(&self.circuit().id, &own, &since, &self.day())?)));
            match before {
                Some(_) => self.compare(before),
                None => self.tell("첫 시험 주행 기록이 나왔습니다. 하나씩 바꿔 달리며 견주어 보세요.".into()),
            }
        } else if self.since.is_some() {
            self.compare(before);
        }
        self.since = None;
    }

    fn weigh_against(&mut self, was: Setup) {
        if self.page() == Some(Page::Garage) {
            (self.since, self.trying) = (None, false);
            if self.is_midrace() {
                self.tell("다음 레이스부터 적용됩니다.".into());
            }
            return self.consult();
        }
        self.since = Some(self.since.unwrap_or(was));
        if self.bench.is_some() {
            self.tell(format!("{}에서 시험 주행하고 있습니다.", self.proving()));
        }
        self.consult();
    }

    fn compare(&mut self, before: Option<Forecast>) {
        let Some((before, (after, _))) = before.zip(self.outlook) else { return };
        let driven = self.page() == Some(Page::Garage);
        let (lap, top) = (((after.lap - before.lap) * 100.0).round() / 100.0, ((after.top - before.top) * 3.6).round());
        let words = |value: f32| match (value > 0.0, driven) {
            (true, true) => "느려졌습니다",
            (false, true) => "빨라졌습니다",
            (true, false) => "느려집니다",
            (false, false) => "빨라집니다",
        };
        let faster = match top {
            0.0 => String::new(),
            top => format!(" 최고 속도는 {:.0}km/h {}.", top.abs(), words(-top)),
        };
        let race = ((after.race() - before.race()) * 100.0).round() / 100.0;
        let faster = if (race - lap).abs() < 0.015 { faster } else { format!("{faster} 타이어까지 보면 레이스 평균은 {}", if race == 0.0 { "그대로입니다.".into() } else { format!("{:.2}초 {}.", race.abs(), words(race)) }) };
        let previous = self.driven().iter().rev().nth(1).copied();
        let from = match (driven, previous == self.since) {
            (true, true) => "지난 시험보다 ",
            (true, false) => "가장 비슷한 시험보다 ",
            _ => "",
        };
        self.tell(match lap {
            0.0 => format!("{from}한 바퀴 기록은 그대로입니다.{faster}"),
            lap => format!("{from}한 바퀴가 {:.2}초 {}.{faster}", lap.abs(), words(lap)),
        });
        self.weighed = driven && self.shift.is_some();
    }

    pub fn pause(&mut self) {
        self.open(Page::Pause);
    }

    pub fn point(&mut self, item: Item) {
        let row = self.items().iter().position(|known| *known == item);
        if let (Some(row), Some((_, at))) = (row, self.pages.last_mut()) {
            *at = row;
        }
    }

    pub fn asking(&self) -> Option<Action> {
        self.asking
    }

    pub fn suggest(&mut self, level: f32) {
        self.settings.level = ((level / STEP).round() * STEP).clamp(0.0, HARDEST);
        self.tell(format!("연습 기록에 맞춰 상대 실력을 {:.0}으로 맞췄습니다.", self.settings.level));
    }

    pub fn is_weighed(&self) -> bool {
        self.weighed
    }

    pub fn tell(&mut self, words: String) {
        (self.said, self.weighed) = (Some(words), false);
    }

    pub fn said(&self) -> Option<&str> {
        self.said.as_deref()
    }

    pub fn type_key(&mut self, code: KeyCode) -> bool {
        let Some(action) = self.asking else { return false };
        if code == KeyCode::Escape {
            self.asking = None;
            return true;
        }
        let name = key_name(code).map_or_else(|| format!("{code:?}").trim_start_matches("Key").to_string(), String::from);
        self.said = match self.settings.keys.bind(action, code) {
            Bound::Refused => {
                self.said = Some(format!("{name} 키는 다른 곳에 쓰여 고를 수 없습니다. 다른 키를 누르세요."));
                return true;
            }
            Bound::Swapped(other) => Some(format!("{name} 키가 겹쳐서 '{}' 키와 서로 바꿨습니다.", action_name(other))),
            Bound::Set => None,
        };
        self.asking = None;
        true
    }

    pub fn turns(&self, press: Press) -> bool {
        let mut ahead = self.clone();
        let act = ahead.press(press);
        matches!(act, Some(Act::Match | Act::Found)) || (ahead.page() != self.page() && act != Some(Act::Resume))
    }

    pub fn press(&mut self, press: Press) -> Option<Act> {
        let item = self.item()?;
        (self.asking, self.said) = (None, None);
        let sure = self.sure.take();
        match press {
            Press::Up => self.travel(-1),
            Press::Down => self.travel(1),
            Press::Left => self.change(item, -1),
            Press::Right => self.change(item, 1),
            Press::Accept if self.is_costly(item) && sure != Some(item) => self.warn(item),
            Press::Accept => return self.accept(item),
            Press::Back => return self.back(),
        }
        None
    }

    fn is_costly(&self, item: Item) -> bool {
        if self.page() == Some(Page::Founding) {
            return item == Item::Go && self.season.is_some();
        }
        self.page() == Some(Page::Pause) && !self.finished && matches!(self.mode, Mode::Season | Mode::Ranked) && matches!(item, Item::Leave | Item::Restart)
    }

    fn warn(&mut self, item: Item) {
        self.sure = Some(item);
        self.tell(match (self.mode, item) {
            (_, Item::Go) => "한 번 더 누르면 진행 중인 시즌을 버리고 새로 시작합니다.",
            (Mode::Ranked, _) => "한 번 더 누르면 꼴찌로 기록하고 나갑니다.",
            (_, Item::Restart) => "한 번 더 누르면 처음부터 다시 시작합니다. 남은 횟수가 하나 줄어듭니다.",
            _ => "한 번 더 누르면 나갑니다. 다시 시작한 것으로 셉니다.",
        }.into());
    }

    fn travel(&mut self, by: i32) {
        let count = self.items().len();
        if let Some((_, at)) = self.pages.last_mut() {
            *at = turned(*at, count, by);
        }
    }

    fn back(&mut self) -> Option<Act> {
        match self.page()? {
            Page::Main => self.point(Item::Quit),
            Page::Pause | Page::Result => return self.close(Act::Resume),
            page => {
                if matches!(page, Page::Prepare | Page::Season) {
                    self.matched = None;
                }
                if page == Page::Founding && self.is_in_season() {
                    self.seat = self.stood;
                }
                self.pages.pop();
                if self.pages.is_empty() {
                    self.open(Page::Main);
                }
            }
        }
        None
    }

    pub fn shut(&mut self) {
        self.pages.clear();
    }

    fn close(&mut self, act: Act) -> Option<Act> {
        self.pages.clear();
        Some(act)
    }

    fn accept(&mut self, item: Item) -> Option<Act> {
        match item {
            Item::Next => match self.quest {
                Quest::Lesson(number) => {
                    self.teach(number);
                    return self.close(Act::Start(self.mode));
                }
                Quest::Found | Quest::Round => self.show_season(),
            },
            Item::Race => self.open(Page::Race),
            Item::Free => self.open(Page::Free),
            Item::Season => {
                let over = self.page() == Some(Page::Result);
                self.show_season();
                if over && self.ready {
                    self.point(Item::Develop);
                }
                return over.then_some(Act::Leave);
            }
            Item::Fresh => {
                self.stood = self.seat;
                self.open(Page::Founding);
            }
            Item::Develop => self.open(Page::Develop),
            Item::Area(area) => return Some(Act::Develop(area, self.bold, self.versions[area])),
            Item::Replay => return Some(Act::Replay),
            Item::Compare if self.watchable => return Some(Act::Pair),
            Item::Settings => self.open(Page::Settings),
            Item::Change => self.open(if self.mode == Mode::Free { Page::Free } else { Page::Race }),
            Item::Back => return self.back(),
            Item::Renew => return Some(Act::Renew),
            Item::Quit => return Some(Act::Quit),
            Item::Resume => return self.close(Act::Resume),
            Item::Restart | Item::Again => return self.close(Act::Restart),
            Item::Garage => {
                let urged = self.urged.filter(|_| self.page() == Some(Page::Result));
                self.open(Page::Garage);
                if let Some(change) = urged {
                    self.point(Item::of(change));
                }
            }
            Item::Sound => self.open(Page::Sound),
            Item::Aids => self.open(Page::Aids),
            Item::Records => self.open(Page::Records),
            Item::Past => self.refit(),
            Item::Trial => return self.try_out(),
            Item::Advise if self.page() == Some(Page::Garage) => return self.heed(),
            Item::Advise => {
                let was = *self.settings.setup();
                match self.advice.as_ref().map(|advice| (advice.pick, advice.setup, advice.step)) {
                    Some((pick, setup, _)) if setup != was => self.settings.slot = pick,
                    Some((_, _, Some(step))) => *self.settings.setup_mut() = step.change.on(was),
                    _ => {
                        self.tell(if self.advice.is_none() || self.progress().is_some() { "엔지니어가 아직 계산하고 있습니다. 잠시 뒤에 다시 눌러 주세요." } else { "엔지니어도 이 세팅에서 더 고칠 한 가지를 찾지 못했습니다." }.into());
                        return None;
                    }
                }
                self.weigh_against(was);
            }
            Item::Ranked => return Some(Act::Match),
            Item::School => self.open(Page::School),
            Item::Lesson(number) => {
                self.teach(number);
                return self.close(Act::Start(self.mode));
            }
            Item::Keys => self.open(Page::Keys),
            Item::Pads => self.open(Page::Pads),
            Item::Key(action) => self.asking = Some(action),
            Item::Usual => self.settings.keys = Keys::default(),
            Item::Shop => self.open(Page::Shop),
            Item::Credits => self.open(Page::Credits),
            Item::Deal => return self.goods().map(|goods| Act::Deal(&goods.id)),
            Item::Pay => {
                self.back();
                return self.goods().map(|goods| Act::Buy(&goods.id));
            }
            Item::Order => return Some(Act::Order(&self.pack().id)),
            Item::Kind | Item::Goods => self.point(Item::Deal),
            Item::Pack => self.point(Item::Order),
            Item::Ready => return self.close(Act::Start(Mode::Ranked)),
            Item::Leave => {
                self.matched = None;
                self.open(Page::Main);
                return Some(Act::Leave);
            }
            Item::Go if self.page() == Some(Page::Founding) => return Some(Act::Found),
            Item::Go if self.page() == Some(Page::Season) => return self.close(Act::Start(Mode::Season)),
            Item::Go => {
                self.matched = None;
                self.mode = if self.page() == Some(Page::Free) { Mode::Free } else { Mode::Race };
                return self.close(Act::Start(self.mode));
            }
            item if item.is_option() => self.change(item, 1),
            _ => self.point(Item::Go),
        }
        None
    }

    fn change(&mut self, item: Item, by: i32) {
        match item {
            Item::Kind => self.kind = turned(self.kind, Kind::ALL.len(), by),
            Item::Goods => self.shelves[self.kind] = turned(self.shelves[self.kind], catalogue().of(self.kind()).count(), by),
            Item::Pack => self.pack = turned(self.pack, catalogue().packs.len(), by),
            Item::Team | Item::Driver if self.is_in_season() => {
                let (team, driver) = self.seat();
                self.seat = Some(if item == Item::Team { (turned(team, TEAMS, by), driver) } else { (team, turned(driver, 2, by)) });
                return;
            }
            _ => {}
        }
        if item == Item::Past {
            self.leaf = turned(self.leaf(), self.races().len().max(1), by);
            return;
        }
        let longest = self.circuit().laps;
        let was = *self.settings.setup();
        let chosen = &mut self.settings;
        let louder = |value: &mut u32| *value = stepped(*value as usize, by * STEP as i32, (0, LOUDEST as usize)) as u32;
        let part = |value: &mut usize| *value = turned(*value, 3, by);
        let trim = |value: &mut f32| *value = (*value + by as f32 * TRIM).clamp(-1.0, 1.0);
        match item {
            Item::Circuit => {
                let at = circuits().iter().position(|c| c.id == chosen.circuit).unwrap_or(0);
                let next = &circuits()[turned(at, circuits().len(), by)];
                chosen.circuit = next.id.clone();
                chosen.laps = chosen.laps.min(next.laps);
                chosen.time = race_hour(&next.id).into();
            }
            Item::Team => chosen.team = turned(chosen.team, TEAMS, by),
            Item::Driver => chosen.driver = turned(chosen.driver, 2, by),
            Item::Tyre => chosen.tyre = turned(chosen.tyre, TYRES, by),
            Item::Level => chosen.level = level_after(chosen.level, by),
            Item::Cars => chosen.cars = stepped(chosen.cars, by, CARS),
            Item::Laps => chosen.laps = stepped(chosen.laps as usize, by, (1, longest as usize)) as u32,
            Item::Time => {
                let all = hours();
                let at = all.iter().position(|t| t.name == chosen.time).unwrap_or(0);
                chosen.time = all[turned(at, all.len(), by)].name.clone();
            }
            Item::Weather => {
                let at = Sky::ALL.iter().position(|sky| *sky == chosen.weather).unwrap_or(0);
                chosen.weather = Sky::ALL[turned(at, Sky::ALL.len(), by)];
            }
            Item::Quality => {
                let at = QUALITIES.iter().position(|q| *q == chosen.quality).unwrap_or(0);
                chosen.quality = QUALITIES[turned(at, QUALITIES.len(), by)].into();
            }
            Item::Volume => louder(&mut chosen.volume),
            Item::Mute => chosen.muted = !chosen.muted,
            Item::Engine => louder(&mut chosen.engine),
            Item::Others => louder(&mut chosen.others),
            Item::Effects => louder(&mut chosen.effects),
            Item::Crowd => louder(&mut chosen.crowd),
            Item::Music => louder(&mut chosen.music),
            Item::Compare => self.table = TABLES[turned(self.table as usize, TABLES.len(), by)],
            Item::Method => self.bold = !self.bold,
            Item::Area(area) => self.versions[area] = turned(self.versions[area], VERSIONS, by),
            Item::Rounds => chosen.rounds = LENGTHS[turned(LENGTHS.iter().position(|known| *known == chosen.rounds).unwrap_or(0), LENGTHS.len(), by)],
            Item::Distance => chosen.distance = SHARES[turned(SHARES.iter().position(|known| *known == chosen.distance).unwrap_or(0), SHARES.len(), by)],
            Item::Qualifying => chosen.qualifying = !chosen.qualifying,
            Item::Slot => chosen.slot = turned(chosen.slot, chosen.kit.setups.len(), by),
            Item::Aero => part(&mut chosen.kit.setups[chosen.slot].aero),
            Item::Gearbox => part(&mut chosen.kit.setups[chosen.slot].gearbox),
            Item::Suspension => part(&mut chosen.kit.setups[chosen.slot].suspension),
            Item::Energy => part(&mut chosen.kit.setups[chosen.slot].energy),
            Item::Wing => trim(&mut chosen.kit.setups[chosen.slot].wing),
            Item::Ratio => trim(&mut chosen.kit.setups[chosen.slot].ratio),
            Item::Balance => trim(&mut chosen.kit.setups[chosen.slot].balance),
            Item::Height => trim(&mut chosen.kit.setups[chosen.slot].height),
            Item::Pressure => trim(&mut chosen.kit.setups[chosen.slot].pressure),
            Item::Preset => {
                let all = PRESETS.map(|(_, aids)| aids());
                let (auto, trust) = (chosen.aids.auto, chosen.aids.trust);
                chosen.aids = match all.iter().position(|aids| chosen.aids.is_like(aids)) {
                    Some(at) => all[turned(at, all.len(), by)],
                    None => all[if by > 0 { 0 } else { all.len() - 1 }],
                };
                (chosen.aids.auto, chosen.aids.trust) = (auto, trust);
            }
            Item::Brake => chosen.aids.brake = !chosen.aids.brake,
            Item::Steer => chosen.aids.steer = !chosen.aids.steer,
            Item::Grip => chosen.aids.grip = !chosen.aids.grip,
            Item::Follow => chosen.follow = !chosen.follow,
            Item::Line => chosen.aids.line = !chosen.aids.line,
            Item::Gears => chosen.aids.gears = !chosen.aids.gears,
            Item::Units => chosen.miles = !chosen.miles,
            Item::Frames => chosen.frames = !chosen.frames,
            Item::Shake => chosen.shake = !chosen.shake,
            Item::Blur => chosen.blur = turned(chosen.blur as usize, BLURS.len(), by) as u32,
            Item::Pits => chosen.aids.pits = !chosen.aids.pits,
            Item::Typed => {
                let next = turned(if chosen.aids.keys { chosen.aids.lead.min(2) as usize + 1 } else { 0 }, 4, by);
                chosen.aids.keys = next > 0;
                chosen.aids.lead = if next > 0 { next as u32 - 1 } else { 1 };
            }
            Item::Auto => chosen.aids.auto = !chosen.aids.auto,
            Item::Opening => chosen.opening = !chosen.opening,
            Item::Pillar => chosen.pillar = turned(chosen.pillar, PILLARS.len(), by),
            Item::Full => chosen.full = !chosen.full,
            Item::Field => chosen.field = stepped(chosen.field as usize, by * FIELD_STEP, FIELDS) as u32,
            Item::Detail => chosen.detail = !chosen.detail,
            Item::Force => chosen.force = (chosen.force as i32 + by * 20).clamp(0, 100) as u32,
            Item::Dead => chosen.dead = (chosen.dead as i32 + by * 5).clamp(0, 40) as u32,
            Item::Curve => chosen.curve = (chosen.curve as i32 + by).clamp(0, 2) as usize,
            Item::Flipped => chosen.flipped = !chosen.flipped,
            Item::Wheel => chosen.wheel = (chosen.wheel as i32 + by * 25).clamp(50, 300) as u32,
            Item::Scale => chosen.scale = SCALES[turned(SCALES.iter().position(|known| *known == chosen.scale).unwrap_or(0), SCALES.len(), by)],
            _ => {}
        }
        match item {
            Item::Aero | Item::Gearbox | Item::Suspension | Item::Energy | Item::Balance | Item::Height | Item::Pressure | Item::Slot | Item::Wing | Item::Ratio => self.weigh_against(was),
            _ => {}
        }
    }
}

#[derive(Clone, Default)]
pub struct Asked {
    pub team: Option<usize>,
    pub driver: Option<usize>,
    pub tyre: Option<usize>,
    pub time: Option<String>,
    pub weather: Option<Sky>,
    pub cars: Option<usize>,
    pub laps: Option<u32>,
    pub level: Option<f32>,
    pub quality: Option<String>,
}

impl Asked {
    pub fn over(&self, base: Settings) -> Settings {
        Settings {
            team: self.team.unwrap_or(base.team).min(TEAMS - 1),
            driver: self.driver.unwrap_or(base.driver).min(1),
            tyre: self.tyre.unwrap_or(base.tyre).min(TYRES - 1),
            time: self.time.clone().unwrap_or(base.time),
            weather: self.weather.unwrap_or(base.weather),
            cars: self.cars.unwrap_or(base.cars).clamp(CARS.0, CARS.1),
            laps: self.laps.unwrap_or(base.laps),
            level: self.level.unwrap_or(base.level).clamp(0.0, HARDEST),
            quality: self.quality.clone().unwrap_or(base.quality),
            ..base
        }
    }

    pub fn mode(&self) -> Mode {
        if self.cars.is_some_and(|cars| cars < 2) { Mode::Free } else { Mode::Race }
    }
}
