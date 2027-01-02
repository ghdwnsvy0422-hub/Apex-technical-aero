#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use apex::damage::Damage;
use apex::soil::Soil;
use apex::assets::{self, Sky};
use apex::desktop;
use apex::canvas::Canvas;
use apex::game::{orbit, parade, Game, View};
use apex::forge::Forge;
use apex::hall::Look as Seat;
use apex::testing::Bench;
use apex::weather::{self, Weather};
use apex::update::{self, Begin};
use apex::gpu::Gpu;
use apex::haste::Speed;
use apex::hud::{Board, Status};
use apex::light::{Effects, Time};
use apex::opening::{Look, Opening};
use apex::pair::Pair;
use apex::replay::Replay;
use apex::race::Phase;
use apex::menu::{Asked, Item, Menu, Mode, Page, Press, Settings};
use apex::flow::Flow;
use apex::overlay::Overlay;
use apex::championship::{Championship, Terms};
use apex::profile::{Duel, Past, Profile, Summary};
use apex::setup::Setup;
use apex::assist::Aids;
use apex::probe::STAGES;
use apex::radio::Radio;
use apex::shelf;
use apex::shop::catalogue;
use apex::sound::Tune;
use apex::pages::{scene, Standing, View as Pages};
use apex::scale::shutter;
use apex::render::{Glass, Quality, Renderer, Scene};
use apex::sim::Controls;
use apex::store::Store;
use apex::teams::Season;
use apex::track::Track;
use apex::window::{run, Launch};
use apex::world::World;
use glam::{Vec2, Vec3};
use std::time::{Duration, Instant};
use wgpu::*;

const LONGEST_VISIT: f32 = 90.0;
const HANDOVER: Duration = Duration::from_secs(8);
const FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;

#[derive(Clone)]
struct Options {
    shot: Option<String>,
    tour: Option<String>,
    size: (u32, u32),
    start: Option<f32>,
    run: f32,
    view: View,
    behind: bool,
    orbit: Option<Vec<f32>>,
    grid: usize,
    hud: bool,
    quality: String,
    autopilot: bool,
    pit: Option<f32>,
    line: bool,
    pace: Option<usize>,
    tested: bool,
    advised: bool,
    costs: bool,
    wear: Vec<String>,
    soil: Option<Vec<f32>>,
    worn: Option<f32>,
    heat: Option<f32>,
    pose: Option<Vec<f32>>,
    teams: Vec<usize>,
    driver: usize,
    trace: bool,
    drop_device: Option<f32>,
    pads: Option<String>,
    time: String,
    track: String,
    check: Option<String>,
    without: String,
    settle: usize,
    tyre: usize,
    inputs: Vec<(Option<Controls>, f32)>,
    cars: Option<usize>,
    laps: u32,
    level: Option<f32>,
    qualifying: Option<f32>,
    asked: Asked,
    drive: bool,
    circuit: Option<String>,
    menu: Option<String>,
    row: usize,
    turn: i32,
    age: Option<f32>,
    struck: Option<f32>,
    hold: apex::pads::Hold,
    opening: Option<String>,
    replay: Option<f32>,
    pair: Option<f32>,
    film: Option<f32>,
    rain: Vec<f32>,
}

fn defaults() -> Options {
    Options {
        shot: None,
        tour: None,
        size: (1280, 720),
        start: None,
        run: 0.0,
        view: View::Chase,
        behind: false,
        orbit: None,
        grid: 1,
        hud: true,
        quality: "high".into(),
        autopilot: false,
        pit: None,
        line: false,
        pace: None,
        tested: false,
        advised: false,
        costs: false,
        wear: Vec::new(),
        soil: None,
        worn: None,
        heat: None,
        pose: None,
        teams: vec![0],
        driver: 0,
        trace: false,
        drop_device: None,
        pads: None,
        time: "day".into(),
        track: "aurora_speedway".into(),
        check: None,
        without: String::new(),
        settle: 3,
        tyre: 0,
        inputs: Vec::new(),
        cars: None,
        laps: 5,
        level: None,
        qualifying: None,
        asked: Asked::default(),
        drive: false,
        circuit: None,
        menu: None,
        row: 0,
        turn: 0,
        age: None,
        struck: None,
        hold: apex::pads::Hold::Keys,
        opening: None,
        replay: None,
        pair: None,
        film: None,
        rain: Vec::new(),
    }
}

const DRIVING: [&str; 13] =
    ["--start", "--view", "--grid", "--autopilot", "--team", "--driver", "--tyre", "--time", "--weather", "--track", "--cars", "--laps", "--level"];

fn step(text: &str) -> Option<(Option<Controls>, f32)> {
    let (pedals, seconds) = text.split_once('@')?;
    let values: Vec<f32> = pedals.split(',').filter_map(|v| v.parse().ok()).collect();
    let controls = match values[..] {
        [throttle, brake, steer] => Some(Controls { throttle, brake, steer, ..Default::default() }),
        _ => None,
    };
    Some((controls, seconds.parse().ok()?))
}

fn read(mut options: Options, arguments: impl Iterator<Item = String>) -> Options {
    for argument in arguments {
        let (key, value) = argument.split_once('=').unwrap_or((&argument, ""));
        options.drive |= DRIVING.contains(&key);
        match key {
            "--shot" => options.shot = Some(value.into()),
            "--tour" => options.tour = Some(value.into()),
            "--size" => {
                if let Some((w, h)) = value.split_once('x') {
                    options.size = (w.parse().unwrap_or(1280), h.parse().unwrap_or(720));
                }
            }
            "--start" => options.start = value.parse().ok(),
            "--run" => options.run = value.parse().unwrap_or(0.0),
            "--view" => (options.view, options.behind) = (View::named(value), value == "behind"),
            "--orbit" => options.orbit = Some(value.split(',').filter_map(|v| v.parse().ok()).collect()),
            "--grid" => options.grid = value.parse().unwrap_or(1),
            "--no-hud" => options.hud = false,
            "--quality" => {
                options.quality = value.into();
                options.asked.quality = Some(value.into());
            }
            "--team" => options.teams = value.split(',').filter_map(|v| v.parse().ok()).collect(),
            "--driver" => options.driver = value.parse().unwrap_or(0),
            "--trace" => options.trace = true,
            "--drop-device" => options.drop_device = value.parse().ok(),
            "--pads" => options.pads = Some(value.into()),
            "--time" => options.time = value.into(),
            "--track" => {
                options.track = value.into();
                options.circuit = Some(value.into());
            }
            "--check-track" => options.check = Some(value.into()),
            "--without" => options.without = value.into(),
            "--tyre" => match ["soft", "medium", "hard", "intermediate", "wet"].iter().position(|name| *name == value) {
                Some(tyre) => options.tyre = tyre,
                None => eprintln!("unknown tyre {value}"),
            },
            "--inputs" => options.inputs = value.split(';').filter_map(step).collect(),
            "--settle" => options.settle = value.parse().unwrap_or(3).max(1),
            "--cars" => options.cars = value.parse().ok(),
            "--qualifying" => options.qualifying = value.parse().ok(),
            "--laps" => options.laps = value.parse().unwrap_or(5).max(1),
            "--level" => options.level = value.parse().ok(),
            "--autopilot" => options.autopilot = true,
            "--pose" => options.pose = Some(value.split(',').filter_map(|v| v.parse().ok()).collect()),
            "--heat" => options.heat = value.parse().ok(),
            "--worn" => options.worn = value.parse().ok(),
            "--soil" => options.soil = Some(value.split(',').filter_map(|v| v.parse().ok()).collect()),
            "--wear" => options.wear = value.split(',').map(String::from).collect(),
            "--pit" => options.pit = value.parse().ok(),
            "--costs" => options.costs = value == "1",
            "--line" => options.line = true,
            "--tested" => {
                options.tested = true;
                options.advised = value == "2";
            }
            "--pace" => options.pace = value.parse().ok(),
            "--weather" if weather::Sky::named(value).is_none() => eprintln!("unknown weather {value}"),
            "--weather" => {}
            "--rain" => options.rain = value.split(',').filter_map(|v| v.parse().ok()).collect(),
            "--age" => options.age = value.parse().ok(),
            "--struck" => options.struck = value.parse().ok(),
            "--menu" => options.menu = Some(value.into()),
            "--turn" => options.turn = value.parse().unwrap_or(0),
            "--row" => options.row = value.parse().unwrap_or(0),
            "--pair" => options.pair = value.parse().ok(),
            "--replay" => options.replay = value.parse().ok(),
            "--opening" => options.opening = Some(value.into()),
            "--film" => options.film = value.parse().ok(),
            "--pad-hints" => options.hold = apex::pads::Hold::Pad,
            "--touch" => options.hold = apex::pads::Hold::Touch,
            _ => eprintln!("unknown option {key}"),
        }
        match key {
            "--team" => options.asked.team = options.teams.first().copied(),
            "--driver" => options.asked.driver = Some(options.driver),
            "--tyre" => options.asked.tyre = Some(options.tyre),
            "--time" => options.asked.time = Some(options.time.clone()),
            "--weather" => options.asked.weather = weather::Sky::named(value),
            "--cars" => options.asked.cars = options.cars,
            "--laps" => options.asked.laps = Some(options.laps),
            "--level" => options.asked.level = options.level,
            _ => {}
        }
    }
    options
}

fn tour(base: &Options, path: &str) -> Result<Vec<Options>, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let shots = text.lines().map(str::trim).filter(|line| !line.is_empty());
    Ok(shots.map(|line| read(base.clone(), line.split_whitespace().map(String::from))).collect())
}

fn shoot(shots: &[Options]) -> Result<(), String> {
    let clock = Instant::now();
    let first = shots.first().ok_or("nothing to shoot")?;
    let forge = Forge::new(&Gpu::open(&Instance::new(&InstanceDescriptor::from_env_or_default()), None)?);
    let track = Track::named(&first.track)?;
    let world = World::build(&track);
    println!("world {:?}", clock.elapsed());
    let quality = Quality::named(&first.quality);
    let mut renderer = Renderer::new(&forge, None, FORMAT, &world, &track, quality, &Time::named(&first.time)?.over(&track.id))?;
    println!("renderer {:?} {}", clock.elapsed(), renderer.describe_light());
    for options in shots {
        if options.opening.is_some() {
            reel(&mut renderer, &track, options, &clock)?;
        } else {
            shot(&mut renderer, &track, options, &clock)?;
        }
        println!("memory textures and buffers {:?} MB", renderer.memory().map(|bytes| bytes >> 20));
    }
    Ok(())
}

fn noted(own: &Setup) -> Vec<Past> {
    let race = |setup: Setup, lap: f32, place: usize| Past { setup, lap, place, cars: 8, laps: 5, ..Default::default() };
    vec![
        race(*own, 89.512, 6),
        race(Setup { aero: (own.aero + 1) % 3, ..*own }, 89.874, 7),
        Past { water: 0.4, ..race(Setup { aero: (own.aero + 1) % 3, gearbox: (own.gearbox + 1) % 3, wing: 1.0, height: -1.0, pressure: 0.5, ..*own }, 101.268, 4) },
        Past { carried: true, ..race(Setup { energy: (own.energy + 1) % 3, ..*own }, 88.401, 3) },
        race(Setup { suspension: (own.suspension + 2) % 3, ratio: 0.5, ..*own }, 90.950, 8),
    ]
}

fn sampled(game: &Game) -> Option<Past> {
    let setup = Setup { aero: (game.setup.aero + 1) % 3, ..game.setup };
    Past::of(game).map(|now| Past { setup, lap: now.lap + 0.42, ..now })
}

fn sample(options: &Options) -> Championship {
    let mut season = Championship::new(options.asked.team.unwrap_or(0), options.asked.driver.unwrap_or(0), 22, 24, Terms::default());
    let mut order = vec![3, 4, 2, 0, 7, 6, 1, 5, 10, 18, 11, 19, 15, 17, 16, 9, 14, 12, 8, 13, 21, 20];
    let rounds = if options.menu.as_deref() == Some("founding") { 24 } else { 4 };
    for lead in [0, 2, 1, 4].into_iter().cycle().take(rounds) {
        order.swap(0, lead);
        order.swap(5, lead + 7);
        let circuit = season.next().unwrap_or_default().to_string();
        season.score(&circuit, &order, 21);
        if options.tested && season.done() == rounds - 1 {
            season.growth.order(0, false, 0);
            season.growth.order(3, true, 1);
        }
    }
    season
}

struct Shown {
    menu: Menu,
    canvas: Canvas,
    overlay: Overlay,
    flow: Flow,
    season: Season,
}

fn shown(options: &Options, track: &Track, renderer: &Renderer) -> Result<Option<Shown>, String> {
    let Some(name) = &options.menu else { return Ok(None) };
    let settings = options.asked.over(Settings { circuit: track.id.clone(), ..Default::default() });
    let mut menu = Menu::driving(settings, if options.cars.is_some_and(|cars| cars < 2) { Mode::Free } else { Mode::Race });
    menu.hire(std::sync::Arc::new(Bench::default()));
    menu.open(Page::Main);
    menu.open(Page::named(name)?);
    (0..options.row).for_each(|_| _ = menu.press(Press::Down));
    (0..options.turn.abs()).for_each(|_| _ = menu.press(if options.turn > 0 { Press::Right } else { Press::Left }));
    if matches!(menu.page(), Some(Page::Season | Page::Develop)) {
        let row = menu.item();
        menu.follow(Some(&sample(options)));
        if menu.page() == Some(Page::Season) {
            menu.show_season();
        } else if let Some(row) = row {
            menu.point(row);
        }
    }
    if options.tested {
        let row = menu.item();
        menu.point(Item::Trial);
        menu.press(Press::Accept);
        if options.advised {
            wait(&mut menu);
            menu.point(Item::Advise);
            menu.press(Press::Accept);
        }
        row.into_iter().for_each(|row| menu.point(row));
    }
    if options.settle > 3 {
        wait(&mut menu);
    }
    let overlay = Overlay::new(renderer.device(), renderer.queue(), FORMAT)?;
    let size = Vec2::new(options.size.0 as f32, options.size.1 as f32);
    let mut flow = Flow::settled();
    if let Some(age) = options.age {
        flow.advance(&menu, size, age);
    }
    if let Some(seconds) = options.struck {
        flow = Flow::default();
        flow.advance(&menu, size, 2.0);
        flow.advance(&menu, size, 2.0);
        flow.hold(&menu, size, Press::Accept);
        for _ in 0..(seconds * 60.0) as usize {
            if let Some(press) = flow.advance(&menu, size, 1.0 / 60.0) {
                menu.press(press);
            }
        }
    }
    Ok(Some(Shown { menu, canvas: Canvas::new()?, overlay, season: Season::load()?, flow }))
}

fn wait(menu: &mut Menu) {
    while menu.progress().is_some() {
        std::thread::sleep(std::time::Duration::from_millis(50));
        menu.advance(0.0);
    }
}

fn canvas_texture(renderer: &Renderer, (width, height): (u32, u32)) -> Texture {
    renderer.device().create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: FORMAT,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

fn keep(renderer: &Renderer, target: &Texture, path: &str) -> Result<(), String> {
    let (width, height) = (target.width(), target.height());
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
    if let Some(costs) = renderer.costs() {
        STAGES.iter().zip(costs).for_each(|(name, cost)| println!("{name} {cost:.2} ms"));
    }
    let data = buffer.slice(..).get_mapped_range();
    let pixels: Vec<u8> = data
        .chunks(row as usize)
        .flat_map(|line| line[..width as usize * 4].chunks(4).flat_map(|p| [p[0], p[1], p[2]]))
        .collect();
    let image = image::RgbImage::from_raw(width, height, pixels).ok_or("bad frame")?;
    image.save(path).map_err(|e| e.to_string())?;
    Ok(())
}

fn reel(renderer: &mut Renderer, track: &Track, options: &Options, clock: &Instant) -> Result<(), String> {
    let path = options.shot.as_deref().ok_or("an opening needs --shot=path with {}")?;
    let mut game = Game::on(track.clone(), None);
    (game.view, game.behind) = (options.view, options.behind);
    game.team = options.teams.first().copied().unwrap_or(0);
    game.driver = options.driver;
    game.line_up(options.cars.unwrap_or(8).clamp(2, 22), options.level.unwrap_or(60.0), options.laps, 1);
    shelf::open(shelf::usual(Store::open().folder()));
    Tune::opening(&track.id).ok_or("this circuit has no song")?.load()?;
    let opening = Opening::new(&game).ok_or("this circuit has no opening")?;
    renderer.load_bodies(&game.views());
    renderer.resize(options.size.0, options.size.1);
    let beat = opening.seconds() / 40.0;
    let mut cuts = opening.beats();
    cuts.push(40.0);
    let (times, step, passes): (Vec<f32>, f32, usize) = match (options.film, options.opening.as_deref()) {
        (Some(rate), _) => ((0..(opening.seconds() * rate) as usize).map(|k| k as f32 / rate).collect(), 1.0 / rate, 1),
        (_, Some("cuts")) => (cuts.windows(2).map(|pair| (pair[0] + (pair[1] - pair[0]) * 0.55) * beat).collect(), 1.0 / 60.0, options.settle),
        (_, list) => (list.unwrap_or("0").split(',').filter_map(|at| at.parse().ok()).collect(), 1.0 / 60.0, options.settle),
    };
    let target = canvas_texture(renderer, options.size);
    let view = target.create_view(&Default::default());
    let overlay_size = Vec2::new(options.size.0 as f32, options.size.1 as f32);
    let mut overlay = Overlay::new(renderer.device(), renderer.queue(), FORMAT)?;
    let mut canvas = Canvas::new()?;
    let (season, flow, profile) = (Season::load()?, Flow::settled(), Profile::default());
    let pages = Pages { size: overlay_size, hold: options.hold, standing: None, season: &season, profile: &profile, summary: None, flow: &flow };
    let mut film = Opening::new(&game).ok_or("this circuit has no opening")?;
    for (number, at) in times.iter().enumerate() {
        if options.film.is_none() {
            film = Opening::new(&game).ok_or("this circuit has no opening")?;
            film.advance((at - step * (passes - 1) as f32).max(0.0));
        }
        for pass in 0..passes {
            let still = film.still(&game);
            let mut cars = still.cars.clone();
            cars.extend(renderer.parked(&cars, still.camera.eye));
            renderer.hud.clear();
            renderer.render(&view, options.size, &Scene {
                camera: still.camera,
                cars: &cars,
                particles: &[],
                works: &Default::default(),
                skids: &game.skids,
                guide: &[],
                dress: &game.dress,
                time: film.clock(),
                shutter: 0.7,
                start_lights: 0.0,
                own: false,
                mirrors: false,
                wet: game.wet(),
                refresh_reflections: true,
                glass: still.glass,
                look: still.look,
                fresh: still.fresh,
            });
            if pass + 1 == passes {
                canvas.begin();
                pages.reel(&mut canvas, film.caption(), &still);
                pages.skippable(&mut canvas, film.clock());
                overlay.draw(&view, options.size, &mut canvas, false);
                keep(renderer, &target, &path.replace("{}", &format!("{number:04}")))?;
                if options.film.is_none() || number % 30 == 0 {
                    println!("{number} {at:.2} {:?} {:?}", still.shot, clock.elapsed());
                }
            }
            film.advance(step);
        }
    }
    Ok(())
}

fn shot(renderer: &mut Renderer, track: &Track, options: &Options, clock: &Instant) -> Result<(), String> {
    let path = options.shot.as_deref().ok_or("a shot needs --shot=path")?;
    let time = Time::named(Time::under(&options.time, options.rain.is_empty()))?.over(&track.id);
    if *renderer.time() != time {
        renderer.set_sky(&time, Sky::load(&time, track.street)?);
    }
    renderer.effects = Effects::without(&options.without)?;
    let mut game = Game::on(track.clone(), options.start);
    (game.view, game.behind) = (options.view, options.behind);
    game.autopilot = !options.autopilot;
    game.driver = options.driver;
    game.tyre = options.tyre;
    if let Some(cars) = options.cars.filter(|cars| *cars > 1) {
        game.team = options.teams.first().copied().unwrap_or(0);
        game.line_up(cars.min(22), options.level.unwrap_or(60.0), options.laps, 1);
        if let (Some(sky), Some(race)) = (options.asked.weather, &game.race) {
            let seconds = race.ladder.lap(1.0) * options.laps as f32;
            let drawn = |seed: u32| Weather::new(sky.over(&track.id, seed), seconds, seed);
            let turning = |weather: &Weather| weather.water(0.0) == 0.0 && weather.water(seconds * 0.6) > 0.3;
            let found = (1..200).map(drawn).find(|weather| sky != weather::Sky::Changing || turning(weather));
            game.endure(found.unwrap_or_else(|| drawn(1)));
        }
        if let Some(since) = options.qualifying {
            game.begin(cars.min(22), options.level.unwrap_or(60.0), options.laps, 1, true);
            if since >= 0.0 {
                game.proceed();
            }
            (0..(since.max(0.5) * 60.0) as usize).for_each(|_| game.advance(Controls::default(), 1.0 / 60.0));
        }
    }
    if let [rain, water, ..] = options.rain[..] {
        game.endure(Weather::steady(rain, water));
    }
    if let Some([wing, broken]) = options.pose.as_deref() {
        game.alter(|car| (car.wing, car.damage) = (*wing, Damage { wing: broken.abs() as u8, corner: broken.signum(), ..Damage::default() }));
    }
    if let Some(heat) = options.heat {
        game.alter(|car| car.wheels.iter_mut().for_each(|wheel| wheel.heat = heat));
    }
    if let Some(worn) = options.worn {
        game.alter(|car| car.tyres.used = [worn * 5.0; 4]);
    }
    if let Some([dust, mud]) = options.soil.as_deref() {
        game.alter(|car| car.soil = Soil { dust: *dust, mud: *mud });
    }
    options.wear.iter().filter_map(|id| catalogue().find(id)).for_each(|goods| game.dress.put(goods));
    game.set_aids(Aids { line: options.line, brake: options.line, auto: options.autopilot, ..game.aids });
    let (width, height) = options.size;
    renderer.resize(width, height);
    renderer.forget();
    let mut shown = shown(options, track, renderer)?;
    if let Some(shown) = &shown {
        game.dress = shown.menu.trying(&game.dress);
        if shown.menu.page() == Some(Page::Garage) {
            game.set_setup(*shown.menu.settings.setup());
        }
    }
    let staged = shown.as_ref().is_some_and(|shown| shown.menu.is_staged());
    let mut radio = Radio::default();
    let frame = 1.0 / 60.0;
    let steps = if staged { 0 } else { (options.run / frame) as usize };
    for _ in 0..steps {
        game.advance(Controls::default(), frame);
        radio.listen(&game, frame);
    }
    let mut held = Controls::default();
    for (controls, seconds) in &options.inputs {
        game.autopilot = controls.is_none() && !options.autopilot;
        held = controls.unwrap_or_default();
        for _ in 0..(seconds / frame) as usize {
            game.advance(held, frame);
            radio.listen(&game, frame);
        }
    }
    if let Some(after) = options.pit.filter(|_| game.race.is_some()) {
        while game.race.as_ref().is_some_and(|race| race.phase() == Phase::Grid) {
            game.advance(held, frame);
        }
        game.approach_the_pits();
        game.call_pit();
        let place = |game: &Game| game.race.as_ref().and_then(|race| race.racers[race.player?].service);
        let waiting = (0..(LONGEST_VISIT / frame) as usize).find(|_| {
            let mut ahead = place(&game).is_some();
            if !ahead {
                game.advance(held, frame);
                ahead = place(&game).is_some();
            }
            ahead
        });
        waiting.ok_or("피트에 서지 못했습니다")?;
        for _ in 0..(after / frame) as usize {
            game.advance(held, frame);
        }
    }
    let mut replay = Replay::default();
    if let Some(seconds) = options.replay {
        while game.race.as_ref().is_some_and(|race| race.phase() != Phase::Over) {
            game.advance(held, frame);
        }
        (0..150).for_each(|_| game.advance(held, frame));
        game.tape.close();
        println!("{:?}", game.tape.plays());
        replay = Replay::of(&game);
        while seconds < 0.0 && !replay.is_on_podium(&game.tape) && !replay.is_over(&game.tape) {
            replay.advance(&game.tape, frame);
        }
        replay.seek(&game.tape, seconds.abs());
    }
    let pair = options.pair.and_then(|seconds| {
        let own = apex::setup::Setup::default();
        let before = apex::setup::Setup { wing: -1.0, ..own };
        let mut pair = Pair::of(&game.track.id, [own, before], &apex::testing::Day::dry(options.level.unwrap_or(60.0), 10), (game.team, game.driver))?;
        (0..(seconds / frame) as usize).for_each(|_| pair.advance(frame));
        Some((pair, apex::pages::swapped(&before, &own)))
    });
    let still = pair.as_ref().map(|(pair, _)| pair.still(&game.track)).or_else(|| options.replay.filter(|_| shown.is_none()).and_then(|_| replay.still(&game.tape, &game.track)));
    let moving = options.pit.is_some() || steps > 0 || !options.inputs.is_empty();
    let target = canvas_texture(renderer, options.size);
    let view = target.create_view(&Default::default());
    let passes = options.settle;
    renderer.probing = options.costs;
    let started = game.time;
    for team in &options.teams {
        game.team = *team;
        let path = &path.replace("{}", &team.to_string());
        for pass in 0..passes {
            if pass > 0 && moving {
                game.advance(held, frame);
            }
            let room = Vec2::new(width as f32, height as f32);
            let inside = shown.as_ref().filter(|_| staged).map(|shown| scene(&game, &shown.menu, room, options.run, options.grid, Seat::at(shown.menu.item())));
            let (camera, cars) = inside.unwrap_or_else(|| (game.camera(), parade(&game, options.grid)));
            let camera = match &options.orbit {
                Some(v) if v.len() >= 3 => {
                    let focus = Vec3::new(*v.get(3).unwrap_or(&0.0), *v.get(4).unwrap_or(&0.45), *v.get(5).unwrap_or(&-0.3));
                    let body = if staged { cars[0].body } else { game.shown() };
                    orbit(body, v[0], v[1], v[2], focus, *v.get(6).unwrap_or(&32.0))
                }
                _ => camera,
            };
            let (camera, cars) = still.as_ref().map_or((camera, cars), |still| (still.camera, still.cars.clone()));
            let mut cars = cars;
            if !staged {
                cars.extend(renderer.parked(&cars, camera.eye));
            }
            if pass == 0 {
                renderer.load_bodies(&cars);
            }
            let guide = game.guide();
            let made = if staged || still.is_some() { Default::default() } else { game.works(camera.eye) };
            let works = still.as_ref().map_or(&made, |still| &still.works);
            renderer.hud.display(&game.car, &game.timer);
            renderer.hud.clear();
            if options.hud && shown.is_none() && still.is_none() {
                let board = game.board().map(|board| Board { speed: options.pace.map(|pace| Speed { pace, seeking: pace == 0 }), ..board });
                let status = Status { slowing: game.slowing(), helping: game.is_helping(), said: game.cue.said, brake_key: game.brake_key, board: board.as_ref(), car: &game.car, track: &game.track, timer: &game.timer, fps: None, costs: None, radio: radio.message(), note: None, prompt: None, inside: options.orbit.is_none() && game.view == View::Cockpit, televised: options.orbit.is_none() && game.view == View::Trackside, seconds: game.time };
                let team = &Season::load()?.teams[game.team];
                (renderer.hud.tint, renderer.hud.code) = (team.tint(), team.drivers[game.driver].code.clone());
                renderer.hud.build(room, &status);
            }
            renderer.render(&view, options.size, &Scene {
                camera,
                cars: &cars,
                particles: still.as_ref().map_or(&game.particles, |still| &still.particles),
                works,
                skids: &game.skids,
                guide: &guide,
                dress: &game.dress,
                time: game.time,
                shutter: shutter(1, 0.0),
                start_lights: still.as_ref().and_then(|still| still.air).map_or(game.race.as_ref().map_or(if moving { 0.0 } else { 5.0 }, |race| race.lights()), |air| air.lights),
                own: game.view == View::Cockpit && !staged && options.orbit.is_none(),
                mirrors: options.orbit.is_none() && !staged && matches!(game.view, View::Cockpit | View::Overhead),
                wet: if staged && !shown.as_ref().is_some_and(|shown| shown.menu.page().is_some_and(|page| !page.is_indoors())) { Default::default() } else { still.as_ref().and_then(|still| still.air).map_or(game.wet(), |air| air.wet) },
                refresh_reflections: pass == 0 && game.time == started,
                glass: if let Some(still) = &still { still.glass } else if staged || options.orbit.is_some() { Glass { flare: 0.5, ..Default::default() } } else { game.glass() },
                look: Look::default(),
                fresh: false,
            });
        }
        if let Some((pair, words)) = &pair {
            let (season, profile) = (Season::load()?, Profile::default());
            let mut canvas = Canvas::new()?;
            canvas.begin();
            let pages = Pages { size: Vec2::new(width as f32, height as f32), hold: apex::pads::Hold::Keys, standing: None, season: &season, profile: &profile, summary: None, flow: &Flow::settled() };
            pages.pair(&mut canvas, pair, game.team, words);
            Overlay::new(renderer.device(), renderer.queue(), FORMAT)?.draw(&view, options.size, &mut canvas, false);
        }
        if let Some(told) = still.as_ref().filter(|_| pair.is_none()).and_then(|_| replay.words(&game.tape, |k| game.code(k))) {
            let (season, profile) = (Season::load()?, Profile::default());
            let mut canvas = Canvas::new()?;
            canvas.begin();
            let pages = Pages { size: Vec2::new(width as f32, height as f32), hold: apex::pads::Hold::Keys, standing: None, season: &season, profile: &profile, summary: None, flow: &Flow::settled() };
            pages.recap(&mut canvas, game.seat(told.0), if replay.is_on_podium(&game.tape) { "시상대" } else { "다시보기" }, &told.1, &told.2, replay.since());
            if !replay.is_ceremony() {
                pages.steered(&mut canvas, "P", replay.count(&game.tape), false);
            }
            Overlay::new(renderer.device(), renderer.queue(), FORMAT)?.draw(&view, options.size, &mut canvas, false);
        }
        if !renderer.hud.captions.is_empty() {
            let mut canvas = Canvas::new()?;
            canvas.begin();
            renderer.hud.caption(&mut canvas);
            Overlay::new(renderer.device(), renderer.queue(), FORMAT)?.draw(&view, options.size, &mut canvas, false);
        }
        if let Some(Shown { menu, canvas, overlay, season, flow }) = shown.as_mut().filter(|_| options.hud) {
            canvas.begin();
            let standing = Standing::of(&game);
            if menu.page() == Some(Page::Garage) {
                menu.notebook = [(menu.circuit().id.clone(), noted(menu.settings.setup()))].into();
            }
            while menu.progress().is_some() {
                std::thread::sleep(std::time::Duration::from_millis(20));
                menu.advance(0.0);
            }
            menu.advance(0.0);
            if menu.page() == Some(Page::Garage) {
                (0..150).take_while(|_| menu.stops().is_none() && menu.shelter().is_none()).for_each(|_| std::thread::sleep(std::time::Duration::from_millis(20)));
            }
            let mut summary = Summary::of(&game, Some(12.0), 108, false, sampled(&game));
            if let Some(summary) = summary.as_mut().filter(|_| menu.page() == Some(Page::Result)) {
                summary.duel = game.foe().map(|foe| Duel { foe, won: 2, lost: 1 });
                (summary.moved, summary.trusted, summary.eased) = (Some([58.0, 54.0]), Some([1, 2]), summary.report.place > 1);
                let bench = Bench::default();
                bench.want(&summary.circuit, &summary.wishes(), &summary.day);
                summary.learn(&bench);
                while summary.testing {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    summary.learn(&bench);
                }
            }
            let pages = Pages { size: Vec2::new(width as f32, height as f32), hold: options.hold, standing: Some(&standing), season, profile: &Profile { championship: Some(sample(options)), duel: Some(Duel { foe: 8, won: 2, lost: 1 }), ..Default::default() }, summary: summary.as_ref(), flow };
            pages.draw(canvas, menu);
            pages.ruler(canvas, menu, &game, options.run, Seat::at(menu.item()));
            if let Some((phase, side)) = flow.wipe() {
                pages.wipe(canvas, menu, phase, side);
            }
            overlay.draw(&view, options.size, canvas, false);
        }
        keep(renderer, &target, path)?;
        println!("{path} {:?} {:.0} km/h", clock.elapsed(), game.car.speed_kph());
    }
    Ok(())
}

fn check(name: &str) -> Result<(), String> {
    let track = Track::named(name)?;
    let slowest = track.samples.iter().map(|s| s.speed).fold(f32::MAX, f32::min);
    let fastest = track.samples.iter().map(|s| s.speed).fold(0.0, f32::max);
    let lap: f32 = track.samples.iter().map(|s| track.step / s.speed).sum();
    let climb = track.samples.iter().map(|s| s.pos.y).fold(f32::MIN, f32::max) - track.samples.iter().map(|s| s.pos.y).fold(f32::MAX, f32::min);
    let places: Vec<String> = track.passing_places().iter().map(|s| format!("{s:.0} m")).collect();
    println!("{} 이상 없음", track.name);
    println!("한 바퀴 {:.0} m, 예상 랩타임 {lap:.1}초, 속도 {:.0}~{:.0} km/h, 높이 차 {climb:.0} m", track.length, slowest * 3.6, fastest * 3.6);
    println!("추월 지점 {}곳: {}", places.len(), places.join(", "));
    Ok(())
}

fn start(options: &Options, proving: bool) -> Result<(), String> {
    if let Some(name) = &options.check {
        return check(name);
    }
    assets::check(&assets::folder())?;
    match (&options.tour, &options.shot) {
        (Some(path), _) => tour(options, path).and_then(|shots| shoot(&shots)),
        (None, Some(_)) => shoot(std::slice::from_ref(options)),
        (None, None) => run(Launch {
            size: options.size,
            start: options.start,
            view: options.view,
            behind: options.behind,
            grid: options.grid,
            hud: options.hud,
            autopilot: options.autopilot,
            trace: options.trace,
            drop_device: options.drop_device,
            proving,
            cast: Vec::new(),
            duel: None,
            growth: Default::default(),
            omen: None,
            pads: options.pads.clone(),
            effects: Effects::without(&options.without)?,
            track: options.circuit.as_deref().map(Track::named).transpose()?,
            asked: options.asked.clone(),
            fresh: options.menu.is_none() && !options.drive,
            menu: match &options.menu {
                Some(name) => Some(Page::named(name)?),
                None => (!options.drive).then_some(Page::Main),
            },
        }),
    }
}

fn main() {
    let store = Store::open();
    let quiet = std::env::args().any(|asked| asked.starts_with("--shot=") || asked.starts_with("--tour="));
    let running = if quiet { Ok(None) } else { store.claim(HANDOVER) };
    if !quiet && matches!(running, Ok(None)) {
        desktop::alarm("게임이 이미 켜져 있습니다. 켜진 창을 닫은 뒤에 다시 켜 주세요.");
        return;
    }
    let begun = update::folder().map_or(Begin::Go, |folder| update::begin(&folder));
    if begun == Begin::Again && update::again().is_ok() {
        return;
    }
    desktop::begin(store.folder());
    if let Err(error) = &running {
        eprintln!("{error}");
    }
    let options = read(defaults(), std::env::args().skip(1));
    if let Err(error) = start(&options, begun == Begin::Prove) {
        desktop::alarm(&error);
        std::process::exit(1);
    }
}
