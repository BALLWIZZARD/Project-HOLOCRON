fn main() {
    tauri_build::build();
    // Re-run the resource compiler when the app icon changes (otherwise Cargo
    // reuses the previously generated .res with the old icon embedded).
    println!("cargo:rerun-if-changed=icon.ico");
}
