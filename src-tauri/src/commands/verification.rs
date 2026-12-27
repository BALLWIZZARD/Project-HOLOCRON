use crate::engines::verification::{ProjectVerificationReport, VerificationEngine};
use crate::models::evidence::EvidenceItem;
use crate::storage::sqlite::SqliteStorage;
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub async fn verify_evidence(
    evidence_id: String,
    storage: State<'_, Arc<SqliteStorage>>,
    verification_engine: State<'_, Arc<VerificationEngine>>,
) -> Result<crate::engines::verification::ProjectVerificationReport, String> {
    let evidence = storage
        .get_evidence(&evidence_id)
        .map_err(|e| e.to_string())?
        .ok_or("Evidence not found")?;

    let report = verification_engine.verify_project_integrity(&evidence.project_id, &storage);
    Ok(report)
}

#[tauri::command]
pub async fn verify_manifest(
    manifest_id: String,
    storage: State<'_, Arc<SqliteStorage>>,
    verification_engine: State<'_, Arc<VerificationEngine>>,
) -> Result<crate::models::manifest::ManifestValidationResult, String> {
    let manifest = storage
        .get_manifest(&manifest_id)
        .map_err(|e| e.to_string())?
        .ok_or("Manifest not found")?;
    let result = verification_engine.verify_manifest(&manifest);
    Ok(result)
}

#[tauri::command]
pub async fn verify_project(
    project_id: String,
    storage: State<'_, Arc<SqliteStorage>>,
    verification_engine: State<'_, Arc<VerificationEngine>>,
) -> Result<ProjectVerificationReport, String> {
    let report = verification_engine.verify_project_integrity(&project_id, &storage);
    Ok(report)
}

#[tauri::command]
pub async fn get_verification_report(
    project_id: String,
    storage: State<'_, Arc<SqliteStorage>>,
    verification_engine: State<'_, Arc<VerificationEngine>>,
) -> Result<ProjectVerificationReport, String> {
    let report = verification_engine.verify_project_integrity(&project_id, &storage);
    Ok(report)
}

#[tauri::command]
pub async fn list_trust_anchors(
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<Vec<String>, String> {
    storage.get_trust_anchors().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_trust_anchor(
    key_id: String,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<(), String> {
    if key_id.trim().is_empty() {
        return Err("Key ID must not be empty".to_string());
    }
    storage
        .get_key(&key_id)
        .map_err(|e| e.to_string())?
        .ok_or("Key not found")?;
    let mut anchors = storage.get_trust_anchors().map_err(|e| e.to_string())?;
    if !anchors.contains(&key_id) {
        anchors.push(key_id);
        storage
            .set_trust_anchors(&anchors)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn remove_trust_anchor(
    key_id: String,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<(), String> {
    let mut anchors = storage.get_trust_anchors().map_err(|e| e.to_string())?;
    anchors.retain(|a| a != &key_id);
    storage
        .set_trust_anchors(&anchors)
        .map_err(|e| e.to_string())?;
    Ok(())
}
