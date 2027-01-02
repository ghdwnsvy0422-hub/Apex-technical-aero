#[cfg(target_arch = "wasm32")]
fn main() {
    apex::browser::begin();
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    eprintln!("this program is for the browser: python3 tools/web.py");
}
