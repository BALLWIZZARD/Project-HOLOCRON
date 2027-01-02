use chrono::{Local, Timelike};
use eframe::egui;
use holocron_core::crypto::keys::KeyManager;
use holocron_core::engines::hashing::HashingEngine;
use holocron_core::import::{import_evidence_with_progress, ImportEvent, ImportReport};
use holocron_core::models::evidence::EvidenceItem;
use holocron_core::models::hash::HashAlgorithm;
use holocron_core::models::project::Project;
use holocron_core::storage::filesystem::FilesystemStorage;
use holocron_core::storage::sqlite::SqliteStorage;
use image::RgbaImage;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};

use crate::theme::Theme;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Home,
    Workspace,
    Timeline,
    PrivacyStudio,
    Verify,
    Settings,
}

#[derive(Clone)]
struct VerifySnapshot {
    item_id: String,
    actual: String,
    expected: String,
    ok: bool,
    signatures: Vec<(String, bool, String)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RedactionTool {
    #[default]
    Pen,
    Blur,
    Redact,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(dead_code)]
pub enum EditKind {
    Pen,
    Blur,
    Redact,
}

#[derive(Clone)]
pub struct EditOp {
    pub kind: EditKind,
    pub points: Vec<(f32, f32)>,
    pub color: [u8; 4],
    pub size_px: f32,
}

#[allow(dead_code)]
pub struct PrivacyState {
    selected: Option<String>,
    message: Option<String>,
    tool: RedactionTool,
    brush_size: f32,
    brush_color: [u8; 4],
    edits: Vec<EditOp>,
    current: Option<EditOp>,
}

impl Default for PrivacyState {
    fn default() -> Self {
        Self {
            selected: None,
            message: None,
            tool: RedactionTool::Pen,
            brush_size: 12.0,
            brush_color: [0, 0, 0, 255],
            edits: Vec::new(),
            current: None,
        }
    }
}

#[derive(Default)]
pub struct ImportState {
    running: bool,
    total: usize,
    completed: usize,
    current: String,
    report: Option<ImportReport>,
    rx: Option<mpsc::Receiver<ImportEvent>>,
}

#[allow(dead_code)]
pub struct HolocronApp {
    storage: Arc<SqliteStorage>,
    vault: Arc<FilesystemStorage>,
    hashing: Arc<HashingEngine>,
    keys: Arc<KeyManager>,
    locked: bool,
    auth_salt: String,
    auth_hash: Option<[u8; 32]>,
    password_error: Option<String>,
    new_password: String,
    confirm_password: String,
    password_edit: String,
    projects: Vec<Project>,
    active_project_id: String,
    evidence: Vec<EvidenceItem>,
    view: View,
    selected: Option<String>,
    import: ImportState,
    theme: Theme,
    privacy: PrivacyState,
    screensaver_matrix: bool,
    screensaver_shape: crate::screensaver::ClockShape,
    screensaver_state: crate::screensaver::HmsMatrixState,
    screensaver_last_frame_ms: u64,
    screensaver_last_pos: Option<egui::Pos2>,
    screensaver_hint_until: u64,
    screensaver_idle_auto: bool,
    last_activity_ms: u64,
    image_cache: HashMap<(String, String), egui::TextureHandle>,
    settings_tab: SettingsTab,
    hash_algo: String,
    enc_algo: String,
    verify_rows: Vec<String>,
    verify_message: Option<String>,
    notification: Option<String>,
    remove_confirm: Option<String>,
    rename_id: Option<String>,
    rename_text: String,
    timeline_filter: String,
    timeline_desc: bool,
    privacy_work: Option<RgbaImage>,
    privacy_work_key: Option<(String, String)>,
    privacy_tex: Option<(String, egui::TextureHandle)>,
    verify_snapshot: Option<VerifySnapshot>,
    screensaver_preview: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
#[allow(dead_code)]
pub enum SettingsTab {
    #[default]
    Themes,
    Screensaver,
    General,
}

fn stamp_circle(img: &mut RgbaImage, cx: f32, cy: f32, radius: i32, color: [u8; 4]) {
    if radius <= 0 {
        return;
    }
    let (w, h) = (img.width() as i32, img.height() as i32);
    let x0 = (cx - radius as f32).floor().max(0.0) as i32;
    let y0 = (cy - radius as f32).floor().max(0.0) as i32;
    let x1 = (cx + radius as f32).ceil().min(w as f32 - 1.0) as i32;
    let y1 = (cy + radius as f32).ceil().min(h as f32 - 1.0) as i32;
    let r2 = (radius as f32) * (radius as f32);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            if dx * dx + dy * dy <= r2 {
                img.put_pixel(x as u32, y as u32, image::Rgba(color));
            }
        }
    }
}

fn box_blur_region(img: &mut RgbaImage, x0: i32, y0: i32, x1: i32, y1: i32, radius: i32) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    if w <= 0 || h <= 0 {
        return;
    }
    let ix0 = x0.max(0).min(w - 1);
    let iy0 = y0.max(0).min(h - 1);
    let ix1 = x1.max(0).min(w - 1);
    let iy1 = y1.max(0).min(h - 1);
    if ix0 > ix1 || iy0 > iy1 {
        return;
    }
    let sx0 = (x0 - radius).max(0);
    let sy0 = (y0 - radius).max(0);
    let sx1 = (x1 + radius).min(w - 1);
    let sy1 = (y1 + radius).min(h - 1);
    let mut sum = [0u64; 4];
    let mut count = 0u64;
    for y in sy0..=sy1 {
        for x in sx0..=sx1 {
            let p = img.get_pixel(x as u32, y as u32);
            for ch in 0..4 {
                sum[ch] += p[ch] as u64;
            }
            count += 1;
        }
    }
    let inv = if count > 0 { 1.0 / count as f32 } else { 0.0 };
    for y in iy0..=iy1 {
        for x in ix0..=ix1 {
            img.put_pixel(
                x as u32,
                y as u32,
                image::Rgba([
                    (sum[0] as f32 * inv) as u8,
                    (sum[1] as f32 * inv) as u8,
                    (sum[2] as f32 * inv) as u8,
                    (sum[3] as f32 * inv) as u8,
                ]),
            );
        }
    }
}

fn apply_image_ops(img: &mut RgbaImage, ops: &[EditOp]) {
    for op in ops {
        match op.kind {
            EditKind::Blur => {
                if op.points.len() >= 2 {
                    let (x0, y0) = op.points[0];
                    let (x1, y1) = *op.points.last().unwrap();
                    let radius = (op.size_px * 0.5).max(2.0) as i32;
                    let min_x = (x0.min(x1) * img.width() as f32).floor() as i32;
                    let min_y = (y0.min(y1) * img.height() as f32).floor() as i32;
                    let max_x = (x1.max(x0) * img.width() as f32).ceil() as i32;
                    let max_y = (y1.max(y0) * img.height() as f32).ceil() as i32;
                    box_blur_region(img, min_x, min_y, max_x, max_y, radius);
                }
            }
            EditKind::Pen | EditKind::Redact => {
                let radius = op.size_px.max(1.0) as i32;
                let color = op.color;
                if op.points.len() == 1 {
                    let (x, y) = op.points[0];
                    stamp_circle(
                        img,
                        x * img.width() as f32,
                        y * img.height() as f32,
                        radius,
                        color,
                    );
                }
                for pair in op.points.windows(2) {
                    let (x0, y0) = pair[0];
                    let (x1, y1) = pair[1];
                    let steps = ((x1 - x0).abs() * img.width() as f32
                        + (y1 - y0).abs() * img.height() as f32)
                        .ceil()
                        .max(1.0) as usize;
                    for step in 0..=steps {
                        let t = step as f32 / steps as f32;
                        stamp_circle(
                            img,
                            (x0 + (x1 - x0) * t) * img.width() as f32,
                            (y0 + (y1 - y0) * t) * img.height() as f32,
                            radius,
                            color,
                        );
                    }
                }
            }
        }
    }
}

impl HolocronApp {
    pub fn new(
        ctx: &egui::Context,
        storage: Arc<SqliteStorage>,
        vault: Arc<FilesystemStorage>,
    ) -> Self {
        let theme = crate::theme::load_theme();
        theme.apply(ctx);
        let screensaver_shape = crate::screensaver::load_shape();
        let mut projects = storage.list_projects().unwrap_or_default();
        if projects.is_empty() {
            let project = Project::new("Default Project".to_string());
            if storage.create_project(&project).is_ok() {
                let _ = storage.set_active_project(&project.id);
                projects.push(project);
            }
        }
        let active_project_id = storage
            .get_active_project()
            .ok()
            .flatten()
            .filter(|id| projects.iter().any(|p| &p.id == id))
            .or_else(|| projects.first().map(|p| p.id.clone()))
            .unwrap_or_default();
        let keys = Arc::new(
            KeyManager::new(storage.clone())
                .unwrap_or_else(|error| panic!("Failed to load signing keys: {error}")),
        );
        if keys.list_keys().is_empty() {
            let _ = keys.generate_key(
                "Holocron signing key".to_string(),
                holocron_core::models::key::KeyAlgorithm::HmacSha256,
                "system".to_string(),
            );
        }
        let mut app = Self {
            storage,
            vault,
            hashing: Arc::new(HashingEngine::new()),
            keys,
            locked: true,
            auth_salt: "0102030405060708090a0b0c0d0e0f10".to_string(),
            auth_hash: None,
            password_error: None,
            new_password: String::new(),
            confirm_password: String::new(),
            password_edit: String::new(),
            projects,
            active_project_id,
            evidence: Vec::new(),
            view: View::Home,
            selected: None,
            import: ImportState::default(),
            theme,
            privacy: PrivacyState::default(),
            screensaver_matrix: true,
            screensaver_state: crate::screensaver::HmsMatrixState::default(),
            screensaver_shape,
            screensaver_last_frame_ms: 0,
            screensaver_last_pos: None,
            screensaver_hint_until: 0,
            screensaver_idle_auto: false,
            last_activity_ms: 0,
            image_cache: HashMap::new(),
            settings_tab: SettingsTab::Themes,
            hash_algo: "SHA-256".to_string(),
            enc_algo: "AES-256-GCM".to_string(),
            verify_rows: Vec::new(),
            verify_message: None,
            notification: None,
            remove_confirm: None,
            rename_id: None,
            rename_text: String::new(),
            timeline_filter: String::new(),
            timeline_desc: false,
            privacy_work: None,
            privacy_work_key: None,
            privacy_tex: None,
            verify_snapshot: None,
            screensaver_preview: false,
        };
        app.load_auth();
        app.load_settings();
        app.refresh_evidence();
        app
    }

    fn auth_path() -> std::path::PathBuf {
        let dir = holocron_core::utils::get_app_data_dir()
            .unwrap_or_else(|| std::env::temp_dir().join("ProjectHolocron"));
        dir.join("auth.bin")
    }

    fn load_auth(&mut self) {
        if let Ok(bytes) = std::fs::read(Self::auth_path()) {
            if bytes.len() == 32 {
                let mut arr = [0u8; 32];
                arr.copy_from_slice(&bytes);
                self.auth_hash = Some(arr);
                self.locked = true;
            }
        }
    }

    #[allow(dead_code)]
    fn save_auth(&self) {
        if let Some(hash) = self.auth_hash {
            let _ = std::fs::write(Self::auth_path(), hash);
        }
    }

    fn settings_path() -> PathBuf {
        let dir = holocron_core::utils::get_app_data_dir()
            .unwrap_or_else(|| std::env::temp_dir().join("ProjectHolocron"));
        dir.join("settings.txt")
    }

    fn load_settings(&mut self) {
        if let Ok(contents) = std::fs::read_to_string(Self::settings_path()) {
            for line in contents.lines() {
                let Some((key, value)) = line.split_once('=') else {
                    continue;
                };
                match key.trim() {
                    "hash" => self.hash_algo = value.trim().to_string(),
                    "enc" => self.enc_algo = value.trim().to_string(),
                    _ => {}
                }
            }
        }
        if !["SHA-256", "SHA-512", "BLAKE3", "HMAC-SHA256"].contains(&self.hash_algo.as_str()) {
            self.hash_algo = "SHA-256".to_string();
        }
        if !["AES-256-GCM", "ChaCha20-Poly1305", "None"].contains(&self.enc_algo.as_str()) {
            self.enc_algo = "AES-256-GCM".to_string();
        }
    }

    fn save_settings(&self) {
        let contents = format!("hash={}\nenc={}\n", self.hash_algo, self.enc_algo);
        if let Some(dir) = holocron_core::utils::get_app_data_dir() {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(Self::settings_path(), contents);
        }
    }

    #[allow(dead_code)]
    fn begin_setup(&mut self) {
        self.auth_salt = hex::encode([
            0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e,
            0x0f, 0x10,
        ]);
        self.auth_hash = None;
        self.locked = true;
        self.password_error = None;
        self.new_password.clear();
        self.confirm_password.clear();
    }

    #[allow(dead_code)]
    fn login(&mut self, password: &str) {
        let Ok(salt) = hex::decode(&self.auth_salt) else {
            self.password_error = Some("Auth salt missing.".to_string());
            return;
        };
        if let Some(expected) = self.auth_hash {
            if crate::password::verify_password(password.as_bytes(), &salt, &expected) {
                self.locked = false;
                self.password_error = None;
            } else {
                self.password_error = Some("Incorrect password.".to_string());
            }
        } else {
            self.password_error = Some("No password set.".to_string());
        }
    }

    #[allow(dead_code)]
    fn setup_password(&mut self) {
        if self.new_password.len() < 8 || self.new_password != self.confirm_password {
            self.password_error = Some("Password must be >=8 chars and match.".to_string());
            return;
        }
        let salt = hex::decode(&self.auth_salt).unwrap_or_else(|_| vec![0u8; 16]);
        self.auth_hash = Some(crate::password::hash_password(
            self.new_password.as_bytes(),
            &salt,
        ));
        self.save_auth();
        self.locked = false;
        self.password_error = None;
    }

    pub fn apply_redaction_to_item(&mut self, evidence: &EvidenceItem) {
        if self.privacy.edits.is_empty() && self.privacy.current.is_none() {
            self.privacy.message = Some("Draw something first, then apply.".to_string());
            return;
        }
        let ops = self.privacy.edits.clone();
        let Ok(bytes) = std::fs::read(&evidence.stored_path) else {
            self.privacy.message = Some("Failed to read the image file.".to_string());
            return;
        };
        let Ok(dynamic) = image::load_from_memory(&bytes) else {
            self.privacy.message = Some("Image could not be decoded.".to_string());
            return;
        };
        let mut rgba = dynamic.to_rgba8();
        apply_image_ops(&mut rgba, &ops);

        let source_path = std::path::Path::new(&evidence.stored_path);
        let ext = source_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png");
        let stem = source_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("redacted");
        let out_path = source_path.with_file_name(format!("{stem}.redacted.{ext}"));
        if rgba.save(&out_path).is_err() {
            self.privacy.message = Some("Failed to write the redacted image.".to_string());
            return;
        }

        // recompute hash via holocron-core hashing
        // (HashingEngine::compute_hash signature: (path, algorithm) -> HashRecord)
        let new_hash = match self.hashing.compute_hash(
            &out_path,
            holocron_core::models::hash::HashAlgorithm::Sha256,
        ) {
            Ok(r) => r,
            Err(e) => {
                self.privacy.message = Some(format!("Hash failed: {e}"));
                return;
            }
        };

        let mut updated = evidence.clone();
        updated.stored_path = out_path.display().to_string();
        updated.size = std::fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
        updated.modified_at = chrono::Utc::now();
        updated.hash_records = vec![new_hash];
        self.storage.update_evidence(&updated).ok();
        self.privacy.edits.clear();
        self.privacy.current = None;
        self.privacy.message = Some("Redactions applied and saved.".to_string());
        self.refresh_evidence();
    }

    pub fn refresh_evidence(&mut self) {
        self.evidence = self
            .storage
            .list_evidence(&self.active_project_id)
            .unwrap_or_default();
        let selected_exists = self
            .selected
            .as_ref()
            .map(|id| self.evidence.iter().any(|e| &e.id == id))
            .unwrap_or(false);
        self.selected = if selected_exists {
            self.selected.clone()
        } else {
            self.evidence.first().map(|e| e.id.clone())
        };
        self.verify_rows.clear();
    }

    fn active_project(&self) -> Option<&Project> {
        self.projects
            .iter()
            .find(|project| project.id == self.active_project_id)
    }

    fn poll_import(&mut self) {
        let Some(rx) = self.import.rx.take() else {
            return;
        };
        let mut finished: Option<ImportReport> = None;
        while let Ok(event) = rx.try_recv() {
            match event {
                ImportEvent::Progress(progress) => {
                    self.import.completed = progress.completed;
                    self.import.total = progress.total;
                    self.import.current = progress.current;
                }
                ImportEvent::Finished(report) => finished = Some(report),
            }
        }
        if let Some(report) = finished {
            self.import.running = false;
            self.import.report = Some(report.clone());
            self.import.rx = None;
            self.refresh_evidence();
            if let Some(first) = report.added.first() {
                self.selected = Some(first.evidence_id.clone());
            }
        } else {
            self.import.rx = Some(rx);
        }
    }

    fn start_import(&mut self, paths: Vec<PathBuf>) {
        if self.import.running || paths.is_empty() {
            return;
        }
        let project_id = self.active_project_id.clone();
        let storage = Arc::clone(&self.storage);
        let vault = Arc::clone(&self.vault);
        let (tx, rx) = mpsc::channel();
        let tx_finished = tx.clone();
        self.import.running = true;
        self.import.total = paths.len();
        self.import.completed = 0;
        self.import.current = String::new();
        self.import.report = None;
        self.import.rx = Some(rx);
        std::thread::spawn(move || {
            let mut on_event = move |event: ImportEvent| {
                let _ = tx.send(event);
            };
            let report =
                import_evidence_with_progress(&paths, &project_id, &storage, &vault, &mut on_event);
            let _ = tx_finished.send(ImportEvent::Finished(report));
        });
    }

    fn pick_files(&mut self) {
        if self.import.running {
            return;
        }
        if let Some(files) = rfd::FileDialog::new()
            .set_title("Import evidence files")
            .pick_files()
        {
            if !files.is_empty() {
                self.start_import(files);
            }
        }
    }

    fn item_revision(item: &EvidenceItem) -> String {
        format!("{}", item.modified_at.timestamp_millis())
    }

    fn image_texture_for_item(
        &mut self,
        ctx: &egui::Context,
        item: &EvidenceItem,
    ) -> Option<egui::TextureHandle> {
        let key = (item.id.clone(), Self::item_revision(item));
        if let Some(t) = self.image_cache.get(&key) {
            return Some(t.clone());
        }
        let bytes = std::fs::read(&item.stored_path).ok()?;
        let image = image::load_from_memory(&bytes).ok()?;
        let rgba = image.to_rgba8();
        let size = [rgba.width() as usize, rgba.height() as usize];
        let color = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
        let texture = ctx.load_texture(
            item.stored_path.clone(),
            color,
            egui::TextureOptions::LINEAR,
        );
        self.image_cache.insert(key, texture.clone());
        Some(texture)
    }

    pub fn render(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let tok = self.theme.tokens();

        if self.locked {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.heading(egui::RichText::new("Project Holocron").size(22.0));
                ui.label("Local-only evidence assurance. Create a master password to begin.");
                if self.auth_hash.is_none() {
                    ui.label("Create a local master password (8+ chars).");
                    ui.text_edit_singleline(&mut self.new_password);
                    ui.text_edit_singleline(&mut self.confirm_password);
                    if ui.button("Create password").clicked() {
                        self.setup_password();
                    }
                } else {
                    ui.label("Enter your password to unlock.");
                    ui.text_edit_singleline(&mut self.password_edit);
                    if ui.button("Unlock").clicked() {
                        let pw = self.password_edit.clone();
                        self.login(&pw);
                    }
                }
                if let Some(e) = &self.password_error {
                    ui.label(egui::RichText::new(e).color(tok.error));
                }
            });
            return;
        }

        if self.screensaver_preview {
            self.screensaver_preview_ui(ctx);
            return;
        }

        self.sidebar(ctx);
        egui::CentralPanel::default().show(ctx, |ui| match self.view {
            View::Home => self.home_ui(ui),
            View::Workspace => self.workspace_ui(ui),
            View::Timeline => self.timeline_ui(ui),
            View::PrivacyStudio => self.privacy_ui(ui),
            View::Verify => self.verify_ui(ui),
            View::Settings => self.settings_ui(ui),
        });
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        let tok = self.theme.tokens();
        egui::SidePanel::left("holocron_sidebar")
            .exact_width(248.0)
            .show(ctx, |ui| {
                ui.add_space(14.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new("HOLOCRON")
                            .monospace()
                            .size(18.0)
                            .strong()
                            .color(tok.ink),
                    );
                    ui.label(
                        egui::RichText::new("EVIDENCE VAULT")
                            .monospace()
                            .size(10.0)
                            .color(tok.muted),
                    );
                });
                ui.add_space(8.0);
                ui.separator();
                let entries = [
                    (View::Home, "Home"),
                    (View::Workspace, "Workspace"),
                    (View::Timeline, "Timeline"),
                    (View::PrivacyStudio, "Privacy Studio"),
                    (View::Verify, "Verify"),
                    (View::Settings, "Settings"),
                ];
                for (view, label) in entries {
                    let selected = self.view == view;
                    if nav_row(ui, &tok, selected, label).clicked() {
                        self.view = view;
                    }
                }
                ui.add_space(10.0);
                if ui.selectable_label(false, "Lock").clicked() {
                    self.locked = true;
                    self.password_error = None;
                    self.password_edit.clear();
                    self.screensaver_preview = false;
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    ui.separator();
                    ui.label(
                        egui::RichText::new("v0.1.0 Ã‚Â· offline")
                            .monospace()
                            .size(10.0)
                            .color(tok.muted),
                    );
                });
            });
    }

    fn screensaver_preview_ui(&mut self, ctx: &egui::Context) {
        let tok = self.theme.tokens();
        let dt = Local::now();
        let hour = dt.hour();
        let minute = dt.minute();
        let second = dt.second();
        let subsec_millis = dt.timestamp_subsec_millis();
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let dt_sec = if self.screensaver_last_frame_ms == 0 {
            0.016
        } else {
            (now_ms.saturating_sub(self.screensaver_last_frame_ms) as f32 / 1000.0).min(0.1)
        };
        self.screensaver_last_frame_ms = now_ms;

        egui::CentralPanel::default()
            .frame(egui::Frame::none().inner_margin(egui::Margin::ZERO))
            .show(ctx, |ui| {
                let avail = ui.available_rect_before_wrap();
                ui.painter().rect_filled(avail, 0.0, tok.bg);
                let canvas_h = (avail.height() - 72.0).max(200.0);
                let canvas = egui::Rect::from_min_max(
                    egui::pos2(avail.min.x, avail.min.y),
                    egui::pos2(avail.max.x, avail.min.y + canvas_h),
                );
                let face_fill = crate::theme::blend(tok.panel, tok.active_row, 0.30);
                if self.screensaver_matrix {
                    crate::screensaver::paint_hms_clock_matrix(
                        ui.painter(),
                        canvas,
                        &mut self.screensaver_state,
                        dt_sec,
                        hour,
                        minute,
                        second,
                        face_fill,
                        tok.border,
                        tok.ink,
                        self.screensaver_shape,
                    );
                } else {
                    crate::screensaver::paint_analog_clock(
                        ui.painter(),
                        canvas,
                        hour,
                        minute,
                        second,
                        subsec_millis,
                        face_fill,
                        tok.border,
                        tok.ink,
                        tok.warn,
                    );
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Exit preview").clicked() {
                            self.screensaver_preview = false;
                        }
                        ui.add_space(12.0);
                        let is_full = ctx.input(|i| i.viewport().fullscreen).unwrap_or(false);
                        let label = if is_full {
                            "Exit Fullscreen"
                        } else {
                            "Fullscreen"
                        };
                        if ui.button(label).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!is_full));
                        }
                    });
                });
            });
        ctx.request_repaint();
    }

    fn home_ui(&mut self, ui: &mut egui::Ui) {
        let tok = self.theme.tokens();
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.label(
                egui::RichText::new("Project Holocron")
                    .size(22.0)
                    .strong()
                    .color(tok.ink),
            );
            let project = self
                .active_project()
                .map(|project| project.name.clone())
                .unwrap_or_else(|| "Default Project".to_string());
            ui.label(egui::RichText::new(project).size(14.0).color(tok.muted));
            ui.add_space(10.0);

            let dt = Local::now();
            let available = ui.available_width();
            let clock_size = (230.0f32).min(available * 0.42).max(120.0);
            let (clock_rect, _) =
                ui.allocate_exact_size(egui::vec2(clock_size, clock_size), egui::Sense::hover());
            let painter = ui.painter_at(clock_rect);
            let face = crate::theme::blend(tok.panel, tok.active_row, 0.25);
            paint_clock(
                &painter,
                clock_rect.center(),
                clock_size * 0.42,
                dt.hour(),
                dt.minute(),
                dt.second(),
                face,
                tok.border,
                tok.ink,
                tok.warn,
            );
            ui.add_space(12.0);
            ui.vertical(|ui| {
                let total_bytes: u64 = self.evidence.iter().map(|evidence| evidence.size).sum();
                stat_card(ui, &tok, "Evidence", &self.evidence.len().to_string());
                ui.add_space(6.0);
                stat_card(ui, &tok, "Total size", &human_size(total_bytes));
                ui.add_space(6.0);
                stat_card(ui, &tok, "Vault", "Content-addressed");
            });

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Recent evidence")
                        .size(16.0)
                        .strong()
                        .color(tok.ink),
                );
                ui.add_space(8.0);
                if ui.button("Open Workspace").clicked() {
                    self.view = View::Workspace;
                }
                if ui.button("Open Timeline").clicked() {
                    self.view = View::Timeline;
                }
                if ui.button("Open Verify").clicked() {
                    self.view = View::Verify;
                }
                if ui.button("Open Privacy Studio").clicked() {
                    self.view = View::PrivacyStudio;
                }
            });
            ui.add_space(4.0);

            if self.evidence.is_empty() {
                ui.label(
                    egui::RichText::new(
                        "No evidence yet. Open Workspace and choose Import FilesÃ¢â‚¬Â¦",
                    )
                    .color(tok.muted),
                );
            } else {
                let rows: Vec<(String, String, u64, bool)> = self
                    .evidence
                    .iter()
                    .take(8)
                    .map(|evidence| {
                        (
                            evidence.id.clone(),
                            evidence.name.clone(),
                            evidence.size,
                            self.selected.as_deref() == Some(evidence.id.as_str()),
                        )
                    })
                    .collect();
                for (id, name, size, selected) in rows {
                    let label =
                        format!("{}  Ã‚Â·  {}  Ã‚Â·  {}", name, "Evidence", human_size(size));
                    if nav_row(ui, &tok, selected, &label).clicked() {
                        self.selected = Some(id);
                    }
                }
            }
            self.import_status_banner(ui, &tok);
        });
        ui.ctx().request_repaint();
    }

    fn import_status_banner(&self, ui: &mut egui::Ui, tok: &crate::theme::ThemeTokens) {
        let Some(report) = &self.import.report else {
            return;
        };
        if report.failed.is_empty() {
            return;
        }
        let frame = egui::Frame::none()
            .fill(crate::theme::blend(tok.bg, tok.error, 0.15))
            .stroke(egui::Stroke::new(1.0_f32, tok.error))
            .rounding(4.0)
            .inner_margin(10.0);
        frame.show(ui, |ui| {
            ui.label(
                egui::RichText::new(format!(
                    "Import errors: {} file(s) failed.",
                    report.failed.len()
                ))
                .strong()
                .color(tok.error),
            );
            for failed in &report.failed {
                ui.label(
                    egui::RichText::new(format!(
                        "  Ã¢â‚¬Â¢ {} Ã¢â‚¬â€ {}",
                        failed.path, failed.reason
                    ))
                    .monospace()
                    .size(11.0)
                    .color(tok.muted),
                );
            }
        });
    }

    fn workspace_ui(&mut self, ui: &mut egui::Ui) {
        let tok = self.theme.tokens();
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.label(
                egui::RichText::new("Workspace")
                    .size(20.0)
                    .strong()
                    .color(tok.ink),
            );
            if let Some(project) = self.active_project() {
                ui.label(
                    egui::RichText::new(format!("Project: {}  Ã‚Â·  {}", project.name, project.id))
                        .monospace()
                        .size(11.0)
                        .color(tok.muted),
                );
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Import FilesÃ¢â‚¬Â¦").clicked() {
                    self.pick_files();
                }
                if self.import.running {
                    ui.label(
                        egui::RichText::new("ImportingÃ¢â‚¬Â¦")
                            .strong()
                            .color(tok.muted),
                    );
                }
                if let Some(report) = &self.import.report {
                    ui.label(
                        egui::RichText::new(format!(
                            "Last import: {} added, {} skipped, {} failed",
                            report.added.len(),
                            report.skipped.len(),
                            report.failed.len()
                        ))
                        .color(tok.muted),
                    );
                }
            });
            ui.separator();

            if self.evidence.is_empty() {
                ui.label(egui::RichText::new("No evidence imported yet.").color(tok.muted));
                return;
            }

            for ev in self.evidence.clone() {
                let id = ev.id.clone();
                let selected = self.selected.as_deref() == Some(id.as_str());
                ui.horizontal(|ui| {
                    if ui.selectable_label(selected, &ev.name).clicked() {
                        self.selected = Some(id.clone());
                    }
                    if self.rename_id.as_deref() == Some(id.as_str()) {
                        ui.text_edit_singleline(&mut self.rename_text);
                        if ui.button("OK").clicked() {
                            let new_name = self.rename_text.trim().to_string();
                            if !new_name.is_empty() && new_name != ev.name {
                                if let Some(evidence) =
                                    self.evidence.iter_mut().find(|e| e.id == id)
                                {
                                    evidence.name = new_name;
                                    evidence.modified_at = chrono::Utc::now();
                                    let _ = self.storage.update_evidence(evidence);
                                }
                                self.refresh_evidence();
                            }
                            self.rename_id = None;
                            self.rename_text.clear();
                        }
                        if ui.button("Cancel").clicked() {
                            self.rename_id = None;
                            self.rename_text.clear();
                        }
                    } else {
                        if ui.button("Rename").clicked() {
                            self.rename_id = Some(id.clone());
                            self.rename_text = ev.name.clone();
                        }
                        if ui.button("Preview").clicked() {
                            self.selected = Some(id.clone());
                        }
                        if ui.button("Reveal").clicked() {
                            open_path(Path::new(&ev.stored_path));
                        }
                        if ui.button("Copy SHA-256").clicked() {
                            let sha = ev
                                .hash_records
                                .iter()
                                .find(|record| record.algorithm == HashAlgorithm::Sha256)
                                .map(|record| record.digest.clone())
                                .unwrap_or_default();
                            ui.ctx().copy_text(sha);
                        }
                        if ui.button("Remove").clicked() {
                            self.remove_confirm = Some(id.clone());
                        }
                    }
                    ui.label(
                        egui::RichText::new(format!(
                            "{} Ã‚Â· {}",
                            category_label(&ev.category),
                            human_size(ev.size)
                        ))
                        .size(11.0)
                        .color(tok.muted),
                    );
                });

                if self.remove_confirm.as_deref() == Some(id.as_str()) {
                    ui.horizontal(|ui| {
                        ui.label("Remove this evidence? This cannot be undone.");
                        if ui.button("Yes, remove").clicked() {
                            self.remove_evidence_by_id(&id);
                        }
                        if ui.button("Cancel").clicked() {
                            self.remove_confirm = None;
                        }
                    });
                }

                if let Some(sha) = ev
                    .hash_records
                    .iter()
                    .find(|record| record.algorithm == HashAlgorithm::Sha256)
                {
                    ui.label(
                        egui::RichText::new(sha.digest.clone())
                            .monospace()
                            .size(10.0)
                            .color(tok.muted),
                    );
                }
                ui.add_space(6.0);
            }

            if let Some(id) = self.selected.clone() {
                if let Some(ev) = self.evidence.iter().find(|e| e.id == id).cloned() {
                    ui.separator();
                    ui.label(egui::RichText::new("Preview").strong().color(tok.ink));
                    if is_image_path(&ev.stored_path) {
                        if let Some(tex) = self.image_texture_for_item(ui.ctx(), &ev) {
                            egui::ScrollArea::both().max_height(380.0).show(ui, |ui| {
                                let max_w = (ui.available_width() - 16.0).max(1.0);
                                let max_h = 360.0f32.min(ui.available_height().max(1.0));
                                show_image_fit(ui, &tex, max_w, max_h);
                            });
                        }
                    } else {
                        ui.label("Non-image evidence; no preview available.");
                    }
                }
            }
        });
    }

    fn remove_evidence_by_id(&mut self, id: &str) {
        let Some(evidence) = self.evidence.iter().find(|e| e.id == id).cloned() else {
            return;
        };
        if let Some(sha) = evidence
            .hash_records
            .iter()
            .find(|record| record.algorithm == HashAlgorithm::Sha256)
            .map(|record| record.digest.clone())
        {
            let _ = self.vault.delete_evidence_sha256(&sha);
        }
        let _ = self.storage.delete_evidence(id);
        if self.selected.as_deref() == Some(id) {
            self.selected = self
                .evidence
                .iter()
                .find(|e| e.id != id)
                .map(|e| e.id.clone());
        }
        if self.rename_id.as_deref() == Some(id) {
            self.rename_id = None;
            self.rename_text.clear();
        }
        if self.remove_confirm.as_deref() == Some(id) {
            self.remove_confirm = None;
        }
        self.refresh_evidence();
    }

    fn timeline_ui(&mut self, ui: &mut egui::Ui) {
        let tok = self.theme.tokens();
        ui.label(
            egui::RichText::new("Timeline")
                .size(20.0)
                .strong()
                .color(tok.ink),
        );
        ui.label(
            egui::RichText::new("Chronological chain-of-custody events for the active project.")
                .color(tok.muted),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Filter:").color(tok.muted));
            ui.text_edit_singleline(&mut self.timeline_filter);
            ui.checkbox(&mut self.timeline_desc, "Newest first");
        });
        ui.add_space(6.0);

        let filter = self.timeline_filter.to_lowercase();
        let mut events: Vec<(
            chrono::DateTime<chrono::Utc>,
            String,
            String,
            String,
            String,
        )> = self
            .evidence
            .iter()
            .flat_map(|evidence| {
                evidence.chain_of_custody.iter().map(move |entry| {
                    (
                        entry.timestamp,
                        evidence.id.clone(),
                        evidence.name.clone(),
                        format!("{:?}", entry.action),
                        entry.notes.clone().unwrap_or_default(),
                    )
                })
            })
            .collect();
        events.retain(|(_, _, name, action, notes)| {
            name.to_lowercase().contains(&filter)
                || action.to_lowercase().contains(&filter)
                || notes.to_lowercase().contains(&filter)
        });
        events.sort_by(|left, right| {
            if self.timeline_desc {
                right.0.cmp(&left.0)
            } else {
                left.0.cmp(&right.0)
            }
        });

        if events.is_empty() {
            ui.label(egui::RichText::new("No custody events match the filter.").color(tok.muted));
        } else {
            for (timestamp, id, name, action, notes) in events {
                let selected = self.selected.as_deref() == Some(id.as_str());
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(
                            selected,
                            format!(
                                "{}  Ã¢â‚¬â€  {}  Ã¢â‚¬â€  {}  Ã¢â‚¬â€  {}",
                                timestamp.to_rfc3339(),
                                name,
                                action,
                                notes
                            ),
                        )
                        .clicked()
                    {
                        self.selected = Some(id.clone());
                    }
                    if ui.button("Open in Workspace").clicked() {
                        self.selected = Some(id.clone());
                        self.view = View::Workspace;
                    }
                });
            }
        }

        if let Some(id) = self.selected.clone() {
            if let Some(ev) = self.evidence.iter().find(|e| e.id == id) {
                ui.separator();
                ui.label(egui::RichText::new(&ev.name).strong().color(tok.ink));
                if let Some(sha) = ev
                    .hash_records
                    .iter()
                    .find(|record| record.algorithm == HashAlgorithm::Sha256)
                {
                    ui.label(
                        egui::RichText::new(format!("SHA-256: {}", sha.digest))
                            .monospace()
                            .size(11.0)
                            .color(tok.muted),
                    );
                }
                ui.label(
                    egui::RichText::new(format!(
                        "Redactions: {} Ã‚Â· Signatures: {}",
                        ev.redactions.len(),
                        ev.signatures.len()
                    ))
                    .color(tok.muted),
                );
            }
        }
    }

    fn privacy_ui(&mut self, ui: &mut egui::Ui) {
        let tok = self.theme.tokens();
        ui.label(
            egui::RichText::new("Privacy Studio")
                .size(20.0)
                .strong()
                .color(tok.ink),
        );
        ui.label(
            egui::RichText::new(
                "Redact images with Pen, Blur, or Black Ink, then save to the vault.",
            )
            .color(tok.muted),
        );
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            for (tool, label) in [
                (RedactionTool::Pen, "Pen"),
                (RedactionTool::Blur, "Blur"),
                (RedactionTool::Redact, "Black Ink"),
            ] {
                if ui
                    .selectable_label(self.privacy.tool == tool, label)
                    .clicked()
                {
                    self.privacy.tool = tool;
                }
            }
            ui.add_space(8.0);
            ui.add(egui::Slider::new(&mut self.privacy.brush_size, 1.0..=256.0).text("brush size"));
            if ui.button("Undo").clicked() {
                self.privacy.edits.pop();
                if let Some(ev) = self.selected_evidence() {
                    self.rebuild_privacy_work(&ev);
                    self.privacy_tex = None;
                }
            }
            if ui.button("Clear").clicked() {
                self.privacy.edits.clear();
                self.privacy.current = None;
                if let Some(ev) = self.selected_evidence() {
                    self.rebuild_privacy_work(&ev);
                    self.privacy_tex = None;
                }
            }
            if ui.button("Save / Apply Redactions").clicked() {
                if let Some(ev) = self.selected_evidence() {
                    self.apply_redaction_to_item(&ev);
                }
            }
        });
        ui.separator();

        let Some(ev) = self.selected_evidence() else {
            ui.label(egui::RichText::new("Select an evidence item to begin.").color(tok.muted));
            return;
        };
        if !self.ensure_privacy_work(&ev) {
            ui.label(egui::RichText::new("Could not load the image for editing.").color(tok.error));
            return;
        }
        let Some(tex) = self.refresh_privacy_texture(ui.ctx(), &ev) else {
            ui.label(egui::RichText::new("Could not prepare the image texture.").color(tok.error));
            return;
        };

        let max_w = (ui.available_width() - 16.0).max(1.0);
        let max_h = 420.0f32.min(ui.available_height().max(1.0));
        let natural = tex.size_vec2();
        let scale = (max_w / natural.x).min(max_h / natural.y).clamp(0.02, 1.0);
        let draw_size = egui::vec2(natural.x * scale, natural.y * scale);
        let (resp, _) = ui.allocate_painter(draw_size, egui::Sense::drag());
        ui.put(resp.rect, egui::Image::new((tex.id(), draw_size)));

        let rect = resp.rect;
        let from_screen = |pos: egui::Pos2| {
            egui::pos2(
                (pos.x - rect.min.x) / rect.width().max(1.0),
                (pos.y - rect.min.y) / rect.height().max(1.0),
            )
        };

        let mut dirty = false;
        if resp.drag_started() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let point = from_screen(pos);
                let kind = match self.privacy.tool {
                    RedactionTool::Pen => EditKind::Pen,
                    RedactionTool::Blur => EditKind::Blur,
                    RedactionTool::Redact => EditKind::Redact,
                };
                let color = if self.privacy.tool == RedactionTool::Redact {
                    [0, 0, 0, 255]
                } else {
                    self.privacy.brush_color
                };
                let size = self.privacy.brush_size;
                if let Some(work) = self.privacy_work.as_mut() {
                    let radius = (size * 0.5).max(1.0) as i32;
                    let x = point.x * work.width() as f32;
                    let y = point.y * work.height() as f32;
                    match kind {
                        EditKind::Blur => box_blur_region(
                            work,
                            x.floor() as i32,
                            y.floor() as i32,
                            x.ceil() as i32,
                            y.ceil() as i32,
                            radius,
                        ),
                        _ => stamp_circle(work, x, y, radius, color),
                    }
                }
                self.privacy.current = Some(EditOp {
                    kind,
                    points: vec![(point.x, point.y)],
                    color,
                    size_px: size,
                });
                dirty = true;
            }
        }
        if self.privacy.current.is_some() && resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let point = from_screen(pos);
                let (kind, color, size, previous) = match &self.privacy.current {
                    Some(current) => (
                        current.kind,
                        current.color,
                        current.size_px,
                        *current.points.last().unwrap_or(&(point.x, point.y)),
                    ),
                    None => return,
                };
                if let Some(current) = self.privacy.current.as_mut() {
                    current.points.push((point.x, point.y));
                }
                if let Some(work) = self.privacy_work.as_mut() {
                    let radius = (size * 0.5).max(2.0) as i32;
                    let x0 = previous.0 * work.width() as f32;
                    let y0 = previous.1 * work.height() as f32;
                    let x1 = point.x * work.width() as f32;
                    let y1 = point.y * work.height() as f32;
                    match kind {
                        EditKind::Blur => box_blur_region(
                            work,
                            x0.floor() as i32,
                            y0.floor() as i32,
                            x1.ceil() as i32,
                            y1.ceil() as i32,
                            radius,
                        ),
                        EditKind::Pen | EditKind::Redact => {
                            let steps =
                                ((x1 - x0).abs() + (y1 - y0).abs()).ceil().max(1.0) as usize;
                            for step in 0..=steps {
                                let t = step as f32 / steps as f32;
                                stamp_circle(
                                    work,
                                    x0 + (x1 - x0) * t,
                                    y0 + (y1 - y0) * t,
                                    radius,
                                    color,
                                );
                            }
                        }
                    }
                }
                dirty = true;
            }
        }
        if self.privacy.current.is_some() && resp.drag_stopped() {
            if let Some(current) = self.privacy.current.clone() {
                if !current.points.is_empty() {
                    self.privacy.edits.push(current);
                }
            }
            self.privacy.current = None;
            dirty = true;
        }
        if dirty {
            self.privacy_tex = None;
            ui.ctx().request_repaint();
        }

        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(format!(
                "Edits: {} Ã‚Â· tool: {}",
                self.privacy.edits.len(),
                match self.privacy.tool {
                    RedactionTool::Pen => "Pen",
                    RedactionTool::Blur => "Blur",
                    RedactionTool::Redact => "Black Ink",
                }
            ))
            .color(tok.muted),
        );
        if let Some(message) = &self.privacy.message {
            ui.label(egui::RichText::new(message).color(tok.muted));
        }
    }

    fn selected_evidence(&self) -> Option<EvidenceItem> {
        let id = self.selected.as_ref()?;
        self.evidence
            .iter()
            .find(|evidence| &evidence.id == id)
            .cloned()
    }

    fn ensure_privacy_work(&mut self, evidence: &EvidenceItem) -> bool {
        let key = (evidence.id.clone(), Self::item_revision(evidence));
        if self.privacy_work_key.as_ref() != Some(&key) {
            let Ok(bytes) = std::fs::read(&evidence.stored_path) else {
                return false;
            };
            let Ok(dynamic) = image::load_from_memory(&bytes) else {
                return false;
            };
            self.privacy_work = Some(dynamic.to_rgba8());
            self.privacy_work_key = Some(key);
            self.privacy.edits.clear();
            self.privacy.current = None;
            self.privacy_tex = None;
            return true;
        }
        self.privacy_work.is_some()
    }

    fn rebuild_privacy_work(&mut self, evidence: &EvidenceItem) -> bool {
        let Ok(bytes) = std::fs::read(&evidence.stored_path) else {
            return false;
        };
        let Ok(dynamic) = image::load_from_memory(&bytes) else {
            return false;
        };
        let mut rgba = dynamic.to_rgba8();
        apply_image_ops(&mut rgba, &self.privacy.edits);
        self.privacy_work = Some(rgba);
        self.privacy_tex = None;
        true
    }

    fn privacy_texture_key(&self, evidence: &EvidenceItem) -> String {
        let mut key = format!(
            "{}:{}:{}",
            evidence.id,
            Self::item_revision(evidence),
            self.privacy.edits.len()
        );
        if let Some(current) = &self.privacy.current {
            key.push_str(&format!(
                ":cur:{}:{}",
                current.kind as u8,
                current.points.len()
            ));
        }
        key
    }

    fn refresh_privacy_texture(
        &mut self,
        ctx: &egui::Context,
        evidence: &EvidenceItem,
    ) -> Option<egui::TextureHandle> {
        if self.privacy_work.is_none() && !self.ensure_privacy_work(evidence) {
            return None;
        }
        let key = self.privacy_texture_key(evidence);
        if let Some((cached_key, texture)) = &self.privacy_tex {
            if cached_key == &key {
                return Some(texture.clone());
            }
        }
        let work = self.privacy_work.as_ref()?;
        let size = [work.width() as usize, work.height() as usize];
        let color = egui::ColorImage::from_rgba_unmultiplied(size, work.as_raw());
        let texture = ctx.load_texture(
            format!("privacy-{}", evidence.id),
            color,
            egui::TextureOptions::LINEAR,
        );
        self.privacy_tex = Some((key, texture.clone()));
        Some(texture)
    }

    fn reverify(&mut self) {
        let Some(evidence) = self.selected_evidence() else {
            self.verify_message = Some("Select an evidence item first.".to_string());
            return;
        };
        let algorithm = hash_algo_from_str(&self.hash_algo);
        let actual = match self.hashing.compute_hash_streaming(
            Path::new(&evidence.stored_path),
            algorithm,
            256 * 1024,
        ) {
            Ok(record) => record.digest,
            Err(error) => {
                self.verify_message = Some(format!("Hashing failed: {error}"));
                self.verify_snapshot = None;
                return;
            }
        };
        let expected = evidence
            .hash_records
            .iter()
            .find(|record| record.algorithm == algorithm)
            .or_else(|| {
                evidence
                    .hash_records
                    .iter()
                    .find(|record| record.algorithm == HashAlgorithm::Sha256)
            })
            .map(|record| record.digest.clone())
            .unwrap_or_default();
        let ok = !expected.is_empty() && actual == expected;

        let mut signatures = Vec::new();
        for signature in &evidence.signatures {
            let valid = self
                .keys
                .verify_with_key(
                    &signature.key_id,
                    signature.payload_hash.as_bytes(),
                    &signature.signature,
                )
                .unwrap_or(false);
            signatures.push((
                format!("{} / {}", signature.algorithm.as_str(), signature.key_id),
                valid,
                signature.payload_hash.clone(),
            ));
        }

        self.verify_snapshot = Some(VerifySnapshot {
            item_id: evidence.id.clone(),
            actual: actual.clone(),
            expected: expected.clone(),
            ok,
            signatures,
        });
        self.verify_message = Some(if ok {
            format!(
                "Verified: {} matches stored {}.",
                self.hash_algo,
                short_hash(&expected)
            )
        } else {
            format!(
                "Mismatch: computed {}, stored {}.",
                short_hash(&actual),
                short_hash(&expected)
            )
        });
    }

    fn verify_ui(&mut self, ui: &mut egui::Ui) {
        let tok = self.theme.tokens();
        ui.label(
            egui::RichText::new("Verify")
                .size(20.0)
                .strong()
                .color(tok.ink),
        );
        ui.label(
            egui::RichText::new("Recompute the selected item's digest and verify its signatures.")
                .color(tok.muted),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button("Re-verify").clicked() {
                self.reverify();
            }
            if ui.button("Verify all evidence").clicked() {
                self.verify_rows.clear();
                for evidence in &self.evidence {
                    let expected = evidence
                        .hash_records
                        .iter()
                        .find(|record| record.algorithm == HashAlgorithm::Sha256)
                        .map(|record| record.digest.clone());
                    let Some(expected) = expected else {
                        self.verify_rows
                            .push(format!("{} Ã¢â‚¬â€ no SHA-256 record", evidence.name));
                        continue;
                    };
                    match self.hashing.compute_hash_streaming(
                        Path::new(&evidence.stored_path),
                        HashAlgorithm::Sha256,
                        256 * 1024,
                    ) {
                        Ok(actual) if actual.digest == expected => self.verify_rows.push(format!(
                            "{} Ã¢â‚¬â€ OK Ã¢â‚¬â€ {}",
                            evidence.name,
                            short_hash(&actual.digest)
                        )),
                        Ok(actual) => self.verify_rows.push(format!(
                            "{} Ã¢â‚¬â€ MISMATCH Ã¢â‚¬â€ expected {}, got {}",
                            evidence.name,
                            short_hash(&expected),
                            short_hash(&actual.digest)
                        )),
                        Err(error) => self
                            .verify_rows
                            .push(format!("{} Ã¢â‚¬â€ ERROR Ã¢â‚¬â€ {error}", evidence.name)),
                    }
                }
                self.verify_message = Some(format!("Checked {} item(s).", self.evidence.len()));
            }
        });
        if let Some(message) = &self.verify_message {
            ui.label(egui::RichText::new(message).color(message_color(&tok, message)));
        }

        let Some(evidence) = self.selected_evidence() else {
            ui.label(egui::RichText::new("Select an evidence item to verify.").color(tok.muted));
            return;
        };
        ui.add_space(6.0);
        if is_image_path(&evidence.stored_path) {
            if let Some(tex) = self.image_texture_for_item(ui.ctx(), &evidence) {
                egui::ScrollArea::both().max_height(320.0).show(ui, |ui| {
                    let max_w = (ui.available_width() - 16.0).max(1.0);
                    let max_h = 300.0f32.min(ui.available_height().max(1.0));
                    show_image_fit(ui, &tex, max_w, max_h);
                });
            }
        }

        ui.separator();
        ui.label(
            egui::RichText::new("Verification detail")
                .strong()
                .color(tok.ink),
        );
        let stored = evidence
            .hash_records
            .iter()
            .find(|record| record.algorithm == HashAlgorithm::Sha256)
            .map(|record| record.digest.clone())
            .unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Stored SHA-256:").color(tok.muted));
            ui.label(
                egui::RichText::new(short_hash(&stored))
                    .monospace()
                    .color(tok.ink),
            );
        });
        match &self.verify_snapshot {
            Some(snapshot) if snapshot.item_id == evidence.id => {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Stored (selected):").color(tok.muted));
                    ui.label(
                        egui::RichText::new(short_hash(&snapshot.expected))
                            .monospace()
                            .color(tok.ink),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Recomputed:").color(tok.muted));
                    ui.label(
                        egui::RichText::new(short_hash(&snapshot.actual))
                            .monospace()
                            .color(tok.ink),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Integrity:").color(tok.muted));
                    ui.label(
                        egui::RichText::new(if snapshot.ok { "PASS" } else { "FAIL" })
                            .color(if snapshot.ok { tok.ok } else { tok.error })
                            .strong(),
                    );
                });
                if snapshot.signatures.is_empty() {
                    ui.label(egui::RichText::new("Signatures: none").color(tok.muted));
                } else {
                    for (label, valid, payload) in &snapshot.signatures {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(label)
                                    .monospace()
                                    .size(11.0)
                                    .color(tok.muted),
                            );
                            ui.label(
                                egui::RichText::new(if *valid { "VALID" } else { "INVALID" })
                                    .color(if *valid { tok.ok } else { tok.error }),
                            );
                            ui.label(
                                egui::RichText::new(short_hash(payload))
                                    .monospace()
                                    .size(10.0)
                                    .color(tok.muted),
                            );
                        });
                    }
                }
            }
            _ => {
                ui.label(
                    egui::RichText::new(
                        "Press Re-verify to compute the digest and signature results.",
                    )
                    .color(tok.muted),
                );
            }
        }

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Hash algorithm:").color(tok.muted));
            ui.label(
                egui::RichText::new(&self.hash_algo)
                    .monospace()
                    .color(tok.ink),
            );
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Encryption:").color(tok.muted));
            ui.label(
                egui::RichText::new(&self.enc_algo)
                    .monospace()
                    .color(tok.ink),
            );
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Signatures on record:").color(tok.muted));
            ui.label(egui::RichText::new(evidence.signatures.len().to_string()).color(tok.ink));
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Redactions on record:").color(tok.muted));
            ui.label(egui::RichText::new(evidence.redactions.len().to_string()).color(tok.ink));
        });
        if let Some(error) = self
            .verify_message
            .as_ref()
            .filter(|m| m.contains("Mismatch") || m.contains("failed"))
        {
            ui.label(egui::RichText::new(error).color(tok.error));
        }
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let tok = self.theme.tokens();
        ui.label(
            egui::RichText::new("Settings")
                .size(20.0)
                .strong()
                .color(tok.ink),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let _ = ui.selectable_value(&mut self.settings_tab, SettingsTab::Themes, "Themes");
            ui.add_space(6.0);
            let _ = ui.selectable_value(
                &mut self.settings_tab,
                SettingsTab::Screensaver,
                "Screensaver",
            );
            ui.add_space(6.0);
            let _ = ui.selectable_value(&mut self.settings_tab, SettingsTab::General, "General");
        });
        ui.separator();
        match self.settings_tab {
            SettingsTab::Themes => {
                ui.label(
                    egui::RichText::new("Theme")
                        .size(16.0)
                        .strong()
                        .color(tok.ink),
                );
                ui.horizontal_wrapped(|ui| {
                    for theme in Theme::ALL {
                        if chip(
                            ui,
                            &tok,
                            &format!("[{}]", theme.label()),
                            theme == self.theme,
                        ) {
                            self.theme = theme;
                            crate::theme::save_theme(self.theme);
                        }
                    }
                });
            }
            SettingsTab::Screensaver => {
                ui.label(
                    egui::RichText::new("Screensaver")
                        .size(16.0)
                        .strong()
                        .color(tok.ink),
                );
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Mode:").color(tok.muted));
                    if chip(ui, &tok, "[Clocks-of-Clocks]", self.screensaver_matrix) {
                        self.screensaver_matrix = true;
                    }
                    ui.add_space(6.0);
                    if chip(ui, &tok, "[Analog]", !self.screensaver_matrix) {
                        self.screensaver_matrix = false;
                    }
                });
                if self.screensaver_matrix {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Shape:").color(tok.muted));
                        for shape in crate::screensaver::ClockShape::ALL {
                            if chip(
                                ui,
                                &tok,
                                &format!("[{}]", shape.label()),
                                shape == self.screensaver_shape,
                            ) {
                                self.screensaver_shape = shape;
                                crate::screensaver::save_shape(shape);
                            }
                        }
                    });
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Preview Screensaver").clicked() {
                        self.screensaver_preview = true;
                    }
                    ui.add_space(10.0);
                    let is_full = ui.ctx().input(|i| i.viewport().fullscreen).unwrap_or(false);
                    let label = if is_full {
                        "Exit Fullscreen"
                    } else {
                        "Fullscreen"
                    };
                    if ui.button(label).clicked() {
                        ui.ctx()
                            .send_viewport_cmd(egui::ViewportCommand::Fullscreen(!is_full));
                    }
                });
                ui.checkbox(
                    &mut self.screensaver_idle_auto,
                    "Auto-start the screensaver after 30s without input",
                );
                ui.label(
                    egui::RichText::new(
                        "Preview runs full-screen inside the window; press Exit preview to return.",
                    )
                    .color(tok.muted),
                );
            }
            SettingsTab::General => {
                ui.label(
                    egui::RichText::new("Crypto")
                        .size(16.0)
                        .strong()
                        .color(tok.ink),
                );
                ui.label(
                    egui::RichText::new("Hash algorithm (persisted locally):").color(tok.muted),
                );
                for hash in ["SHA-256", "SHA-512", "BLAKE3", "HMAC-SHA256"] {
                    if ui.selectable_label(self.hash_algo == hash, hash).clicked() {
                        self.hash_algo = hash.to_string();
                        self.save_settings();
                    }
                }
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Encryption (persisted locally):").color(tok.muted));
                for encryption in ["AES-256-GCM", "ChaCha20-Poly1305", "None"] {
                    if ui
                        .selectable_label(self.enc_algo == encryption, encryption)
                        .clicked()
                    {
                        self.enc_algo = encryption.to_string();
                        self.save_settings();
                    }
                }
                ui.add_space(10.0);
                let data_dir = holocron_core::utils::get_app_data_dir();
                let evidence_dir = holocron_core::utils::get_evidence_dir();
                ui.label(egui::RichText::new("Data locations:").color(tok.muted));
                ui.label(
                    egui::RichText::new(
                        data_dir
                            .as_ref()
                            .map(|path| path.display().to_string())
                            .unwrap_or_else(|| "unavailable".to_string()),
                    )
                    .monospace()
                    .color(tok.ink),
                );
                ui.label(
                    egui::RichText::new(
                        evidence_dir
                            .as_ref()
                            .map(|path| path.display().to_string())
                            .unwrap_or_else(|| "unavailable".to_string()),
                    )
                    .monospace()
                    .color(tok.ink),
                );
                if ui.button("Open data folder").clicked() {
                    if let Some(path) = data_dir {
                        open_path(&path);
                    }
                }
            }
        }
    }
}

fn nav_row(
    ui: &mut egui::Ui,
    tok: &crate::theme::ThemeTokens,
    selected: bool,
    label: &str,
) -> egui::Response {
    let font = egui::FontId::monospace(14.0);
    let text = if selected {
        format!("> {}", label)
    } else {
        format!("  {}", label)
    };
    let color = if selected { tok.ink } else { tok.muted };
    let galley = ui.fonts(|fonts| fonts.layout_no_wrap(text.clone(), font.clone(), color));
    let height = galley.size().y + 12.0;
    let size = egui::vec2(ui.available_width(), height);
    let response = ui.allocate_response(size, egui::Sense::click());
    let rect = response.rect;
    let hovered = response.hovered();
    let background = if selected {
        tok.active_row
    } else if hovered {
        tok.hover_row()
    } else {
        egui::Color32::TRANSPARENT
    };
    let painter = ui.painter();
    if background != egui::Color32::TRANSPARENT {
        painter.rect_filled(rect, 0.0, background);
    }
    if selected {
        painter.rect_stroke(rect, 0.0, egui::Stroke::new(1.0_f32, tok.border));
    }
    let text_pos = rect.min + egui::vec2(10.0, (rect.height() - galley.size().y) / 2.0);
    painter.text(text_pos, egui::Align2::LEFT_TOP, text, font, color);
    response
}

fn chip(ui: &mut egui::Ui, tok: &crate::theme::ThemeTokens, label: &str, active: bool) -> bool {
    let font = egui::FontId::monospace(11.0);
    let color = if active { tok.ink } else { tok.muted };
    let galley = ui.fonts(|fonts| fonts.layout_no_wrap(label.to_owned(), font.clone(), color));
    let size = egui::vec2(galley.size().x + 12.0, galley.size().y + 6.0);
    let response = ui.allocate_response(size, egui::Sense::click());
    let rect = response.rect;
    let hovered = response.hovered();
    let background = if active {
        tok.active_row
    } else if hovered {
        tok.hover_row()
    } else {
        egui::Color32::TRANSPARENT
    };
    let painter = ui.painter();
    if background != egui::Color32::TRANSPARENT {
        painter.rect_filled(rect, 3.0, background);
    }
    if active || hovered {
        painter.rect_stroke(
            rect,
            3.0,
            egui::Stroke::new(1.0_f32, if active { tok.ink } else { tok.border }),
        );
    }
    let text_pos = rect.center() - egui::vec2(galley.size().x / 2.0, galley.size().y / 2.0);
    painter.text(text_pos, egui::Align2::LEFT_TOP, label, font, color);
    response.clicked()
}

fn stat_card(ui: &mut egui::Ui, tok: &crate::theme::ThemeTokens, title: &str, value: &str) {
    const WIDTH: f32 = 220.0;
    const HEIGHT: f32 = 72.0;
    let rect = ui.allocate_space(egui::vec2(WIDTH, HEIGHT)).1;
    let painter = ui.painter();
    painter.rect(rect, 6.0, tok.panel, egui::Stroke::new(1.0_f32, tok.border));
    painter.text(
        rect.min + egui::vec2(14.0, 10.0),
        egui::Align2::LEFT_TOP,
        title,
        egui::FontId::monospace(11.0),
        tok.muted,
    );
    painter.text(
        rect.min + egui::vec2(14.0, 30.0),
        egui::Align2::LEFT_TOP,
        value,
        egui::FontId::monospace(16.0),
        tok.ink,
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_clock(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    hour: u32,
    minute: u32,
    second: u32,
    face: egui::Color32,
    rim: egui::Color32,
    ink: egui::Color32,
    accent: egui::Color32,
) {
    painter.circle(center, radius, face, egui::Stroke::new(2.0_f32, rim));
    for tick in 0..12 {
        let angle = (tick as f32) * 30.0 * std::f32::consts::PI / 180.0;
        let inner = radius * 0.88;
        let outer = if tick % 3 == 0 {
            radius * 0.78
        } else {
            radius * 0.84
        };
        let a = egui::pos2(
            center.x + inner * angle.sin(),
            center.y - inner * angle.cos(),
        );
        let b = egui::pos2(
            center.x + outer * angle.sin(),
            center.y - outer * angle.cos(),
        );
        painter.line_segment([a, b], egui::Stroke::new(1.0_f32, ink));
    }
    let hand_angle = |degrees: f32| -> egui::Pos2 {
        let radians = degrees * std::f32::consts::PI / 180.0;
        egui::pos2(
            center.x + radius * 0.5 * radians.sin(),
            center.y - radius * 0.5 * radians.cos(),
        )
    };
    let hour_angle = ((hour % 12) as f32 + minute as f32 / 60.0) * 30.0;
    let minute_angle = (minute as f32 + second as f32 / 60.0) * 6.0;
    let second_angle = second as f32 * 6.0;
    painter.line_segment(
        [center, hand_angle(hour_angle)],
        egui::Stroke::new(4.0_f32, ink),
    );
    painter.line_segment(
        [center, hand_angle(minute_angle)],
        egui::Stroke::new(2.0_f32, ink),
    );
    painter.line_segment(
        [center, hand_angle(second_angle)],
        egui::Stroke::new(1.0_f32, accent),
    );
    painter.circle_filled(center, 3.0, ink);
}

fn show_image_fit(
    ui: &mut egui::Ui,
    texture: &egui::TextureHandle,
    max_w: f32,
    max_h: f32,
) -> egui::Response {
    let natural = texture.size_vec2();
    if natural.x <= 0.0 || natural.y <= 0.0 {
        ui.label("Image preview has no usable size.");
        return ui.response();
    }
    let scale = (max_w / natural.x).min(max_h / natural.y).min(1.0);
    let size = egui::vec2(natural.x * scale, natural.y * scale);
    ui.image((texture.id(), size))
}

fn is_image_path(path: &str) -> bool {
    matches!(
        std::path::Path::new(path)
            .extension()
            .and_then(|extension| extension.to_str())
            .map(|extension| extension.to_ascii_lowercase())
            .as_deref(),
        Some("png" | "jpg" | "jpeg" | "webp")
    )
}

fn hash_algo_from_str(value: &str) -> HashAlgorithm {
    match value {
        "SHA-512" => HashAlgorithm::Sha512,
        "BLAKE3" => HashAlgorithm::Blake3,
        "HMAC-SHA256" => HashAlgorithm::Sha256,
        _ => HashAlgorithm::Sha256,
    }
}

fn short_hash(hash: &str) -> String {
    if hash.len() <= 16 {
        hash.to_string()
    } else {
        format!("{}Ã¢â‚¬Â¦", &hash[..16])
    }
}

fn message_color(tok: &crate::theme::ThemeTokens, message: &str) -> egui::Color32 {
    let lowered = message.to_ascii_lowercase();
    if lowered.contains("verified") || (lowered.contains("added,") && !lowered.contains("failed")) {
        tok.ok
    } else if lowered.contains("mismatch")
        || lowered.contains("failed")
        || lowered.contains("error")
        || lowered.contains("warning")
    {
        tok.error
    } else {
        tok.muted
    }
}

fn category_label(category: &holocron_core::models::evidence::EvidenceCategory) -> String {
    let label = match category {
        holocron_core::models::evidence::EvidenceCategory::Document => "Document",
        holocron_core::models::evidence::EvidenceCategory::Image => "Image",
        holocron_core::models::evidence::EvidenceCategory::Video => "Video",
        holocron_core::models::evidence::EvidenceCategory::Audio => "Audio",
        holocron_core::models::evidence::EvidenceCategory::Archive => "Archive",
        holocron_core::models::evidence::EvidenceCategory::DiskImage => "Disk image",
        holocron_core::models::evidence::EvidenceCategory::Log => "Log",
        holocron_core::models::evidence::EvidenceCategory::Database => "Database",
        holocron_core::models::evidence::EvidenceCategory::SourceCode => "Source",
        holocron_core::models::evidence::EvidenceCategory::Other => "Other",
    };
    label.to_string()
}

fn human_size(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} B", bytes)
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn open_path(path: &std::path::Path) {
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(path).spawn();
    #[cfg(target_os = "linux")]
    let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(path).spawn();
}

impl eframe::App for HolocronApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_import();
        self.render(ctx, _frame);
    }
}
