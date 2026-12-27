use crate::engines::hashing::HashingEngine;
use crate::models::hash::{HashAlgorithm, HashRecord};
use crate::storage::sqlite::SqliteStorage;
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub async fn compute_hash(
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

#[tauri::command]
pub async fn compute_hash_bytes(
    bytes: Vec<u8>,
    algorithm: String,
    hashing_engine: State<'_, Arc<HashingEngine>>,
) -> Result<String, String> {
    let algo = algorithm
        .parse::<HashAlgorithm>()
        .map_err(|e| e.to_string())?;
    hashing_engine
        .compute_hash_bytes(&bytes, algo)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn compute_hashes_batch(
    evidence_ids: Vec<String>,
    algorithm: String,
    storage: State<'_, Arc<SqliteStorage>>,
    hashing_engine: State<'_, Arc<HashingEngine>>,
) -> Result<Vec<HashRecord>, String> {
    let algo = algorithm
        .parse::<crate::models::hash::HashAlgorithm>()
        .map_err(|e| e.to_string())?;
    let mut results = Vec::new();

    for evidence_id in evidence_ids {
        let evidence = storage
            .get_evidence(&evidence_id)
            .map_err(|e| e.to_string())?
            .ok_or("Evidence not found")?;
        let path = std::path::PathBuf::from(&evidence.stored_path);

        let mut hash_record = hashing_engine
            .compute_hash(&path, algo)
            .map_err(|e| e.to_string())?;
        hash_record.evidence_id = evidence_id.clone();

        storage
            .add_hash_record(&hash_record)
            .map_err(|e| e.to_string())?;

        // Update evidence
        let mut evidence = evidence;
        evidence.hash_records.push(hash_record.clone());
        storage
            .update_evidence(&evidence)
            .map_err(|e| e.to_string())?;

        results.push(hash_record);
    }

    Ok(results)
}

#[tauri::command]
pub async fn verify_hash(
    evidence_id: String,
    algorithm: String,
    expected_digest: String,
    storage: State<'_, Arc<SqliteStorage>>,
    hashing_engine: State<'_, Arc<HashingEngine>>,
) -> Result<bool, String> {
    let evidence = storage
        .get_evidence(&evidence_id)
        .map_err(|e| e.to_string())?
        .ok_or("Evidence not found")?;
    let path = std::path::PathBuf::from(&evidence.stored_path);

    let algo = algorithm
        .parse::<HashAlgorithm>()
        .map_err(|e| e.to_string())?;
    hashing_engine
        .verify_hash(&path, algo, &expected_digest)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_hash_algorithms() -> Result<Vec<String>, String> {
    let engine = HashingEngine::new();
    Ok(engine
        .get_supported_algorithms()
        .into_iter()
        .map(|a| format!("{:?}", a))
        .collect())
}
