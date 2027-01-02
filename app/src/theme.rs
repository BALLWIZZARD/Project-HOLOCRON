//! Centralized design tokens + persistence for the Holocron UI.
//!
//! Five themes (PAPER / DARK / COFFEE / HUD / ASCII-FI) with palettes from the
//! redesign spec. There are NO neon or saturated primary accents: buttons, active
//! rows, borders and selection use only ink / muted / border / active_row on top
//! of the theme bg/panel. Semantic ok/warn/error tones are desaturated and are
//! reserved for status, never for decoration.

#![allow(dead_code)]
use std::path::PathBuf;

use eframe::egui;

pub const THEME_FILE: &str = "theme.txt";

/// Parse a `#RRGGBB` (or `RRGGBB`) string into a Color32.
fn hex_color(hex: &str) -> egui::Color32 {
    let h = hex.trim_start_matches('#');
    let r = u8::from_str_radix(&h[0..2], 16).expect("theme hex red");
    let g = u8::from_str_radix(&h[2..4], 16).expect("theme hex green");
    let b = u8::from_str_radix(&h[4..6], 16).expect("theme hex blue");
    egui::Color32::from_rgb(r, g, b)
}

/// Linear-interpolate two opaque colors; `t` in 0..=1.
pub fn blend(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let mix = |x: u8, y: u8| (x as f32 * (1.0 - t) + y as f32 * t).round() as u8;
    let a = a.to_array();
    let b = b.to_array();
    egui::Color32::from_rgb(mix(a[0], b[0]), mix(a[1], b[1]), mix(a[2], b[2]))
}

/// The resolved palette for a theme. All colors are opaque.
#[derive(Clone, Copy, Debug)]
pub struct ThemeTokens {
    pub bg: egui::Color32,
    pub panel: egui::Color32,
    pub ink: egui::Color32,
    pub muted: egui::Color32,
    pub border: egui::Color32,
    pub active_row: egui::Color32,
    #[allow(dead_code)] // Reserved for row selection styling.
    pub selection_bg: egui::Color32,
    #[allow(dead_code)] // Reserved for row selection hover styling.
    pub selection_hover: egui::Color32,
    pub ok: egui::Color32,
    pub warn: egui::Color32,
    pub error: egui::Color32,
}

impl ThemeTokens {
    /// Subtle hover surface for non-selected rows: bg blended toward active_row.
    pub fn hover_row(self) -> egui::Color32 {
        blend(self.bg, self.active_row, 0.55)
    }
}

/// The five live-switchable, persisted themes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Paper,
    Dark,
    Coffee,
    Hud,
    AsciiFi,
}

impl Theme {
    pub const ALL: [Theme; 5] = [
        Theme::Paper,
        Theme::Dark,
        Theme::Coffee,
        Theme::Hud,
        Theme::AsciiFi,
    ];

    pub fn tokens(self) -> ThemeTokens {
        match self {
            Theme::Paper => ThemeTokens {
                bg: hex_color("#F6F5F1"),
                panel: hex_color("#F6F5F1"),
                ink: hex_color("#0C0C0C"),
                muted: hex_color("#6E6D6A"),
                border: hex_color("#D5D4CF"),
                active_row: hex_color("#ECEBE6"),
                selection_bg: hex_color("#ECEBE6"),
                selection_hover: hex_color("#D5D4CF"),
                ok: hex_color("#4F6B57"),
                warn: hex_color("#8A6A3B"),
                error: hex_color("#8A4A4A"),
            },
            Theme::Dark => ThemeTokens {
                bg: hex_color("#000000"),
                panel: hex_color("#000000"),
                ink: hex_color("#FFFFFF"),
                muted: hex_color("#8E8E8E"),
                border: hex_color("#2A2A2A"),
                active_row: hex_color("#141414"),
                selection_bg: hex_color("#2A2A2A"),
                selection_hover: hex_color("#141414"),
                ok: hex_color("#7E9B82"),
                warn: hex_color("#B09A6A"),
                error: hex_color("#B07A7A"),
            },
            Theme::Coffee => ThemeTokens {
                bg: hex_color("#E5D7C0"),
                panel: hex_color("#F2EAE0"),
                ink: hex_color("#3D2418"),
                muted: hex_color("#8E765F"),
                border: hex_color("#C8B69C"),
                active_row: hex_color("#FFFFFF"),
                selection_bg: hex_color("#7CC8F8"),
                selection_hover: hex_color("#B3E0FC"),
                ok: hex_color("#4F7A48"),
                warn: hex_color("#B87324"),
                error: hex_color("#B0413E"),
            },
            Theme::Hud => ThemeTokens {
                bg: hex_color("#09090B"),
                panel: hex_color("#111114"),
                ink: hex_color("#F4F4F5"),
                muted: hex_color("#71717A"),
                border: hex_color("#27272A"),
                active_row: hex_color("#1C1C21"),
                selection_bg: hex_color("#27272A"),
                selection_hover: hex_color("#1C1C21"),
                ok: hex_color("#7E9386"),
                warn: hex_color("#A89A72"),
                error: hex_color("#A87C7C"),
            },
            Theme::AsciiFi => ThemeTokens {
                bg: hex_color("#EEF1F4"),
                panel: hex_color("#E4E8EC"),
                ink: hex_color("#0B1117"),
                muted: hex_color("#52606D"),
                border: hex_color("#9AA5B1"),
                active_row: hex_color("#D5DCE3"),
                selection_bg: hex_color("#D5DCE3"),
                selection_hover: hex_color("#E4E8EC"),
                ok: hex_color("#4F6B57"),
                warn: hex_color("#8A6A3B"),
                error: hex_color("#8A4A4A"),
            },
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Theme::Paper => "PAPER",
            Theme::Dark => "DARK",
            Theme::Coffee => "COFFEE",
            Theme::Hud => "HUD",
            Theme::AsciiFi => "ASCII-FI",
        }
    }

    pub fn from_str(s: &str) -> Option<Theme> {
        match s.trim().to_ascii_lowercase().as_str() {
            "paper" => Some(Theme::Paper),
            "dark" => Some(Theme::Dark),
            "coffee" => Some(Theme::Coffee),
            "hud" => Some(Theme::Hud),
            "ascii-fi" | "asciifi" | "nospeaker" => Some(Theme::AsciiFi),
            _ => None,
        }
    }

    pub fn cycle(self) -> Theme {
        let i = Theme::ALL.iter().position(|t| *t == self).unwrap_or(0);
        Theme::ALL[(i + 1) % Theme::ALL.len()]
    }

    /// Push this theme's palette into egui visuals (panels, widgets, text).
    pub fn apply(self, ctx: &egui::Context) {
        let t = self.tokens();
        let mut v = if matches!(self, Theme::Dark | Theme::Hud | Theme::Coffee) {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        v.panel_fill = t.panel;
        v.window_fill = t.panel;
        v.extreme_bg_color = t.bg;
        v.faint_bg_color = t.bg;
        v.override_text_color = Some(t.ink);

        let w = &mut v.widgets;
        // noninteractive (frames, labels backdrop)
        w.noninteractive.bg_fill = t.border;
        w.noninteractive.weak_bg_fill = t.border;
        w.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, t.muted);
        w.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, t.border);
        // idle widget (buttons, selectable labels at rest)
        w.inactive.bg_fill = t.panel;
        w.inactive.weak_bg_fill = t.panel;
        w.inactive.fg_stroke = egui::Stroke::new(1.0_f32, t.ink);
        w.inactive.bg_stroke = egui::Stroke::new(1.0_f32, t.border);
        // hover / active -> active_row with ink text and ink hairline
        w.hovered.bg_fill = t.active_row;
        w.hovered.weak_bg_fill = t.active_row;
        w.hovered.fg_stroke = egui::Stroke::new(1.0_f32, t.ink);
        w.hovered.bg_stroke = egui::Stroke::new(1.0_f32, t.ink);
        w.active.bg_fill = t.active_row;
        w.active.weak_bg_fill = t.active_row;
        w.active.fg_stroke = egui::Stroke::new(1.0_f32, t.ink);
        w.active.bg_stroke = egui::Stroke::new(1.0_f32, t.ink);

        ctx.set_visuals(v);
    }
}

fn data_dir() -> Option<PathBuf> {
    holocron_core::utils::get_app_data_dir()
}

/// Load the persisted theme; missing/corrupt file falls back to PAPER.
pub fn load_theme() -> Theme {
    let Some(dir) = data_dir() else {
        return Theme::Paper;
    };
    match std::fs::read_to_string(dir.join(THEME_FILE)) {
        Ok(contents) => Theme::from_str(&contents).unwrap_or(Theme::Paper),
        Err(_) => Theme::Paper,
    }
}

/// Persist the theme key (dependency-free plain text). Failures are non-fatal.
pub fn save_theme(theme: Theme) {
    let Some(dir) = data_dir() else {
        return;
    };
    if std::fs::create_dir_all(&dir).is_ok() {
        let _ = std::fs::write(dir.join(THEME_FILE), theme.label().to_ascii_lowercase());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ascii_fi_aliases() {
        assert_eq!(Theme::from_str("ascii-fi"), Some(Theme::AsciiFi));
        assert_eq!(Theme::from_str("asciifi"), Some(Theme::AsciiFi));
        assert_eq!(Theme::from_str("NOSPEAKER"), Some(Theme::AsciiFi));
        assert_eq!(Theme::from_str(" ascii-fi "), Some(Theme::AsciiFi));
    }

    #[test]
    fn parses_existing_theme_keys() {
        assert_eq!(Theme::from_str("paper"), Some(Theme::Paper));
        assert_eq!(Theme::from_str("dark"), Some(Theme::Dark));
        assert_eq!(Theme::from_str("coffee"), Some(Theme::Coffee));
        assert_eq!(Theme::from_str("hud"), Some(Theme::Hud));
    }

    #[test]
    fn rejects_unknown_theme_key() {
        assert_eq!(Theme::from_str("nope"), None);
        assert_eq!(Theme::from_str(""), None);
    }

    #[test]
    fn ascii_fi_label() {
        assert_eq!(Theme::AsciiFi.label(), "ASCII-FI");
    }

    #[test]
    fn ascii_fi_and_paper_are_distinct() {
        assert_ne!(Theme::AsciiFi, Theme::Paper);
        let fi = Theme::AsciiFi.tokens();
        let paper = Theme::Paper.tokens();
        assert_ne!(fi.bg, paper.bg);
        assert_ne!(fi.ink, paper.ink);
    }

    #[test]
    fn coffee_palette_matches_spec() {
        let coffee = Theme::Coffee.tokens();
        assert_eq!(coffee.bg, egui::Color32::from_rgb(0xE5, 0xD7, 0xC0));
        assert_eq!(coffee.panel, egui::Color32::from_rgb(0xF2, 0xEA, 0xE0));
        assert_eq!(coffee.ink, egui::Color32::from_rgb(0x3D, 0x24, 0x18));
        assert_eq!(coffee.muted, egui::Color32::from_rgb(0x8E, 0x76, 0x5F));
        assert_eq!(coffee.border, egui::Color32::from_rgb(0xC8, 0xB6, 0x9C));
        assert_eq!(coffee.active_row, egui::Color32::from_rgb(0xFF, 0xFF, 0xFF));
        assert_eq!(
            coffee.selection_bg,
            egui::Color32::from_rgb(0x7C, 0xC8, 0xF8)
        );
        assert_eq!(
            coffee.selection_hover,
            egui::Color32::from_rgb(0xB3, 0xE0, 0xFC)
        );
        assert_eq!(coffee.ok, egui::Color32::from_rgb(0x4F, 0x7A, 0x48));
        assert_eq!(coffee.warn, egui::Color32::from_rgb(0xB8, 0x73, 0x24));
        assert_eq!(coffee.error, egui::Color32::from_rgb(0xB0, 0x41, 0x3E));
    }

    #[test]
    fn cycle_wraps_through_all_five() {
        let mut t = Theme::Paper;
        let mut seen = vec![t];
        for _ in 0..5 {
            t = t.cycle();
            seen.push(t);
        }
        // Must visit all five exactly once and wrap back to start.
        seen.pop();
        assert_eq!(seen.len(), 5);
        assert_eq!(seen[0], Theme::Paper);
        assert_eq!(t, Theme::Paper);
        assert_eq!(seen, Theme::ALL.to_vec());
    }
}
