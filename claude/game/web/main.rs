#[cfg(target_arch = "wasm32")]
fn main() {
    apex::browser::begin();
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), String> {
    print!("{}", apex::render::scene_source()?);
    Ok(())
}
