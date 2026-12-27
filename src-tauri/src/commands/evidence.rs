use crate::engines::hashing::HashingEngine;
use crate::models::evidence::{
    CustodyAction, CustodyEntry, EvidenceCategory, EvidenceItem, EvidenceMetadata,
};
use crate::models::hash::HashAlgorithm;
use crate::models::project::Project;
use crate::models::*;
use crate::storage::filesystem::FilesystemStorage;
use crate::storage::sqlite::SqliteStorage;
use crate::utils::paths::get_evidence_dir;
use base64::{engine::general_purpose, Engine as _};
use infer;
use mime_guess::from_path;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::State;
use walkdir::WalkDir;

#[tauri::command]
pub async fn list_evidence(
    project_id: String,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<Vec<EvidenceItem>, String> {
    storage
        .list_evidence(&project_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_evidence(
    id: String,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<Option<EvidenceItem>, String> {
    storage.get_evidence(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_evidence(
    project_id: String,
    paths: Vec<String>,
    storage: State<'_, Arc<SqliteStorage>>,
    hashing_engine: State<'_, Arc<HashingEngine>>,
) -> Result<Vec<EvidenceItem>, String> {
    let evidence_dir = get_evidence_dir().ok_or("Failed to get evidence directory")?;
    let fs_storage = FilesystemStorage::new(evidence_dir).map_err(|e| e.to_string())?;

    let mut added = Vec::new();

    for path_str in paths {
        let path = PathBuf::from(&path_str);

        if path.is_dir() {
            for entry in WalkDir::new(&path).into_iter().filter_map(|e| e.ok()) {
                if entry.file_type().is_file() {
                    if let Ok(evidence) = add_single_file(
                        entry.path(),
                        &project_id,
                        &storage,
                        &fs_storage,
                        &hashing_engine,
                    )
                    .await
                    {
                        added.push(evidence);
                    }
                }
            }
        } else if path.is_file() {
            if let Ok(evidence) =
                add_single_file(&path, &project_id, &storage, &fs_storage, &hashing_engine).await
            {
                added.push(evidence);
            }
        }
    }

    Ok(added)
}

async fn add_single_file(
    path: &std::path::Path,
    project_id: &str,
    storage: &Arc<SqliteStorage>,
    fs_storage: &FilesystemStorage,
    hashing_engine: &Arc<HashingEngine>,
) -> Result<EvidenceItem, String> {
    let metadata = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let mime_type = from_path(path).first_or_octet_stream().to_string();
    let size = metadata.len();
    let file_name = path
        .file_name()
        .ok_or_else(|| format!("Invalid file path: missing file name in {}", path.display()))?
        .to_string_lossy()
        .to_string();

    // Compute content address
    let hash = fs_storage
        .compute_content_address(path)
        .map_err(|e| e.to_string())?;
    let stored_path = fs_storage.get_evidence_path(&hash);

    // Store file if not already stored
    if !stored_path.exists() {
        fs_storage
            .store_evidence(
                &EvidenceItem::new(
                    project_id.to_string(),
                    file_name.clone(),
                    path.to_string_lossy().to_string(),
                    "".to_string(),
                    mime_type.clone(),
                    size,
                ),
                path,
            )
            .map_err(|e| e.to_string())?;
    }

    // Create evidence item
    let mut evidence = EvidenceItem::new(
        project_id.to_string(),
        file_name.clone(),
        path.to_string_lossy().to_string(),
        stored_path.to_string_lossy().to_string(),
        mime_type,
        size,
    );

    // Set category based on MIME type
    evidence.category = categorize_mime_type(&evidence.mime_type);

    // Extract metadata
    evidence.metadata = extract_metadata_inner(path, &evidence.mime_type).await?;

    // Auto-hash if enabled
    let project = storage
        .get_project(project_id)
        .map_err(|e| e.to_string())?
        .ok_or("Project not found")?;
    if project.settings.auto_hash_on_import {
        let default_algo = project
            .settings
            .default_hash_algorithm
            .parse::<HashAlgorithm>()
            .unwrap_or(HashAlgorithm::Blake3);
        let hash_record = hashing_engine
            .compute_hash(path, default_algo)
            .map_err(|e| e.to_string())?;
        let mut hash_record = hash_record;
        hash_record.evidence_id = evidence.id.clone();
        evidence.hash_records.push(hash_record.clone());
        storage
            .add_hash_record(&hash_record)
            .map_err(|e| e.to_string())?;
    }

    // Save to database
    storage
        .create_evidence(&evidence)
        .map_err(|e| e.to_string())?;

    Ok(evidence)
}

fn categorize_mime_type(mime: &str) -> EvidenceCategory {
    if mime.starts_with("image/") {
        EvidenceCategory::Image
    } else if mime.starts_with("video/") {
        EvidenceCategory::Video
    } else if mime.starts_with("audio/") {
        EvidenceCategory::Audio
    } else if mime.starts_with("application/pdf")
        || mime.starts_with("application/msword")
        || mime.starts_with("application/vnd.openxmlformats")
    {
        EvidenceCategory::Document
    } else if mime.starts_with("application/zip")
        || mime.starts_with("application/x-tar")
        || mime.starts_with("application/gzip")
    {
        EvidenceCategory::Archive
    } else if mime.starts_with("application/x-sqlite") || mime.starts_with("application/vnd.sqlite")
    {
        EvidenceCategory::Database
    } else if mime.starts_with("text/") || mime == "application/json" || mime == "application/xml" {
        EvidenceCategory::Document
    } else {
        EvidenceCategory::Other
    }
}

async fn extract_metadata_inner(
    path: &std::path::Path,
    mime_type: &str,
) -> Result<EvidenceMetadata, String> {
    let mut metadata = EvidenceMetadata {
        filesystem: None,
        exif: None,
        document: None,
        custom: std::collections::HashMap::new(),
    };

    // Filesystem metadata
    if let Ok(fs_meta) = std::fs::metadata(path) {
        metadata.filesystem = Some(crate::models::evidence::FilesystemMetadata {
            permissions: format!("{:?}", fs_meta.permissions()),
            owner: "unknown".to_string(),
            inode: None,
        });
    }

    // EXIF for images (pure-Rust JPEG APP1/TIFF parser — no native libexif)
    if mime_type.starts_with("image/") {
        if let Ok(bytes) = std::fs::read(path) {
            if let Some(exif_map) = parse_jpeg_exif(&bytes) {
                metadata.exif = Some(exif_map);
            }
        }
    }

    // Document properties for PDFs
    if mime_type == "application/pdf" {
        if let Ok(doc_info) = pdf_extract::extract_text(path) {
            metadata.document = Some(crate::models::evidence::DocumentMetadata {
                author: None,
                title: None,
                subject: None,
                keywords: None,
                creator_tool: None,
                created_date: None,
                modified_date: None,
                page_count: None,
            });
        }
    }

    Ok(metadata)
}

#[tauri::command]
pub async fn remove_evidence(
    id: String,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<(), String> {
    // Get evidence first to delete file
    if let Some(evidence) = storage.get_evidence(&id).map_err(|e| e.to_string())? {
        let evidence_dir = get_evidence_dir().ok_or("Failed to get evidence directory")?;
        let fs_storage = FilesystemStorage::new(evidence_dir).map_err(|e| e.to_string())?;

        // Compute hash from stored path
        let hash = evidence.stored_path.split('/').last().unwrap_or("");
        if !hash.is_empty() {
            fs_storage
                .delete_evidence(hash)
                .map_err(|e| e.to_string())?;
        }
    }

    storage.delete_evidence(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_evidence_metadata(
    id: String,
    metadata: EvidenceMetadata,
    tags: Vec<String>,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<(), String> {
    let mut evidence = storage
        .get_evidence(&id)
        .map_err(|e| e.to_string())?
        .ok_or("Evidence not found")?;
    evidence.metadata = metadata;
    evidence.tags = tags;
    evidence.modified_at = chrono::Utc::now();
    storage
        .update_evidence(&evidence)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_evidence_preview(
    id: String,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<Option<String>, String> {
    let evidence = storage
        .get_evidence(&id)
        .map_err(|e| e.to_string())?
        .ok_or("Evidence not found")?;

    // Return base64 preview for images, text content for text files
    if evidence.mime_type.starts_with("image/") {
        let bytes = std::fs::read(&evidence.stored_path).map_err(|e| e.to_string())?;
        let encoded = base64::encode(&bytes);
        Ok(Some(format!("data:{};base64,{}", evidence.mime_type, encoded)))
    } else if evidence.mime_type.starts_with("text/") || evidence.mime_type == "application/json" {
        let content = std::fs::read_to_string(&evidence.stored_path).map_err(|e| e.to_string())?;
        Ok(Some(content))
    } else {
        Ok(None)
    }
}

#[tauri::command]
pub async fn extract_metadata(
    id: String,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<EvidenceMetadata, String> {
    let evidence = storage
        .get_evidence(&id)
        .map_err(|e| e.to_string())?
        .ok_or("Evidence not found")?;
    let path = std::path::PathBuf::from(&evidence.stored_path);
    extract_metadata_inner(&path, &evidence.mime_type).await
}

// Project commands
#[tauri::command]
pub async fn create_project(
    name: String,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<Project, String> {
    let project = Project::new(name);
    storage
        .create_project(&project)
        .map_err(|e| e.to_string())?;
    Ok(project)
}

#[tauri::command]
pub async fn get_project(
    id: String,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<Option<Project>, String> {
    storage.get_project(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_projects(storage: State<'_, Arc<SqliteStorage>>) -> Result<Vec<Project>, String> {
    storage.list_projects().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_project(
    id: String,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<(), String> {
    storage.delete_project(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_active_project(
    id: String,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<(), String> {
    storage.set_active_project(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_active_project(
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<Option<Project>, String> {
    let project_id = storage.get_active_project().map_err(|e| e.to_string())?;
    if let Some(id) = project_id {
        storage.get_project(&id).map_err(|e| e.to_string())
    } else {
        Ok(None)
    }
}

#[tauri::command]
pub async fn add_evidence_from_base64(
    project_id: String,
    file_name: String,
    mime_type: String,
    base64_data: String,
    storage: State<'_, Arc<SqliteStorage>>,
    hashing_engine: State<'_, Arc<HashingEngine>>,
) -> Result<EvidenceItem, String> {
    let evidence_dir = get_evidence_dir().ok_or("Failed to get evidence directory")?;
    let fs_storage = FilesystemStorage::new(evidence_dir).map_err(|e| e.to_string())?;

    // Decode base64 data
    let bytes = general_purpose::STANDARD
        .decode(&base64_data)
        .map_err(|e| e.to_string())?;
    let size = bytes.len() as u64;

    // Compute content address
    let hash = fs_storage
        .compute_content_address_bytes(&bytes)
        .map_err(|e| e.to_string())?;
    let stored_path = fs_storage.get_evidence_path(&hash);

    // Store file if not already stored
    if !stored_path.exists() {
        let parent = stored_path.parent().ok_or_else(|| {
            format!("Invalid stored path: missing parent directory in {}", stored_path.display())
        })?;
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        std::fs::write(&stored_path, &bytes).map_err(|e| e.to_string())?;
    }

    // Create evidence item
    let mut evidence = EvidenceItem::new(
        project_id.clone(),
        file_name.clone(),
        file_name.clone(),
        stored_path.to_string_lossy().to_string(),
        mime_type.clone(),
        size,
    );

    // Set category based on MIME type
    evidence.category = categorize_mime_type(&mime_type);

    // Extract metadata from bytes
    evidence.metadata = extract_metadata_from_bytes(&bytes, &mime_type).await?;

    // Auto-hash if enabled
    let project = storage
        .get_project(&project_id)
        .map_err(|e| e.to_string())?
        .ok_or("Project not found")?;
    if project.settings.auto_hash_on_import {
        let default_algo = project
            .settings
            .default_hash_algorithm
            .parse::<HashAlgorithm>()
            .unwrap_or(HashAlgorithm::Blake3);
        let digest = hashing_engine
            .compute_hash_bytes(&bytes, default_algo)
            .map_err(|e| e.to_string())?;
        let hash_record = crate::models::hash::HashRecord::new(
            evidence.id.clone(),
            default_algo,
            digest,
            "system".to_string(),
        );
        evidence.hash_records.push(hash_record.clone());
        storage
            .add_hash_record(&hash_record)
            .map_err(|e| e.to_string())?;
    }

    // Save to database
    storage
        .create_evidence(&evidence)
        .map_err(|e| e.to_string())?;

    Ok(evidence)
}

/// Minimal pure-Rust JPEG EXIF reader: finds the APP1 `Exif\0\0` segment,
/// walks IFD0 and the ExifIFD, and returns ASCII tags (dates/make/model)
/// keyed by tag name. Returns None for non-JPEG files or unparseable data.
fn parse_jpeg_exif(bytes: &[u8]) -> Option<std::collections::HashMap<String, serde_json::Value>> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut pos = 2usize;
    let mut tiff: Option<&[u8]> = None;
    while pos + 4 <= bytes.len() {
        if bytes[pos] != 0xFF {
            break;
        }
        let marker = bytes[pos + 1];
        if marker == 0xDA || marker == 0xD9 {
            break; // SOS / EOI — metadata segments are before image data
        }
        let len = u16::from_be_bytes([bytes[pos + 2], bytes[pos + 3]]) as usize;
        if len < 2 || pos + 2 + len > bytes.len() {
            break;
        }
        let seg = &bytes[pos + 4..pos + 2 + len];
        if marker == 0xE1 && seg.len() >= 6 && &seg[0..6] == b"Exif\0\0" {
            tiff = Some(&seg[6..]);
            break;
        }
        pos += 2 + len;
    }
    let tiff = tiff?;
    let le = match tiff.get(0..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let u16_at = |b: &[u8], o: usize| -> Option<u16> {
        let s = b.get(o..o + 2)?;
        Some(if le {
            u16::from_le_bytes([s[0], s[1]])
        } else {
            u16::from_be_bytes([s[0], s[1]])
        })
    };
    let u32_at = |b: &[u8], o: usize| -> Option<u32> {
        let s = b.get(o..o + 4)?;
        Some(if le {
            u32::from_le_bytes([s[0], s[1], s[2], s[3]])
        } else {
            u32::from_be_bytes([s[0], s[1], s[2], s[3]])
        })
    };
    if u16_at(tiff, 2)? != 42 {
        return None;
    }
    let type_sizes = |ty: u16| -> usize {
        match ty {
            1 | 2 | 6 | 7 => 1,
            3 | 8 => 2,
            4 | 9 | 11 => 4,
            5 | 10 | 12 => 8,
            _ => 0,
        }
    };
    let names: std::collections::HashMap<u16, &str> = [
        (271, "Make"),
        (272, "Model"),
        (306, "DateTime"),
        (36867, "DateTimeOriginal"),
        (36868, "DateTimeDigitized"),
        (36880, "OffsetTimeOriginal"),
    ]
    .into_iter()
    .collect();
    let mut out: std::collections::HashMap<String, serde_json::Value> =
        std::collections::HashMap::new();
    let read_ifd = |ifd_off: usize,
                    out: &mut std::collections::HashMap<String, serde_json::Value>|
     -> Option<Option<usize>> {
        let count = u16_at(tiff, ifd_off)? as usize;
        let mut exif_ifd: Option<usize> = None;
        for i in 0..count {
            let e = ifd_off + 2 + i * 12;
            let tag = u16_at(tiff, e)?;
            let ty = u16_at(tiff, e + 2)?;
            let n = u32_at(tiff, e + 4)? as usize;
            if tag == 34665 {
                exif_ifd = Some(u32_at(tiff, e + 8)? as usize);
                continue;
            }
            if ty != 2 {
                continue; // ASCII only — dates and make/model are ASCII in EXIF
            }
            let total = type_sizes(ty) * n;
            let val_off = if total <= 4 {
                e + 8
            } else {
                u32_at(tiff, e + 8)? as usize
            };
            if let Some(raw) = tiff.get(val_off..val_off + total) {
                let s = String::from_utf8_lossy(raw)
                    .trim_end_matches('\0')
                    .trim()
                    .to_string();
                if let Some(name) = names.get(&tag) {
                    out.insert(name.to_string(), serde_json::Value::String(s));
                }
            }
        }
        Some(exif_ifd)
    };
    let ifd0 = u32_at(tiff, 4)? as usize;
    if let Some(Some(exif_off)) = read_ifd(ifd0, &mut out) {
        let _ = read_ifd(exif_off, &mut out);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

async fn extract_metadata_from_bytes(
    bytes: &[u8],
    mime_type: &str,
) -> Result<EvidenceMetadata, String> {
    let mut metadata = EvidenceMetadata {
        filesystem: None,
        exif: None,
        document: None,
        custom: std::collections::HashMap::new(),
    };

    // Filesystem metadata
    metadata.filesystem = Some(crate::models::evidence::FilesystemMetadata {
        permissions: "rw-r--r--".to_string(),
        owner: "user".to_string(),
        inode: None,
    });

    // EXIF for images
    if mime_type.starts_with("image/") {
        if let Some(exif_map) = parse_jpeg_exif(bytes) {
            metadata.exif = Some(exif_map);
        }
    }

    // Document properties for PDFs
    if mime_type == "application/pdf" {
        // Write bytes to temp file for pdf-extract
        let temp_path =
            std::env::temp_dir().join(format!("pdf_extract_{}.pdf", uuid::Uuid::new_v4()));
        if std::fs::write(&temp_path, bytes).is_ok() {
            if let Ok(doc_info) = pdf_extract::extract_text(&temp_path) {
                metadata.document = Some(crate::models::evidence::DocumentMetadata {
                    author: None,
                    title: None,
                    subject: None,
                    keywords: None,
                    creator_tool: None,
                    created_date: None,
                    modified_date: None,
                    page_count: None,
                });
            }
            let _ = std::fs::remove_file(&temp_path);
        }
    }

    Ok(metadata)
}

#[tauri::command]
pub async fn add_evidence_note(
    evidence_id: String,
    note: String,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<(), String> {
    let mut evidence = storage
        .get_evidence(&evidence_id)
        .map_err(|e| e.to_string())?
        .ok_or("Evidence not found")?;

    let custody_entry = crate::models::evidence::CustodyEntry {
        id: uuid::Uuid::now_v7().to_string(),
        timestamp: chrono::Utc::now(),
        actor: "user".to_string(),
        action: crate::models::evidence::CustodyAction::Analyzed,
        location: None,
        notes: Some(note),
        signature: None,
    };

    evidence.chain_of_custody.push(custody_entry);
    evidence.modified_at = chrono::Utc::now();
    storage
        .update_evidence(&evidence)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn compute_hash_for_evidence(
    evidence_id: String,
    algorithm: String,
    storage: State<'_, Arc<SqliteStorage>>,
    hashing_engine: State<'_, Arc<HashingEngine>>,
) -> Result<HashRecord, String> {
    let evidence = storage
        .get_evidence(&evidence_id)
        .map_err(|e| e.to_string())?
        .ok_or("Evidence not found")?;
    let path = std::path::PathBuf::from(&evidence.stored_path);

    let algo = algorithm
        .parse::<HashAlgorithm>()
        .map_err(|e| e.to_string())?;
    let mut hash_record = hashing_engine
        .compute_hash(&path, algo)
        .map_err(|e| e.to_string())?;
    hash_record.evidence_id = evidence_id.clone();

    storage
        .add_hash_record(&hash_record)
        .map_err(|e| e.to_string())?;

    // Update evidence with new hash
    let mut evidence = evidence;
    evidence.hash_records.push(hash_record.clone());
    storage
        .update_evidence(&evidence)
        .map_err(|e| e.to_string())?;

    Ok(hash_record)
}
