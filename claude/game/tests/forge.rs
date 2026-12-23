use apex::forge::Forge;
use apex::game::Game;
use apex::gpu::Gpu;
use apex::light::Time;
use apex::render::{Kit, Quality, Renderer};
use apex::track::Track;
use apex::world::World;
use wgpu::{Instance, InstanceDescriptor, TextureFormat};

fn enter(forge: &Forge, kit: Option<Kit>, name: &str) -> Renderer {
    let track = Track::named(name).unwrap();
    let mut game = Game::on(track.clone(), None);
    game.line_up(8, 60.0, 3, 1);
    let world = World::build(&track);
    let mut renderer = Renderer::new(forge, kit, TextureFormat::Rgba8UnormSrgb, &world, &track, Quality::named("low"), &Time::named("day").unwrap()).unwrap();
    renderer.load_bodies(&game.views());
    renderer
}

#[test]
fn a_second_circuit_asks_the_graphics_driver_for_nothing_it_already_made() {
    let gpu = Gpu::open(&Instance::new(&InstanceDescriptor::from_env_or_default()), None).unwrap();
    let forge = Forge::new(&gpu);
    let first = enter(&forge, None, "spielberg");
    let made = forge.made();
    assert!(made > 20, "{made}");
    let kit = first.into_kit();
    assert!(kit.bodies() > 0);
    let second = enter(&forge, Some(kit), "monza");
    assert_eq!(forge.made(), made);
    assert_eq!(second.arrivals(), 0);
}
