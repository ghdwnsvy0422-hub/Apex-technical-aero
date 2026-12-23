use std::hash::{Hash, Hasher};

fn main() {
    let mut names: Vec<_> = std::fs::read_dir("cpp").unwrap().map(|entry| entry.unwrap().path()).filter(|path| path.is_file()).collect();
    names.sort();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    names.extend(["src/mesh.rs", "src/detail.rs"].map(Into::into));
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
        .files(["cpp/car.cpp", "cpp/tail.cpp", "cpp/fittings.cpp", "cpp/cockpit.cpp", "cpp/body.cpp", "cpp/sdf.cpp", "cpp/mesh_tools.cpp", "cpp/occlusion.cpp", "cpp/scene/particles.cpp", "cpp/scene/sheet.cpp", "cpp/scene/marks.cpp", "cpp/devices/wheel_force.cpp"]);
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        build.cpp_link_stdlib(None);
        println!("cargo:rustc-link-lib=dinput8");
        println!("cargo:rustc-link-arg=-static");
        for part in ["-Wl,--start-group", "-l:libstdc++.a", "-lgcc_eh", "-lgcc", "-lmingwex", "-lmsvcrt", "-lkernel32", "-Wl,--end-group"] {
            println!("cargo:rustc-link-arg={part}");
        }
        dress();
    }
    build.compile("apex_native");
}

fn dress() {
    println!("cargo:rerun-if-changed=data/windows");
    let made = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("dress.o");
    let make = |tool: &str| std::process::Command::new(tool).args(["-I", "data/windows", "data/windows/apex.rc", "-O", "coff", "-o"]).arg(&made).status().is_ok_and(|status| status.success());
    if make("x86_64-w64-mingw32-windres") || make("windres") {
        println!("cargo:rustc-link-arg-bins={}", made.display());
    } else {
        println!("cargo:warning=windres is missing; the program gets no icon");
    }
}
