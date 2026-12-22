use std::hash::{Hash, Hasher};

fn main() {
    let mut names: Vec<_> = std::fs::read_dir("cpp").unwrap().map(|entry| entry.unwrap().path()).filter(|path| path.is_file()).collect();
    names.sort();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    names.push("src/mesh.rs".into());
    names.iter().for_each(|name| std::fs::read(name).unwrap().hash(&mut hasher));
    println!("cargo:rustc-env=SHAPE_KEY={:016x}", hasher.finish());
    println!("cargo:rerun-if-changed=cpp");
    println!("cargo:rerun-if-changed=src/mesh.rs");
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        .opt_level(3)
        .flag_if_supported("-ffast-math")
        .flag_if_supported("-fno-exceptions")
        .flag_if_supported("-fno-rtti")
        .flag_if_supported("-Wall")
        .files(["cpp/car.cpp", "cpp/cockpit.cpp", "cpp/body.cpp", "cpp/sdf.cpp", "cpp/mesh_tools.cpp", "cpp/occlusion.cpp", "cpp/scene/particles.cpp", "cpp/scene/sheet.cpp", "cpp/scene/marks.cpp"]);
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        build.cpp_link_stdlib(None);
        println!("cargo:rustc-link-arg=-static");
        println!("cargo:rustc-link-arg=-lstdc++");
    }
    build.compile("apex_native");
}
