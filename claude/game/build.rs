use std::hash::{Hash, Hasher};
use std::path::PathBuf;

const SHIPPED: (u64, u64) = (0x0fad3021472850fe, 0x5c454de250881cac);

fn key(variable: &str, names: &[PathBuf], known: Option<(u64, u64)>) {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for name in names {
        println!("cargo:rerun-if-changed={}", name.display());
        std::fs::read(name).unwrap().hash(&mut hasher);
    }
    let found = hasher.finish();
    let given = known.filter(|(content, _)| *content == found).map_or(found, |(_, shipped)| shipped);
    println!("cargo:rustc-env={variable}={given:016x}");
}

fn main() {
    key("THIN_KEY", &["src/detail.rs".into()], None);
    let mut names: Vec<_> = std::fs::read_dir("cpp").unwrap().map(|entry| entry.unwrap().path()).filter(|path| path.is_file()).collect();
    names.sort();
    names.push("src/mesh.rs".into());
    key("SHAPE_KEY", &names, Some(SHIPPED));
    println!("cargo:rerun-if-changed=cpp");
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
