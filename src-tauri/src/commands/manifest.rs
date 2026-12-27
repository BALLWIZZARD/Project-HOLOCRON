use crate::engines::manifest::ManifestEngine;
use crate::models::evidence::{CustodyEntry, EvidenceMetadata};
use crate::models::hash::HashRecord;
use crate::models::manifest::{Manifest, ManifestEntry, ManifestFormat};
use crate::models::signature::SignatureRecord;
use crate::storage::sqlite::SqliteStorage;
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub async fn create_manifest(
    project_id: String,
    name: String,
    format: String,
    created_by: String,
    storage: State<'_, Arc<SqliteStorage>>,
    manifest_engine: State<'_, Arc<ManifestEngine>>,
) -> Result<Manifest, String> {
    let fmt = format
        .parse::<ManifestFormat>()
        .map_err(|e| e.to_string())?;
    let manifest = manifest_engine.create_manifest(project_id, name, created_by, fmt);
    storage
        .create_manifest(&manifest)
        .map_err(|e| e.to_string())?;
    Ok(manifest)
}

#[tauri::command]
pub async fn get_manifest(
    id: String,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<Option<Manifest>, String> {
    storage.get_manifest(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_manifests(
    project_id: String,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<Vec<Manifest>, String> {
    storage
        .list_manifests(&project_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_manifest(
    manifest: Manifest,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<(), String> {
    storage
        .create_manifest(&manifest)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_manifest(
    id: String,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<(), String> {
    // Would need to add delete to storage
    Ok(())
}

#[tauri::command]
pub async fn export_manifest(
    id: String,
    format: String,
    storage: State<'_, Arc<SqliteStorage>>,
    manifest_engine: State<'_, Arc<ManifestEngine>>,
) -> Result<String, String> {
    let manifest = storage
        .get_manifest(&id)
        .map_err(|e| e.to_string())?
        .ok_or("Manifest not found")?;
    let fmt = format
        .parse::<ManifestFormat>()
        .map_err(|e| e.to_string())?;
    manifest_engine
        .export_manifest(&manifest, fmt)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn import_manifest(
    data: String,
    format: String,
    storage: State<'_, Arc<SqliteStorage>>,
    manifest_engine: State<'_, Arc<ManifestEngine>>,
) -> Result<Manifest, String> {
    let fmt = format
        .parse::<ManifestFormat>()
        .map_err(|e| e.to_string())?;
    let manifest = manifest_engine
        .import_manifest(&data, fmt)
        .map_err(|e| e.to_string())?;
    storage
        .create_manifest(&manifest)
        .map_err(|e| e.to_string())?;
    Ok(manifest)
}

#[tauri::command]
pub async fn get_manifest_formats() -> Result<Vec<String>, String> {
    let engine = ManifestEngine::new();
    Ok(engine
        .get_supported_formats()
        .into_iter()
        .map(|f| format!("{:?}", f))
        .collect())
}
