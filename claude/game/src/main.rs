use apex::game::{parade, Game, View};
use apex::gpu::Gpu;
use apex::hud::Status;
use apex::render::{Quality, Renderer, Scene};
use apex::sim::Controls;
use apex::window::{run, Launch};
use apex::world::World;
use glam::{Vec2, Vec3};
use std::time::Instant;
use wgpu::*;

struct Options {
    shot: Option<String>,
    size: (u32, u32),
    start: Option<f32>,
    run: f32,
    view: View,
    orbit: Option<Vec<f32>>,
    grid: usize,
    hud: bool,
    quality: String,
    autopilot: bool,
    teams: Vec<usize>,
    driver: usize,
    trace: bool,
    drop_device: Option<f32>,
    pads: Option<String>,
}

fn options() -> Options {
    let mut options = Options {
        shot: None,
        size: (1280, 720),
        start: None,
        run: 0.0,
        view: View::Chase,
        orbit: None,
        grid: 1,
        hud: true,
        quality: "high".into(),
        autopilot: false,
        teams: vec![0],
        driver: 0,
        trace: false,
        drop_device: None,
        pads: None,
    };
    for argument in std::env::args().skip(1) {
        let (key, value) = argument.split_once('=').unwrap_or((&argument, ""));
        match key {
            "--shot" => options.shot = Some(value.into()),
            "--size" => {
                if let Some((w, h)) = value.split_once('x') {
                    options.size = (w.parse().unwrap_or(1280), h.parse().unwrap_or(720));
                }
            }
            "--start" => options.start = value.parse().ok(),
            "--run" => options.run = value.parse().unwrap_or(0.0),
            "--view" => options.view = View::named(value),
            "--orbit" => options.orbit = Some(value.split(',').filter_map(|v| v.parse().ok()).collect()),
            "--grid" => options.grid = value.parse().unwrap_or(1),
            "--no-hud" => options.hud = false,
            "--quality" => options.quality = value.into(),
            "--team" => options.teams = value.split(',').filter_map(|v| v.parse().ok()).collect(),
            "--driver" => options.driver = value.parse().unwrap_or(0),
            "--trace" => options.trace = true,
            "--drop-device" => options.drop_device = value.parse().ok(),
            "--pads" => options.pads = Some(value.into()),
            "--autopilot" => options.autopilot = true,
            _ => eprintln!("unknown option {key}"),
        }
    }
    options
}

fn shot(options: &Options, path: &str) -> Result<(), String> {
    let clock = Instant::now();
    let Gpu { device, queue, .. } = Gpu::open(&Instance::default(), None)?;
    let mut game = Game::new(options.start);
    game.view = options.view;
    game.autopilot = true;
    game.driver = options.driver;
    let world = World::build(&game.track);
    println!("world {:?}", clock.elapsed());
    let format = TextureFormat::Rgba8UnormSrgb;
    let quality = Quality::named(&options.quality);
    let mut renderer = Renderer::new(device, queue, format, &world, game.track.length, quality)?;
    println!("renderer {:?} {}", clock.elapsed(), renderer.describe_light());
    let (width, height) = options.size;
    renderer.resize(width, height);
    let frame = 1.0 / 60.0;
    let steps = (options.run / frame) as usize;
    for _ in 0..steps {
        game.advance(Controls::default(), frame);
    }
    let target = renderer.device().create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let passes = if options.run > 0.0 { 2 } else { 1 };
    let started = game.time;
    for team in &options.teams {
        game.team = *team;
        let path = &path.replace("{}", &team.to_string());
        for pass in 0..passes {
            if pass > 0 {
                game.advance(Controls::default(), frame);
            }
            let camera = match &options.orbit {
                Some(v) if v.len() >= 3 => {
                    let focus = Vec3::new(*v.get(3).unwrap_or(&0.0), *v.get(4).unwrap_or(&0.45), *v.get(5).unwrap_or(&-0.3));
                    game.orbit(v[0], v[1], v[2], focus, *v.get(6).unwrap_or(&32.0))
                }
                _ => game.camera(),
            };
            let cars = parade(&game, options.grid);
            renderer.hud.display(&game.car, &game.timer);
            if options.hud {
                let status = Status { car: &game.car, track: &game.track, timer: &game.timer, fps: None, note: None, prompt: None, inside: options.orbit.is_none() && game.view == View::Cockpit };
                renderer.hud.build(Vec2::new(width as f32, height as f32), &status);
            }
            renderer.render(&view, options.size, &Scene {
                camera,
                cars: &cars,
                particles: &game.particles,
                time: game.time,
                shutter: 0.5,
                start_lights: if options.run > 0.0 { 0.0 } else { 1.0 },
                own: game.view == View::Cockpit && options.orbit.is_none(),
                mirrors: options.orbit.is_none() && matches!(game.view, View::Cockpit | View::Overhead),
                refresh_reflections: pass == 0 && game.time == started,
            });
        }
        let device = renderer.device();
        let row = (width * 4).next_multiple_of(256);
        let buffer = device.create_buffer(&BufferDescriptor {
            label: None,
            size: (row * height) as u64,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &buffer,
                layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
            },
            target.size(),
        );
        renderer.queue().submit([encoder.finish()]);
        buffer.slice(..).map_async(MapMode::Read, |result| result.expect("readback"));
        device.poll(PollType::Wait).map_err(|e| e.to_string())?;
        let data = buffer.slice(..).get_mapped_range();
        let pixels: Vec<u8> = data
            .chunks(row as usize)
            .flat_map(|line| line[..width as usize * 4].chunks(4).flat_map(|p| [p[0], p[1], p[2]]))
            .collect();
        let image = image::RgbImage::from_raw(width, height, pixels).ok_or("bad frame")?;
        image.save(path).map_err(|e| e.to_string())?;
        println!("{path} {:?} {:.0} km/h", clock.elapsed(), game.car.speed_kph());
    }
    Ok(())
}

fn main() {
    let options = options();
    let result = match &options.shot {
        Some(path) => shot(&options, path),
        None => run(Launch {
            size: options.size,
            start: options.start,
            view: options.view,
            grid: options.grid,
            hud: options.hud,
            quality: Quality::named(&options.quality),
            autopilot: options.autopilot,
            team: options.teams.first().copied().unwrap_or(0).min(10),
            driver: options.driver.min(1),
            trace: options.trace,
            drop_device: options.drop_device,
            pads: options.pads,
        }),
    };
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
