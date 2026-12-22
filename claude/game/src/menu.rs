use crate::course::{Course, BUNDLED, SPACING};
use crate::light::times;
use crate::rival::HARDEST;
use crate::store::Store;
use glam::Vec2;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::LazyLock;

pub const FILE: &str = "settings.json";
pub const QUALITIES: [&str; 4] = ["low", "medium", "high", "ultra"];
pub const TEAMS: usize = 11;
pub const TYRES: usize = 3;
pub const CARS: (usize, usize) = (2, 22);
const STEP: f32 = 5.0;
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
            length: points.len() as f32 * SPACING,
            outline: points.iter().step_by(OUTLINE_STEP).map(|p| Vec2::new(p.x, p.z)).collect(),
            id: course.id,
            name: course.name,
        })
    }
}

pub fn circuits() -> &'static [Circuit] {
    static ALL: LazyLock<Vec<Circuit>> = LazyLock::new(|| BUNDLED.iter().filter_map(|(id, _)| Circuit::read(id)).collect());
    &ALL
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub level: f32,
    pub circuit: String,
    pub team: usize,
    pub driver: usize,
    pub tyre: usize,
    pub cars: usize,
    pub laps: u32,
    pub time: String,
    pub quality: String,
    pub volume: u32,
    pub muted: bool,
    pub miles: bool,
    pub frames: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            level: 60.0,
            circuit: BUNDLED[0].0.into(),
            team: 0,
            driver: 0,
            tyre: 0,
            cars: 8,
            laps: 5,
            time: "day".into(),
            quality: "high".into(),
            volume: 80,
            muted: false,
            miles: false,
            frames: true,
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
        serde_json::from_value(all).map(Settings::sane).unwrap_or_default()
    }

    pub fn load(store: &Store) -> Settings {
        match store.load::<Value>(FILE) {
            Ok(kept) => kept.map_or_else(Settings::default, |kept| Settings::read(&kept)),
            Err(error) => {
                eprintln!("설정을 읽을 수 없어 기본값으로 시작합니다: {error}");
                Settings::default()
            }
        }
    }

    pub fn save(&self, store: &Store) -> Result<(), String> {
        store.save(FILE, self)
    }

    pub fn circuit(&self) -> &'static Circuit {
        circuits().iter().find(|c| c.id == self.circuit).unwrap_or(&circuits()[0])
    }

    fn sane(mut self) -> Settings {
        let usual = Settings::default();
        self.level = if self.level.is_finite() { ((self.level / STEP).round() * STEP).clamp(0.0, HARDEST) } else { usual.level };
        self.circuit = self.circuit().id.clone();
        self.team = if self.team < TEAMS { self.team } else { usual.team };
        self.driver = if self.driver < 2 { self.driver } else { usual.driver };
        self.tyre = if self.tyre < TYRES { self.tyre } else { usual.tyre };
        self.cars = self.cars.clamp(CARS.0, CARS.1);
        self.laps = self.laps.clamp(1, self.circuit().laps);
        self.time = if times().iter().any(|t| t.name == self.time) { self.time } else { usual.time };
        self.quality = if QUALITIES.contains(&self.quality.as_str()) { self.quality } else { usual.quality };
        self.volume = self.volume.min(LOUDEST);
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
    wait: f32,
}

impl Repeat {
    pub fn advance(&mut self, held: Option<Press>, dt: f32) -> Option<Press> {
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
    Race,
    Free,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Main,
    Race,
    Free,
    Settings,
    Pause,
}

impl Page {
    pub fn named(name: &str) -> Result<Page, String> {
        match name {
            "" | "main" => Ok(Page::Main),
            "race" => Ok(Page::Race),
            "free" => Ok(Page::Free),
            "settings" => Ok(Page::Settings),
            "pause" => Ok(Page::Pause),
            _ => Err(format!("{name} 화면이 없습니다. 고를 수 있는 화면: main, race, free, settings, pause")),
        }
    }

    fn items(self) -> &'static [Item] {
        match self {
            Page::Main => &[Item::Race, Item::Free, Item::Settings, Item::Quit],
            Page::Race => &[
                Item::Circuit, Item::Team, Item::Driver, Item::Tyre, Item::Level, Item::Cars, Item::Laps, Item::Time, Item::Go, Item::Back,
            ],
            Page::Free => &[Item::Circuit, Item::Team, Item::Driver, Item::Tyre, Item::Time, Item::Go, Item::Back],
            Page::Settings => &[Item::Quality, Item::Volume, Item::Mute, Item::Units, Item::Frames, Item::Back],
            Page::Pause => &[Item::Resume, Item::Restart, Item::Change, Item::Settings, Item::Leave],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Item {
    Race,
    Free,
    Settings,
    Quit,
    Circuit,
    Team,
    Driver,
    Tyre,
    Level,
    Cars,
    Laps,
    Time,
    Go,
    Back,
    Quality,
    Volume,
    Mute,
    Units,
    Frames,
    Resume,
    Restart,
    Change,
    Leave,
}

impl Item {
    pub fn is_choice(self) -> bool {
        use Item::*;
        matches!(self, Circuit | Team | Driver | Tyre | Level | Cars | Laps | Time | Quality | Volume | Mute | Units | Frames)
    }

    fn is_option(self) -> bool {
        matches!(self, Item::Quality | Item::Volume | Item::Mute | Item::Units | Item::Frames)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Start(Mode),
    Resume,
    Restart,
    Leave,
    Quit,
}

pub struct Menu {
    pub settings: Settings,
    mode: Mode,
    pages: Vec<(Page, usize)>,
}

fn turned(at: usize, count: usize, by: i32) -> usize {
    (at as i32 + by).rem_euclid(count as i32) as usize
}

fn stepped(value: usize, by: i32, (low, high): (usize, usize)) -> usize {
    (value as i32 + by).clamp(low as i32, high as i32) as usize
}

impl Menu {
    pub fn new(settings: Settings) -> Menu {
        Menu { settings, mode: Mode::Race, pages: vec![(Page::Main, 0)] }
    }

    pub fn driving(settings: Settings, mode: Mode) -> Menu {
        Menu { settings, mode, pages: Vec::new() }
    }

    pub fn page(&self) -> Option<Page> {
        self.pages.last().map(|(page, _)| *page)
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn is_open(&self) -> bool {
        !self.pages.is_empty()
    }

    pub fn is_paused(&self) -> bool {
        self.pages.first().is_some_and(|(page, _)| *page == Page::Pause)
    }

    pub fn items(&self) -> &'static [Item] {
        self.page().map_or(&[], Page::items)
    }

    pub fn item(&self) -> Option<Item> {
        self.pages.last().map(|(page, at)| page.items()[*at])
    }

    pub fn open(&mut self, page: Page) {
        match page {
            Page::Main | Page::Pause => self.pages = vec![(page, 0)],
            _ => self.pages.push((page, 0)),
        }
    }

    pub fn pause(&mut self) {
        self.open(Page::Pause);
    }

    pub fn point(&mut self, item: Item) {
        if let Some((page, at)) = self.pages.last_mut() {
            *at = page.items().iter().position(|known| *known == item).unwrap_or(*at);
        }
    }

    pub fn press(&mut self, press: Press) -> Option<Act> {
        let item = self.item()?;
        match press {
            Press::Up => self.travel(-1),
            Press::Down => self.travel(1),
            Press::Left => self.change(item, -1),
            Press::Right => self.change(item, 1),
            Press::Accept => return self.accept(item),
            Press::Back => return self.back(),
        }
        None
    }

    fn travel(&mut self, by: i32) {
        if let Some((page, at)) = self.pages.last_mut() {
            *at = turned(*at, page.items().len(), by);
        }
    }

    fn back(&mut self) -> Option<Act> {
        match self.page()? {
            Page::Main => self.point(Item::Quit),
            Page::Pause => return self.close(Act::Resume),
            _ => {
                self.pages.pop();
                if self.pages.is_empty() {
                    self.open(Page::Main);
                }
            }
        }
        None
    }

    fn close(&mut self, act: Act) -> Option<Act> {
        self.pages.clear();
        Some(act)
    }

    fn accept(&mut self, item: Item) -> Option<Act> {
        match item {
            Item::Race => self.open(Page::Race),
            Item::Free => self.open(Page::Free),
            Item::Settings => self.open(Page::Settings),
            Item::Change => self.open(if self.mode == Mode::Race { Page::Race } else { Page::Free }),
            Item::Back => return self.back(),
            Item::Quit => return Some(Act::Quit),
            Item::Resume => return self.close(Act::Resume),
            Item::Restart => return self.close(Act::Restart),
            Item::Leave => {
                self.open(Page::Main);
                return Some(Act::Leave);
            }
            Item::Go => {
                self.mode = if self.page() == Some(Page::Free) { Mode::Free } else { Mode::Race };
                return self.close(Act::Start(self.mode));
            }
            item if item.is_option() => self.change(item, 1),
            _ => self.point(Item::Go),
        }
        None
    }

    fn change(&mut self, item: Item, by: i32) {
        let chosen = &mut self.settings;
        match item {
            Item::Circuit => {
                let at = circuits().iter().position(|c| c.id == chosen.circuit).unwrap_or(0);
                let next = &circuits()[turned(at, circuits().len(), by)];
                chosen.circuit = next.id.clone();
                chosen.laps = chosen.laps.min(next.laps);
            }
            Item::Team => chosen.team = turned(chosen.team, TEAMS, by),
            Item::Driver => chosen.driver = turned(chosen.driver, 2, by),
            Item::Tyre => chosen.tyre = turned(chosen.tyre, TYRES, by),
            Item::Level => chosen.level = (chosen.level + by as f32 * STEP).clamp(0.0, HARDEST),
            Item::Cars => chosen.cars = stepped(chosen.cars, by, CARS),
            Item::Laps => chosen.laps = stepped(chosen.laps as usize, by, (1, chosen.circuit().laps as usize)) as u32,
            Item::Time => {
                let all = times();
                let at = all.iter().position(|t| t.name == chosen.time).unwrap_or(0);
                chosen.time = all[turned(at, all.len(), by)].name.clone();
            }
            Item::Quality => {
                let at = QUALITIES.iter().position(|q| *q == chosen.quality).unwrap_or(0);
                chosen.quality = QUALITIES[turned(at, QUALITIES.len(), by)].into();
            }
            Item::Volume => chosen.volume = stepped(chosen.volume as usize, by * STEP as i32, (0, LOUDEST as usize)) as u32,
            Item::Mute => chosen.muted = !chosen.muted,
            Item::Units => chosen.miles = !chosen.miles,
            Item::Frames => chosen.frames = !chosen.frames,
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
