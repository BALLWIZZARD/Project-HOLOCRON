#![allow(dead_code)]
//! Screensaver rendering: a "clocks-of-clocks" matrix (grid of analog dials) as the
//! primary mode, with a single analog clock as the optional fallback. All colors are
//! theme-aware (see `crate::theme`); nothing is hardcoded to a neon/saturated accent.

use eframe::egui::{Color32, Painter, Pos2, Rect, Stroke};
use std::f32::consts::PI;

/// Hand angles in degrees: 0 = up (12 o'clock), 90 = right (3), 180 = down (6), 270 = left (9).
#[derive(Clone, Copy)]
struct Cell(f32, f32);

const fn rest_730() -> Cell {
    Cell(225.0, 180.0)
}

const H: Cell = Cell(90.0, 270.0);
const V: Cell = Cell(0.0, 180.0);
const TL: Cell = Cell(90.0, 180.0);
const TR: Cell = Cell(180.0, 270.0);
const BL: Cell = Cell(0.0, 90.0);
const BR: Cell = Cell(0.0, 270.0);
const R: Cell = rest_730();

/// 4 cols x 6 rows per digit (0..=9).
const DIGITS: [[[Cell; 4]; 6]; 10] = [
    // 0
    [
        [TL, H, H, TR],
        [V, TL, TR, V],
        [V, V, V, V],
        [V, V, V, V],
        [V, BL, BR, V],
        [BL, H, H, BR],
    ],
    // 1
    [
        [TL, H, TR, R],
        [BL, TR, V, R],
        [R, V, V, R],
        [R, V, V, R],
        [TL, BR, BL, TR],
        [BL, H, H, BR],
    ],
    // 2
    [
        [TL, H, H, TR],
        [BL, H, TR, V],
        [TL, H, BR, V],
        [V, TL, H, BR],
        [V, BL, H, TR],
        [BL, H, H, BR],
    ],
    // 3
    [
        [TL, H, H, TR],
        [BL, H, TR, V],
        [TL, H, BR, V],
        [BL, H, TR, V],
        [TL, H, BR, V],
        [BL, H, H, BR],
    ],
    // 4
    [
        [TL, TR, TL, TR],
        [V, V, V, V],
        [V, BL, BR, V],
        [BL, H, TR, V],
        [R, R, V, V],
        [R, R, BL, BR],
    ],
    // 5
    [
        [TL, H, H, TR],
        [V, TL, H, BR],
        [V, BL, H, TR],
        [BL, H, TR, V],
        [TL, H, BR, V],
        [BL, H, H, BR],
    ],
    // 6
    [
        [TL, H, H, TR],
        [V, TL, H, BR],
        [V, BL, H, TR],
        [V, TL, TR, V],
        [V, BL, BR, V],
        [BL, H, H, BR],
    ],
    // 7
    [
        [TL, H, H, TR],
        [BL, H, TR, V],
        [R, R, V, V],
        [R, R, V, V],
        [R, R, V, V],
        [R, R, BL, BR],
    ],
    // 8
    [
        [TL, H, H, TR],
        [V, TL, TR, V],
        [V, BL, BR, V],
        [V, TL, TR, V],
        [V, BL, BR, V],
        [BL, H, H, BR],
    ],
    // 9
    [
        [TL, H, H, TR],
        [V, TL, TR, V],
        [V, BL, BR, V],
        [BL, H, TR, V],
        [TL, H, BR, V],
        [BL, H, H, BR],
    ],
];

#[derive(Default)]
pub struct HmsMatrixState {
    initialized: bool,
    /// [block 0..6][row 0..6][col 0..4] -> (hand_a_deg, hand_b_deg)
    angles: [[[(f32, f32); 4]; 6]; 6],
}

/// Selectable shape of the individual sub-clocks in the matrix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockShape {
    Circle,
    RoundedSquare,
    Square,
    Diamond,
    Minimal,
}

impl ClockShape {
    pub const ALL: [ClockShape; 5] = [
        ClockShape::Circle,
        ClockShape::RoundedSquare,
        ClockShape::Square,
        ClockShape::Diamond,
        ClockShape::Minimal,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ClockShape::Circle => "Circle",
            ClockShape::RoundedSquare => "Rounded Square",
            ClockShape::Square => "Square",
            ClockShape::Diamond => "Diamond",
            ClockShape::Minimal => "Minimal",
        }
    }

    pub fn from_str(s: &str) -> Option<ClockShape> {
        match s.trim().to_ascii_lowercase().as_str() {
            "circle" => Some(ClockShape::Circle),
            "roundedsquare" | "rounded" | "rounded-square" => Some(ClockShape::RoundedSquare),
            "square" => Some(ClockShape::Square),
            "diamond" => Some(ClockShape::Diamond),
            "minimal" | "borderless" => Some(ClockShape::Minimal),
            _ => None,
        }
    }
}

pub const SHAPE_FILE: &str = "clock_shape.txt";

pub fn load_shape() -> ClockShape {
    let dir = holocron_core::utils::get_app_data_dir();
    let Some(dir) = dir else {
        return ClockShape::Circle;
    };
    match std::fs::read_to_string(dir.join(SHAPE_FILE)) {
        Ok(c) => ClockShape::from_str(&c).unwrap_or(ClockShape::Circle),
        Err(_) => ClockShape::Circle,
    }
}

pub fn save_shape(shape: ClockShape) {
    let Some(dir) = holocron_core::utils::get_app_data_dir() else {
        return;
    };
    if std::fs::create_dir_all(&dir).is_ok() {
        let _ = std::fs::write(dir.join(SHAPE_FILE), shape.label().to_ascii_lowercase());
    }
}

fn shortest_arc_step(current: f32, target: f32, max_delta_deg: f32) -> f32 {
    let cur = current.rem_euclid(360.0);
    let tgt = target.rem_euclid(360.0);
    let diff = ((tgt - cur + 540.0) % 360.0) - 180.0;
    let step = diff.clamp(-max_delta_deg, max_delta_deg);
    (cur + step).rem_euclid(360.0)
}

#[allow(clippy::too_many_arguments)]
pub fn paint_hms_clock_matrix(
    painter: &Painter,
    rect: Rect,
    state: &mut HmsMatrixState,
    dt_sec: f32,
    hour: u32,
    minute: u32,
    second: u32,
    face_fill: Color32,
    rim_color: Color32,
    hand_color: Color32,
    shape: ClockShape,
) {
    let digits = [
        ((hour / 10) % 10) as usize,
        (hour % 10) as usize,
        ((minute / 10) % 10) as usize,
        (minute % 10) as usize,
        ((second / 10) % 10) as usize,
        (second % 10) as usize,
    ];

    // 3 groups of 8 cols (HH, MM, SS) + 2 gaps of 1.6 cells between groups.
    let group_gap = 1.6_f32;
    let total_cols = 24.0 + group_gap * 2.0;
    let total_rows = 6.0;

    let pad = 20.0;
    let cell = ((rect.width() - pad * 2.0).max(10.0) / total_cols)
        .min((rect.height() - pad * 2.0).max(10.0) / total_rows);
    let radius = cell * 0.41; // crisp daylight between dials (no merging)
    let hand_width = (cell * 0.068).clamp(1.4, 2.5);

    let grid_w = total_cols * cell;
    let grid_h = total_rows * cell;
    let start_x = rect.center().x - grid_w * 0.5;
    let start_y = rect.center().y - grid_h * 0.5;

    // Fast enough for seconds to sweep smoothly without lagging behind every tick.
    let max_step = (dt_sec.clamp(0.0, 0.1) * 540.0).max(3.0);

    for (b, &d) in digits.iter().enumerate() {
        let group = b / 2;
        let in_group_col = (b % 2) as f32 * 4.0;
        let base_col = group as f32 * (8.0 + group_gap) + in_group_col;

        for row in 0..6 {
            for col in 0..4 {
                let target = DIGITS[d][row][col];

                if !state.initialized {
                    state.angles[b][row][col] = (target.0, target.1);
                } else {
                    let (cur_a, cur_b) = state.angles[b][row][col];
                    state.angles[b][row][col] = (
                        shortest_arc_step(cur_a, target.0, max_step),
                        shortest_arc_step(cur_b, target.1, max_step),
                    );
                }

                let (a_deg, b_deg) = state.angles[b][row][col];
                let center = Pos2::new(
                    start_x + (base_col + col as f32 + 0.5) * cell,
                    start_y + (row as f32 + 0.5) * cell,
                );

                let rim = Color32::from_rgba_unmultiplied(
                    rim_color.r(),
                    rim_color.g(),
                    rim_color.b(),
                    128,
                );
                match shape {
                    ClockShape::Circle => {
                        painter.circle_filled(center, radius, face_fill);
                        painter.circle_stroke(center, radius, Stroke::new(0.9_f32, rim));
                    }
                    ClockShape::RoundedSquare => {
                        let side = radius * 2.0;
                        let r = Rect::from_center_size(center, egui::vec2(side, side));
                        let rounding = egui::Rounding::same(radius * 0.35);
                        painter.rect_filled(r, rounding, face_fill);
                        painter.rect_stroke(r, rounding, Stroke::new(0.9_f32, rim));
                    }
                    ClockShape::Square => {
                        let side = radius * 2.0;
                        let r = Rect::from_center_size(center, egui::vec2(side, side));
                        painter.rect_filled(r, egui::Rounding::ZERO, face_fill);
                        painter.rect_stroke(r, egui::Rounding::ZERO, Stroke::new(0.9_f32, rim));
                    }
                    ClockShape::Diamond => {
                        let r = radius;
                        let pts = vec![
                            Pos2::new(center.x, center.y - r),
                            Pos2::new(center.x + r, center.y),
                            Pos2::new(center.x, center.y + r),
                            Pos2::new(center.x - r, center.y),
                        ];
                        painter.add(egui::Shape::convex_polygon(
                            pts,
                            face_fill,
                            Stroke::new(0.9_f32, rim),
                        ));
                    }
                    ClockShape::Minimal => {
                        painter.circle_filled(center, radius, face_fill);
                    }
                }

                // Subtle hour/minute hand length distinction while preserving digit corners.
                let (len_a, len_b) = match shape {
                    ClockShape::Diamond => (radius * 0.54, radius * 0.62),
                    _ => (radius * 0.78, radius * 0.90),
                };
                for (deg, len) in [a_deg, b_deg].into_iter().zip([len_a, len_b]) {
                    let rad = (deg - 90.0) * PI / 180.0;
                    let tip = Pos2::new(center.x + rad.cos() * len, center.y + rad.sin() * len);
                    painter.line_segment([center, tip], Stroke::new(hand_width, hand_color));
                }

                painter.circle_filled(center, (hand_width * 0.55).max(1.1), hand_color);
            }
        }
    }

    state.initialized = true;
}

/// Fallback mode: a single centered analog clock with distinct hands and a date line beneath.
#[allow(clippy::too_many_arguments)]
pub fn paint_analog_clock(
    painter: &Painter,
    rect: Rect,
    hour: u32,
    minute: u32,
    second: u32,
    subsec_millis: u32,
    face_fill: Color32,
    rim_color: Color32,
    ink_color: Color32,
    accent_color: Color32,
) {
    let center = rect.center();
    let radius = (rect.width().min(rect.height()) * 0.42).max(24.0);

    // Dial face, outer rim, and 60/12 ticks
    painter.circle_filled(center, radius, face_fill);
    painter.circle_stroke(center, radius, Stroke::new(1.5_f32, rim_color));

    for i in 0..60 {
        let angle = (i as f32 / 60.0) * 2.0 * PI - PI * 0.5;
        let is_hour = i % 5 == 0;
        let inner = radius * if is_hour { 0.80 } else { 0.90 };
        let outer = radius * 0.96;
        let p0 = Pos2::new(
            center.x + angle.cos() * inner,
            center.y + angle.sin() * inner,
        );
        let p1 = Pos2::new(
            center.x + angle.cos() * outer,
            center.y + angle.sin() * outer,
        );
        painter.line_segment(
            [p0, p1],
            Stroke::new(if is_hour { 2.0 } else { 1.0_f32 }, rim_color),
        );
    }

    let smooth_sec = (second % 60) as f32 + (subsec_millis.min(999) as f32 / 1000.0);
    let smooth_min = (minute % 60) as f32 + (smooth_sec / 60.0);
    let smooth_hour = ((hour % 12) as f32) + (smooth_min / 60.0);

    // 1. Hour hand (shortest, thickest)
    let hour_angle = (smooth_hour / 12.0) * 2.0 * PI - PI * 0.5;
    let hour_tip = Pos2::new(
        center.x + hour_angle.cos() * (radius * 0.52),
        center.y + hour_angle.sin() * (radius * 0.52),
    );
    painter.line_segment(
        [center, hour_tip],
        Stroke::new((radius * 0.045).max(3.5), ink_color),
    );

    // 2. Minute hand (longer, medium thickness)
    let min_angle = (smooth_min / 60.0) * 2.0 * PI - PI * 0.5;
    let min_tip = Pos2::new(
        center.x + min_angle.cos() * (radius * 0.78),
        center.y + min_angle.sin() * (radius * 0.78),
    );
    painter.line_segment(
        [center, min_tip],
        Stroke::new((radius * 0.03).max(2.5), ink_color),
    );

    // 3. Second hand (longest, thin accent + counterweight tail)
    let sec_angle = (smooth_sec / 60.0) * 2.0 * PI - PI * 0.5;
    let sec_tip = Pos2::new(
        center.x + sec_angle.cos() * (radius * 0.88),
        center.y + sec_angle.sin() * (radius * 0.88),
    );
    let sec_tail = Pos2::new(
        center.x - sec_angle.cos() * (radius * 0.18),
        center.y - sec_angle.sin() * (radius * 0.18),
    );
    painter.line_segment([sec_tail, sec_tip], Stroke::new(1.5_f32, accent_color));

    // Center cap
    painter.circle_filled(center, (radius * 0.035).max(3.5), ink_color);
    painter.circle_filled(center, 1.8, accent_color);
}
