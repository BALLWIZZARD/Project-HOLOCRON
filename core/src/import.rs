use crate::engines::hashing::{HashError, HashingEngine};
use crate::models::evidence::{
    EvidenceCategory, EvidenceItem, EvidenceMetadata, FilesystemMetadata,
};
use crate::models::hash::HashAlgorithm;
use crate::storage::filesystem::{FilesystemError, FilesystemStorage};
use crate::storage::sqlite::SqliteStorage;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub const IMPORT_HASH_ALGORITHM: HashAlgorithm = HashAlgorithm::Sha256;
const HASH_CHUNK_SIZE: usize = 256 * 1024;

const SUPPORTED_EXTENSIONS: &[&str] = &[
    "7z", "avi", "bak", "bat", "bmp", "csv", "css", "csv", "dmg", "doc", "docx", "eml", "epub",
    "exe", "gif", "gz", "h", "html", "htm", "iso", "jpeg", "jpg", "json", "log", "md", "mkv",
    "mov", "mp3", "mp4", "m4a", "msi", "o", "ogg", "otf", "pdf", "php", "png", "ppt", "pptx",
    "ps1", "py", "rar", "rs", "rtf", "rs", "sh", "sql", "sqlite", "svg", "tar", "tif", "tiff",
    "ttf", "txt", "vhd", "vhdx", "webp", "xcf", "xml", "yaml", "yml", "zip",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportedEvidence {
    pub path: String,
    pub evidence_id: String,
    pub name: String,
    pub size: u64,
    pub sha256: String,
    pub stored_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkippedFile {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FailedFile {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImportReport {
    pub added: Vec<ImportedEvidence>,
    pub skipped: Vec<SkippedFile>,
    pub failed: Vec<FailedFile>,
    pub total: usize,
}

impl ImportReport {
    pub fn counts(&self) -> (usize, usize, usize) {
        (self.added.len(), self.skipped.len(), self.failed.len())
    }

    pub fn is_silent_success(&self) -> bool {
        self.total > 0 && self.added.is_empty() && self.skipped.is_empty() && self.failed.is_empty()
    }

    pub fn invariant_holds(&self) -> bool {
        self.added.len() + self.skipped.len() + self.failed.len() == self.total
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum FileOutcome {
    Added,
    Skipped,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileProgress {
    pub completed: usize,
    pub total: usize,
    pub current: String,
    pub outcome: FileOutcome,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ImportEvent {
    Progress(FileProgress),
    Finished(ImportReport),
}

pub fn categorise_extension(path: &Path) -> EvidenceCategory {
    let mime = mime_guess::from_path(path)
        .first_or_octet_stream()
        .to_string();
    categorize_mime(&mime)
}

fn categorize_mime(mime: &str) -> EvidenceCategory {
    if mime.starts_with("image/") {
        EvidenceCategory::Image
    } else if mime.starts_with("video/") {
        EvidenceCategory::Video
    } else if mime.starts_with("audio/") {
        EvidenceCategory::Audio
    } else if mime.starts_with("application/pdf")
        || mime.starts_with("application/msword")
        || mime.starts_with("application/vnd.openxmlformats")
        || mime.starts_with("text/")
        || mime == "application/json"
        || mime == "application/xml"
    {
        EvidenceCategory::Document
    } else if mime.starts_with("application/zip")
        || mime.starts_with("application/x-tar")
        || mime.starts_with("application/gzip")
        || mime == "application/x-7z-compressed"
        || mime == "application/x-rar-compressed"
    {
        EvidenceCategory::Archive
    } else if mime.starts_with("application/x-sqlite")
        || mime.starts_with("application/vnd.sqlite")
        || mime == "application/x-db3"
    {
        EvidenceCategory::Database
    } else {
        EvidenceCategory::Other
    }
}

pub fn is_supported_extension(path: &Path) -> bool {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some(ext) => SUPPORTED_EXTENSIONS.contains(&ext.to_lowercase().as_str()),
        None => false,
    }
}

pub fn unsupported_extension_reason(path: &Path) -> String {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some(ext) => format!(
            "Unsupported file extension '.{}' — allowed types include images, PDFs, documents, archives, and media",
            ext.to_lowercase()
        ),
        None => "Unsupported file extension (missing extension) — allowed types include images, PDFs, documents, archives, and media".to_string(),
    }
}

pub fn import_evidence(
    paths: &[PathBuf],
    project_id: &str,
    storage: &SqliteStorage,
    vault: &FilesystemStorage,
) -> ImportReport {
    let mut noop = |_event: ImportEvent| {};
    import_evidence_with_progress(paths, project_id, storage, vault, &mut noop)
}

pub fn import_evidence_with_progress(
    paths: &[PathBuf],
    project_id: &str,
    storage: &SqliteStorage,
    vault: &FilesystemStorage,
    on_event: &mut dyn FnMut(ImportEvent),
) -> ImportReport {
    if paths.is_empty() {
        let mut report = ImportReport {
            total: 1,
            ..Default::default()
        };
        report.failed.push(FailedFile {
            path: String::new(),
            reason: "No files were selected".to_string(),
        });
        on_event(ImportEvent::Finished(report.clone()));
        return report;
    }

    let (files, initial_failures) = expand_paths(paths);
    let total = files.len() + initial_failures.len();
    let mut report = ImportReport {
        total,
        ..Default::default()
    };

    let mut processed = 0usize;
    for (path, reason) in &initial_failures {
        record(
            &mut report,
            &mut processed,
            total,
            path,
            FileOutcome::Failed,
            Some(reason),
            on_event,
        );
    }

    let project = match storage.get_project(project_id) {
        Ok(project) => project,
        Err(error) => {
            report.failed.push(FailedFile {
                path: project_id.to_string(),
                reason: format!("DB error while loading project: {error}"),
            });
            report.total += 1;
            on_event(ImportEvent::Finished(report.clone()));
            return report;
        }
    };

    if project.is_none() {
        for path in &files {
            record(
                &mut report,
                &mut processed,
                total,
                path,
                FileOutcome::Failed,
                Some(&format!("Project not found: {project_id}")),
                on_event,
            );
        }
        on_event(ImportEvent::Finished(report.clone()));
        return report;
    }

    let engine = HashingEngine::new();

    for path in &files {
        if !is_supported_extension(path) {
            record(
                &mut report,
                &mut processed,
                total,
                path,
                FileOutcome::Skipped,
                Some(&unsupported_extension_reason(path)),
                on_event,
            );
            continue;
        }

        let hash_record =
            match engine.compute_hash_streaming(path, IMPORT_HASH_ALGORITHM, HASH_CHUNK_SIZE) {
                Ok(record) => record,
                Err(error) => {
                    let reason = match &error {
                        HashError::Io(io) => io_reason(path, io, "Reading"),
                        HashError::Hex(_) => format!("Hashing error: {error}"),
                    };
                    record(
                        &mut report,
                        &mut processed,
                        total,
                        path,
                        FileOutcome::Failed,
                        Some(&reason),
                        on_event,
                    );
                    continue;
                }
            };

        let sha256 = hash_record.digest.clone();
        match storage.find_evidence_id_by_hash(project_id, &sha256) {
            Ok(Some(existing_id)) => {
                let reason = format!(
                    "Duplicate SHA-256 {} already exists in this project (evidence {})",
                    short_hash(&sha256),
                    existing_id
                );
                record(
                    &mut report,
                    &mut processed,
                    total,
                    path,
                    FileOutcome::Skipped,
                    Some(&reason),
                    on_event,
                );
                continue;
            }
            Ok(None) => {}
            Err(error) => {
                record(
                    &mut report,
                    &mut processed,
                    total,
                    path,
                    FileOutcome::Failed,
                    Some(&format!("DB error while checking duplicates: {error}")),
                    on_event,
                );
                continue;
            }
        }

        let stored_path = match vault.store_evidence_by_sha256(path, &sha256) {
            Ok(path) => path,
            Err(error) => {
                let reason = match &error {
                    FilesystemError::Io(io) => io_reason(path, io, "Copying to vault"),
                    FilesystemError::Walkdir(_) => format!("Vault error: {error}"),
                };
                record(
                    &mut report,
                    &mut processed,
                    total,
                    path,
                    FileOutcome::Failed,
                    Some(&reason),
                    on_event,
                );
                continue;
            }
        };

        let metadata = match std::fs::metadata(path) {
            Ok(metadata) => metadata,
            Err(error) => {
                record(
                    &mut report,
                    &mut processed,
                    total,
                    path,
                    FileOutcome::Failed,
                    Some(&io_reason(path, &error, "Reading")),
                    on_event,
                );
                continue;
            }
        };

        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| path.display().to_string());
        let mime_type = mime_guess::from_path(path)
            .first_or_octet_stream()
            .to_string();

        let mut evidence = EvidenceItem::new(
            project_id.to_string(),
            name,
            path.display().to_string(),
            stored_path.display().to_string(),
            mime_type.clone(),
            metadata.len(),
        );
        evidence.category = categorise_extension(path);
        evidence.metadata = EvidenceMetadata {
            filesystem: Some(FilesystemMetadata {
                permissions: format!("{:?}", metadata.permissions()),
                owner: "unknown".to_string(),
                inode: None,
            }),
            exif: None,
            document: None,
            custom: std::collections::HashMap::new(),
        };

        let mut hash_record = hash_record;
        hash_record.evidence_id = evidence.id.clone();
        evidence.hash_records.push(hash_record.clone());

        if let Err(error) = storage.create_evidence(&evidence) {
            record(
                &mut report,
                &mut processed,
                total,
                path,
                FileOutcome::Failed,
                Some(&format!("DB insert error: {error}")),
                on_event,
            );
            continue;
        }

        if let Err(error) = storage.add_hash_record(&hash_record) {
            let _ = storage.delete_evidence(&evidence.id);
            record(
                &mut report,
                &mut processed,
                total,
                path,
                FileOutcome::Failed,
                Some(&format!("DB insert error: {error}")),
                on_event,
            );
            continue;
        }

        report.added.push(ImportedEvidence {
            path: path.display().to_string(),
            evidence_id: evidence.id.clone(),
            name: evidence.name.clone(),
            size: metadata.len(),
            sha256: sha256.clone(),
            stored_path: stored_path.display().to_string(),
        });
        record(
            &mut report,
            &mut processed,
            total,
            path,
            FileOutcome::Added,
            None,
            on_event,
        );
    }

    on_event(ImportEvent::Finished(report.clone()));
    report
}

fn record(
    report: &mut ImportReport,
    processed: &mut usize,
    total: usize,
    path: &Path,
    outcome: FileOutcome,
    reason: Option<&str>,
    on_event: &mut dyn FnMut(ImportEvent),
) {
    *processed += 1;
    match outcome {
        FileOutcome::Added => {}
        FileOutcome::Skipped => report.skipped.push(SkippedFile {
            path: path.display().to_string(),
            reason: reason.unwrap_or("Skipped").to_string(),
        }),
        FileOutcome::Failed => report.failed.push(FailedFile {
            path: path.display().to_string(),
            reason: reason.unwrap_or("Failed").to_string(),
        }),
    }
    on_event(ImportEvent::Progress(FileProgress {
        completed: *processed,
        total,
        current: path.display().to_string(),
        outcome,
    }));
}

fn expand_paths(paths: &[PathBuf]) -> (Vec<PathBuf>, Vec<(PathBuf, String)>) {
    let mut files = Vec::new();
    let mut failures = Vec::new();

    for path in paths {
        match std::fs::metadata(path) {
            Ok(metadata) if metadata.is_dir() => {
                for entry in WalkDir::new(path) {
                    match entry {
                        Ok(entry) if entry.file_type().is_file() => files.push(entry.into_path()),
                        Ok(_) => {}
                        Err(error) => {
                            failures.push((path.clone(), format!("Unreadable directory: {error}")))
                        }
                    }
                }
            }
            Ok(metadata) if metadata.is_file() => files.push(path.clone()),
            Ok(_) => failures.push((path.clone(), "Path is not a regular file".to_string())),
            Err(error) => failures.push((path.clone(), io_reason(path, &error, "Reading"))),
        }
    }

    (files, failures)
}

fn io_reason(path: &Path, error: &std::io::Error, context: &str) -> String {
    match error.kind() {
        std::io::ErrorKind::NotFound => format!("Missing file: {} does not exist", path.display()),
        std::io::ErrorKind::PermissionDenied => {
            format!("Unreadable file: permission denied ({})", path.display())
        }
        _ => {
            let message = error.to_string().to_lowercase();
            if message.contains("no space")
                || message.contains("disk full")
                || message.contains("errno 28")
            {
                format!("Disk full while {context}: {}", path.display())
            } else {
                format!("{context} error: {} ({})", error, path.display())
            }
        }
    }
}

fn short_hash(hash: &str) -> String {
    if hash.len() <= 16 {
        hash.to_string()
    } else {
        format!("{}…", &hash[..16])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::hmac::HmacEngine;
    use crate::models::project::Project;
    use crate::models::signature::SignatureAlgorithm;
    use sha2::{Digest, Sha256};
    use std::fs;

    struct TestEnv {
        _tmp: tempfile::TempDir,
        storage: SqliteStorage,
        vault: FilesystemStorage,
        project_id: String,
    }

    impl TestEnv {
        fn new() -> Self {
            let tmp = tempfile::tempdir().unwrap();
            let storage = SqliteStorage::new_in(tmp.path()).unwrap();
            let project = Project::new("Default Project".to_string());
            storage.create_project(&project).unwrap();
            let vault = FilesystemStorage::new(tmp.path().join("vault")).unwrap();
            Self {
                _tmp: tmp,
                storage,
                vault,
                project_id: project.id,
            }
        }
    }

    fn sha256_hex(bytes: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        hex::encode(hasher.finalize())
    }

    #[test]
    fn imports_valid_file_and_records_sha256() {
        let env = TestEnv::new();
        let source = env._tmp.path().join("evidence.txt");
        fs::write(&source, b"holocron import test").unwrap();

        let report = import_evidence(&[source], &env.project_id, &env.storage, &env.vault);

        assert_eq!(report.total, 1);
        assert_eq!(report.added.len(), 1);
        assert!(report.skipped.is_empty());
        assert!(report.failed.is_empty());
        assert!(report.invariant_holds());
        assert!(!report.is_silent_success());

        let added = &report.added[0];
        assert_eq!(added.sha256, sha256_hex(b"holocron import test"));
        assert!(env.vault.evidence_exists_sha256(&added.sha256));
        assert!(Path::new(&added.stored_path).is_file());

        let stored = env
            .storage
            .get_evidence(&added.evidence_id)
            .unwrap()
            .unwrap();
        assert_eq!(stored.size, b"holocron import test".len() as u64);
        assert_eq!(stored.hash_records.len(), 1);
        assert_eq!(stored.hash_records[0].algorithm, HashAlgorithm::Sha256);
        assert_eq!(stored.hash_records[0].digest, added.sha256);
    }

    #[test]
    fn duplicate_sha256_is_skipped_with_reason() {
        let env = TestEnv::new();
        let first = env._tmp.path().join("first.txt");
        let second = env._tmp.path().join("second.txt");
        fs::write(&first, b"identical bytes").unwrap();
        fs::write(&second, b"identical bytes").unwrap();

        let initial = import_evidence(
            std::slice::from_ref(&first),
            &env.project_id,
            &env.storage,
            &env.vault,
        );
        assert_eq!(initial.added.len(), 1);

        let report = import_evidence(&[first, second], &env.project_id, &env.storage, &env.vault);
        assert_eq!(report.total, 2);
        assert!(report.added.is_empty());
        assert_eq!(report.skipped.len(), 2);
        assert!(report
            .skipped
            .iter()
            .all(|entry| entry.reason.to_lowercase().contains("duplicate sha-256")));
        assert!(report.invariant_holds());
        assert!(!report.is_silent_success());
    }

    #[test]
    fn missing_file_is_failed_with_reason() {
        let env = TestEnv::new();
        let missing = env._tmp.path().join("does-not-exist.txt");

        let report = import_evidence(&[missing], &env.project_id, &env.storage, &env.vault);

        assert_eq!(report.total, 1);
        assert!(report.added.is_empty());
        assert_eq!(report.failed.len(), 1);
        assert!(report.failed[0].reason.to_lowercase().contains("missing"));
        assert!(report.failed[0].path.ends_with("does-not-exist.txt"));
        assert!(report.invariant_holds());
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_file_is_failed_with_reason() {
        use std::os::unix::fs::PermissionsExt;

        if is_root() {
            return;
        }

        let env = TestEnv::new();
        let locked = env._tmp.path().join("locked.txt");
        fs::write(&locked, b"secret").unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();

        let report = import_evidence(&[locked], &env.project_id, &env.storage, &env.vault);
        assert_eq!(report.total, 1);
        assert!(report.added.is_empty());
        assert_eq!(report.failed.len(), 1);
        assert!(report.failed[0]
            .reason
            .to_lowercase()
            .contains("unreadable"));
    }

    #[test]
    fn unsupported_extension_is_skipped_with_reason() {
        let env = TestEnv::new();
        let file = env._tmp.path().join("notes.xyz");
        fs::write(&file, b"hello").unwrap();

        let report = import_evidence(&[file], &env.project_id, &env.storage, &env.vault);

        assert_eq!(report.total, 1);
        assert!(report.added.is_empty());
        assert_eq!(report.skipped.len(), 1);
        assert!(report.skipped[0]
            .reason
            .to_lowercase()
            .contains("unsupported file extension"));
        assert!(report.failed.is_empty());
    }

    #[test]
    fn mixed_import_report_is_complete_and_not_silent() {
        let env = TestEnv::new();
        let good = env._tmp.path().join("good.txt");
        let duplicate = env._tmp.path().join("duplicate.txt");
        let missing = env._tmp.path().join("missing.txt");
        let unsupported = env._tmp.path().join("unsupported.xyz");
        fs::write(&good, b"good evidence").unwrap();
        fs::write(&duplicate, b"good evidence").unwrap();
        fs::write(&unsupported, b"not supported").unwrap();

        let report = import_evidence(
            &[good, duplicate, missing, unsupported],
            &env.project_id,
            &env.storage,
            &env.vault,
        );

        assert_eq!(report.total, 4);
        assert_eq!(report.added.len(), 1, "added: {:#?}", report.added);
        assert_eq!(report.skipped.len(), 2, "skipped: {:#?}", report.skipped);
        assert_eq!(report.failed.len(), 1, "failed: {:#?}", report.failed);
        assert_eq!(
            report.added.len() + report.skipped.len() + report.failed.len(),
            report.total
        );
        assert!(!report.is_silent_success());
    }

    #[test]
    fn empty_import_is_not_a_silent_success() {
        let env = TestEnv::new();
        let report = import_evidence(&[], &env.project_id, &env.storage, &env.vault);
        assert!(!report.is_silent_success());
        assert_eq!(report.failed.len(), 1);
        assert!(report.failed[0]
            .reason
            .to_lowercase()
            .contains("no files were selected"));
    }

    #[test]
    fn streaming_sha256_matches_full_hash_for_large_file() {
        let env = TestEnv::new();
        let path = env._tmp.path().join("large.bin");
        let data: Vec<u8> = (0..(256 * 1024)).map(|index| (index % 251) as u8).collect();
        fs::write(&path, &data).unwrap();

        let engine = HashingEngine::new();
        let streaming = engine
            .compute_hash_streaming(&path, HashAlgorithm::Sha256, 64 * 1024)
            .unwrap();
        let full = engine.compute_hash(&path, HashAlgorithm::Sha256).unwrap();

        assert_eq!(streaming.digest, full.digest);
        assert_eq!(streaming.chunk_size, Some(64 * 1024));
        assert_eq!(
            streaming.chunk_hashes.as_ref().unwrap().len(),
            data.len().div_ceil(64 * 1024)
        );
    }

    #[test]
    fn hmac_sha256_sign_verify_roundtrip() {
        let engine = HmacEngine::new();
        let key = b"0123456789abcdef0123456789abcdef";
        let payload = b"evidence payload";

        let signature = engine
            .sign(key, SignatureAlgorithm::HmacSha256, payload)
            .unwrap();
        assert!(engine
            .verify(key, SignatureAlgorithm::HmacSha256, payload, &signature)
            .unwrap());
        assert!(!engine
            .verify(key, SignatureAlgorithm::HmacSha256, b"tampered", &signature)
            .unwrap());
    }

    #[test]
    fn sha256_vault_store_verify_and_delete() {
        let env = TestEnv::new();
        let source = env._tmp.path().join("vault.txt");
        fs::write(&source, b"vault content").unwrap();

        let hash = env.vault.compute_sha256_content_address(&source).unwrap();
        let stored = env.vault.store_evidence_by_sha256(&source, &hash).unwrap();
        assert!(stored.exists());
        assert!(env.vault.verify_content_sha256(&hash).unwrap());
        assert_eq!(
            env.vault.compute_sha256_content_address(&stored).unwrap(),
            hash
        );

        env.vault.delete_evidence_sha256(&hash).unwrap();
        assert!(!env.vault.evidence_exists_sha256(&hash));
    }

    #[test]
    fn data_paths_use_dirs_data_dir() {
        let expected = dirs::data_dir().unwrap().join("ProjectHolocron");
        assert_eq!(crate::utils::get_app_data_dir().unwrap(), expected);
        assert_eq!(
            crate::utils::get_evidence_dir().unwrap(),
            expected.join("evidence")
        );
        assert!(crate::utils::get_temp_dir().ends_with("ProjectHolocron"));
    }

    #[cfg(unix)]
    fn is_root() -> bool {
        std::process::Command::new("id")
            .arg("-u")
            .output()
            .ok()
            .and_then(|output| String::from_utf8(output.stdout).ok())
            .and_then(|value| value.trim().parse::<u32>().ok())
            .map(|uid| uid == 0)
            .unwrap_or(false)
    }
}
