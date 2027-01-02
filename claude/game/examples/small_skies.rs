use image::{codecs::hdr::HdrEncoder, imageops::FilterType};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = std::env::args().nth(1).ok_or("어느 폴더에 둘지 적어야 합니다.")?;
    for path in std::env::args().skip(2) {
        let whole = image::open(&path)?.into_rgb32f();
        let (w, h) = (whole.width() / 2, whole.height() / 2);
        let small = image::imageops::resize(&whole, w, h, FilterType::Triangle);
        let name = std::path::Path::new(&path).file_name().ok_or("이름이 없습니다.")?;
        let texels: Vec<image::Rgb<f32>> = small.pixels().copied().collect();
        HdrEncoder::new(std::fs::File::create(std::path::Path::new(&folder).join(name))?).encode(&texels, w as usize, h as usize)?;
        println!("{path} {w}x{h}");
    }
    Ok(())
}
