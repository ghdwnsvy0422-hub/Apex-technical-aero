use apex::shelf;
use std::path::Path;

fn main() -> Result<(), String> {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    for pair in paths.chunks_exact(2) {
        let cut = shelf::read(Path::new(&pair[0])).map_err(|error| format!("{}: {error}", pair[0]))?;
        let sound: Vec<u8> = cut.frames.iter().flatten().flat_map(|value| value.to_le_bytes()).collect();
        std::fs::write(&pair[1], sound).map_err(|error| error.to_string())?;
        println!("{} {} {:.2}", pair[1], cut.rate, cut.bpm);
    }
    Ok(())
}
