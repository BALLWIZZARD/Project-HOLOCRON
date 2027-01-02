//! Minimal launcher for Project Holocron.
//!
//! In scope: splash handoff, profile/workspace discovery, config/theme pre-load
//! (default COFFEE), spawning/delegating to the main UI process, and basic
//! crash/exit-code reporting. Out of scope: no crypto, no indexing, no
//! holocron-core business logic, no heavy rendering.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    // Splash handoff
    println!("Project Holocron launcher — handing off to the main UI process...");

    // Profile/workspace discovery
    let data_dir = std::env::var("APPDATA")
        .map(|p| PathBuf::from(p).join("ProjectHolocron"))
        .unwrap_or_else(|_| PathBuf::from("ProjectHolocron"));
    let _ = std::fs::create_dir_all(&data_dir);
    let profile = data_dir.join("profile.txt");
    if !profile.exists() {
        let _ = std::fs::write(&profile, "default");
    }
    println!("Workspace data dir: {}", data_dir.display());

    // Config/theme pre-load (default COFFEE)
    let theme_file = data_dir.join("theme.txt");
    if !theme_file.exists() {
        let _ = std::fs::write(&theme_file, "coffee");
    }
    let shape_file = data_dir.join("clock_shape.txt");
    if !shape_file.exists() {
        let _ = std::fs::write(&shape_file, "circle");
    }

    // Spawn/delegate to the main UI process
    let ui_bin = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("holocron-app.exe")))
        .unwrap_or_else(|| PathBuf::from("holocron-app.exe"));

    if !ui_bin.exists() {
        eprintln!("Main UI binary not found: {}", ui_bin.display());
        std::process::exit(2);
    }

    let status = Command::new(&ui_bin).status();
    match status {
        Ok(s) => {
            if s.success() {
                println!("Main UI exited cleanly (code {}).", s.code().unwrap_or(0));
            } else {
                eprintln!(
                    "Main UI exited with code {} (crash or abnormal termination).",
                    s.code().unwrap_or(-1)
                );
                std::process::exit(s.code().unwrap_or(1));
            }
        }
        Err(e) => {
            eprintln!("Failed to spawn main UI process: {e}");
            std::process::exit(3);
        }
    }
}
