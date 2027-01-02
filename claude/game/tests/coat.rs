use apex::coat::{Coat, Use};
use wgpu::Features;

#[test]
fn each_graphics_chip_gets_pictures_it_can_read() {
    assert_eq!(Coat::among(Features::TEXTURE_COMPRESSION_BC), Coat::Desk);
    assert_eq!(Coat::among(Features::TEXTURE_COMPRESSION_ASTC), Coat::Phone);
    assert_eq!(Coat::among(Features::empty()), Coat::Plain);
}

#[test]
fn colours_are_srgb_and_reliefs_are_not() {
    for coat in [Coat::Desk, Coat::Phone, Coat::Plain] {
        assert!(coat.format(Use::Cover).is_srgb() && coat.format(Use::Paint).is_srgb());
        assert!(!coat.format(Use::Relief).is_srgb());
    }
}
