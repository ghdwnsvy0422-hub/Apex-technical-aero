use apex::forge::Forge;
use apex::game::Game;
use apex::gpu::Gpu;
use apex::light::Time;
use apex::render::{Quality, Renderer};
use apex::track::Track;
use apex::world::World;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use wgpu::{Instance, InstanceDescriptor, PollType, TextureFormat};

const MB: isize = 1 << 20;

struct Used {
    most: isize,
    kept: isize,
}

fn used(quality: &str) -> Used {
    let forge = Forge::new(&Gpu::open(&Instance::new(&InstanceDescriptor::from_env_or_default()), None).unwrap());
    let device = forge.device.clone();
    let track = Track::named("monaco").unwrap();
    let mut game = Game::on(track.clone(), None);
    game.line_up(8, 60.0, 3, 1);
    let (most, over) = (AtomicIsize::new(0), AtomicBool::new(false));
    let count = |device: &wgpu::Device| {
        let hal = device.get_internal_counters().hal;
        hal.texture_memory.read() + hal.buffer_memory.read()
    };
    let watched = device.clone();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            while !over.load(Ordering::Relaxed) {
                most.fetch_max(count(&watched), Ordering::Relaxed);
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        });
        let world = World::build(&track);
        let mut renderer = Renderer::new(&forge, None, TextureFormat::Rgba8UnormSrgb, &world, &track, Quality::named(quality), &Time::named("day").unwrap()).unwrap();
        renderer.load_bodies(&game.views());
        renderer.resize(1920, 1080);
        device.poll(PollType::Wait).unwrap();
        over.store(true, Ordering::Relaxed);
        Used { most: most.load(Ordering::Relaxed) / MB, kept: renderer.memory().iter().sum::<isize>() / MB }
    })
}

#[test]
fn loading_never_needs_much_more_than_what_stays() {
    let found = used("high");
    assert!(found.most < found.kept + 320, "{} MB at most, {} MB kept", found.most, found.kept);
}

#[test]
fn the_light_picture_fits_a_laptop() {
    let found = used("low");
    assert!(found.kept < 1000 && found.most < 1300, "{} MB at most, {} MB kept", found.most, found.kept);
}
