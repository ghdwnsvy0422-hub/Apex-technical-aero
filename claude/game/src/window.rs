use crate::course::Course;
use crate::desktop;
use crate::driver::autopilot;
use crate::game::{parade, Game, View};
use crate::gpu::Gpu;
use crate::hud::Status;
use crate::assets::Sky;
use crate::input::{choose, Command, Keyboard};
use crate::light::{Effects, Time};
use crate::pads::Devices;
use crate::plugs::Plugs;
use crate::render::{Quality, Renderer, Scene};
use crate::rival::HARDEST;
use crate::sound::Sound;
use crate::store::Store;
use crate::track::Track;
use crate::world::World;
use glam::Vec2;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use wgpu::*;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::window::{Window, WindowId};

const HELP: &str = "W S A D   C  VIEW   T  TIME   M  TRACK   N  NEW RACE   - +  AI LEVEL   K  SOUND   R  RESET   ESC  QUIT";
const PAD_HELP: &str = "TRIGGERS AND LEFT STICK   Y  VIEW   BACK  RESET";
const UNKNOWN: &str = "NEW CONTROLLER   PRESS F2 TO SET IT UP";
const UNPLUGGED: &str = "CONTROLLER UNPLUGGED   KEYBOARD READY";
const NOTHING: &str = "NO CONTROLLER FOUND";
const READY: &str = "CONTROLLER READY";
const SOUND: [&str; 2] = ["SOUND ON", "SOUND OFF"];
const BINDING: &str = "controller.json";
const SETTINGS: &str = "settings.json";
const LEVEL_STEP: f32 = 5.0;
const NOTICE_SECONDS: f32 = 6.0;
const MOST_CARS: usize = 22;
const HELP_SECONDS: f32 = 6.0;
const STEADY_FRAMES: u32 = 60;
const MOST_FAILURES: u32 = 3;

pub struct Launch {
    pub size: (u32, u32),
    pub start: Option<f32>,
    pub view: View,
    pub grid: usize,
    pub hud: bool,
    pub quality: Quality,
    pub autopilot: bool,
    pub team: usize,
    pub driver: usize,
    pub tyre: usize,
    pub trace: bool,
    pub drop_device: Option<f32>,
    pub pads: Option<String>,
    pub time: Time,
    pub track: Track,
    pub effects: Effects,
    pub cars: usize,
    pub laps: u32,
    pub level: Option<f32>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub level: f32,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { level: 60.0 }
    }
}

impl Launch {
    fn game(&self) -> Game {
        let mut game = Game::on(self.track.clone(), self.start);
        game.view = self.view;
        game.autopilot = self.autopilot;
        game.team = self.team;
        game.driver = self.driver;
        game.tyre = self.tyre;
        if self.cars > 1 && self.start.is_none() {
            let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |t| t.as_secs() as u32);
            game.line_up(self.cars.min(MOST_CARS), self.level.unwrap_or(Settings::default().level), self.laps, seed);
        }
        game
    }
}

fn renderer_time(renderer: &Option<Renderer>) -> &str {
    renderer.as_ref().map_or("none", |renderer| &renderer.time().name)
}

struct Screen {
    surface: Surface<'static>,
    config: SurfaceConfiguration,
    limit: u32,
    device: Device,
    queue: Queue,
    lost: Arc<AtomicBool>,
}

struct Rate {
    since: Instant,
    frames: u32,
    shown: Option<f32>,
}

struct App {
    launch: Launch,
    game: Game,
    keyboard: Keyboard,
    sound: Sound,
    focused: bool,
    plugs: Plugs,
    devices: Devices,
    store: Store,
    notice: Option<(String, Instant)>,
    window: Option<Arc<Window>>,
    screen: Option<Screen>,
    loading: Option<Receiver<Result<Renderer, String>>>,
    dawn: Option<Receiver<Result<(Time, Sky), String>>>,
    renderer: Option<Renderer>,
    last: Instant,
    rate: Rate,
    steady: u32,
    failures: u32,
    error: Option<String>,
}

pub fn run(mut launch: Launch) -> Result<(), String> {
    let events = EventLoop::new().map_err(|e| e.to_string())?;
    events.set_control_flow(ControlFlow::Wait);
    let store = Store::open();
    let settings: Settings = store.load(SETTINGS).unwrap_or_else(|error| {
        eprintln!("{error}");
        None
    }).unwrap_or_default();
    launch.level = Some(launch.level.unwrap_or(settings.level).clamp(0.0, HARDEST));
    let game = launch.game();
    let binding = store.load(BINDING).unwrap_or_else(|error| {
        eprintln!("{error}");
        None
    });
    let mut app = App {
        plugs: Plugs::open(launch.pads.as_deref()),
        devices: Devices::new(binding),
        store,
        focused: true,
        notice: None,
        launch,
        game,
        keyboard: Keyboard::default(),
        sound: Sound::open(),
        window: None,
        screen: None,
        loading: None,
        dawn: None,
        renderer: None,
        last: Instant::now(),
        rate: Rate { since: Instant::now(), frames: 0, shown: None },
        steady: 0,
        failures: 0,
        error: None,
    };
    events.run_app(&mut app).map_err(|e| e.to_string())?;
    app.error.map_or(Ok(()), Err)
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
    fn open(window: &Arc<Window>) -> Result<Screen, String> {
        let instance = Instance::new(&InstanceDescriptor::from_env_or_default());
        let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
        let gpu = Gpu::open(&instance, Some(&surface))?;
        let formats = surface.get_capabilities(&gpu.adapter).formats;
        let format = formats
            .iter()
            .copied()
            .find(|f| matches!(f, TextureFormat::Bgra8UnormSrgb | TextureFormat::Rgba8UnormSrgb))
            .or_else(|| formats.iter().copied().find(|f| f.is_srgb()))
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
            view_formats: vec![],
        };
        surface.configure(&gpu.device, &config);
        Ok(Screen { surface, config, limit, device: gpu.device, queue: gpu.queue, lost: gpu.lost })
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

    fn blank(&mut self) -> Result<(), String> {
        let Some(frame) = self.frame()? else { return Ok(()) };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.begin_render_pass(&RenderPassDescriptor {
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: Operations { load: LoadOp::Clear(Color { r: 0.004, g: 0.005, b: 0.008, a: 1.0 }), store: StoreOp::Store },
            })],
            ..Default::default()
        });
        self.queue.submit([encoder.finish()]);
        frame.present();
        Ok(())
    }
}

impl App {
    fn open(&mut self) -> Result<(), String> {
        let window = self.window.as_ref().expect("window");
        self.renderer = None;
        self.screen = None;
        self.screen = Some(Screen::open(window)?);
        self.load();
        Ok(())
    }

    fn load(&mut self) {
        let Some(screen) = &self.screen else { return };
        self.renderer = None;
        self.dawn = None;
        let (device, queue, format) = (screen.device.clone(), screen.queue.clone(), screen.config.format);
        let (quality, track, time) = (self.launch.quality, self.game.track.clone(), self.launch.time.clone());
        let cars = parade(&self.game, self.launch.grid);
        let (send, receive) = channel();
        thread::spawn(move || {
            let world = World::build(&track);
            let made = Renderer::new(device, queue, format, &world, &track, quality, &time).map(|mut renderer| {
                renderer.load_bodies(&cars);
                renderer
            });
            let _ = send.send(made);
        });
        self.loading = Some(receive);
        self.steady = 0;
        self.window.as_ref().expect("window").set_title("Apex - loading");
    }

    fn loaded(&mut self) -> Result<bool, String> {
        let Some(receive) = &self.loading else { return Ok(self.renderer.is_some()) };
        let made = match receive.try_recv() {
            Ok(made) => made,
            Err(TryRecvError::Empty) => return Ok(false),
            Err(TryRecvError::Disconnected) => Err("트랙과 차를 불러오다가 멈췄습니다".into()),
        };
        self.loading = None;
        let mut renderer = made?;
        let screen = self.screen.as_ref().expect("screen");
        renderer.effects = self.launch.effects;
        renderer.resize(screen.config.width, screen.config.height);
        self.renderer = Some(renderer);
        self.last = Instant::now();
        self.window.as_ref().expect("window").set_title("Apex");
        Ok(true)
    }

    fn draw(&mut self) -> Result<(), String> {
        let lost = self.screen.as_ref().is_some_and(|screen| screen.lost.load(Ordering::Relaxed));
        if lost {
            self.failures += 1;
            if self.failures > MOST_FAILURES {
                return Err("그래픽 카드가 자꾸 멈춥니다. 그래픽 드라이버를 최신으로 바꿔 보세요.".into());
            }
            println!("reopening the graphics device");
            self.open()?;
        }
        if !self.loaded()? {
            thread::sleep(Duration::from_millis(15));
            return self.screen.as_mut().map_or(Ok(()), Screen::blank);
        }
        let dt = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        self.poll(dt);
        if self.devices.prompt().is_none() {
            let controller = self.devices.controls().filter(|_| self.focused);
            self.game.advance(choose(self.keyboard.controls(), controller), dt);
            self.sound.follow(&self.game.car);
        }
        self.rate.count();
        let (Some(screen), Some(renderer)) = (&mut self.screen, &mut self.renderer) else { return Ok(()) };
        if let Some(made) = self.dawn.as_ref().and_then(|made| made.try_recv().ok()) {
            let (time, sky) = made?;
            renderer.set_sky(&time, sky);
            self.dawn = None;
        }
        let Some(frame) = screen.frame()? else { return Ok(()) };
        let size = (screen.config.width, screen.config.height);
        let game = &self.game;
        if self.launch.hud {
            let notice = self.notice.as_ref().filter(|(_, since)| since.elapsed().as_secs_f32() < NOTICE_SECONDS);
            let help = if self.devices.controls().is_some() { PAD_HELP } else { HELP };
            let note = notice.map(|(text, _)| text.as_str()).or((game.time < HELP_SECONDS && !game.autopilot).then_some(help));
            let prompt = self.devices.prompt();
            let board = game.board();
            let status = Status {
                car: &game.car,
                track: &game.track,
                timer: &game.timer,
                fps: self.rate.shown,
                note: note.filter(|_| prompt.is_none()),
                prompt: prompt.as_ref(),
                inside: game.view == View::Cockpit,
                board: board.as_ref(),
            };
            renderer.hud.build(Vec2::new(size.0 as f32, size.1 as f32), &status);
        }
        let cars = parade(game, self.launch.grid);
        renderer.hud.display(&game.car, &game.timer);
        renderer.render(&frame.texture.create_view(&Default::default()), size, &Scene {
            camera: game.camera(),
            cars: &cars,
            particles: &game.particles,
            skids: &game.skids,
            time: game.time,
            shutter: 0.5,
            start_lights: game.race.as_ref().map_or(0.0, |race| (race.lights() > 0.0) as u8 as f32),
            own: game.view == View::Cockpit,
            mirrors: matches!(game.view, View::Cockpit | View::Overhead),
            refresh_reflections: true,
            glass: game.glass(),
        });
        self.window.as_ref().expect("window").pre_present_notify();
        frame.present();
        self.steady += 1;
        if self.steady > STEADY_FRAMES {
            self.failures = 0;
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

    fn poll(&mut self, dt: f32) {
        for signal in self.plugs.poll() {
            let (before, unknown) = (self.devices.controls().is_some(), self.devices.unknown().is_some());
            let command = self.devices.apply(signal);
            if self.devices.unknown().is_some() && !unknown {
                self.say(UNKNOWN);
            } else if before && self.devices.controls().is_none() && self.devices.prompt().is_none() {
                self.say(UNPLUGGED);
            }
            if let Some(command) = command.filter(|_| self.focused) {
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

    fn obey(&mut self, command: Command) {
        match command {
            Command::NextTime => {
                let time = self.launch.time.next();
                self.launch.time = time.clone();
                let street = self.game.track.street;
                let (send, receive) = channel();
                thread::spawn(move || {
                    let _ = send.send(Sky::load(&time, street).map(|sky| (time, sky)));
                });
                self.dawn = Some(receive);
            }
            Command::NextTrack => match Track::named(Course::after(&self.launch.track.id)) {
                Ok(track) => {
                    self.launch.view = self.game.view;
                    self.launch.start = None;
                    self.launch.track = track;
                    self.game = self.launch.game();
                    self.say(&self.launch.track.name.to_uppercase());
                    self.load();
                }
                Err(reason) => eprintln!("{reason}"),
            },
            Command::NewRace => self.game.restart(),
            Command::Easier => self.change_level(-LEVEL_STEP),
            Command::Harder => self.change_level(LEVEL_STEP),
            Command::NextView => self.game.view = self.game.view.next(),
            Command::Reset => self.game.reset(),
            Command::Setup => {
                self.devices.begin_setup();
                if self.devices.is_empty() {
                    self.say(NOTHING);
                }
            }
            Command::Skip => {
                self.devices.skip();
                self.keep_binding();
            }
            Command::Pit => {
                self.game.call_pit();
            }
            Command::Mute => self.say(SOUND[self.sound.toggle_mute() as usize]),
            Command::Quit => self.devices.cancel_setup(),
        }
    }

    fn change_level(&mut self, by: f32) {
        let level = (self.game.level + by).clamp(0.0, HARDEST);
        self.game.set_level(level);
        self.launch.level = Some(level);
        if let Err(error) = self.store.save(SETTINGS, &Settings { level }) {
            eprintln!("{error}");
        }
        self.say(&format!("AI LEVEL {level:.0} / {HARDEST:.0}"));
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
            "frame time={:.2} s={:.1} d={:.2} kph={:.0} pace={:.0} lap={} last={:.3} view={:?} track={} sky={} device={:?} setup={} size={}x{} throttle={:.2}/{:.2} brake={:.2}/{:.2} steer={:.2}/{:.2} {race}",
            game.time, found.s, found.d, car.speed_kph(), pace * 3.6, game.timer.lap, game.timer.last.unwrap_or(0.0), game.view, game.track.id, renderer_time(&self.renderer),
            held.device, self.devices.prompt().map_or(0, |prompt| prompt.step),
            self.screen.as_ref().map_or(0, |s| s.config.width), self.screen.as_ref().map_or(0, |s| s.config.height),
            held.throttle, wanted.throttle, held.brake, wanted.brake, held.steer, wanted.steer,
        );
        let _ = std::io::stdout().flush();
    }

    fn stop(&mut self, events: &ActiveEventLoop, result: Result<(), String>) {
        if let Err(error) = result {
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
        let attributes = Window::default_attributes()
            .with_title("Apex")
            .with_window_icon(desktop::icon())
            .with_inner_size(PhysicalSize::new(self.launch.size.0, self.launch.size.1))
            .with_min_inner_size(PhysicalSize::new(320, 180));
        let result = events.create_window(attributes).map_err(|e| e.to_string()).and_then(|window| {
            self.window = Some(Arc::new(window));
            self.open()
        });
        self.stop(events, result);
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                self.sound.focus(focused);
                self.keyboard.release_all();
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
                if event.state == ElementState::Released {
                    self.keyboard.release(code);
                    return;
                }
                match self.keyboard.press(code) {
                    Some(Command::Quit) if self.devices.prompt().is_none() => events.exit(),
                    Some(command) => self.obey(command),
                    None => {}
                }
            }
            WindowEvent::RedrawRequested => {
                let result = self.draw();
                self.stop(events, result);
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
