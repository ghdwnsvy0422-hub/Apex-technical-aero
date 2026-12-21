fn main() {
    println!("cargo:rerun-if-changed=cpp");
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        .opt_level(2)
        .flag_if_supported("-fno-exceptions")
        .flag_if_supported("-fno-rtti")
        .flag_if_supported("-Wall")
        .files(["cpp/car.cpp", "cpp/mesh_tools.cpp", "cpp/particles.cpp"]);
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        build.cpp_link_stdlib(None);
        println!("cargo:rustc-link-arg=-static");
        println!("cargo:rustc-link-arg=-lstdc++");
    }
    build.compile("apex_native");
}
