use crate::canvas::{hex, Area, Canvas, Colour, Face};
use crate::game::Game;
use crate::hud::clock;
use crate::menu::{circuits, Circuit, Item, Menu, Mode, Page, Press};
use crate::render::Camera;
use crate::teams::Season;
use glam::{Vec2, Vec3};
use std::f32::consts::TAU;

const WHITE: u32 = 0xf4f6f8;
const SOFT: u32 = 0xa9b1bb;
const NIGHT: u32 = 0x07090d;
const TYRES: [(&str, u32); 3] = [("소프트", 0xe8262a), ("미디엄", 0xf2c81e), ("하드", 0xeef0f2)];
const TIMES: [(&str, &str); 3] = [("day", "낮"), ("sunset", "노을"), ("night", "밤")];
const QUALITIES: [(&str, &str); 4] = [("low", "낮음"), ("medium", "보통"), ("high", "높음"), ("ultra", "최고")];

const FRAME: Vec2 = Vec2::new(1920.0, 1080.0);
const COVER: f32 = 0.97;
const COLUMN: f32 = 800.0;
const MARGIN: f32 = 72.0;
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

fn heading(page: Page, mode: Mode) -> &'static str {
    match page {
        Page::Main => "APEX",
        Page::Race => "레이스",
        Page::Free => "자유 주행",
        Page::Settings => "설정",
        Page::Pause if mode == Mode::Race => "레이스 멈춤",
        Page::Pause => "주행 멈춤",
    }
}

fn label(item: Item, mode: Mode) -> &'static str {
    match item {
        Item::Race => "레이스",
        Item::Free => "자유 주행",
        Item::Settings => "설정",
        Item::Quit => "게임 끝내기",
        Item::Circuit => "서킷",
        Item::Team => "팀",
        Item::Driver => "드라이버",
        Item::Tyre => "타이어",
        Item::Level => "상대 실력",
        Item::Cars => "참가 차량",
        Item::Laps => "바퀴 수",
        Item::Time => "시간대",
        Item::Go => "출발",
        Item::Back => "뒤로",
        Item::Quality => "그래픽 품질",
        Item::Volume => "소리 크기",
        Item::Mute => "소리",
        Item::Units => "속도 단위",
        Item::Frames => "FPS 표시",
        Item::Resume => "계속 달리기",
        Item::Restart => "처음부터 다시",
        Item::Change if mode == Mode::Race => "레이스 바꾸기",
        Item::Change => "주행 바꾸기",
        Item::Leave => "메인 화면으로",
    }
}

fn advice(item: Item, mode: Mode, page: Page) -> &'static str {
    match item {
        Item::Race => "상대 차들과 순위를 겨룹니다.",
        Item::Free => "혼자서 원하는 만큼 달립니다.",
        Item::Settings => "화면, 소리, 표시 방식을 바꿉니다.",
        Item::Quit => "고른 것은 저장되어 다음에도 그대로입니다.",
        Item::Circuit => "실제 서킷 24곳과 가상 서킷 1곳이 있습니다.",
        Item::Team => "차체와 도색이 팀마다 다릅니다.",
        Item::Driver => "헬멧과 차 번호가 바뀝니다.",
        Item::Tyre if page == Page::Free => "자유 주행에서는 닳지 않고 모양만 다릅니다.",
        Item::Tyre => "소프트는 빠르지만 빨리 닳고, 하드는 느리지만 오래갑니다.",
        Item::Level => "숫자가 클수록 상대가 빠릅니다.",
        Item::Cars => "내 차까지 더한 수입니다. 맨 뒤에서 출발합니다.",
        Item::Laps => "이 서킷의 실제 레이스 거리까지 고를 수 있습니다.",
        Item::Time => "하늘과 조명이 바뀝니다.",
        Item::Go => "이대로 달리기 시작합니다.",
        Item::Back => "이전 화면으로 돌아갑니다.",
        Item::Quality => "높을수록 선명하고 느립니다. 이 화면을 나갈 때 바뀝니다.",
        Item::Volume => "엔진, 타이어, 바람 소리를 함께 조절합니다.",
        Item::Mute => "달리는 중에는 K 키로도 바꿀 수 있습니다.",
        Item::Units => "계기판의 속도를 표시하는 단위입니다.",
        Item::Frames => "오른쪽 위에 초당 화면 수를 보여 줍니다.",
        Item::Resume => "멈춘 곳에서 이어 달립니다.",
        Item::Restart if mode == Mode::Race => "출발선에서 레이스를 다시 시작합니다.",
        Item::Restart => "출발선에서 다시 달립니다.",
        Item::Change => "서킷, 팀, 타이어를 다시 고릅니다.",
        Item::Leave => "지금 기록은 남지 않습니다.",
    }
}

fn row(item: Item, page: Page) -> (f32, f32) {
    match page {
        Page::Main => (96.0, 48.0),
        Page::Pause => (84.0, 40.0),
        _ if item == Item::Go => (78.0, 34.0),
        _ => (66.0, 27.0),
    }
}

fn first_row(page: Page) -> f32 {
    match page {
        Page::Main => 400.0,
        Page::Pause => 300.0,
        _ => 190.0,
    }
}

pub fn slots(size: Vec2, menu: &Menu) -> Vec<Slot> {
    let Some(page) = menu.page() else { return Vec::new() };
    let grid = Grid::new(size);
    let mut y = first_row(page);
    let mut made = Vec::new();
    for &item in menu.items() {
        if item == Item::Go || (item == Item::Back && page == Page::Settings) {
            y += 22.0;
        }
        let height = row(item, page).0;
        let start = MARGIN + LABEL;
        let arrows = item.is_choice().then(|| [grid.area(start, y, ARROW, height), grid.area(MARGIN + ROW - ARROW, y, ARROW, height)]);
        made.push(Slot { item, area: grid.area(MARGIN, y, ROW, height), arrows });
        y += height + if item == Item::Go { 8.0 } else { 0.0 };
    }
    made
}

pub fn hit(size: Vec2, menu: &Menu, at: Vec2) -> Option<(Item, Option<Press>)> {
    let slot = slots(size, menu).into_iter().find(|slot| slot.area.holds(at))?;
    let press = match slot.arrows {
        Some([left, _]) if left.holds(at) => Some(Press::Left),
        Some([_, right]) if right.holds(at) => Some(Press::Right),
        Some(_) => None,
        None => Some(Press::Accept),
    };
    Some((slot.item, press))
}

pub fn stage(game: &Game, size: Vec2, seconds: f32) -> Camera {
    let yaw = open_side(game) * (MIDDLE_YAW + SWING * (FIRST_SWING + seconds * TAU / SWING_SECONDS).sin());
    let (pitch, distance, fov) = (9.0f32, 8.2f32, 42.0f32);
    let half = (fov.to_radians() * 0.5).tan();
    let clear = COLUMN * Grid::new(size).unit / size.x;
    let (sin, cos) = yaw.to_radians().sin_cos();
    let left = Vec3::new(-cos, 0.0, sin) * clear * distance * half * size.x / size.y;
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

fn named<'a>(list: &[(&str, &'a str)], name: &str) -> &'a str {
    list.iter().find(|(known, _)| *known == name).map_or("", |(_, shown)| shown)
}

pub struct View<'a> {
    pub size: Vec2,
    pub pad: bool,
    pub standing: Option<&'a Standing>,
    pub season: &'a Season,
}

impl View<'_> {
    fn tint(&self, menu: &Menu) -> Colour {
        let [r, g, b] = self.season.teams[menu.settings.team].tint();
        [r, g, b, 1.0]
    }

    pub fn draw(&self, canvas: &mut Canvas, menu: &Menu) {
        let (Some(page), Some(focus)) = (menu.page(), menu.item()) else { return };
        let grid = Grid::new(self.size);
        let u = grid.unit;
        let (white, soft) = (hex(WHITE, 1.0), hex(SOFT, 1.0));
        let tint = self.tint(menu);
        if menu.is_paused() {
            canvas.fill(Area::new(0.0, 0.0, self.size.x, self.size.y), hex(NIGHT, 0.6));
        }
        let edge = COLUMN * u;
        let fade = 120.0 * u;
        canvas.fill(Area::new(0.0, 0.0, edge, self.size.y), hex(NIGHT, COVER));
        canvas.shade(Area::new(edge.round(), 0.0, fade, self.size.y), [hex(NIGHT, COVER), hex(NIGHT, 0.0), hex(NIGHT, 0.0), hex(NIGHT, COVER)]);
        let title = heading(page, menu.mode());
        match page {
            Page::Main => {
                canvas.text(title, grid.at(MARGIN - 8.0, 300.0), Face::Number, 230.0 * u, 0.0, white);
            }
            Page::Pause => {
                canvas.text(title, grid.at(MARGIN, 220.0), Face::Title, 64.0 * u, 0.0, white);
            }
            _ => {
                canvas.text(title, grid.at(MARGIN, 138.0), Face::Title, 64.0 * u, 0.0, white);
            }
        }
        for slot in slots(self.size, menu) {
            self.slot(canvas, menu, &slot, slot.item == focus, tint, page);
        }
        let advice = advice(focus, menu.mode(), page);
        canvas.text(advice, grid.at(MARGIN, 960.0), Face::Text, 24.0 * u, 0.0, white);
        self.hints(canvas, page, grid, soft);
        match page {
            Page::Main | Page::Settings => self.entry(canvas, menu, grid, tint),
            Page::Race | Page::Free => self.circuit(canvas, menu.settings.circuit(), grid, tint),
            Page::Pause => {
                if let Some(standing) = self.standing {
                    self.status(canvas, standing, grid);
                }
            }
        }
    }

    fn hints(&self, canvas: &mut Canvas, page: Page, grid: Grid, colour: Colour) {
        let keys = if self.pad { ["↑↓", "←→", "A", "B"] } else { ["↑↓", "←→", "Enter", "Esc"] };
        let change = !matches!(page, Page::Main | Page::Pause);
        let back = if page == Page::Pause { "계속" } else { "뒤로" };
        let u = grid.unit;
        let mut x = MARGIN * u;
        let baseline = grid.at(0.0, 1012.0).y;
        for (key, meaning) in keys.into_iter().zip(["이동", "바꾸기", "결정", back]) {
            if (meaning == "바꾸기" && !change) || (key == "Esc" || key == "B") && page == Page::Main {
                continue;
            }
            x += canvas.text(key, Vec2::new(x, baseline), Face::Title, 21.0 * u, 0.0, hex(WHITE, 1.0)) + 9.0 * u;
            x += canvas.text(meaning, Vec2::new(x, baseline), Face::Text, 21.0 * u, 0.0, colour) + 30.0 * u;
        }
    }

    fn slot(&self, canvas: &mut Canvas, menu: &Menu, slot: &Slot, focused: bool, tint: Colour, page: Page) {
        let u = Grid::new(self.size).unit;
        let area = slot.area;
        let (_, height) = row(slot.item, page);
        let baseline = area.middle().y + height * u * 0.36;
        let inset = 24.0 * u;
        let (white, soft) = (hex(WHITE, 1.0), hex(SOFT, 1.0));
        if focused {
            canvas.fill(area, hex(WHITE, 0.055));
            for (x, reach) in [(area.x, 1.0), (area.x + area.w, -1.0)] {
                let (thick, tick) = (5.0 * u, 22.0 * u);
                let bar = |from: f32, to: f32| (from.min(to), (to - from).abs());
                let (bx, bw) = bar(x, x + thick * reach);
                let (tx, tw) = bar(x, x + tick * reach);
                canvas.fill(Area::new(bx, area.y, bw, area.h), tint);
                canvas.fill(Area::new(tx, area.y, tw, thick), tint);
                canvas.fill(Area::new(tx, area.y + area.h - thick, tw, thick), tint);
            }
        }
        let face = if slot.item.is_choice() { Face::Text } else { Face::Title };
        let colour = if focused || !slot.item.is_choice() { white } else { soft };
        let shown = if slot.item.is_choice() { height * 0.92 } else { height };
        canvas.text(label(slot.item, menu.mode()), Vec2::new(area.x + inset, baseline), face, shown * u, 0.0, colour);
        let Some([left, right]) = slot.arrows else { return };
        let arrow = if focused { white } else { hex(SOFT, 0.45) };
        for (at, sign) in [(left, "‹"), (right, "›")] {
            canvas.text(sign, Vec2::new(at.middle().x, baseline), Face::Title, height * 1.2 * u, 0.5, arrow);
        }
        let room = Area::new(left.x + left.w, area.y, right.x - left.x - left.w, area.h);
        self.value(canvas, menu, slot.item, room, baseline, height * u, tint);
    }

    fn value(&self, canvas: &mut Canvas, menu: &Menu, item: Item, room: Area, baseline: f32, size: f32, tint: Colour) {
        let chosen = &menu.settings;
        let white = hex(WHITE, 1.0);
        let team = &self.season.teams[chosen.team];
        let middle = room.middle();
        let mut plain = |text: &str| {
            let size = canvas.fit(text, Face::Title, size, room.w - 8.0);
            canvas.text(text, Vec2::new(middle.x, baseline), Face::Title, size, 0.5, white);
        };
        match item {
            Item::Circuit => plain(&chosen.circuit().name),
            Item::Cars => plain(&format!("{}대", chosen.cars)),
            Item::Laps => plain(&format!("{}바퀴", chosen.laps)),
            Item::Time => plain(named(&TIMES, &chosen.time)),
            Item::Quality => plain(named(&QUALITIES, &chosen.quality)),
            Item::Mute => plain(if chosen.muted { "끔" } else { "켬" }),
            Item::Units => plain(if chosen.miles { "mph" } else { "km/h" }),
            Item::Frames => plain(if chosen.frames { "켬" } else { "끔" }),
            Item::Team | Item::Driver | Item::Tyre => {
                let driver = &team.drivers[chosen.driver];
                let (text, lead) = match item {
                    Item::Team => (team.short.as_str(), size * 0.9),
                    Item::Driver => (driver.name.as_str(), size * 1.5),
                    _ => (TYRES[chosen.tyre].0, size * 1.1),
                };
                let gap = size * 0.45;
                let wide = canvas.width(text, Face::Title, size) + lead + gap;
                let x = middle.x - wide * 0.5;
                match item {
                    Item::Team => canvas.fill(Area::new(x, baseline - size * 0.74, lead, size * 0.76), tint),
                    Item::Driver => {
                        canvas.text(&driver.number.to_string(), Vec2::new(x + lead, baseline), Face::Number, size * 1.25, 1.0, tint);
                    }
                    _ => canvas.disc(Vec2::new(x + lead * 0.5, baseline - size * 0.36), size * 0.40, size * 0.24, hex(TYRES[chosen.tyre].1, 1.0)),
                }
                canvas.text(text, Vec2::new(x + lead + gap, baseline), Face::Title, size, 0.0, white);
            }
            Item::Level | Item::Volume => {
                let value = if item == Item::Level { chosen.level } else { chosen.volume as f32 };
                let number = size * 2.4;
                let bar = Area::new(room.x + size * 0.4, middle.y - size * 0.16, room.w - number - size * 0.4, size * 0.32);
                canvas.fill(bar, hex(WHITE, 0.16));
                if value > 0.0 {
                    canvas.fill(Area { w: bar.w * value / 100.0, ..bar }, tint);
                }
                canvas.text(&format!("{value:.0}"), Vec2::new(room.x + room.w - size * 0.3, baseline), Face::Number, size * 1.2, 1.0, white);
            }
            _ => {}
        }
    }

    fn outline(&self, canvas: &mut Canvas, circuit: &Circuit, room: Area, unit: f32, tint: Colour) {
        let (low, high) = circuit.outline.iter().fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(low, high), p| (low.min(*p), high.max(*p)));
        let scale = (Vec2::new(room.w, room.h) / (high - low)).min_element();
        let place = |p: Vec2| room.middle() + (p - (low + high) * 0.5) * scale;
        let points: Vec<Vec2> = circuit.outline.iter().map(|p| place(*p)).collect();
        canvas.ribbon(&points, 13.0 * unit, hex(NIGHT, 0.9));
        canvas.ribbon(&points, 5.5 * unit, hex(WHITE, 1.0));
        let across = (points[1] - points[0]).normalize_or(Vec2::X).perp() * 13.0 * unit;
        canvas.ribbon(&[points[0] - across, points[0] + across], 6.0 * unit, tint);
    }

    fn circuit(&self, canvas: &mut Canvas, circuit: &Circuit, grid: Grid, tint: Colour) {
        let u = grid.unit;
        let (w, h) = (600.0, 560.0);
        let x = grid.from_right(MARGIN + w);
        canvas.fill(grid.area(x, 72.0, w, h), hex(NIGHT, 0.93));
        self.outline(canvas, circuit, grid.area(x + 60.0, 108.0, w - 120.0, 326.0), u, tint);
        let inset = x + 36.0;
        let size = canvas.fit(&circuit.name, Face::Title, 34.0 * u, (w - 72.0) * u);
        canvas.text(&circuit.name, grid.at(inset, 506.0), Face::Title, size, 0.0, hex(WHITE, 1.0));
        canvas.text(circuit.place, grid.at(inset, 542.0), Face::Text, 23.0 * u, 0.0, hex(SOFT, 1.0));
        let facts = [(format!("{:.2}", circuit.length / 1000.0), "km"), (circuit.laps.to_string(), "바퀴")];
        let mut pen = grid.at(inset, 604.0);
        for (value, meaning) in facts {
            pen.x += canvas.text(&value, pen, Face::Number, 46.0 * u, 0.0, hex(WHITE, 1.0)) + 9.0 * u;
            pen.x += canvas.text(meaning, pen, Face::Text, 23.0 * u, 0.0, hex(SOFT, 1.0)) + 40.0 * u;
        }
        let at = circuits().iter().position(|c| c.id == circuit.id).unwrap_or(0) + 1;
        let end = grid.at(x + w - 36.0, 604.0);
        canvas.text(&format!("{at} / {}", circuits().len()), end, Face::Number, 28.0 * u, 1.0, hex(SOFT, 1.0));
    }

    fn entry(&self, canvas: &mut Canvas, menu: &Menu, grid: Grid, tint: Colour) {
        let u = grid.unit;
        let team = &self.season.teams[menu.settings.team];
        let driver = &team.drivers[menu.settings.driver];
        let right = grid.from_right(MARGIN);
        let number = driver.number.to_string();
        let digits = canvas.width(&number, Face::Number, 170.0 * u) / u;
        let words = canvas.width(&driver.name, Face::Title, 44.0 * u).max(canvas.width(&team.short, Face::Text, 27.0 * u)) / u;
        let wide = digits + words + 100.0;
        canvas.fill(grid.area(right - wide, 72.0, wide, 190.0), hex(NIGHT, 0.93));
        canvas.text(&number, grid.at(right - 34.0, 222.0), Face::Number, 170.0 * u, 1.0, tint);
        let edge = right - 34.0 - digits - 32.0;
        canvas.text(&driver.name, grid.at(edge, 166.0), Face::Title, 44.0 * u, 1.0, hex(WHITE, 1.0));
        canvas.text(&team.short, grid.at(edge, 214.0), Face::Text, 27.0 * u, 1.0, hex(SOFT, 1.0));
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
        canvas.fill(grid.area(x, 236.0, w, 40.0 + lines.len() as f32 * 74.0), hex(NIGHT, 0.93));
        for (k, (name, value)) in lines.into_iter().enumerate() {
            let y = 306.0 + k as f32 * 74.0;
            canvas.text(name, grid.at(x + 36.0, y), Face::Text, 25.0 * u, 0.0, hex(SOFT, 1.0));
            canvas.text(&value, grid.at(x + w - 36.0, y + 3.0), Face::Number, 48.0 * u, 1.0, hex(WHITE, 1.0));
        }
    }

    pub fn loading(&self, canvas: &mut Canvas, circuit: &Circuit, seconds: f32) {
        let grid = Grid::new(self.size);
        let u = grid.unit;
        let middle = self.size.x * 0.5;
        let room = Area::new(middle - 330.0 * u, grid.at(0.0, 200.0).y, 660.0 * u, 440.0 * u);
        self.outline(canvas, circuit, room, u * 1.3, hex(0xe8262a, 1.0));
        let line = |y: f32| Vec2::new(middle, grid.at(0.0, y).y);
        let size = canvas.fit(&circuit.name, Face::Title, 54.0 * u, self.size.x * 0.9);
        canvas.text(&circuit.name, line(760.0), Face::Title, size, 0.5, hex(WHITE, 1.0));
        canvas.text("불러오는 중", line(815.0), Face::Text, 28.0 * u, 0.5, hex(SOFT, 1.0));
        let (wide, part) = (360.0 * u, 90.0 * u);
        let sway = 0.5 - 0.5 * (seconds * 2.2).cos();
        let y = grid.at(0.0, 850.0).y;
        canvas.fill(Area::new(middle - wide * 0.5, y, wide, 4.0 * u), hex(WHITE, 0.14));
        canvas.fill(Area::new(middle - wide * 0.5 + (wide - part) * sway, y, part, 4.0 * u), hex(WHITE, 0.9));
    }
}
