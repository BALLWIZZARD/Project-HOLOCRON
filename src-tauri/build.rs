fn main() {
    tauri_build::build();
    // Re-run the resource compiler when the app icon changes (otherwise Cargo
    // reuses the previously generated .res with the old icon embedded).
    println!("cargo:rerun-if-changed=icon.ico");
    // The vendored windows_x86_64_msvc crate is build-script-free, so emit its
    // link-search here (upstream build.rs only printed this one line).
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let lib_dir = std::path::Path::new(&manifest_dir)
        .join("../vendor/windows_x86_64_msvc/lib");
    println!("cargo:rustc-link-search=native={}", lib_dir.display());
}
