use crate::crypto::keys::KeyManager;
use crate::engines::hmac::HmacEngine;
use crate::models::key::PublicKeyRecord;
use crate::models::signature::{SignatureAlgorithm, SignaturePayloadType, SignatureRecord};
use crate::storage::sqlite::SqliteStorage;
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub async fn generate_key(
    name: String,
    algorithm: String,
    created_by: String,
    key_manager: State<'_, Arc<KeyManager>>,
) -> Result<PublicKeyRecord, String> {
    let algo = algorithm
        .parse::<crate::models::key::KeyAlgorithm>()
        .map_err(|e| e.to_string())?;
    let key = key_manager
        .generate_key(name, algo, created_by)
        .map_err(|e| e.to_string())?;
    Ok(PublicKeyRecord::from(key))
}

#[tauri::command]
pub async fn import_key(
    name: String,
    algorithm: String,
    key_data: String,
    public_key: Option<String>,
    created_by: String,
    key_manager: State<'_, Arc<KeyManager>>,
) -> Result<PublicKeyRecord, String> {
    let algo = algorithm
        .parse::<crate::models::key::KeyAlgorithm>()
        .map_err(|e| e.to_string())?;
    let key = key_manager
        .import_key(name, algo, key_data, public_key, created_by)
        .map_err(|e| e.to_string())?;
    Ok(PublicKeyRecord::from(key))
}

#[tauri::command]
pub async fn export_key(
    key_id: String,
    key_manager: State<'_, Arc<KeyManager>>,
) -> Result<PublicKeyRecord, String> {
    let key = key_manager
        .get_key(&key_id)
        .ok_or("Key not found".to_string())?;
    Ok(PublicKeyRecord::from(key))
}

#[tauri::command]
pub async fn list_keys(
    key_manager: State<'_, Arc<KeyManager>>,
) -> Result<Vec<PublicKeyRecord>, String> {
    Ok(key_manager
        .list_keys()
        .iter()
        .map(PublicKeyRecord::from)
        .collect())
}

#[tauri::command]
pub async fn delete_key(
    key_id: String,
    key_manager: State<'_, Arc<KeyManager>>,
) -> Result<(), String> {
    key_manager.delete_key(&key_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn sign_evidence(
    evidence_id: String,
    key_id: String,
    algorithm: String,
    signed_by: String,
    storage: State<'_, Arc<SqliteStorage>>,
    key_manager: State<'_, Arc<KeyManager>>,
    hmac_engine: State<'_, Arc<HmacEngine>>,
) -> Result<SignatureRecord, String> {
    let evidence = storage
        .get_evidence(&evidence_id)
        .map_err(|e| e.to_string())?
        .ok_or("Evidence not found")?;
    let path = std::path::PathBuf::from(&evidence.stored_path);
    let payload = std::fs::read(&path).map_err(|e| e.to_string())?;

    let algo = algorithm
        .parse::<SignatureAlgorithm>()
        .map_err(|e| e.to_string())?;

    // Compute payload hash
    let payload_hash = crate::engines::hashing::HashingEngine::new()
        .compute_hash_bytes(&payload, crate::models::hash::HashAlgorithm::Blake3)
        .map_err(|e| e.to_string())?;

    let signature = hmac_engine
        .create_signature_record(
            &key_manager,
            &key_id,
            algo,
            &payload,
            &payload_hash,
            SignaturePayloadType::Evidence,
            &signed_by,
            Some(evidence_id),
            None,
        )
        .map_err(|e| e.to_string())?;

    storage
        .add_signature(&signature)
        .map_err(|e| e.to_string())?;

    // Update evidence
    let mut evidence = evidence;
    evidence.signatures.push(signature.clone());
    storage
        .update_evidence(&evidence)
        .map_err(|e| e.to_string())?;

    // Add custody entry
    let custody_entry = crate::models::evidence::CustodyEntry {
        id: uuid::Uuid::now_v7().to_string(),
        timestamp: chrono::Utc::now(),
        actor: signed_by.clone(),
        action: crate::models::evidence::CustodyAction::Analyzed,
        location: None,
        notes: Some(format!("Signed with {:?}", algo)),
        signature: Some(signature.signature.clone()),
    };
    storage
        .add_custody_entry(&evidence.id, &custody_entry)
        .map_err(|e| e.to_string())?;

    Ok(signature)
}

#[tauri::command]
pub async fn sign_manifest(
    manifest_id: String,
    key_id: String,
    algorithm: String,
    signed_by: String,
    storage: State<'_, Arc<SqliteStorage>>,
    key_manager: State<'_, Arc<KeyManager>>,
    hmac_engine: State<'_, Arc<HmacEngine>>,
) -> Result<SignatureRecord, String> {
    let manifest = storage
        .get_manifest(&manifest_id)
        .map_err(|e| e.to_string())?
        .ok_or("Manifest not found")?;

    let algo = algorithm
        .parse::<SignatureAlgorithm>()
        .map_err(|e| e.to_string())?;

    // Serialize manifest as payload
    let payload = serde_json::to_vec(&manifest).map_err(|e| e.to_string())?;
    let payload_hash = crate::engines::hashing::HashingEngine::new()
        .compute_hash_bytes(&payload, crate::models::hash::HashAlgorithm::Blake3)
        .map_err(|e| e.to_string())?;

    let signature = hmac_engine
        .create_signature_record(
            &key_manager,
            &key_id,
            algo,
            &payload,
            &payload_hash,
            crate::models::signature::SignaturePayloadType::Manifest,
            &signed_by,
            None,
            Some(manifest_id),
        )
        .map_err(|e| e.to_string())?;

    storage
        .add_signature(&signature)
        .map_err(|e| e.to_string())?;

    Ok(signature)
}

#[tauri::command]
pub async fn verify_signature(
    _signature_id: String,
    _storage: State<'_, Arc<SqliteStorage>>,
    _key_manager: State<'_, Arc<KeyManager>>,
    _hmac_engine: State<'_, Arc<HmacEngine>>,
) -> Result<bool, String> {
    // This would need to fetch the signature and its payload
    // For now, return a placeholder
    Ok(false)
}

#[tauri::command]
pub async fn get_signing_algorithms() -> Result<Vec<String>, String> {
    let engine = HmacEngine::new();
    Ok(engine
        .get_supported_algorithms()
        .into_iter()
        .map(|a| format!("{:?}", a))
        .collect())
}
