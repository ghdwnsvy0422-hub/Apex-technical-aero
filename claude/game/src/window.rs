use crate::canvas::Canvas;
use crate::care::{fitting, Start};
use crate::championship::{Left, Championship};
use crate::course::Course;
#[cfg(not(target_arch = "wasm32"))]
use crate::desktop;
use crate::driver::autopilot;
use crate::game::{parade, Game, View};
use crate::growth::Growth;
use crate::gpu::Gpu;
use crate::hud::{Board, Status};
use crate::assets;
use crate::weather::{Sky, Weather};
use crate::flow::Flow;
use crate::feel::{Feel, Push};
use crate::force::Force;
use crate::lesson::{Lesson, TRYOUT};
use crate::quest::Quest;
use crate::haste::Haste;
use crate::radio::Radio;
use crate::scale::{shutter, Governor};
use crate::input::{Confirm, choose, Action, menu_key, Command, Keyboard, Keys};
use crate::light::{Effects, Time};
use crate::opening::{Look, Opening, Still};
use crate::pair::Pair;
use crate::replay::Replay;
use crate::menu::{level_after, noted, Act, Asked, Item, Menu, Mode, Page, Press, Repeat, Settings, PILLARS, QUALITIES};
use crate::profile::{chased, Duel, Outcome, Past, Profile, Summary};
use crate::overlay::Overlay;
use crate::pads::{CURVES, Devices, Hold, Signal};
use crate::pages::{back_area, hit, is_reaching, leaf_at, scene, swapped, Standing, View as Pages};
use crate::plugs::Plugs;
use crate::forge::Forge;
use crate::testing::{lost, Bench};
use crate::update::{self, Word};
use crate::render::{Glass, Kit, Quality, Renderer, Scene};
use crate::assist::Aids;
use crate::rival::{Ladder, HARDEST};
use crate::race::{ranked_laps, Kind, Phase};
use crate::setup::{tested, Setup};
use crate::shelf;
use crate::sound::{score, Chime, Mix, Sound, Tune};
use crate::shop::{catalogue, TestTill, Till};
use crate::store::Store;
use crate::teams::Season;
use crate::touch::{Pad, Touch};
use crate::track::Track;
use crate::tryout::{Stage, Tryout};
use crate::world::World;
use glam::Vec2;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use crate::host::thread;
use crate::host::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use wgpu::*;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, MouseButton, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

const DAY: u64 = 86_400;
const WHEEL_HELP: [&str; 2] = [
    "핸들과 페달로 운전   지정한 버튼으로 부스트, 피트, 기어, 시점   F2를 누르면 뒤 보기 버튼도 지정   Esc 메뉴",
    "핸들과 페달로 운전   지정한 버튼으로 부스트, 피트, 기어, 시점, 뒤 보기   F2 버튼 다시 지정   Esc 메뉴",
];
const PAD_HELP: &str = "트리거와 왼쪽 스틱 운전   A 부스트   X 피트   LB RB 기어   Y 시점   오른쪽 스틱 눌러 뒤 보기   Back 되돌리기   Start 메뉴";
const UNKNOWN: &str = "새 조작 장치를 찾았습니다. F2를 눌러 설정하세요";
const UNPLUGGED: &str = "조작 장치가 빠졌습니다. 키보드로 조작하세요";
const CURTAIN_SECONDS: f32 = 0.55;
const SLOWEST: f32 = 0.1;
const HASTING: Duration = Duration::from_millis(40);
const NOTHING: &str = "연결된 조작 장치가 없습니다";
const READY: &str = "조작 장치 준비 완료";
const SOUND: [&str; 2] = ["소리 켬", "소리 끔"];
const BINDING: &str = "controller.json";
const WITHHELD: &str = "경쟁전으로 잡힌 서킷입니다. 경쟁전을 마친 뒤에 연습할 수 있습니다.";
const NOTICE_SECONDS: f32 = 6.0;
const CALM_SECONDS: f32 = 0.35;
const OUTING: f32 = 1200.0;
const HELP_SECONDS: f32 = 6.0;
const TOUCH_HELP: &str = "왼쪽 화면을 누른 채 좌우로 밀면 핸들이 돌아갑니다. 오른쪽 단추로 가속하고 제동합니다.";
const DRIVEN: [&str; 3] = ["자동 운전으로 달립니다. Esc를 누르면 끌 수 있습니다.", "자동 운전으로 달립니다. Start를 누르면 끌 수 있습니다.", "자동 운전으로 달립니다. 멈춤을 누르면 끌 수 있습니다."];
const RIVALS: usize = 7;
const LONGEST_HUSH: f32 = 12.0;
const RESULT_SECONDS: f32 = 6.0;
const STEADY_FRAMES: u32 = 60;
const MOST_FAILURES: u32 = 3;
const WAKING: f32 = 0.3;
const FETCHING: &str = "새 버전을 받는 중";

pub struct Launch {
    pub size: (u32, u32),
    pub start: Option<f32>,
    pub view: View,
    pub behind: bool,
    pub grid: usize,
    pub hud: bool,
    pub autopilot: bool,
    pub trace: bool,
    pub drop_device: Option<f32>,
    pub pads: Option<String>,
    pub effects: Effects,
    pub track: Option<Track>,
    pub asked: Asked,
    pub menu: Option<Page>,
    pub fresh: bool,
    pub proving: bool,
    pub cast: Vec<usize>,
    pub duel: Option<Duel>,
    pub growth: [Growth; 2],
    pub omen: Option<u32>,
}

impl Launch {
    fn game(&self, track: Track, chosen: &Settings, mode: Mode) -> Game {
        let mut game = Game::on(track, self.start);
        game.view = self.view;
        game.team = chosen.team;
        game.driver = chosen.driver;
        game.tyre = chosen.tyre;
        game.level = chosen.level;
        if mode == Mode::Season {
            [game.growth, game.opposed] = self.growth;
        }
        game.set_setup(*chosen.setup());
        game.set_aids(Aids { auto: chosen.aids.auto || self.autopilot, ..chosen.aids });
        game.shake = chosen.shake;
        game.field = chosen.field as f32;
        game.pillar = PILLARS[chosen.pillar];
        game.free = mode == Mode::Race;
        game.strict = mode == Mode::Ranked;
        game.formed = mode == Mode::Season;
        game.cast = if game.formed { self.cast.clone() } else { Vec::new() };
        game.duel = self.duel;
        game.name_keys(&chosen.keys, false);
        game.sky = match mode {
            Mode::Race => chosen.weather,
            Mode::School(number) => Lesson::new(number).plan().sky,
            _ => Sky::Forecast,
        };
        let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |t| t.as_secs() as u32);
        if let Some(omen) = self.omen.filter(|_| game.formed) {
            game.foretell(omen);
        }
        if !mode.is_alone() && self.start.is_none() {
            game.begin(chosen.cars, chosen.level, chosen.laps, seed, chosen.qualifying);
        } else if mode == Mode::Free && self.start.is_none() {
            game.venture(chosen.weather, OUTING, seed);
        }
        game
    }
}

fn trace_file(circuit: &str) -> String {
    format!("lap_{circuit}.json")
}

fn help(keys: &Keys) -> String {
    let name = |action| keys.name(action);
    let [ahead, back, left, right] = [Action::Throttle, Action::Brake, Action::Left, Action::Right].map(name);
    let [boost, pit, down, up, view, behind, reset] = [Action::Boost, Action::Pit, Action::GearDown, Action::GearUp, Action::View, Action::Behind, Action::Reset].map(name);
    format!("{ahead} {back} {left} {right} 운전   {boost} 부스트   {pit} 피트   {down} {up} 기어   {view} 시점   {behind} 뒤 보기   {reset} 되돌리기   T 시간대   M 서킷   N 새 레이스   - + 난이도   K 소리   Esc 메뉴")
}

fn share(chosen: &Settings, governor: &Governor) -> f32 {
    if chosen.scale == 0 { governor.share } else { chosen.scale as f32 / 100.0 }
}

fn renderer_time(renderer: &Option<Renderer>) -> &str {
    renderer.as_ref().map_or("none", |renderer| &renderer.time().name)
}

struct Screen {
    forge: Arc<Forge>,
    surface: Surface<'static>,
    config: SurfaceConfiguration,
    limit: u32,
    device: Device,
    lost: Arc<AtomicBool>,
    kind: DeviceType,
    overlay: Overlay,
}

struct Rate {
    since: Instant,
    frames: u32,
    shown: Option<f32>,
}

struct App {
    launch: Launch,
    menu: Menu,
    kept: Settings,
    canvas: Canvas,
    flow: Flow,
    lifted: f32,
    season: Season,
    repeat: Repeat,
    cursor: Vec2,
    clicked: Option<Press>,
    waited: f32,
    idled: f32,
    returned: Option<Instant>,
    parked: Option<(usize, usize)>,
    changed: Instant,
    quality: String,
    time: Time,
    over: bool,
    game: Game,
    keyboard: Keyboard,
    touch: Touch,
    touched: bool,
    sound: Sound,
    focused: bool,
    plugs: Plugs,
    devices: Devices,
    store: Store,
    unsaved: bool,
    profile: Profile,
    till: TestTill,
    summary: Option<Summary>,
    lesson: Option<Lesson>,
    opening: Option<Opening>,
    replay: Option<Replay>,
    pair: Option<(Pair, String)>,
    pairing: Option<(Receiver<Option<Pair>>, String)>,
    due: bool,
    showed: bool,
    turned: bool,
    typing: bool,
    spared: bool,
    lower: Option<&'static str>,
    governor: Governor,
    radio: Radio,
    haste: Haste,
    stood: u32,
    feel: Feel,
    force: Force,
    ended: Option<f32>,
    record: bool,
    notice: Option<(String, Instant)>,
    confirm: Confirm,
    window: Option<Arc<Window>>,
    screen: Option<Screen>,
    loading: Option<Receiver<Result<Renderer, String>>>,
    again: bool,
    news: Option<Receiver<Word>>,
    dawn: Option<Receiver<Result<(Time, assets::Sky), String>>>,
    warned: u32,
    perch: Option<Vec2>,
    called: Option<String>,
    hushed: f32,
    renderer: Option<Renderer>,
    last: Instant,
    rate: Rate,
    steady: u32,
    failures: u32,
    care: Start,
    bench: Arc<Bench>,
    ahead: Option<(String, Setup, f32)>,
    working: Option<thread::JoinHandle<()>>,
    error: Option<String>,
}

pub fn run(launch: Launch) -> Result<(), String> {
    let events = EventLoop::new().map_err(|e| e.to_string())?;
    events.set_control_flow(ControlFlow::Wait);
    let mut app = make(launch, Store::open())?;
    app.news = update::watch();
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        events.spawn_app(app);
        return Ok(());
    }
    #[cfg(not(target_arch = "wasm32"))]
    finish(events, app)
}

#[cfg(not(target_arch = "wasm32"))]
fn finish(events: EventLoop<()>, mut app: App) -> Result<(), String> {
    events.run_app(&mut app).map_err(|e| e.to_string())?;
    if app.error.is_none() {
        app.care.settle(&app.store);
        app.settle_version();
    }
    app.error.map_or(Ok(()), Err)
}

fn make(mut launch: Launch, store: Store) -> Result<App, String> {
    let care = Start::begin(&store);
    println!("start {:?}", care.step());
    shelf::open(shelf::usual(store.folder()));
    let kept = Settings::load(&store);
    let usual = Settings::default();
    let base = match launch.menu {
        Some(_) => kept.clone(),
        None => Settings { circuit: usual.circuit, team: usual.team, driver: usual.driver, tyre: usual.tyre, cars: usual.cars, laps: usual.laps, time: usual.time, weather: usual.weather, qualifying: false, ..kept.clone() },
    };
    let mut chosen = launch.asked.over(base);
    let track = launch.track.take().map_or_else(|| Track::named(&chosen.circuit), Ok)?;
    chosen.circuit = track.id.clone();
    let mode = if launch.menu.is_some() { Mode::Free } else { launch.asked.mode() };
    let game = launch.game(track, &chosen, mode);
    let time = Time::named(Time::under(&chosen.time, game.is_fair()))?.over(&game.track.id);
    let mut menu = Menu::driving(chosen, launch.asked.mode());
    let bench = Arc::new(Bench::default());
    menu.hire(bench.clone());
    if let Some(page) = launch.menu {
        menu.open(Page::Main);
        menu.open(page);
    }
    let binding = store.load(BINDING).unwrap_or_else(|error| {
        eprintln!("{error}");
        None
    });
    let mut app = App {
        plugs: Plugs::open(launch.pads.as_deref()),
        devices: Devices::new(binding),
        profile: Profile::load(&store),
        till: TestTill,
        summary: None,
        lesson: None,
        opening: None,
        replay: None,
        pair: None,
        pairing: None,
        due: false,
        showed: false,
        turned: false,
        typing: false,
        spared: false,
        lower: None,
        governor: Governor::default(),
        radio: Radio::default(),
        haste: Haste::default(),
        stood: 1,
        feel: Feel::default(),
        force: Force::default(),
        ended: None,
        record: false,
        store,
        unsaved: false,
        focused: true,
        notice: None,
        confirm: Confirm::default(),
        launch,
        quality: menu.settings.quality.clone(),
        menu,
        kept,
        canvas: Canvas::new()?,
        flow: Flow::default(),
        lifted: 0.0,
        season: Season::load()?,
        repeat: Repeat::default(),
        cursor: Vec2::ZERO,
        clicked: None,
        waited: 0.0,
        idled: 0.0,
        returned: None,
        parked: None,
        changed: Instant::now(),
        time,
        over: false,
        game,
        keyboard: Keyboard::default(),
        touch: Touch::default(),
        touched: crate::host::has_touch(),
        sound: Sound::open(),
        window: None,
        screen: None,
        loading: None,
        again: false,
        news: None,
        dawn: None,
        warned: 0,
        perch: None,
        called: None,
        hushed: 0.0,
        renderer: None,
        last: Instant::now(),
        rate: Rate { since: Instant::now(), frames: 0, shown: None },
        steady: 0,
        failures: 0,
        care,
        bench,
        ahead: None,
        working: None,
        error: None,
    };
    app.collect();
    app.menu.follow(app.profile.championship.as_ref());
    app.recall();
    app.menu.aim(Quest::of(&app.profile));
    app.menu.notebook = app.profile.notebook();
    if app.launch.fresh && app.profile.is_new() {
        app.greet();
    }
    app.tune();
    Ok(app)
}

impl Rate {
    fn count(&mut self) {
        self.frames += 1;
        let elapsed = self.since.elapsed().as_secs_f32();
        if elapsed >= 0.5 {
            self.shown = Some(self.frames as f32 / elapsed);
            self.since = Instant::now();
            self.frames = 0;
        }
    }
}

impl Screen {
    fn open(window: &Arc<Window>, #[cfg_attr(target_arch = "wasm32", allow(unused_variables))] backend: Option<Backend>) -> Result<Screen, String> {
        #[cfg(target_arch = "wasm32")]
        let (instance, gpu) = Gpu::given()?;
        #[cfg(not(target_arch = "wasm32"))]
        let usual = InstanceDescriptor::from_env_or_default();
        #[cfg(not(target_arch = "wasm32"))]
        let instance = Instance::new(&InstanceDescriptor { backends: backend.map_or(usual.backends, Backends::from), ..usual });
        let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
        #[cfg(not(target_arch = "wasm32"))]
        let gpu = Gpu::open(&instance, Some(&surface))?;
        let formats = surface.get_capabilities(&gpu.adapter).formats;
        let format = formats
            .iter()
            .copied()
            .find(|f| matches!(f, TextureFormat::Bgra8UnormSrgb | TextureFormat::Rgba8UnormSrgb))
            .or_else(|| formats.iter().copied().find(|f| f.is_srgb()))
            .or_else(|| formats.iter().copied().find(|f| f.add_srgb_suffix().is_srgb()))
            .ok_or("화면이 sRGB 색 형식을 지원하지 않습니다")?;
        let limit = gpu.device.limits().max_texture_dimension_2d;
        let size = window.inner_size();
        let config = SurfaceConfiguration {
            usage: TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.clamp(1, limit),
            height: size.height.clamp(1, limit),
            present_mode: PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: CompositeAlphaMode::Auto,
            view_formats: if format.is_srgb() { vec![] } else { vec![format.add_srgb_suffix()] },
        };
        surface.configure(&gpu.device, &config);
        let overlay = Overlay::new(&gpu.device, &gpu.queue, format.add_srgb_suffix())?;
        let forge = Arc::new(Forge::new(&gpu));
        Ok(Screen { surface, config, limit, device: gpu.device, lost: gpu.lost, kind: gpu.kind, overlay, forge })
    }

    fn resize(&mut self, size: PhysicalSize<u32>) {
        self.config.width = size.width.clamp(1, self.limit);
        self.config.height = size.height.clamp(1, self.limit);
        self.surface.configure(&self.device, &self.config);
    }

    fn frame(&mut self) -> Result<Option<SurfaceTexture>, String> {
        match self.surface.get_current_texture() {
            Ok(frame) => Ok(Some(frame)),
            Err(SurfaceError::Timeout) => Ok(None),
            Err(SurfaceError::OutOfMemory) => Err("그래픽 카드의 메모리가 모자랍니다".into()),
            Err(_) => {
                let _ = self.device.poll(PollType::Poll);
                if !self.lost.load(Ordering::Relaxed) {
                    self.surface.configure(&self.device, &self.config);
                }
                Ok(None)
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
#[allow(clippy::too_many_arguments)]
fn in_steps(forge: Arc<Forge>, kit: Option<Kit>, format: TextureFormat, track: Track, quality: Quality, time: Time, cars: Vec<crate::render::CarView>, send: std::sync::mpsc::Sender<Result<Renderer, String>>) {
    use std::cell::RefCell;
    use std::rc::Rc;
    let held = Rc::new(RefCell::new((kit.map(Ok), None::<World>, None::<Result<Renderer, String>>)));
    let step = |name: &'static str, job: Box<dyn FnOnce(&Forge)>| {
        let (first, then) = (forge.clone(), forge.clone());
        thread::spawn(move || first.enter(name));
        thread::spawn(move || job(&then));
    };
    let own = held.clone();
    step("그림", Box::new(move |forge| {
        let kit = own.borrow_mut().0.take().transpose();
        let made = kit.and_then(|kit| Kit::ready(forge, kit, &quality));
        own.borrow_mut().0 = Some(made);
    }));
    let (own, place) = (held.clone(), track.clone());
    step("풍경", Box::new(move |_| own.borrow_mut().1 = Some(World::ready(&place))));
    let own = held.clone();
    step("셰이더", Box::new(move |forge| {
        let kit = own.borrow_mut().0.take().expect("kit");
        let world = own.borrow_mut().1.take().expect("world");
        let made = kit.and_then(|kit| Renderer::new(forge, Some(kit), format, &world, &track, quality, &time));
        own.borrow_mut().2 = Some(made);
    }));
    for car in cars {
        let own = held.clone();
        step("출전 차", Box::new(move |_| {
            if let Some(Ok(renderer)) = &mut own.borrow_mut().2 {
                renderer.load_bodies(&[car]);
            }
        }));
    }
    step("마무리", Box::new(move |_| drop(send.send(held.borrow_mut().2.take().expect("renderer")))));
}

fn easier([was, now]: [f32; 2]) -> String {
    format!("상대 실력을 낮췄습니다 ({was:.0} → {now:.0})")
}

impl App {
    fn open(&mut self) -> Result<(), String> {
        let window = self.window.as_ref().expect("window");
        self.renderer = None;
        self.screen = None;
        (self.loading, self.again) = (None, false);
        let screen = Screen::open(window, self.care.step().backend)?;
        self.fit(screen.kind);
        self.screen = Some(screen);
        self.canvas.stale = true;
        self.load();
        Ok(())
    }

    fn fit(&mut self, kind: DeviceType) {
        if self.launch.asked.quality.is_some() {
            return;
        }
        let light = self.care.fell();
        let wanted = fitting(kind).filter(|_| !self.menu.settings.fitted).or(light.then_some("low"));
        if let Some(quality) = wanted {
            println!("the picture is {quality} for a {kind:?}");
            self.menu.settings.quality = quality.into();
            self.kept.quality = quality.into();
        }
        (self.menu.settings.fitted, self.kept.fitted) = (true, true);
        self.keep();
        if light && self.menu.is_open() {
            self.menu.tell("지난번에 게임이 켜지다가 꺼져서, 화질을 낮춰 다시 열었습니다. 설정에서 바꿀 수 있습니다.".into());
        }
    }

    fn lighten(&mut self, reason: String) -> Result<(), String> {
        eprintln!("{:?} failed: {reason}", self.care.step());
        if cfg!(target_arch = "wasm32") {
            return Err(reason);
        }
        let mut last = reason;
        while self.care.next(&self.store) {
            println!("start {:?}", self.care.step());
            self.failures = 0;
            match self.open() {
                Ok(()) => return Ok(()),
                Err(reason) => last = reason,
            }
        }
        Err(last)
    }

    fn load(&mut self) {
        self.care.risk(&self.store);
        if self.loading.is_some() {
            self.again = true;
            return;
        }
        let kit = self.renderer.take().map(Renderer::into_kit);
        self.load_with(kit);
    }

    fn load_with(&mut self, kit: Option<Kit>) {
        self.relieve();
        let Some(screen) = &self.screen else { return };
        self.again = false;
        self.dawn = None;
        self.quality = self.menu.settings.quality.clone();
        let (forge, format) = (screen.forge.clone(), screen.config.format.add_srgb_suffix());
        self.time = self.time.over(&self.game.track.id);
        let (quality, track, time) = (if cfg!(target_arch = "wasm32") { crate::phone::fitted(&self.quality) } else { Quality::named(&self.quality) }, self.game.track.clone(), self.time.clone());
        println!("loading {} {}", track.id, self.quality);
        let cars = parade(&self.game, self.launch.grid);
        crate::host::ask(&[format!("assets/circuits/{}.bin", track.id), format!("assets/{}", time.sky), format!("assets/songs/{}.ogg", track.id)]);
        crate::host::again(kit.is_none());
        let (send, receive) = channel();
        #[cfg(target_arch = "wasm32")]
        in_steps(forge, kit, format, track, quality, time, cars, send);
        #[cfg(not(target_arch = "wasm32"))]
        thread::spawn(move || {
            forge.enter("풍경");
            let (world, kit) = thread::scope(|both| {
                let world = both.spawn(|| World::ready(&track));
                let kit = Kit::ready(&forge, kit, &quality);
                (world.join().unwrap_or_else(|broken| std::panic::resume_unwind(broken)), kit)
            });
            let made = kit.and_then(|kit| Renderer::new(&forge, Some(kit), format, &world, &track, quality, &time)).map(|mut renderer| {
                drop(world);
                forge.enter("출전 차");
                renderer.load_bodies(&cars);
                renderer
            });
            let _ = send.send(made);
        });
        self.loading = Some(receive);
        self.steady = 0;
        self.window.as_ref().expect("window").set_title("Apex - loading");
    }

    fn dress(&mut self) {
        let cars = parade(&self.game, self.launch.grid);
        if self.menu.is_open() || self.renderer.as_ref().is_none_or(|renderer| renderer.has_bodies(&cars)) {
            return;
        }
        let Some(mut renderer) = self.renderer.take() else { return };
        self.care.risk(&self.store);
        self.steady = 0;
        let (send, receive) = channel();
        thread::spawn(move || {
            renderer.load_bodies(&cars);
            let _ = send.send(Ok(renderer));
        });
        self.loading = Some(receive);
    }

    fn loaded(&mut self) -> Result<(), String> {
        let Some(receive) = &self.loading else {
            self.dress();
            return Ok(());
        };
        let made = match receive.try_recv() {
            Ok(made) => made,
            Err(TryRecvError::Empty) => return Ok(()),
            Err(TryRecvError::Disconnected) => Err("트랙과 차를 불러오다가 멈췄습니다".into()),
        };
        self.loading = None;
        if self.again {
            self.load_with(made.ok().map(Renderer::into_kit));
            return Ok(());
        }
        let mut renderer = match made {
            Ok(renderer) => renderer,
            Err(reason) => return self.lighten(reason),
        };
        println!("loaded {} {}, graphics memory {:?} MB", self.game.track.id, self.quality, renderer.memory().map(|bytes| bytes >> 20));
        let screen = self.screen.as_ref().expect("screen");
        renderer.effects = self.launch.effects;
        self.governor = Governor::beside(self.window.as_ref().and_then(|window| window.current_monitor()?.refresh_rate_millihertz()));
        renderer.share = share(&self.menu.settings, &self.governor);
        renderer.resize(screen.config.width, screen.config.height);
        self.renderer = Some(renderer);
        self.last = Instant::now();
        self.window.as_ref().expect("window").set_title("Apex");
        if !self.focused {
            self.rest();
        }
        self.dress();
        Ok(())
    }

    fn draw(&mut self) -> Result<(), String> {
        let lost = self.screen.as_ref().is_some_and(|screen| screen.lost.load(Ordering::Relaxed));
        if lost {
            self.failures += 1;
            if self.failures > MOST_FAILURES {
                return self.lighten("그래픽 카드가 자꾸 멈춥니다. 그래픽 드라이버를 최신으로 바꿔 보세요.".into());
            }
            println!("reopening the graphics device");
            self.open()?;
        }
        self.hear_news();
        self.menu.watchable = self.summary.as_ref().and_then(|summary| summary.now.zip(summary.past)).is_some_and(|(now, past)| now.setup != past.setup);
        if let Some(summary) = self.summary.as_mut().filter(|summary| summary.testing) {
            summary.learn(&self.bench);
            self.urge();
        }
        self.loaded()?;
        let dt = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        self.poll(dt);
        self.waited += dt;
        if let Some(Act::Start(mode)) = self.menu.advance(dt) {
            self.sound.ring(Chime::Start);
            self.go_to(mode);
            self.show_cursor();
            if !self.focused {
                self.rest();
            }
        }
        self.call_tune();
        if self.renderer.is_some() && self.is_tuning_up() {
            self.hushed += dt;
        }
        self.introduce();
        let page = self.menu.page().or(self.replay.as_ref().filter(|replay| replay.is_on_podium(&self.game.tape)).map(|_| Page::Result));
        self.sound.score(score(page, self.game.race.as_ref().map(|race| race.phase()), self.opening.as_ref().filter(|opening| !opening.is_skipped()).map(Opening::tune)));
        let mut push = Push::default();
        let held = self.clicked.or_else(|| self.keyboard.direction()).or_else(|| self.devices.direction());
        if !self.menu.is_open() {
            self.repeat.rest(held);
        } else if let Some(press) = self.repeat.advance(held, dt) {
            self.press(press);
        }
        self.hear_pair();
        self.try_out();
        if (self.menu.is_open() && !self.menu.is_halted()) || self.replay.is_some() && self.focused {
            self.idled += dt.min(SLOWEST);
        }
        if self.menu.is_open() {
            self.show_choice();
            self.work_ahead();
        } else if let Some((pair, _)) = &mut self.pair {
            if self.focused && self.renderer.is_some() {
                pair.advance(dt);
                if let Some(heard) = pair.heard(&self.game.track) {
                    self.sound.replay(&self.game.track, &heard, dt);
                }
            }
            if pair.is_over() {
                self.end_pair();
            }
        } else if let Some(replay) = &mut self.replay {
            if self.focused && self.renderer.is_some() {
                replay.advance(&self.game.tape, dt);
                if let Some(heard) = replay.heard(&self.game.tape) {
                    self.sound.replay(&self.game.track, &heard, dt);
                }
            }
            if replay.is_over(&self.game.tape) {
                self.end_replay();
            }
        } else if self.is_showing() {
            if let Some(opening) = self.opening.as_mut().filter(|opening| opening.tune().is_ready()) {
                opening.advance(dt);
            }
        } else if self.renderer.is_some() && self.devices.prompt().is_none() && !self.is_tuning_up() {
            if let Some(opening) = &mut self.opening {
                opening.advance(dt);
            }
            let controller = self.devices.controls().or_else(|| Some(self.touch.controls(self.extent()?)).filter(|_| self.touched)).filter(|_| self.focused);
            let wanted = choose(self.keyboard.controls(), controller, &mut self.typing);
            let watched = self.trying_out().map_or(1, Tryout::pace);
            for _ in 0..watched {
                let rung = match watched {
                    1 => self.haste.run(&mut self.game, &mut self.radio, wanted, dt.min(SLOWEST), HASTING),
                    _ => {
                        self.game.advance(wanted, dt.min(SLOWEST));
                        false
                    }
                };
                if rung {
                    self.sound.ring(Chime::Radio);
                }
                if let Some(tryout) = self.lesson.as_mut().and_then(|lesson| lesson.tryout.as_mut()).filter(|tryout| tryout.stage == Stage::Driving) {
                    tryout.watch(&self.game.timer);
                    if tryout.stage != Stage::Driving {
                        self.sound.ring(Chime::Radio);
                        break;
                    }
                }
            }
            self.sound.hear(&self.game);
            if std::mem::replace(&mut self.warned, self.game.cue.rung) < self.game.cue.rung {
                self.sound.ring(Chime::Brake);
            }
            push = self.feel.watch(&self.game.car, dt);
            self.count(dt);
        }
        self.shake(push);
        self.game.dress = self.menu.trying(&self.profile.wallet.dress());
        let hasty = self.haste.shown(&self.game).is_some_and(|speed| speed.seeking || speed.pace > 1) || self.game.is_hurrying();
        if self.menu.settings.scale == 0 && self.renderer.is_some() && self.focused && !hasty && self.bench.is_idle() {
            self.governor.watch(dt);
        }
        self.rate.count();
        #[cfg(target_arch = "wasm32")]
        self.chores();
        if let Some(screen) = &self.screen {
            let size = Vec2::new(screen.config.width as f32, screen.config.height as f32);
            if let Some(press) = self.flow.advance(&self.menu, size, dt.min(SLOWEST)) {
                self.carry(press);
            }
        }
        self.lifted = if self.renderer.is_none() { 0.0 } else { self.lifted + dt.min(0.05) };
        self.paint()
    }

    #[cfg(target_arch = "wasm32")]
    fn chores(&mut self) {
        crate::sound::pump();
        if !crate::host::turn() && self.menu.is_open() {
            self.bench.turn();
        }
    }

    fn try_out(&mut self) {
        if self.menu.is_open() || self.renderer.is_none() {
            return;
        }
        let Some(tryout) = self.lesson.as_mut().and_then(|lesson| lesson.tryout.as_mut()) else { return };
        if let Some(setup) = tryout.order() {
            self.game.view = View::Trackside;
            self.game.fly(setup);
        }
    }

    fn settle_version(&self) {
        if let Some(folder) = update::folder().filter(|_| self.launch.proving) {
            update::settle(&folder);
        }
    }

    fn wrap_up(&mut self) {
        if self.game.settle() {
            self.tally();
        }
    }

    fn call_tune(&mut self) {
        let id = &self.game.track.id;
        if !self.due || !self.menu.settings.opening || self.called.as_ref() == Some(id) {
            return;
        }
        (self.called, self.hushed) = (Some(id.clone()), 0.0);
        if let Some(tune) = Tune::opening(id).filter(|tune| !tune.is_ready()) {
            thread::spawn(move || tune.load().inspect_err(|error| eprintln!("{error}")));
        }
    }

    fn hear_news(&mut self) {
        let words: Vec<Word> = self.news.iter().flat_map(|news| news.try_iter()).collect();
        for word in words {
            match word {
                Word::Share(share) if self.menu.said().is_none_or(|said| said.starts_with(FETCHING)) => self.menu.tell(format!("{FETCHING} {:.0}%", share * 100.0)),
                Word::Share(_) => {}
                Word::Ready => self.menu.offer_renewal(),
                Word::Trouble(reason) => self.menu.tell(reason),
            }
        }
    }

    fn is_showing(&self) -> bool {
        self.renderer.is_some() && !self.menu.is_open() && self.opening.as_ref().is_some_and(|opening| !opening.is_over())
    }

    fn is_tuning_up(&self) -> bool {
        let lined = self.game.race.as_ref().is_some_and(|race| race.kind == Kind::Race && race.phase() == Phase::Grid);
        self.hushed < LONGEST_HUSH && self.due && lined && self.menu.settings.opening && Tune::opening(&self.game.track.id).is_some_and(|tune| !tune.is_ready())
    }

    fn introduce(&mut self) {
        if !self.due || self.menu.is_open() || self.renderer.is_none() || self.is_tuning_up() {
            return;
        }
        if let Some(opening) = Opening::new(&self.game) {
            self.due = false;
            self.opening = Some(opening).filter(|opening| self.menu.settings.opening && opening.tune().is_ready());
        }
    }

    fn hand_of(&self, plugged: Hold) -> Hold {
        match plugged {
            _ if self.typing => Hold::Keys,
            Hold::Keys if self.touched => Hold::Touch,
            _ => plugged,
        }
    }

    fn named(&self, pad: bool) -> bool {
        pad && !self.typing
    }

    fn paint(&mut self) -> Result<(), String> {
        let hand = self.hand_of(self.devices.hold());
        self.game.name_keys(&self.menu.settings.keys, self.named(self.devices.has_pad()));
        if hand == Hold::Touch {
            self.game.name_touches();
        }
        self.game.brake_key = match self.devices.hold() {
            _ if self.typing => self.menu.settings.keys.name(Action::Brake),
            Hold::Wheel => "페달",
            _ if hand == Hold::Touch => self.game.brake_key,
            _ => self.game.brake_key,
        };
        let still: Option<Still> = if let Some((pair, _)) = &self.pair {
            Some(pair.still(&self.game.track))
        } else if let Some(replay) = self.replay.as_mut().filter(|_| !self.menu.is_open()) {
            replay.still(&self.game.tape, &self.game.track)
        } else if self.is_showing() { self.opening.as_mut().map(|opening| opening.still(&self.game)) } else { None };
        let left = std::mem::replace(&mut self.showed, still.is_some()) && still.is_none();
        self.game.behind = self.launch.behind || self.focused && !self.menu.is_open() && (self.keyboard.looks_behind() || self.devices.looks_behind());
        let turned = std::mem::replace(&mut self.turned, self.game.looks_behind()) != self.game.looks_behind();
        let Some(screen) = &mut self.screen else { return Ok(()) };
        if self.renderer.is_none() {
            thread::sleep(Duration::from_millis(15));
        }
        if let Some(renderer) = &mut self.renderer {
            if let Some(made) = self.dawn.as_ref().and_then(|made| made.try_recv().ok()) {
                let (time, sky) = made?;
                renderer.set_sky(&time, sky);
                self.dawn = None;
            }
        }
        let Some(frame) = screen.frame()? else { return Ok(()) };
        let target = frame.texture.create_view(&TextureViewDescriptor { format: Some(screen.config.format.add_srgb_suffix()), ..Default::default() });
        let size = (screen.config.width, screen.config.height);
        let room = Vec2::new(size.0 as f32, size.1 as f32);
        let game = &self.game;
        let (open, staged) = (self.menu.is_open(), self.menu.is_staged());
        if let Some(renderer) = &mut self.renderer {
            let wanted = share(&self.menu.settings, &self.governor);
            if renderer.share != wanted {
                renderer.share = wanted;
                renderer.resize(screen.config.width, screen.config.height);
            }
            renderer.probing = self.menu.settings.detail;
            let costs = renderer.costs().copied();
            renderer.hud.clear();
            renderer.hud.miles = self.menu.settings.miles;
            if self.launch.hud && !open && still.is_none() {
                let notice = self.notice.as_ref().filter(|(_, since)| since.elapsed().as_secs_f32() < NOTICE_SECONDS);
                let help = match hand {
                    Hold::Pad => PAD_HELP.to_string(),
                    Hold::Wheel => WHEEL_HELP[self.devices.has_look_back() as usize].to_string(),
                    Hold::Touch => TOUCH_HELP.to_string(),
                    Hold::Keys => help(&self.keyboard.keys),
                };
                let note = notice.map(|(text, _)| text.as_str()).or((game.time < HELP_SECONDS && self.lesson.is_none()).then_some(if game.is_driven() { match hand { Hold::Pad => DRIVEN[1], Hold::Touch => DRIVEN[2], _ => DRIVEN[0] } } else { help.as_str() }));
                let prompt = self.devices.prompt();
                let board = game.board().map(|board| Board { speed: self.haste.shown(game), ..board });
                let status = Status {
                    car: &game.car,
                    track: &game.track,
                    timer: &game.timer,
                    fps: self.rate.shown.filter(|_| self.menu.settings.frames),
                    costs: costs.as_ref().filter(|_| self.menu.settings.detail),
                    note: note.filter(|_| prompt.is_none()),
                    radio: self.radio.message(),
                    prompt: prompt.as_ref(),
                    inside: game.view == View::Cockpit,
                    televised: game.view == View::Trackside,
                    board: board.as_ref(),
                    slowing: game.slowing(),
                    helping: game.is_helping(),
                    said: game.cue.said,
                    brake_key: game.brake_key,
                    seconds: game.time,
                };
                let team = &self.season.teams[game.team];
                (renderer.hud.tint, renderer.hud.code) = (team.tint(), team.drivers[game.driver].code.clone());
                renderer.hud.build(room, &status);
            }
            let (camera, mut cars) = if let Some(still) = &still { (still.camera, still.cars.clone()) } else if staged { scene(game, &self.menu, room, self.waited, self.launch.grid, self.flow.look()) } else { (game.camera(), parade(game, self.launch.grid)) };
            if staged {
                renderer.fetch_bodies(&cars);
                if let (Some((team, driver)), false) = (self.parked, renderer.has_bodies(&cars[..1])) {
                    (cars[0].team, cars[0].driver) = (team, driver);
                }
                cars.retain(|car| renderer.has_bodies(&[*car]));
                self.parked = cars.first().map(|car| (car.team, car.driver));
            }
            if !staged {
                let mut bays = renderer.parked(&cars, camera.eye);
                renderer.fetch_bodies(&bays);
                bays.retain(|car| renderer.has_bodies(&[*car]));
                cars.extend(bays);
            }
            let made = if staged || still.is_some() { Default::default() } else { game.works(camera.eye) };
            let works = still.as_ref().map_or(&made, |still| &still.works);
            let plain = crate::shop::Dress::default();
            let own = cars.first().is_none_or(|car| (car.team, car.driver) == (game.team, game.driver));
            let guide = if staged || still.is_some() { Vec::new() } else { game.guide() };
            renderer.hud.display(&game.car, &game.timer);
            renderer.render(&target, size, &Scene {
                camera,
                cars: &cars,
                works,
                particles: still.as_ref().map_or(&game.particles, |still| &still.particles),
                skids: &game.skids,
                guide: &guide,
                dress: if own || staged { &game.dress } else { &plain },
                time: game.time + self.idled + self.opening.as_ref().map_or(0.0, |opening| opening.clock().min(opening.seconds())),
                shutter: if staged { 0.0 } else if still.is_some() { 0.7 } else { shutter(self.menu.settings.blur, self.rate.shown.map_or(0.0, |rate| 1.0 / rate.max(1.0))) },
                start_lights: still.as_ref().and_then(|still| still.air).map_or(game.race.as_ref().map_or(0.0, |race| race.lights()), |air| air.lights),
                own: game.view == View::Cockpit && !game.looks_behind() && !staged && still.is_none(),
                mirrors: matches!(game.view, View::Cockpit | View::Overhead) && !game.looks_behind() && !staged && still.is_none(),
                wet: if staged && self.menu.page().is_some_and(crate::menu::Page::is_indoors) { Default::default() } else { still.as_ref().and_then(|still| still.air).map_or(game.wet(), |air| air.wet) },
                refresh_reflections: true,
                glass: if let Some(still) = &still { still.glass } else if staged { Glass { flare: 0.5, ..Default::default() } } else { game.glass() },
                look: match (&still, &self.opening) {
                    (Some(still), _) => still.look,
                    (None, Some(opening)) if !staged && game.shake => opening.echo(),
                    _ => Look::default(),
                },
                fresh: left || turned || still.as_ref().is_some_and(|still| still.fresh),
            });
        }
        self.canvas.begin();
        let standing = Standing::of(game);
        let pages = Pages { size: room, hold: hand, standing: Some(&standing), season: &self.season, profile: &self.profile, summary: self.summary.as_ref(), flow: &self.flow };
        if open {
            pages.draw(&mut self.canvas, &self.menu);
            pages.ruler(&mut self.canvas, &self.menu, game, self.waited, self.flow.look());
            if self.renderer.is_none() {
                pages.awaiting(&mut self.canvas, &self.menu, self.waited, screen.forge.stage());
            }
        } else if self.renderer.is_none() {
            pages.loading(&mut self.canvas, &self.menu, self.waited, screen.forge.stage());
        }
        if let Some((replay, told)) = self.replay.as_ref().filter(|_| still.is_some()).and_then(|replay| Some((replay, replay.words(&game.tape, |k| game.code(k))?))) {
            pages.recap(&mut self.canvas, game.seat(told.0), if replay.is_on_podium(&game.tape) { "시상대" } else { "다시보기" }, &told.1, &told.2, replay.since());
            if replay.is_ceremony() {
                pages.skippable(&mut self.canvas, replay.since());
            } else {
                pages.steered(&mut self.canvas, self.keyboard.keys.name(Action::Pit), replay.count(&game.tape), replay.is_paused());
            }
        } else if let Some((pair, words)) = self.pair.as_ref().filter(|_| self.renderer.is_some()) {
            pages.pair(&mut self.canvas, pair, game.team, words);
            pages.repeatable(&mut self.canvas);
        } else if let (Some(still), Some(opening)) = (&still, &self.opening) {
            pages.reel(&mut self.canvas, opening.caption(), still);
            pages.skippable(&mut self.canvas, opening.clock());
        }
        let worded = !open && self.renderer.as_ref().is_some_and(|renderer| !renderer.hud.captions.is_empty());
        if let Some(renderer) = self.renderer.as_ref().filter(|_| worded) {
            renderer.hud.caption(&mut self.canvas);
        }
        let taught = self.lesson.as_ref().filter(|_| !open && self.renderer.is_some()).and_then(|lesson| lesson.words(game, &self.keyboard.keys, hand));
        let tryout = self.lesson.as_ref().and_then(|lesson| lesson.tryout.as_ref()).filter(|_| !open && self.renderer.is_some());
        if let Some(tryout) = tryout {
            pages.tryout(&mut self.canvas, tryout, self.season.teams[game.team].tint());
        }
        if let Some(words) = &taught {
            pages.teach(&mut self.canvas, words);
        }
        let steered = self.touched && !open && self.renderer.is_some() && still.is_none() && !game.race.as_ref().is_some_and(|race| race.is_done());
        if steered {
            self.touch.draw(&mut self.canvas, room);
        }
        let lifting = self.renderer.is_some() && self.lifted < CURTAIN_SECONDS;
        if lifting {
            pages.wipe(&mut self.canvas, &self.menu, 1.0 + self.lifted / CURTAIN_SECONDS, 1.0);
        }
        let wiping = self.flow.wipe().filter(|_| !lifting);
        if let Some((phase, side)) = wiping {
            pages.wipe(&mut self.canvas, &self.menu, phase, side);
        }
        if open || self.renderer.is_none() || worded || still.is_some() || taught.is_some() || tryout.is_some() || steered || lifting || wiping.is_some() {
            screen.overlay.draw(&target, size, &mut self.canvas, self.renderer.is_none());
        }
        self.window.as_ref().expect("window").pre_present_notify();
        frame.present();
        if self.renderer.is_none() {
            return Ok(());
        }
        self.steady += 1;
        if self.steady > STEADY_FRAMES {
            self.failures = 0;
            self.care.settle(&self.store);
            if self.steady == STEADY_FRAMES + 1 {
                self.settle_version();
            }
        }
        if self.launch.trace {
            self.report();
        }
        if self.launch.drop_device.is_some_and(|at| self.game.time > at) {
            self.launch.drop_device = None;
            self.screen.as_ref().expect("screen").device.destroy();
        }
        Ok(())
    }

    fn press(&mut self, press: Press) {
        if let Some(held) = self.flow.hurry() {
            self.carry(held);
        }
        let stood = self.menu.item();
        let size = self.screen.as_ref().map(|screen| Vec2::new(screen.config.width as f32, screen.config.height as f32));
        if !size.is_some_and(|size| self.flow.hold(&self.menu, size, press)) {
            self.carry(press);
        }
        self.sound.ring(match press {
            Press::Accept => Chime::Accept,
            Press::Back => Chime::Back,
            _ if self.menu.item() != stood => Chime::Move,
            _ => {
                self.flow.tap();
                Chime::Change
            }
        });
    }

    fn carry(&mut self, press: Press) {
        let before = self.menu.settings.clone();
        let (page, seat) = (self.menu.page(), self.menu.seat());
        let act = self.menu.press(press);
        self.settle(&before);
        if page == Some(Page::Season) && self.menu.page() == page && self.menu.seat() != seat {
            let (team, driver) = self.menu.seat();
            if let Some(season) = &mut self.profile.championship {
                season.sit(team, driver);
            }
            self.changed = Instant::now();
            self.keep_profile();
        }
        if matches!(act, Some(Act::Restart | Act::Leave)) && self.game.settle() {
            self.tally();
        }
        if act == Some(Act::Restart) && self.menu.mode() == Mode::Season && self.game.race.is_some() && !self.is_racing() {
            return self.show_result();
        }
        if matches!(act, Some(Act::Restart | Act::Leave)) && self.menu.mode() == Mode::Season && self.is_racing() && !self.retry(act == Some(Act::Leave)) {
            return self.show_cursor();
        }
        if act == Some(Act::Leave) {
            self.withdraw();
        }
        if let Some([was, now]) = if act == Some(Act::Leave) { self.ease() } else { None } {
            self.menu.tell(format!("상대 실력을 낮췄습니다 ({was:.0} → {now:.0}). 레이스 화면에서 바꿀 수 있습니다."));
        }
        if act == Some(Act::Leave) {
            self.keep_view();
        }
        if matches!(act, Some(Act::Restart | Act::Leave)) {
            self.forget();
            self.lesson = self.lesson.take().filter(|_| act == Some(Act::Restart)).map(|lesson| Lesson::new(lesson.number));
        }
        if act == Some(Act::Restart) {
            self.relieve();
        }
        match act {
            Some(Act::Start(mode)) => {
                let eased = self.ease();
                self.go_to(mode);
                if let Some(eased) = eased {
                    self.say(&easier(eased));
                }
            }
            Some(Act::Restart) if self.game.race.is_some() => self.race_again(),
            Some(Act::Restart) => {
                let view = self.game.view;
                self.game = self.launch.game(self.game.track.clone(), &self.raced(), self.menu.mode());
                self.game.view = view;
                self.recall();
                self.tune();
            }
            Some(Act::Leave) => {
                self.game = self.launch.game(self.game.track.clone(), &self.menu.settings, Mode::Free);
            }
            Some(Act::Deal(id)) if self.profile.wallet.owns(id) => {
                self.profile.wallet.wear(id);
                self.keep_profile();
            }
            Some(Act::Deal(id)) if catalogue().find(id).is_some_and(|goods| goods.price <= self.profile.wallet.credits) => self.menu.open(Page::Confirm),
            Some(Act::Deal(_)) => {}
            Some(Act::Buy(id)) => {
                if self.profile.wallet.buy(id).is_ok() {
                    self.profile.wallet.wear(id);
                    self.keep_profile();
                }
            }
            Some(Act::Order(pack)) => {
                let day = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs() / DAY);
                if self.profile.wallet.is_filled(day) {
                    self.menu.tell("오늘은 이미 충전했습니다. 내일 다시 할 수 있습니다.".into());
                }
                if let Some(order) = self.profile.wallet.refill(pack, day) {
                    self.keep_profile();
                    self.profile.wallet.settle(order, self.till.ask(order));
                    self.keep_profile();
                }
            }
            Some(Act::Match) => self.find_match(),
            Some(Act::Found) => {
                self.profile.championship = Some(self.menu.found());
                let before = self.menu.settings.clone();
                self.menu.settings.forget_the_season();
                self.settle(&before);
                self.keep_profile();
                self.menu.follow(self.profile.championship.as_ref());
                self.menu.show_season();
            }
            Some(Act::Develop(area, bold, kind)) => {
                let Some(season) = &mut self.profile.championship else { return };
                if season.growth.coming[area].is_some() {
                    self.menu.tell("이미 만들고 있습니다. 도착한 뒤에 이어서 개발할 수 있습니다.".into());
                } else if !season.arrives(bold) {
                    self.menu.tell("남은 그랑프리 안에 도착하지 못합니다.".into());
                } else if season.growth.order(area, bold, kind) {
                    self.menu.follow(self.profile.championship.as_ref());
                    self.keep_profile();
                } else if season.growth.price(area).is_some() {
                    self.menu.tell("개발 점수가 모자랍니다. 그랑프리를 마치면 받습니다.".into());
                } else {
                    self.menu.tell("이미 끝까지 개발했습니다.".into());
                }
            }
            Some(Act::Replay) => {
                if self.game.tape.is_empty() {
                    self.menu.tell("다시 볼 장면이 없습니다.".into());
                } else {
                    self.menu.shut();
                    self.replay = Some(Replay::of(&self.game));
                }
            }
            Some(Act::Pair) => self.compare(),
            Some(Act::Trial) => {
                if let Some(season) = &mut self.profile.championship {
                    season.test();
                    self.menu.follow(self.profile.championship.as_ref());
                    self.keep_profile();
                }
            }
            Some(Act::Renew) => match update::again() {
                Ok(()) => self.over = true,
                Err(error) => self.menu.tell(error),
            },
            Some(Act::Quit) => self.over = true,
            Some(Act::Resume) | None => {}
        }
        if self.menu.page() != Some(Page::Settings) && self.quality != self.menu.settings.quality {
            self.load();
        }
        self.show_cursor();
    }

    fn retry(&mut self, leaving: bool) -> bool {
        let Some(season) = self.profile.championship.as_mut().filter(|season| season.is_at(&self.game.track.id)) else { return true };
        if season.retry() {
            if leaving {
                season.leave();
            }
            let left = season.retries();
            self.keep_profile();
            if leaving {
                self.menu.tell(match left {
                    0 => "이번 그랑프리는 한 번만 더 달릴 수 있습니다.".into(),
                    left => format!("이번 그랑프리는 {}번 더 달릴 수 있습니다.", left + 1),
                });
            }
            return true;
        }
        if !leaving {
            self.menu.open(Page::Pause);
            self.menu.tell("이번 그랑프리는 더 다시 시작할 수 없습니다.".into());
            return false;
        }
        season.forfeit(&self.game.seats().0);
        self.menu.tell("끝내지 않고 나가서 이번 그랑프리는 꼴찌로 처리했습니다.".into());
        self.settle_season();
        true
    }

    fn settle_season(&mut self) {
        if let Some(season) = &mut self.profile.championship {
            self.profile.wallet.earn(season.claim());
        }
        self.menu.follow(self.profile.championship.as_ref());
        self.keep_profile();
    }

    fn settle(&mut self, before: &Settings) {
        if self.menu.settings != *before {
            self.kept = self.menu.settings.clone();
            self.changed = Instant::now();
            if matches!(self.menu.page(), Some(Page::Garage | Page::Prepare)) {
                let setup = *self.menu.settings.setup();
                if self.menu.is_midrace() { self.game.plan_setup(setup) } else { self.game.set_setup(setup) }
            }
            self.tune();
            self.keep();
        }
    }

    fn collect(&mut self) {
        if self.profile.unread {
            self.menu.tell("기록 파일을 읽지 못해 이번에는 기록을 저장하지 않습니다. 게임을 껐다가 다시 켜 주세요.".into());
        }
        if self.kept.unread {
            self.menu.tell("설정 파일을 읽지 못해 이번에는 바꾼 설정을 저장하지 않습니다. 게임을 껐다가 다시 켜 주세요.".into());
        }
        if self.profile.damaged {
            self.menu.tell("기록 파일이 손상되어 읽을 수 있는 것만 되살렸습니다. 원래 파일은 profile.json.broken으로 남겼습니다.".into());
        }
        match self.profile.championship.as_mut().and_then(Championship::resume) {
            Some(Left::Tries(left)) => {
                self.settle_season();
                self.menu.tell(match left {
                    0 => "지난번에 시즌 그랑프리 도중에 게임이 꺼졌습니다. 이번이 마지막 기회입니다.".into(),
                    left => format!("지난번에 시즌 그랑프리 도중에 게임이 꺼졌습니다. 이번 말고도 {left}번 더 다시 달릴 수 있습니다."),
                });
            }
            Some(Left::Last) => {
                self.settle_season();
                self.menu.tell("시즌 그랑프리를 끝내지 않고 게임을 꺼서 꼴찌로 처리했습니다.".into());
            }
            None => {}
        }
        let Some(lost) = self.profile.settle() else { return };
        self.keep_profile();
        self.menu.tell(format!("지난 경쟁전을 끝내지 않고 나가서 꼴찌로 처리했습니다. 점수 {lost:+.0}"));
    }

    fn withdraw(&mut self) {
        if self.profile.staked.is_some() {
            let done = self.game.race.as_ref().is_some_and(|race| race.kind == Kind::Race && race.is_done());
            self.profile.leave(&self.game.abandoned(RIVALS + 1), done);
            self.keep_profile();
        }
    }

    fn is_racing(&self) -> bool {
        self.game.race.as_ref().is_some_and(|race| race.kind != Kind::Race || race.phase() != Phase::Over)
    }

    fn race_again(&mut self) {
        let over = self.game.race.as_ref().is_some_and(|race| race.kind == Kind::Race && (race.is_done() || race.phase() == Phase::Over));
        let eased = self.ease();
        if self.menu.mode() == Mode::Race && (over || eased.is_some()) {
            self.game.level = self.menu.settings.level;
        }
        self.game.restart();
        if let Some(eased) = eased {
            self.say(&easier(eased));
        }
    }

    fn ease(&mut self) -> Option<[f32; 2]> {
        let outcome = self.game.given_up().filter(|_| self.menu.mode() == Mode::Race)?;
        let eased = self.follow(&outcome)?;
        self.kept = self.menu.settings.clone();
        self.keep();
        Some(eased)
    }

    fn raced(&self) -> Settings {
        Settings { team: self.game.team, driver: self.game.driver, tyre: self.game.tyre, laps: self.menu.settings.laps.min(self.menu.circuit().laps), ..self.menu.settings.clone() }
    }

    fn forget(&mut self) {
        (self.summary, self.ended, self.record) = (None, None, false);
        (self.opening, self.replay) = (None, None);
        self.stood = self.menu.settings.aids.stage();
        self.haste.rest();
    }

    fn find_match(&mut self) {
        let chance = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |t| t.subsec_nanos() as f32 / 1e9);
        let circuit = self.profile.matched(chance);
        self.keep_profile();
        self.menu.reveal(&circuit, self.profile.level());
        self.go_to(Mode::Free);
    }

    fn agreed(&self, mode: Mode) -> Settings {
        let chosen = Settings { circuit: self.menu.circuit().id.clone(), ..self.menu.settings.clone() };
        match mode {
            Mode::Ranked => Settings { cars: RIVALS + 1, level: self.profile.level(), qualifying: true, ..chosen },
            Mode::Season => {
                let season = self.profile.championship.clone().unwrap_or_default();
                Settings { team: season.team, driver: season.driver, cars: season.cars.max(2), laps: season.laps(self.menu.circuit().laps), level: season.terms.level, ..chosen }
            }
            Mode::School(number) => {
                let plan = Lesson::new(number).plan();
                Settings { circuit: plan.circuit.into(), cars: plan.cars, laps: plan.laps, level: plan.level, qualifying: plan.qualifying, aids: plan.aids, ..chosen }
            }
            _ => chosen,
        }
    }

    fn recall(&mut self) {
        let known = self.store.load(&trace_file(&self.game.track.id)).unwrap_or_else(|error| {
            eprintln!("{error}");
            None
        });
        if let Some(reference) = known {
            self.game.recall(reference);
        }
    }

    fn greet(&mut self) {
        self.profile.greeted = true;
        self.keep_profile();
        self.teach(0);
    }

    fn teach(&mut self, number: usize) {
        self.menu.teach(number);
        self.go_to(self.menu.mode());
    }

    fn keep_view(&mut self) {
        if self.lesson.as_ref().is_none_or(|lesson| lesson.tryout.is_none()) {
            self.launch.view = self.game.view;
        }
    }

    fn trying_out(&self) -> Option<&Tryout> {
        self.lesson.as_ref().and_then(|lesson| lesson.tryout.as_ref())
    }

    fn go_to(&mut self, mode: Mode) {
        if matches!(mode, Mode::Free | Mode::Race) && !self.menu.is_open() && self.profile.withholds(&self.agreed(mode).circuit) {
            self.menu.open(Page::Main);
            self.menu.tell(WITHHELD.into());
            return;
        }
        self.wrap_up();
        self.forget();
        self.relieve();
        self.lifted = 0.0;
        let mut agreed = self.agreed(mode);
        let same = self.game.track.id == agreed.circuit;
        let track = if same { Ok(self.game.track.clone()) } else { Track::named(&agreed.circuit) };
        match track {
            Ok(track) => {
                if mode == Mode::Ranked {
                    agreed.laps = ranked_laps(&Arc::new(Ladder::new(&track)));
                }
                self.keep_view();
                self.launch.start = None;
                self.launch.cast = self.profile.championship.as_ref().and_then(Championship::field).unwrap_or_default();
                self.launch.duel = self.profile.duel;
                self.launch.growth = self.profile.championship.as_ref().map_or_else(Default::default, |season| [season.growth, season.rivals()]);
                let fresh = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |t| t.as_secs() as u32);
                self.launch.omen = self.profile.championship.as_mut().filter(|_| mode == Mode::Season).map(|season| season.omen(fresh));
                self.game = self.launch.game(track, &agreed, mode);
                self.recall();
                if mode == Mode::Ranked {
                    self.profile.stake(&agreed.circuit, agreed.level, agreed.cars);
                    self.keep_profile();
                }
                if let (Mode::Season, Some(season)) = (mode, &mut self.profile.championship) {
                    season.enter(&self.game.seats().0);
                    self.keep_profile();
                }
                self.due = !matches!(mode, Mode::School(_));
                self.called = None;
                self.call_tune();
                self.lesson = if let Mode::School(number) = mode { Some(Lesson::new(number)) } else { None };
                self.light();
                if !same {
                    self.load();
                }
                if self.devices.unknown().is_some() {
                    self.say(UNKNOWN);
                }
            }
            Err(reason) => {
                eprintln!("{reason}");
                self.menu.open(Page::Main);
            }
        }
    }

    fn work_ahead(&mut self) {
        let mode = self.menu.heading();
        if !self.menu.is_open() || mode.is_alone() || self.changed.elapsed().as_secs_f32() < CALM_SECONDS || self.working.as_ref().is_some_and(|work| !work.is_finished()) {
            return;
        }
        let agreed = self.agreed(mode);
        let wish = (agreed.circuit.clone(), *agreed.setup(), tested(agreed.level, false));
        if self.ahead.as_ref() != Some(&wish) {
            self.ahead = Some(wish.clone());
            self.working = Some(thread::spawn(move || {
                lost(&wish.0, &wish.1, wish.2);
            }));
        }
    }

    fn scout(&mut self, circuit: &str) {
        if self.working.as_ref().is_none_or(|work| work.is_finished()) {
            let chosen = self.raced();
            let (circuit, setup, level) = (circuit.to_string(), *chosen.setup(), tested(chosen.level, false));
            self.working = Some(thread::spawn(move || {
                lost(&circuit, &setup, level);
            }));
        }
    }

    fn show_choice(&mut self) {
        if !self.menu.is_paused() && self.changed.elapsed().as_secs_f32() > CALM_SECONDS {
            let chosen = &self.menu.settings;
            (self.game.team, self.game.driver) = self.menu.seat();
            self.game.tyre = chosen.tyre;
            if matches!(self.menu.page(), Some(Page::Race | Page::Free)) {
                self.game.weather = Weather::sample(chosen.weather);
            }
            self.light();
        }
    }

    fn light(&mut self) {
        let wanted = Time::under(self.menu.hour(), self.game.is_fair());
        if self.time.name == wanted && self.time.place == self.game.track.id {
            return;
        }
        let Ok(time) = Time::named(wanted).map(|time| time.over(&self.game.track.id)) else { return };
        self.time = time.clone();
        let street = self.game.track.street;
        let (send, receive) = channel();
        thread::spawn(move || {
            let _ = send.send(assets::Sky::load(&time, street).map(|sky| (time, sky)));
        });
        self.dawn = Some(receive);
    }

    fn tune(&mut self) {
        let chosen = &self.menu.settings;
        let part = |value: u32| value as f32 / 100.0;
        self.sound.set_mix(Mix { master: part(chosen.volume), engine: part(chosen.engine), others: part(chosen.others), effects: part(chosen.effects), crowd: part(chosen.crowd), music: part(chosen.music) });
        let aids = self.agreed(self.menu.mode()).aids;
        if self.menu.is_paused() || !self.menu.is_open() {
            self.game.set_aids(Aids { auto: aids.auto || self.launch.autopilot, ..aids });
        }
        self.game.shake = self.menu.settings.shake;
        self.devices.reach = self.menu.settings.wheel as f32 / 100.0;
        (self.devices.dead, self.devices.curve) = (self.menu.settings.dead as f32 / 100.0, CURVES[self.menu.settings.curve]);
        self.game.field = self.menu.settings.field as f32;
        self.game.pillar = PILLARS[self.menu.settings.pillar];
        self.stretch();
        self.keyboard.keys = self.menu.settings.keys.clone();
        if self.sound.is_muted() != self.menu.settings.muted {
            self.sound.toggle_mute();
        }
    }

    fn stretch(&self) {
        let Some(window) = &self.window else { return };
        if window.fullscreen().is_some() != self.menu.settings.full {
            window.set_fullscreen(self.menu.settings.full.then_some(Fullscreen::Borderless(None)));
        }
    }

    fn count(&mut self, dt: f32) {
        if let Some(lesson) = self.lesson.as_mut().filter(|lesson| !lesson.is_over()) {
            lesson.watch(&self.game, dt);
            if lesson.is_over() && self.profile.lessons.insert(lesson.number) {
                self.keep_profile();
            }
        }
        if self.lesson.is_none() && self.game.aids.trust != self.menu.settings.aids.trust {
            (self.menu.settings.aids.trust, self.kept.aids.trust) = (self.game.aids.trust, self.game.aids.trust);
            self.keep();
        }
        if let Some(best) = self.game.fresh_best() {
            self.record |= self.profile.lap(&self.game.track.id, best);
            self.keep_profile();
        }
        if let Some(reference) = self.game.fresh_reference() {
            if let Err(error) = self.store.save(&trace_file(&self.game.track.id), &reference) {
                eprintln!("{error}");
            }
        }
        self.tally();
        if let Some(since) = &mut self.ended {
            *since += dt;
            if *since > RESULT_SECONDS {
                self.show_result();
            }
        }
    }

    fn tally(&mut self) {
        if let Some(outcome) = self.game.outcome() {
            let ranked = self.menu.mode() == Mode::Ranked;
            let before = self.profile.notebook().remove(&outcome.circuit).unwrap_or_default();
            let past = Past::of(&self.game).filter(|_| !matches!(self.menu.mode(), Mode::School(_))).and_then(|now| self.profile.remember(&outcome.circuit, now));
            let gained = self.profile.finish(&outcome, ranked);
            self.keep_profile();
            let stage = self.game.aids.stage();
            let taught = matches!(self.menu.mode(), Mode::School(_));
            let trusted = (!taught && self.game.aids.brake && stage != self.stood).then_some([self.stood, stage]);
            if let (Mode::School(_) | Mode::Race, Some(level)) = (self.menu.mode(), outcome.pace) {
                let fresh = self.profile.races == 1;
                if (taught || fresh) && self.profile.taught(level) && fresh && self.menu.settings.follow {
                    let before = self.menu.settings.clone();
                    self.menu.suggest(level);
                    self.settle(&before);
                    self.keep_profile();
                }
            }
            let moved = self.follow(&outcome);
            self.keep_profile();
            let eased = self.profile.is_struggling(outcome.level) && !(self.game.aids.steer && self.game.aids.brake) && !self.game.aids.auto && !outcome.carried && !taught;
            self.menu.settings.know(&noted(&self.game.track.id, self.menu.mode() == Mode::Season), self.game.raced_setup());
            self.kept = self.menu.settings.clone();
            self.keep();
            self.game.duel = self.profile.duel;
            let mut grown = 0;
            if let (Mode::Season, Some(season)) = (self.menu.mode(), &mut self.profile.championship) {
                let (order, finished) = self.game.seats();
                let before = season.growth.points;
                if season.score(&self.game.track.id, &order, finished) {
                    grown = season.growth.points - before;
                    self.settle_season();
                }
            }
            self.summary = Summary::of(&self.game, gained, Profile::reward(&outcome, ranked) + self.profile.prize, self.record, past);
            if let Some(summary) = &mut self.summary {
                summary.duel = self.profile.duel.filter(|duel| outcome.beaten.is_some() && outcome.foe == Some(duel.foe));
                (summary.grown, summary.moved, summary.trusted, summary.eased) = (grown, moved, trusted, eased);
                summary.ago = before.iter().position(|known| Some(*known) == past).unwrap_or(0) + 1;
                summary.stopped = self.radio.verdict.clone();
                self.bench.want(&summary.circuit, &summary.wishes(), &summary.day);
                summary.learn(&self.bench);
            }
            self.ended = Some(0.0);
        }
    }

    fn follow(&mut self, outcome: &Outcome) -> Option<[f32; 2]> {
        let run = self.profile.streak(outcome);
        let level = match (self.menu.mode(), &mut self.profile.championship) {
            _ if !self.menu.settings.follow => return None,
            (Mode::Race, _) if self.menu.settings.level == self.game.level => &mut self.menu.settings.level,
            (Mode::Season, Some(season)) if season.is_at(&outcome.circuit) => &mut season.terms.level,
            _ => return None,
        };
        let was = std::mem::replace(level, chased(*level, outcome, run));
        (was != *level).then_some([was, *level])
    }

    fn urge(&mut self) {
        let told = self.summary.as_ref().filter(|summary| !summary.testing);
        let change = told.and_then(|summary| summary.step).map(|step| step.change);
        self.menu.urge(change, told.and_then(|summary| Some((summary.circuit.clone(), summary.lost()?))));
    }

    fn relieve(&mut self) {
        if let Some(quality) = self.lower.take().filter(|_| self.quality == self.menu.settings.quality) {
            (self.menu.settings.quality, self.kept.quality) = (quality.into(), quality.into());
            self.spared = false;
            self.keep();
        }
    }

    fn spare(&mut self) {
        let chosen = &self.menu.settings;
        if chosen.scale != 0 || self.menu.said().is_some() || !self.governor.is_strained() || self.launch.asked.quality.is_some() || std::mem::replace(&mut self.spared, true) {
            return;
        }
        let lower = QUALITIES.iter().position(|quality| *quality == self.quality).and_then(|at| at.checked_sub(1)).map(|at| QUALITIES[at]);
        self.lower = lower;
        self.menu.tell(match lower {
            Some(quality) => format!("이 컴퓨터에는 화질이 무거워서, 다음 레이스부터 \"{}\"으로 낮춥니다. 설정에서 되돌릴 수 있습니다.", crate::pages::quality_name(quality)),
            None => "가장 낮은 화질에서도 화면이 느립니다. 레이스에서 차 수를 줄이면 부드러워집니다.".into(),
        });
    }

    fn show_result(&mut self) {
        let ended = self.ended.take().is_some();
        self.game.tape.close();
        self.urge();
        self.replay = Replay::ceremony(&self.game).filter(|_| ended && !self.menu.is_open());
        if self.replay.is_none() {
            self.menu.open(Page::Result);
            self.spare();
            self.show_cursor();
        }
    }

    fn go_on(&mut self) {
        if let Some(lesson) = &mut self.lesson {
            let done = lesson.is_over();
            match &mut lesson.tryout {
                Some(tryout) => {
                    if tryout.accept() {
                        return;
                    }
                    self.sound.ring(Chime::Accept);
                    self.menu.pause();
                    self.menu.point(Item::Leave);
                    return self.carry(Press::Accept);
                }
                None if done && lesson.number == 0 => {
                    self.sound.ring(Chime::Accept);
                    return self.teach(TRYOUT);
                }
                None => {}
            }
        }
        if self.haste.shown(&self.game).is_some() {
            self.haste.seek(&self.game);
            return self.sound.ring(Chime::Accept);
        }
        let over = self.game.race.as_ref().is_some_and(|race| race.kind == Kind::Race && race.phase() == Phase::Over);
        if over && self.summary.is_some() {
            self.show_result();
        } else {
            self.game.proceed();
        }
    }

    fn keep_profile(&mut self) {
        self.menu.aim(Quest::of(&self.profile));
        self.menu.notebook = self.profile.notebook();
        let saved = self.profile.save(&self.store);
        if !self.profile.unread {
            self.warn(saved);
        }
    }

    fn keep(&mut self) {
        let saved = self.kept.save(&self.store);
        if !self.kept.unread {
            self.warn(saved);
        }
    }

    fn warn(&mut self, saved: Result<(), String>) {
        let Err(error) = saved else { return };
        eprintln!("{error}");
        if !std::mem::replace(&mut self.unsaved, true) {
            self.menu.tell(format!("기록을 저장하지 못했습니다. 저장 공간과 폴더 권한을 확인하세요: {}", self.store.folder().display()));
        }
    }

    fn compare(&mut self) {
        let over = self.menu.page() == Some(Page::Result);
        let raced = self.summary.as_ref().filter(|_| over).and_then(|summary| Some(([summary.now?.setup, summary.past?.setup], summary.day)));
        let tried = self.menu.shift().filter(|_| !over).map(|(own, before, _)| ([*own, *before], self.menu.day()));
        let Some((setups, day)) = raced.or(tried).filter(|_| self.pairing.is_none()) else { return };
        if self.menu.is_paused() && self.game.track.id != self.menu.circuit().id {
            return self.menu.tell("다음 서킷으로 넘어간 뒤에 볼 수 있습니다.".into());
        }
        let circuit = if over { self.game.track.id.clone() } else { self.menu.circuit().id.clone() };
        let (seat, words) = (if over { (self.game.team, self.game.driver) } else { self.menu.seat() }, swapped(&setups[1], &setups[0]));
        let (send, receive) = channel();
        thread::spawn(move || {
            let _ = send.send(Pair::of(&circuit, setups, &day, seat));
        });
        self.pairing = Some((receive, words));
        self.menu.tell("두 세팅의 차를 같은 코너에 세우고 있습니다.".into());
    }

    fn hear_pair(&mut self) {
        let Some(made) = self.pairing.as_ref().and_then(|(made, _)| match made.try_recv() {
            Ok(made) => Some(made),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(None),
        }) else {
            return;
        };
        let Some((_, words)) = self.pairing.take() else { return };
        let over = self.menu.page() == Some(Page::Result) && self.menu.watchable;
        if !over && !self.menu.is_comparable() {
            return;
        }
        let Some(pair) = made else { return self.menu.tell("두 세팅이 거의 똑같이 달려서 보여 줄 코너가 없습니다.".into()) };
        if !over && self.game.track.id != self.menu.circuit().id {
            let agreed = self.agreed(self.menu.heading());
            let Ok(track) = Track::named(&agreed.circuit) else { return };
            self.keep_view();
            self.game = self.launch.game(track, &agreed, Mode::Free);
            self.light();
            self.load();
        }
        self.menu.step_aside();
        self.pair = Some((pair, words));
        self.show_cursor();
    }

    fn end_pair(&mut self) -> bool {
        let Some((pair, _)) = self.pair.take() else { return false };
        self.menu.step_back();
        self.menu.tell(pair.verdict());
        self.show_cursor();
        true
    }

    fn end_replay(&mut self) {
        let asked = self.replay.take().is_some_and(|replay| !replay.is_ceremony());
        self.menu.open(Page::Result);
        if asked {
            self.menu.point(Item::Replay);
        } else {
            self.spare();
        }
        self.show_cursor();
    }

    fn pass_over(&mut self) -> bool {
        if self.end_pair() {
            return true;
        }
        if self.replay.is_some() && !self.menu.is_open() {
            self.end_replay();
            return true;
        }
        let showing = self.is_showing();
        if let Some(opening) = self.opening.as_mut().filter(|_| showing) {
            opening.skip();
        }
        showing
    }

    fn leaf(&mut self, press: Press) -> bool {
        if let Some((pair, _)) = self.pair.as_mut().filter(|_| press == Press::Left) {
            pair.rewind();
            self.sound.ring(Chime::Change);
            return true;
        }
        let Some(replay) = self.replay.as_mut().filter(|_| !self.menu.is_open()) else { return false };
        match press {
            Press::Left | Press::Right => {
                if replay.turn(&self.game.tape, if press == Press::Left { -1 } else { 1 }) {
                    self.sound.ring(Chime::Change);
                }
            }
            _ => return false,
        }
        true
    }

    fn tap(&mut self) {
        if self.pass_over() {
            return;
        }
        if let Some(held) = self.flow.hurry() {
            self.carry(held);
        }
        if let Some(size) = self.extent() {
            self.click(size);
        }
    }

    fn is_held_up(&self) -> bool {
        let halted = self.game.board().is_some_and(|board| board.waiting.is_some() || board.briefing.is_some() || board.handover.is_some() || board.over || board.done);
        halted || self.haste.shown(&self.game).is_some() || self.lesson.as_ref().is_some_and(|lesson| lesson.is_over())
    }

    fn is_steered_by_touch(&self) -> bool {
        self.touched && !self.menu.is_open() && !self.is_showing() && self.renderer.is_some() && self.replay.is_none() && self.pair.is_none()
    }

    fn feel(&mut self, finger: winit::event::Touch) {
        let Some(size) = self.extent() else { return };
        let at = Vec2::new(finger.location.x as f32, finger.location.y as f32);
        self.touched = true;
        let started = finger.phase == TouchPhase::Started;
        self.typing &= !started;
        let choosing = !self.menu.is_open() && self.renderer.is_some() && (self.replay.is_some() || self.pair.is_some() || self.trying_out().is_some());
        let third = (at.x / size.x * 3.0) as usize;
        match finger.phase {
            TouchPhase::Started if choosing => self.obey(Command::Press([Press::Left, Press::Accept, Press::Right][third.min(2)])),
            TouchPhase::Started if self.is_steered_by_touch() && self.is_held_up() && !Pad::ALL.iter().any(|pad| pad.command().is_some() && pad.area(size).holds(at)) => self.obey(Command::Press(Press::Accept)),
            TouchPhase::Started if self.is_steered_by_touch() => {
                if let Some(command) = self.touch.press(finger.id, at, size) {
                    self.obey(command);
                    if self.menu.is_open() {
                        self.touch.release_all();
                    }
                }
            }
            TouchPhase::Started => {
                self.touch.release_all();
                self.clicked = None;
                self.hover(size, at);
                self.cursor = at;
                let back = self.menu.page().filter(|_| self.menu.is_open()).and_then(|page| back_area(size, page));
                match back.filter(|area| area.holds(at)) {
                    Some(_) => self.press(Press::Back),
                    None => self.tap(),
                }
            }
            TouchPhase::Moved => self.touch.slide(finger.id, at),
            TouchPhase::Ended | TouchPhase::Cancelled => {
                self.touch.lift(finger.id);
                self.clicked = None;
            }
        }
    }

    fn strike(&mut self, code: KeyCode) -> bool {
        if self.is_showing() {
            return self.pass_over();
        }
        match menu_key(code) {
            Some(Press::Accept | Press::Back) => self.pass_over(),
            Some(press) => self.leaf(press),
            None => false,
        }
    }

    fn pause(&mut self) {
        if self.pass_over() && self.menu.is_open() {
            return;
        }
        self.menu.finished = self.game.race.as_ref().is_some_and(|race| race.player.is_some_and(|k| race.racers[k].finish.is_some()));
        self.menu.pause();
        self.spare();
        self.show_cursor();
    }

    fn show_cursor(&self) {
        if let Some(window) = &self.window {
            window.set_cursor_visible(self.menu.is_open());
        }
    }

    fn extent(&self) -> Option<Vec2> {
        self.screen.as_ref().map(|screen| Vec2::new(screen.config.width as f32, screen.config.height as f32))
    }

    fn hover(&mut self, size: Vec2, at: Vec2) {
        self.cursor = at;
        let Some((item, _)) = hit(size, &self.menu, at) else { return };
        if item != Item::Past && self.perch.is_some_and(|from| is_reaching(size, &self.menu, from, at)) {
            return;
        }
        self.perch = Some(at).filter(|_| item == Item::Past);
        self.menu.point(item);
    }

    fn click(&mut self, size: Vec2) {
        if let Some(leaf) = leaf_at(size, &self.menu, self.cursor) {
            let before = self.menu.settings.clone();
            self.menu.turn_to(leaf);
            self.sound.ring(if self.menu.settings == before { Chime::Move } else { Chime::Change });
            self.settle(&before);
        } else if let Some((item, press)) = hit(size, &self.menu, self.cursor) {
            self.perch = None;
            self.menu.point(item);
            if let Some(press) = press {
                self.press(press);
                self.clicked = Some(press);
            }
        }
    }

    fn shake(&mut self, push: Push) {
        let strength = if self.focused { self.menu.settings.force as f32 / 100.0 } else { 0.0 };
        let way = if self.menu.settings.flipped { -1.0 } else { 1.0 };
        self.plugs.shake(push.low * strength, push.high * strength);
        self.force.push(push.turn * strength * way);
    }

    fn poll(&mut self, dt: f32) {
        let signals = self.plugs.poll();
        if let (true, Some(window)) = (signals.iter().any(|signal| matches!(signal, Signal::Connected { .. })), &self.window) {
            self.force.find(window);
        }
        for signal in signals {
            self.devices.in_menu(self.menu.is_open());
            let (before, whole, unknown) = (self.devices.controls().is_some(), self.devices.is_whole(), self.devices.unknown().is_some());
            let command = self.devices.apply(signal);
            if self.devices.unknown().is_some() && !unknown {
                self.say(UNKNOWN);
            } else if (self.devices.was_in_hand() || before && self.devices.controls().is_none() || whole && !self.devices.is_whole()) && self.devices.prompt().is_none() {
                self.say(UNPLUGGED);
                if !self.menu.is_open() && self.replay.is_none() && self.pair.is_none() && !self.is_showing() && !self.game.is_driven() && !self.typing {
                    self.pause();
                    self.menu.tell(UNPLUGGED.into());
                }
            }
            if let Some(command) = command.filter(|_| self.focused) {
                self.typing &= !self.menu.is_open();
                self.obey(command);
            }
            self.keep_binding();
        }
        self.devices.advance(dt);
    }

    fn say(&mut self, text: &str) {
        self.notice = Some((text.into(), Instant::now()));
    }

    fn keep_binding(&mut self) {
        if let Some(binding) = self.devices.finished() {
            if let Err(error) = self.store.save(BINDING, &binding) {
                eprintln!("{error}");
            }
            self.say(READY);
        }
    }

    fn key(&mut self, code: KeyCode, repeat: bool) {
        if self.menu.asking().is_some() {
            if !repeat {
                let before = self.menu.settings.clone();
                self.menu.type_key(code);
                self.settle(&before);
            }
            return;
        }
        self.typing |= self.menu.is_open();
        let command = self.keyboard.press(code);
        if let Some(press @ (Press::Left | Press::Right)) = menu_key(code).filter(|_| !repeat && !self.menu.is_open() && (self.trying_out().is_some() || self.haste.shown(&self.game).is_some())) {
            return self.obey(Command::Press(press));
        }
        if repeat {
            return;
        }
        if self.menu.is_open() {
            if let Some(press) = menu_key(code) {
                self.press(press);
            } else if command == Some(Command::Full) {
                self.obey(Command::Full);
            }
        } else if let Some(command) = command {
            self.obey(command);
        } else {
            self.strike(code);
        }
    }

    fn obey(&mut self, command: Command) {
        if command == Command::Full {
            let before = self.menu.settings.clone();
            self.menu.settings.full = !before.full;
            return self.settle(&before);
        }
        if self.menu.is_open() {
            match command {
                Command::Press(press) => self.press(press),
                Command::Pause if self.menu.is_paused() => {
                    self.menu.pause();
                    self.press(Press::Back);
                }
                _ => {}
            }
            return;
        }
        let filmed = self.replay.is_some() || self.pair.is_some();
        if let Command::Press(press @ (Press::Left | Press::Right)) = command {
            if self.leaf(press) {
                return;
            }
        }
        if let Some(replay) = self.replay.as_mut().filter(|_| command == Command::Pit && !self.menu.is_open()) {
            replay.pause();
            return;
        }
        if filmed && command != Command::Mute && !matches!(command, Command::Pause | Command::Quit | Command::Skip | Command::Press(Press::Accept | Press::Back)) {
            return;
        }
        if !(filmed && command == Command::Mute) && self.pass_over() {
            return;
        }
        let ranked = self.menu.mode() == Mode::Ranked;
        match command {
            Command::NextTrack | Command::NewRace | Command::NextTime | Command::Easier | Command::Harder if ranked => self.say("경쟁전에서는 쓸 수 없습니다"),
            Command::NextTrack | Command::NewRace | Command::NextTime | Command::Easier | Command::Harder if self.menu.mode() == Mode::Season && self.game.race.is_some() => self.say("시즌에서는 쓸 수 없습니다"),
            Command::NextTrack | Command::NewRace | Command::NextTime | Command::Easier | Command::Harder if self.lesson.is_some() => self.say("연습 중에는 쓸 수 없습니다"),
            Command::NextTrack | Command::NewRace if self.is_racing() && !self.confirm.agrees(command, self.waited) => {
                if command == Command::NextTrack {
                    self.scout(self.following());
                }
                self.say(if command == Command::NewRace { "한 번 더 누르면 이 레이스를 버리고 새로 시작합니다" } else { "한 번 더 누르면 이 레이스를 버리고 서킷을 바꿉니다" });
            }
            Command::Press(Press::Accept) if self.devices.prompt().is_none() => self.go_on(),
            Command::Press(press @ (Press::Left | Press::Right)) => {
                if let Some(tryout) = self.lesson.as_mut().and_then(|lesson| lesson.tryout.as_mut()).filter(|tryout| tryout.stage == Stage::Choosing) {
                    tryout.turn(if press == Press::Left { -1 } else { 1 });
                    self.sound.ring(Chime::Change);
                } else if self.haste.shown(&self.game).is_some() {
                    self.haste.turn(if press == Press::Left { -1 } else { 1 });
                    self.sound.ring(Chime::Change);
                }
            }
            Command::Press(_) => {}
            Command::Pause => {
                if self.devices.prompt().is_none() {
                    self.pause();
                }
            }
            Command::NextTime => {
                self.menu.settings.time = Time::named(&self.menu.settings.time).unwrap_or_else(|_| self.time.clone()).next().name;
                self.light();
            }
            Command::NextTrack => match Track::named(self.following()) {
                Ok(track) => {
                    self.launch.view = self.game.view;
                    self.launch.start = None;
                    self.wrap_up();
                    let eased = self.ease();
                    self.menu.settings.circuit = track.id.clone();
                    self.launch.duel = self.profile.duel;
                    self.game = self.launch.game(track, &self.raced(), self.menu.mode());
                    self.light();
                    self.recall();
                    self.forget();
                    let name = self.game.track.name.to_uppercase();
                    self.say(&eased.map_or(name.clone(), |eased| format!("{name}. {}", easier(eased))));
                    self.load();
                }
                Err(reason) => eprintln!("{reason}"),
            },
            Command::NewRace => {
                self.wrap_up();
                self.race_again();
                self.forget();
            }
            Command::Easier => self.change_level(-1),
            Command::Harder => self.change_level(1),
            Command::NextView => self.game.view = self.game.view.next(),
            Command::Reset => self.game.reset(),
            Command::Full => {}
            Command::Setup => {
                self.devices.begin_setup();
                if self.devices.is_empty() {
                    self.say(NOTHING);
                }
            }
            Command::Skip if self.devices.prompt().is_none() => self.go_on(),
            Command::Skip => {
                self.devices.skip();
                self.keep_binding();
            }
            Command::ShiftUp => self.game.shift(1),
            Command::ShiftDown => self.game.shift(-1),
            Command::Pit => {
                self.game.call_pit();
            }
            Command::Mute => {
                let muted = self.sound.toggle_mute();
                (self.menu.settings.muted, self.kept.muted) = (muted, muted);
                self.keep();
                self.say(SOUND[muted as usize]);
            }
            Command::Quit if self.devices.prompt().is_some() => self.devices.cancel_setup(),
            Command::Quit => self.pause(),
        }
    }

    fn following(&self) -> &'static str {
        let next = Course::after(&self.game.track.id);
        if self.profile.withholds(next) { Course::after(next) } else { next }
    }

    fn change_level(&mut self, by: i32) {
        let level = level_after(self.game.level, by);
        self.game.set_level(level);
        (self.menu.settings.level, self.kept.level) = (level, level);
        self.keep();
        self.say(&format!("AI 난이도 {level:.0} / {HARDEST:.0}"));
    }

    fn report(&self) {
        let (game, car) = (&self.game, &self.game.car);
        let found = game.track.locate(car.position.x, car.position.z, Some(car.track_index()));
        let wanted = autopilot(car, &game.track);
        let held = car.controls;
        let pace = (0..30)
            .map(|k| k as f32 * 10.0)
            .map(|ahead| (game.track.at(found.s + ahead).speed.powi(2) + 24.0 * ahead).sqrt())
            .fold(f32::MAX, f32::min);
        let race = game.race.as_ref().map_or("phase=None".to_string(), |race| {
            let order = race.order();
            let place = order.iter().position(|k| Some(*k) == race.player).map_or(0, |k| k + 1);
            format!("phase={:?} place={place} level={:.0} leader={:.0}", race.phase(), game.level, race.racers[order[0]].distance)
        });
        println!(
            "frame time={:.2} s={:.1} d={:.2} kph={:.0} pace={:.0} lap={} last={:.3} view={:?} track={} sky={} device={:?} setup={} size={}x{} kind={} waiting={:.0} rating={:.0} opening={:.2} page={} team={} parked={} cars={} throttle={:.2}/{:.2} brake={:.2}/{:.2} steer={:.2}/{:.2} {race}",
            game.time, found.s, found.d, car.speed_kph(), pace * 3.6, game.timer.lap, game.timer.last.unwrap_or(0.0), game.view, game.track.id, renderer_time(&self.renderer),
            held.device, self.devices.prompt().map_or(0, |prompt| prompt.step),
            self.screen.as_ref().map_or(0, |s| s.config.width), self.screen.as_ref().map_or(0, |s| s.config.height),
            game.race.as_ref().map_or("None".into(), |race| format!("{:?}", race.kind)), game.race.as_ref().and_then(|race| race.waiting()).unwrap_or(0.0), self.profile.rating.value, self.opening.as_ref().filter(|opening| !opening.is_over()).map_or(0.0, Opening::clock),
            self.menu.page().map_or("None".into(), |page| format!("{page:?}")), game.team, self.parked.map_or("None".into(), |(team, _)| team.to_string()), parade(game, self.launch.grid).len(),
            held.throttle, wanted.throttle, held.brake, wanted.brake, held.steer, wanted.steer,
        );
        let _ = std::io::stdout().flush();
    }

    fn leave(&self, events: &ActiveEventLoop) {
        if self.over {
            events.exit();
        }
    }

    fn rest(&mut self) {
        if !self.menu.is_open() && self.replay.is_none() && self.pair.is_none() && self.renderer.is_some() && self.devices.prompt().is_none() {
            self.pause();
        }
    }

    fn stop(&mut self, events: &ActiveEventLoop, result: Result<(), String>) {
        if let Err(error) = result {
            self.profile.staked = None;
            self.keep_profile();
            #[cfg(target_arch = "wasm32")]
            crate::browser::stop(&error);
            self.error = Some(error);
            events.exit();
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        let attributes = Window::default_attributes()
            .with_title("Apex")
            .with_window_icon(desktop::icon())
            .with_fullscreen(self.menu.settings.full.then_some(Fullscreen::Borderless(None)))
            .with_inner_size(PhysicalSize::new(self.launch.size.0, self.launch.size.1))
            .with_min_inner_size(PhysicalSize::new(320, 180));
        #[cfg(target_arch = "wasm32")]
        let attributes = winit::platform::web::WindowAttributesExtWebSys::with_append(Window::default_attributes().with_title("Apex"), true);
        let result = events.create_window(attributes).map_err(|e| e.to_string()).and_then(|window| {
            self.window = Some(Arc::new(window));
            self.open().or_else(|reason| self.lighten(reason))
        });
        self.stop(events, result);
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                self.wrap_up();
                self.withdraw();
                events.exit();
            }
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                self.sound.focus(focused);
                self.keyboard.release_all();
                self.touch.release_all();
                self.clicked = None;
                self.returned = focused.then(Instant::now);
                if !focused {
                    self.rest();
                }
            }
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                if let Some(screen) = &mut self.screen {
                    screen.resize(size);
                    if let Some(renderer) = &mut self.renderer {
                        renderer.resize(screen.config.width, screen.config.height);
                    }
                }
            }
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } => {
                let PhysicalKey::Code(code) = event.physical_key else { return };
                match event.state {
                    ElementState::Released => self.keyboard.release(code),
                    ElementState::Pressed => {
                        self.key(code, event.repeat);
                        self.leave(events);
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let at = Vec2::new(position.x as f32, position.y as f32);
                match self.extent() {
                    Some(size) if self.clicked.is_none() && !self.flow.is_held() => self.hover(size, at),
                    _ => self.cursor = at,
                }
            }
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => self.clicked = None,
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                let woken = self.returned.is_some_and(|since| since.elapsed().as_secs_f32() < WAKING);
                if !woken {
                    self.tap();
                }
                self.leave(events);
            }
            WindowEvent::Touch(finger) => {
                self.feel(finger);
                self.leave(events);
            }
            WindowEvent::RedrawRequested => {
                let result = self.draw();
                self.stop(events, result);
                self.leave(events);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            let size = window.inner_size();
            let hidden = window.is_minimized().unwrap_or(false) || size.width == 0 || size.height == 0;
            if hidden {
                self.last = Instant::now();
            } else {
                window.request_redraw();
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/inside/app.rs"]
mod inside;
