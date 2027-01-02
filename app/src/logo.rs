use eframe::egui;

const LOGO: &[u8] = include_bytes!("../assets/holocron-logo.png");

pub fn icon_data() -> egui::IconData {
    let image = image::load_from_memory(LOGO)
        .expect("embedded holocron logo must be a valid image")
        .to_rgba8();
    let (width, height) = image.dimensions();
    egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    }
}
