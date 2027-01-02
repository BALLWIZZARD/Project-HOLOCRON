use crate::engines::redaction::RedactionEngine;
use crate::models::evidence::{CustodyAction, CustodyEntry, EvidenceCategory, EvidenceItem};
use crate::models::redaction::{
    ApplyImageRedactionResponse, ImageRedactionRect, PIIDetectionResult, RedactionLocation,
    RedactionRecord, RedactionRule,
};
use crate::storage::filesystem::FilesystemStorage;
use crate::storage::sqlite::SqliteStorage;
use crate::utils::paths::{get_content_address_path, get_evidence_dir};
use base64::{engine::general_purpose, Engine as _};
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub async fn detect_pii(
    evidence_id: String,
    storage: State<'_, Arc<SqliteStorage>>,
    redaction_engine: State<'_, Arc<RedactionEngine>>,
) -> Result<PIIDetectionResult, String> {
    let evidence = storage
        .get_evidence(&evidence_id)
        .map_err(|e| e.to_string())?
        .ok_or("Evidence not found")?;
    let path = std::path::PathBuf::from(&evidence.stored_path);

    let text =
        if evidence.mime_type.starts_with("text/") || evidence.mime_type == "application/json" {
            std::fs::read_to_string(&path).map_err(|e| e.to_string())?
        } else {
            String::new()
        };

    let rules = storage.get_redaction_rules().map_err(|e| e.to_string())?;
    let mut result = redaction_engine.detect_pii(&text, &evidence.mime_type, &rules);
    result.evidence_id = evidence_id;

    Ok(result)
}

#[tauri::command]
pub async fn apply_redaction(
    evidence_id: String,
    rule_ids: Vec<String>,
    applied_by: String,
    storage: State<'_, Arc<SqliteStorage>>,
    redaction_engine: State<'_, Arc<RedactionEngine>>,
) -> Result<Vec<RedactionRecord>, String> {
    let evidence = storage
        .get_evidence(&evidence_id)
        .map_err(|e| e.to_string())?
        .ok_or("Evidence not found")?;
    let path = std::path::PathBuf::from(&evidence.stored_path);

    let text =
        if evidence.mime_type.starts_with("text/") || evidence.mime_type == "application/json" {
            std::fs::read_to_string(&path).map_err(|e| e.to_string())?
        } else {
            return Err("Redaction only supported for text files".to_string());
        };

    let all_rules = storage.get_redaction_rules().map_err(|e| e.to_string())?;
    let rules: Vec<_> = all_rules
        .into_iter()
        .filter(|r| rule_ids.contains(&r.id))
        .collect();

    let detections = redaction_engine.detect_pii(&text, &evidence.mime_type, &rules);
    let (redacted_text, locations) =
        redaction_engine.apply_redaction(&text, &detections.detections, &rules);

    // Compute hashes
    let original_hash = crate::engines::hashing::HashingEngine::new()
        .compute_hash_bytes(text.as_bytes(), crate::models::hash::HashAlgorithm::Blake3)
        .map_err(|e| e.to_string())?;
    let redacted_hash = crate::engines::hashing::HashingEngine::new()
        .compute_hash_bytes(redacted_text.as_bytes(), crate::models::hash::HashAlgorithm::Blake3)
        .map_err(|e| e.to_string())?;

    // Write redacted file
    std::fs::write(&path, redacted_text).map_err(|e| e.to_string())?;

    let mut records = Vec::new();
    for detection in detections.detections {
        if let Some(rule) = rules.iter().find(|r| r.id == detection.rule_id) {
            let record = RedactionRecord::new(
                evidence_id.clone(),
                rule.id.clone(),
                applied_by.clone(),
                locations.clone(),
                original_hash.clone(),
                redacted_hash.clone(),
                rule.action == crate::models::redaction::RedactionAction::Replace,
                None,
            );
            storage.add_redaction(&record).map_err(|e| e.to_string())?;
            records.push(record);
        }
    }

    Ok(records)
}

#[tauri::command]
pub async fn preview_redaction(
    evidence_id: String,
    storage: State<'_, Arc<SqliteStorage>>,
    redaction_engine: State<'_, Arc<RedactionEngine>>,
) -> Result<String, String> {
    let evidence = storage
        .get_evidence(&evidence_id)
        .map_err(|e| e.to_string())?
        .ok_or("Evidence not found")?;
    let path = std::path::PathBuf::from(&evidence.stored_path);

    let text =
        if evidence.mime_type.starts_with("text/") || evidence.mime_type == "application/json" {
            std::fs::read_to_string(&path).map_err(|e| e.to_string())?
        } else {
            return Err("Preview only supported for text files".to_string());
        };

    let rules = storage.get_redaction_rules().map_err(|e| e.to_string())?;
    let preview = redaction_engine.preview_redaction(&text, &rules);
    Ok(preview)
}

#[tauri::command]
pub async fn get_redaction_rules(
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<Vec<RedactionRule>, String> {
    storage.get_redaction_rules().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn create_redaction_rule(
    rule: RedactionRule,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<RedactionRule, String> {
    storage
        .create_redaction_rule(&rule)
        .map_err(|e| e.to_string())?;
    Ok(rule)
}

#[tauri::command]
pub async fn update_redaction_rule(
    rule: RedactionRule,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<RedactionRule, String> {
    storage
        .create_redaction_rule(&rule)
        .map_err(|e| e.to_string())?;
    Ok(rule)
}

#[tauri::command]
pub async fn delete_redaction_rule(
    _id: String,
    _storage: State<'_, Arc<SqliteStorage>>,
) -> Result<(), String> {
    // Would need to implement delete
    Ok(())
}

#[tauri::command]
pub async fn get_redaction_log(
    evidence_id: String,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<Vec<RedactionRecord>, String> {
    storage
        .get_redactions(&evidence_id)
        .map_err(|e| e.to_string())
}

/// Export a canvas-redacted image as NEW evidence. The original evidence file
/// is only read (for its hash) and is never modified — the redacted bytes are
/// stored at a new content-addressed path and recorded with a RedactionRecord
/// audit entry. All rendering happens locally on the client canvas; this
/// command only persists bytes + audit metadata (no cloud, no network).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn apply_image_redaction(
    evidence_id: Option<String>,
    project_id: String,
    file_name: String,
    mime_type: String,
    base64_data: String,
    original_base64: Option<String>,
    rects: Vec<ImageRedactionRect>,
    applied_by: String,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<ApplyImageRedactionResponse, String> {
    if !mime_type.starts_with("image/") {
        return Err(
            "Only image evidence can be exported from the Privacy Redaction Studio".to_string()
        );
    }
    let normalized: Vec<ImageRedactionRect> = rects
        .iter()
        .map(|r| r.normalized())
        .filter(|r| r.width > 0.0 && r.height > 0.0)
        .collect();
    if normalized.is_empty() {
        return Err("Draw at least one redaction rectangle before exporting".to_string());
    }

    let redacted_bytes = general_purpose::STANDARD
        .decode(&base64_data)
        .map_err(|e| e.to_string())?;

    let hashing = crate::engines::hashing::HashingEngine::new();
    let redacted_hash = hashing
        .compute_hash_bytes(&redacted_bytes, crate::models::hash::HashAlgorithm::Blake3)
        .map_err(|e| e.to_string())?;

    // Original hash: authoritative file bytes when redacting existing evidence;
    // otherwise the locally rendered original supplied by the client.
    let (original_hash, source_name, source_tags) = if let Some(id) = &evidence_id {
        let original = storage
            .get_evidence(id)
            .map_err(|e| e.to_string())?
            .ok_or("Evidence not found")?;
        let bytes = std::fs::read(&original.stored_path).map_err(|e| e.to_string())?;
        let hash = hashing
            .compute_hash_bytes(&bytes, crate::models::hash::HashAlgorithm::Blake3)
            .map_err(|e| e.to_string())?;
        (hash, original.name.clone(), original.tags.clone())
    } else {
        let original_b64 =
            original_base64.ok_or("Original image data is required for local-file exports")?;
        let bytes = general_purpose::STANDARD
            .decode(&original_b64)
            .map_err(|e| e.to_string())?;
        let hash = hashing
            .compute_hash_bytes(&bytes, crate::models::hash::HashAlgorithm::Blake3)
            .map_err(|e| e.to_string())?;
        (hash, file_name.clone(), Vec::<String>::new())
    };

    // Store redacted bytes at a NEW content-addressed path (original untouched).
    let evidence_dir = get_evidence_dir().ok_or("Failed to get evidence directory")?;
    let fs_storage = FilesystemStorage::new(evidence_dir.clone()).map_err(|e| e.to_string())?;
    let content_hash = fs_storage
        .compute_content_address_bytes(&redacted_bytes)
        .map_err(|e| e.to_string())?;
    let stored_path = get_content_address_path(&evidence_dir, &content_hash);
    if !stored_path.exists() {
        std::fs::create_dir_all(stored_path.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(&stored_path, &redacted_bytes).map_err(|e| e.to_string())?;
    }

    let safe_name = std::path::Path::new(&file_name)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "redacted-image.png".to_string());

    let mut evidence = EvidenceItem::new(
        project_id.clone(),
        safe_name.clone(),
        source_name.clone(),
        stored_path.to_string_lossy().to_string(),
        mime_type.clone(),
        redacted_bytes.len() as u64,
    );
    evidence.category = EvidenceCategory::Image;
    evidence.tags = source_tags;
    evidence
        .metadata
        .custom
        .insert("redaction_tool".into(), serde_json::json!("privacy-redaction-studio"));
    evidence
        .metadata
        .custom
        .insert("redacted_from_evidence_id".into(), serde_json::json!(evidence_id));
    evidence
        .metadata
        .custom
        .insert("redacted_from_name".into(), serde_json::json!(source_name));
    evidence.metadata.custom.insert(
        "redaction_rects".into(),
        serde_json::to_value(&normalized).map_err(|e| e.to_string())?,
    );

    // Auto-hash like other imports when the project asks for it.
    if let Ok(Some(project)) = storage.get_project(&project_id) {
        if project.settings.auto_hash_on_import {
            let algo = project
                .settings
                .default_hash_algorithm
                .parse::<crate::models::hash::HashAlgorithm>()
                .unwrap_or(crate::models::hash::HashAlgorithm::Blake3);
            let digest = hashing
                .compute_hash_bytes(&redacted_bytes, algo)
                .map_err(|e| e.to_string())?;
            let rec = crate::models::hash::HashRecord::new(
                evidence.id.clone(),
                algo,
                digest,
                "privacy-redaction-studio".to_string(),
            );
            storage.add_hash_record(&rec).map_err(|e| e.to_string())?;
            evidence.hash_records.push(rec);
        }
    }

    storage
        .create_evidence(&evidence)
        .map_err(|e| e.to_string())?;

    // Custody: seeded Created entry plus an explicit export note.
    for entry in evidence.chain_of_custody.clone() {
        let _ = storage.add_custody_entry(&evidence.id, &entry);
    }
    let export_entry = CustodyEntry {
        id: uuid::Uuid::now_v7().to_string(),
        timestamp: chrono::Utc::now(),
        actor: applied_by.clone(),
        action: CustodyAction::Exported,
        location: None,
        notes: Some(format!(
            "Redacted export from Privacy Redaction Studio ({} rectangle(s)); original evidence preserved unchanged.",
            normalized.len()
        )),
        signature: None,
    };
    let _ = storage.add_custody_entry(&evidence.id, &export_entry);

    let locations: Vec<RedactionLocation> = normalized
        .iter()
        .map(|r| RedactionLocation {
            page: None,
            x: Some(r.x),
            y: Some(r.y),
            width: Some(r.width),
            height: Some(r.height),
            offset: None,
            length: None,
            metadata_key: Some(format!("{:?}", r.mode)),
        })
        .collect();
    let record = RedactionRecord::new(
        evidence.id.clone(),
        "manual-image-studio".to_string(),
        applied_by,
        locations,
        original_hash.clone(),
        redacted_hash.clone(),
        false,
        None,
    );
    storage.add_redaction(&record).map_err(|e| e.to_string())?;

    Ok(ApplyImageRedactionResponse {
        evidence,
        redaction_id: record.id,
        original_hash,
        redacted_hash,
        rect_count: normalized.len(),
    })
}
