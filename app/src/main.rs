mod app;
mod logo;
mod password;
mod screensaver;
mod theme;

use app::HolocronApp;
use eframe::egui;
use holocron_core::storage::filesystem::FilesystemStorage;
use holocron_core::storage::sqlite::SqliteStorage;
use holocron_core::utils::{get_app_data_dir, get_evidence_dir};
use std::sync::Arc;

/// Register JetBrains Mono as the monospace (and proportional) family when the
/// font is vendored at `assets/fonts/JetBrainsMono-*.ttf` next to the manifest or
/// the executable; otherwise keep egui's bundled monospace (still tabular).
fn install_fonts(ctx: &egui::Context) {
    let candidates = [
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/fonts/JetBrainsMono-Regular.ttf"
        ),
        "assets/fonts/JetBrainsMono-Regular.ttf",
    ];
    let Some(path) = candidates.iter().find(|p| std::path::Path::new(p).exists()) else {
        return; // fallback: egui default monospace
    };
    let Ok(bytes) = std::fs::read(path) else {
        return;
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts
        .font_data
        .insert("jetbrains".to_owned(), egui::FontData::from_owned(bytes));
    if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        list.insert(0, "jetbrains".to_owned());
    }
    if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        list.insert(0, "jetbrains".to_owned());
    }
    ctx.set_fonts(fonts);
}

fn main() -> eframe::Result<()> {
    let data_dir =
        get_app_data_dir().unwrap_or_else(|| std::env::temp_dir().join("ProjectHolocron"));
    std::fs::create_dir_all(&data_dir).expect("failed to create app data directory");
    let evidence_dir = get_evidence_dir().unwrap_or_else(|| data_dir.join("evidence"));
    std::fs::create_dir_all(&evidence_dir).expect("failed to create evidence directory");

    let storage = Arc::new(SqliteStorage::new().expect("failed to initialize SQLite storage"));
    let vault = Arc::new(
        FilesystemStorage::new(evidence_dir).expect("failed to initialize evidence vault"),
    );

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 740.0])
            .with_min_inner_size([860.0, 540.0])
            .with_title("Project Holocron")
            .with_icon(std::sync::Arc::new(logo::icon_data())),
        ..Default::default()
    };

    eframe::run_native(
        "Project Holocron",
        options,
        Box::new(move |cc| {
            install_fonts(&cc.egui_ctx);
            Ok(Box::new(HolocronApp::new(&cc.egui_ctx, storage, vault)))
        }),
    )
}
