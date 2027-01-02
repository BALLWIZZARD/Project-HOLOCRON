use crate::crypto::keys::KeyManager;
use crate::engines::seal::SealEngine;
use crate::models::seal::{
    CreateSealRequest, CreateSealResponse, SealVerificationInput, VerificationResult,
};
use crate::storage::sqlite::SqliteStorage;
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub async fn create_seal(
    request: CreateSealRequest,
    key_manager: State<'_, Arc<KeyManager>>,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<CreateSealResponse, String> {
    let seal_engine = SealEngine::new(key_manager.inner().clone(), storage.inner().clone());
    seal_engine.create_seal(request).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn verify_seal(
    input: SealVerificationInput,
    key_manager: State<'_, Arc<KeyManager>>,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<VerificationResult, String> {
    let seal_engine = SealEngine::new(key_manager.inner().clone(), storage.inner().clone());
    seal_engine.verify_seal(input).map_err(|e| e.to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn export_sealed_dossier(
    project_id: String,
    manifest_id: String,
    output_path: String,
    mode: String,
    passphrase: Option<String>,
    sealed_by: String,
    key_manager: State<'_, Arc<KeyManager>>,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<String, String> {
    let request = CreateSealRequest {
        project_id,
        manifest_id,
        mode: mode
            .parse::<crate::models::seal::SealMode>()
            .map_err(|e| e.to_string())?,
        passphrase,
        sealed_by,
    };

    let seal_engine = SealEngine::new(key_manager.inner().clone(), storage.inner().clone());
    let response = seal_engine
        .create_seal(request)
        .map_err(|e| e.to_string())?;

    std::fs::write(&output_path, &response.sealed_manifest_json).map_err(|e| e.to_string())?;

    Ok(output_path)
}

#[tauri::command]
pub async fn verify_sealed_dossier(
    manifest_path: String,
    evidence_dir: String,
    passphrase: Option<String>,
    key_manager: State<'_, Arc<KeyManager>>,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<VerificationResult, String> {
    let manifest_json = std::fs::read_to_string(&manifest_path).map_err(|e| e.to_string())?;

    let mut evidence_files = Vec::new();
    let sealed: crate::models::seal::SealedDossier =
        serde_json::from_str(&manifest_json).map_err(|e| e.to_string())?;
    let entries = sealed.evidence_index;

    for entry in entries {
        let file_path = std::path::Path::new(&evidence_dir).join(&entry.name);
        if file_path.exists() {
            let data = std::fs::read(&file_path).map_err(|e| e.to_string())?;
            evidence_files.push(crate::models::seal::EvidenceFileInput {
                evidence_id: entry.evidence_id,
                name: entry.name,
                base64_data: base64::Engine::encode(
                    &base64::engine::general_purpose::STANDARD,
                    &data,
                ),
                mime_type: entry.mime_type,
                size: entry.size,
            });
        }
    }

    let input = SealVerificationInput { manifest_json, evidence_files, passphrase };

    let seal_engine = SealEngine::new(key_manager.inner().clone(), storage.inner().clone());
    seal_engine.verify_seal(input).map_err(|e| e.to_string())
}
