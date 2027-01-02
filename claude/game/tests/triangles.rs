use apex::forge::Forge;
use apex::game::{Game, View};
use apex::gpu::Gpu;
use apex::light::Time;
use apex::opening::Look;
use apex::render::{Quality, Renderer, Scene};
use apex::track::Track;
use apex::world::World;
use wgpu::*;

const SIZE: (u32, u32) = (320, 180);

fn counted(quality: &str, view: View) -> usize {
    let gpu = Gpu::open(&Instance::new(&InstanceDescriptor::from_env_or_default()), None).unwrap();
    let forge = Forge::new(&gpu);
    let track = Track::named("monza").unwrap();
    let mut game = Game::on(track.clone(), None);
    game.line_up(20, 60.0, 3, 1);
    game.view = view;
    let format = TextureFormat::Rgba8UnormSrgb;
    let mut renderer = Renderer::new(&forge, None, format, &World::build(&track), &track, Quality::named(quality), &Time::named("day").unwrap()).unwrap();
    let target = gpu.device.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d { width: SIZE.0, height: SIZE.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    renderer.resize(SIZE.0, SIZE.1);
    renderer.load_bodies(&game.views());
    renderer.render(&target.create_view(&Default::default()), SIZE, &Scene {
        camera: game.camera(),
        cars: &game.views(),
        particles: &game.particles,
        skids: &game.skids,
        guide: &[],
        dress: &game.dress,
        time: 0.0,
        shutter: 0.0,
        start_lights: 0.0,
        refresh_reflections: false,
        own: view == View::Cockpit,
        mirrors: false,
        glass: Default::default(),
        look: Look::default(),
        fresh: true, wet: Default::default(), works: &Default::default(),
    });
    renderer.car_triangles()
}

#[test]
fn a_full_grid_fits_a_laptop() {
    let most = counted("low", View::Chase);
    assert!(most < 8_000_000, "{most}");
}

#[test]
fn a_full_grid_from_the_cockpit_fits_a_laptop() {
    let most = counted("low", View::Cockpit);
    assert!(most < 11_000_000, "{most}");
}

#[test]
fn a_full_grid_fits_a_phone() {
    let most = [View::Chase, View::Cockpit].map(|view| counted("phone", view));
    assert!(most.iter().all(|count| *count < 1_000_000), "{most:?}");
}
