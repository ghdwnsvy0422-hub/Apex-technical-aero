use apex::{assets, mesh::Mesh, phone, render::Quality, teams::Season};

fn main() -> Result<(), String> {
    let folder = assets::folder().join("cache");
    let cell = Quality::named("phone").body_cell;
    for team in &Season::load()?.teams {
        let levels = phone::car(&folder, &team.shape, cell, || Mesh::body(&folder, &team.shape, cell, &Mesh::wheels(&folder)));
        println!("{} {:?}", team.sheet, levels.iter().map(|mesh| mesh.indices.len() / 3).collect::<Vec<_>>());
    }
    Ok(())
}
