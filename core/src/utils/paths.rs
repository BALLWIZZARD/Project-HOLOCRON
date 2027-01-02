use std::path::{Path, PathBuf};

/// Per-user Project Holocron data dir: `%APPDATA%\ProjectHolocron` on Windows
/// (via `dirs::data_dir()`), matching `SqliteStorage`.
pub fn get_app_data_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|p| p.join("ProjectHolocron"))
}

pub fn get_evidence_dir() -> Option<PathBuf> {
    get_app_data_dir().map(|p| p.join("evidence"))
}

pub fn get_temp_dir() -> PathBuf {
    std::env::temp_dir().join("ProjectHolocron")
}

pub fn ensure_dir_exists(path: &PathBuf) -> std::io::Result<()> {
    std::fs::create_dir_all(path)
}

pub fn get_content_address_path(base: &Path, hash: &str) -> PathBuf {
    let first = &hash[..2.min(hash.len())];
    let second = &hash[2.min(hash.len())..4.min(hash.len())];
    base.join(first).join(second).join(hash)
}

/// One-time migration from the legacy pre-rebrand data directory. Copies the
/// old `%APPDATA%\project HOLOCRON` contents (database + evidence store) into
/// `%APPDATA%\ProjectHolocron` the first time the new database is absent.
/// Existing files in the new location are never overwritten, and the legacy
/// directory is left in place. The legacy names below are intentional: they
/// are the historical on-disk locations being migrated from.
pub fn migrate_legacy_data_dir() {
    let Some(new_dir) = get_app_data_dir() else {
        return;
    };
    if new_dir.join("project_holocron.db").exists() {
        return;
    }
    let Some(legacy_dir) = dirs::data_dir().map(|p| p.join("project HOLOCRON")) else {
        return;
    };
    if !legacy_dir.join("project HOLOCRON.db").exists() {
        return;
    }
    if copy_dir_recursive(&legacy_dir, &new_dir).is_ok() {
        eprintln!("[startup] migrated legacy app data directory to the new location");
    }
}

fn copy_dir_recursive(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let name = entry.file_name();
        // Rename the legacy database file (and its -wal/-shm sidecars) on copy.
        let mapped = name
            .to_string_lossy()
            .replace("project HOLOCRON.db", "project_holocron.db");
        let target = dst.join(&*mapped);
        let path = entry.path();
        if path.is_dir() {
            copy_dir_recursive(&path, &target)?;
        } else if !target.exists() {
            std::fs::copy(&path, &target)?;
        }
    }
    Ok(())
}
