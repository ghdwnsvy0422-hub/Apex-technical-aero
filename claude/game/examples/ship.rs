use apex::render::Quality;
use apex::ship;
use apex::teams::Season;

fn main() {
    let cells: Vec<f32> = std::env::args().skip(1).map(|name| Quality::named(&name).body_cell).collect();
    match Season::load().and_then(|season| ship::prepare(&season.teams, &cells)) {
        Ok(names) => names.iter().for_each(|name| println!("{name}")),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}
