use crate::driver::autopilot;
use crate::game::{parade, Game, View};
use crate::gpu::Gpu;
use crate::hud::Status;
use crate::input::{Command, Keyboard};
use crate::render::{Quality, Renderer, Scene};
use crate::world::World;
use glam::Vec2;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use wgpu::*;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::window::{Window, WindowId};

const HELP: &str = "W S A D   C  VIEW   R  RESET   ESC  QUIT";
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
    pub trace: bool,
    pub drop_device: Option<f32>,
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
    window: Option<Arc<Window>>,
    screen: Option<Screen>,
    loading: Option<Receiver<Result<Renderer, String>>>,
    renderer: Option<Renderer>,
    last: Instant,
    rate: Rate,
    steady: u32,
    failures: u32,
    error: Option<String>,
}

pub fn run(launch: Launch) -> Result<(), String> {
    let events = EventLoop::new().map_err(|e| e.to_string())?;
    events.set_control_flow(ControlFlow::Wait);
    let mut game = Game::new(launch.start);
    game.view = launch.view;
    game.autopilot = launch.autopilot;
    game.team = launch.team;
    game.driver = launch.driver;
    let mut app = App {
        launch,
        game,
        keyboard: Keyboard::default(),
        window: None,
        screen: None,
        loading: None,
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
        let instance = Instance::default();
        let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
        let gpu = Gpu::open(&instance, Some(&surface))?;
        let formats = surface.get_capabilities(&gpu.adapter).formats;
        let format = formats
            .iter()
            .copied()
            .find(|f| matches!(f, TextureFormat::Bgra8UnormSrgb | TextureFormat::Rgba8UnormSrgb))
            .or_else(|| formats.iter().copied().find(|f| f.is_srgb()))
            .ok_or("the display offers no sRGB format")?;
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
            Err(SurfaceError::OutOfMemory) => Err("the graphics card is out of memory".into()),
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
        let screen = Screen::open(window)?;
        let (device, queue, format) = (screen.device.clone(), screen.queue.clone(), screen.config.format);
        let (quality, length, track) = (self.launch.quality, self.game.track.length, self.game.track.clone());
        let cars = parade(&self.game, self.launch.grid);
        let (send, receive) = channel();
        thread::spawn(move || {
            let world = World::build(&track);
            let made = Renderer::new(device, queue, format, &world, length, quality).map(|mut renderer| {
                renderer.load_bodies(&cars);
                renderer
            });
            let _ = send.send(made);
        });
        self.loading = Some(receive);
        self.screen = Some(screen);
        self.steady = 0;
        window.set_title("Apex - loading");
        Ok(())
    }

    fn loaded(&mut self) -> Result<bool, String> {
        let Some(receive) = &self.loading else { return Ok(self.renderer.is_some()) };
        let made = match receive.try_recv() {
            Ok(made) => made,
            Err(TryRecvError::Empty) => return Ok(false),
            Err(TryRecvError::Disconnected) => Err("loading stopped unexpectedly".into()),
        };
        self.loading = None;
        let mut renderer = made?;
        let screen = self.screen.as_ref().expect("screen");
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
                return Err("the graphics device keeps failing".into());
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
        self.game.advance(self.keyboard.controls(), dt);
        self.rate.count();
        let (Some(screen), Some(renderer)) = (&mut self.screen, &mut self.renderer) else { return Ok(()) };
        let Some(frame) = screen.frame()? else { return Ok(()) };
        let size = (screen.config.width, screen.config.height);
        let game = &self.game;
        if self.launch.hud {
            let note = (game.time < HELP_SECONDS && !game.autopilot).then_some(HELP);
            let status = Status { car: &game.car, track: &game.track, timer: &game.timer, fps: self.rate.shown, note };
            renderer.hud.build(Vec2::new(size.0 as f32, size.1 as f32), &status);
        }
        let cars = parade(game, self.launch.grid);
        renderer.render(&frame.texture.create_view(&Default::default()), size, &Scene {
            camera: game.camera(),
            cars: &cars,
            particles: &game.particles,
            time: game.time,
            shutter: 0.5,
            start_lights: 0.0,
            refresh_reflections: true,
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

    fn report(&self) {
        let (game, car) = (&self.game, &self.game.car);
        let found = game.track.locate(car.position.x, car.position.z, Some(car.track_index()));
        let wanted = autopilot(car, &game.track);
        let held = car.controls;
        let pace = (0..30)
            .map(|k| k as f32 * 10.0)
            .map(|ahead| (game.track.at(found.s + ahead).speed.powi(2) + 24.0 * ahead).sqrt())
            .fold(f32::MAX, f32::min);
        println!(
            "frame time={:.2} s={:.1} d={:.2} kph={:.0} pace={:.0} lap={} last={:.3} view={:?} size={}x{} throttle={:.2}/{:.2} brake={:.2}/{:.2} steer={:.2}/{:.2}",
            game.time, found.s, found.d, car.speed_kph(), pace * 3.6, game.timer.lap, game.timer.last.unwrap_or(0.0), game.view,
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
            WindowEvent::Focused(false) => self.keyboard.release_all(),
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
                    Some(Command::NextView) => self.game.view = self.game.view.next(),
                    Some(Command::Reset) => self.game.reset(),
                    Some(Command::Quit) => events.exit(),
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
