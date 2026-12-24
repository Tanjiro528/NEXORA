fn main() {
    println!("cargo:rerun-if-changed=pulse");
    let mut native = cc::Build::new();
    if std::env::var("DEBUG").as_deref() == Ok("true") {
        native.define("PULSE_TESTS", None);
        println!("cargo:rustc-cfg=pulse_fixture");
    }
    println!("cargo:rustc-check-cfg=cfg(pulse_fixture)");
    native
        .cpp(true)
        .static_crt(true)
        .flag("/std:c++17")
        .flag("/EHsc")
        .flag("/utf-8")
        .file("pulse/gpu.cpp")
        .file("pulse/frames.cpp")
        .file("pulse/permission.cpp")
        .compile("pulse");
    for lib in ["dxgi", "pdh", "advapi32", "shell32"] {
        println!("cargo:rustc-link-lib={lib}");
    }
    tauri_build::build()
}
