fn main() -> Result<(), String> {
    print!("{}", apex::render::scene_source()?);
    Ok(())
}
