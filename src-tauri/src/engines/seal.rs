use crate::crypto::keys::KeyManager;
use crate::engines::ManifestEngine;
use crate::models::{
    hash::HashAlgorithm,
    seal::{
        CreateSealRequest, CreateSealResponse, EvidenceFileInput, FileVerificationResult,
        FileVerificationStatus, SealMetadata, SealMode, SealVerificationInput, SealedDossier,
        SealedEvidenceRef, VerificationResult,
    },
};
use crate::storage::sqlite::SqliteStorage;
use aes_gcm::aead::Aead;
use aes_gcm::Aes256Gcm;
use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::SaltString;
use argon2::{Argon2, PasswordHasher};
use base64::Engine as _;
use blake3;
use chrono::Utc;
use cipher::generic_array::GenericArray;
use hex;
use hmac::{Hmac, Mac};
use rand::Rng;
use sha2::{Digest, Sha256, Sha512};
use sha3::Sha3_256;
use std::str::FromStr;
use std::sync::Arc;
use uuid::Uuid;

pub struct SealEngine {
    key_manager: Arc<KeyManager>,
    storage: Arc<SqliteStorage>,
}

impl SealEngine {
    pub fn new(key_manager: Arc<KeyManager>, storage: Arc<SqliteStorage>) -> Self {
        Self { key_manager, storage }
    }

    pub fn create_seal(&self, request: CreateSealRequest) -> Result<CreateSealResponse, SealError> {
        let manifest = self
            .storage
            .get_manifest(&request.manifest_id)?
            .ok_or(SealError::ManifestNotFound)?;

        let manifest_json = ManifestEngine::new()
            .export_manifest(&manifest, crate::models::manifest::ManifestFormat::Json)?;
        let manifest_bytes = manifest_json.as_bytes();

        let manifest_hash = self.compute_manifest_hash(manifest_bytes, &request.mode);

        let (signature, key_id, passphrase_salt, passphrase_iterations, encrypted_payload) =
            match request.mode {
                SealMode::StandardSha256 => (None, None, None, None, None),
                SealMode::StandardSha3_256 => (None, None, None, None, None),
                SealMode::HmacSha256 => {
                    let passphrase = request.passphrase.ok_or(SealError::PassphraseRequired)?;
                    let (key_material, salt) =
                        self.derive_hmac_key(&passphrase, HashAlgorithm::Sha256)?;

                    let mut mac = Hmac::<Sha256>::new_from_slice(&key_material)?;
                    mac.update(manifest_bytes);
                    let signature = hex::encode(mac.finalize().into_bytes());

                    let key_record = self.key_manager.generate_key(
                        format!("HMAC Seal Key - {}", request.sealed_by),
                        crate::models::key::KeyAlgorithm::HmacSha256,
                        request.sealed_by.clone(),
                    )?;

                    (Some(signature), Some(key_record.id), Some(salt), Some(100000), None)
                }
                SealMode::HmacSha512 => {
                    let passphrase = request.passphrase.ok_or(SealError::PassphraseRequired)?;
                    let (key_material, salt) =
                        self.derive_hmac_key(&passphrase, HashAlgorithm::Sha512)?;

                    let mut mac = Hmac::<Sha512>::new_from_slice(&key_material)?;
                    mac.update(manifest_bytes);
                    let signature = hex::encode(mac.finalize().into_bytes());

                    let key_record = self.key_manager.generate_key(
                        format!("HMAC Seal Key - {}", request.sealed_by),
                        crate::models::key::KeyAlgorithm::HmacSha512,
                        request.sealed_by.clone(),
                    )?;

                    (Some(signature), Some(key_record.id), Some(salt), Some(100000), None)
                }
                SealMode::HmacBlake3 => {
                    let passphrase = request.passphrase.ok_or(SealError::PassphraseRequired)?;
                    let salt_bytes = SaltString::generate(&mut OsRng);
                    let salt = salt_bytes.to_string();

                    let kb = *blake3::hash(passphrase.as_bytes()).as_bytes();
                    let keyed = blake3::keyed_hash(&kb, manifest_bytes);
                    let signature = hex::encode(keyed.as_bytes());

                    let key_record = self.key_manager.generate_key(
                        format!("HMAC Seal Key - {}", request.sealed_by),
                        crate::models::key::KeyAlgorithm::HmacBlake3,
                        request.sealed_by.clone(),
                    )?;

                    (Some(signature), Some(key_record.id), Some(salt), Some(100000), None)
                }
                SealMode::Aes256Gcm => {
                    let passphrase = request.passphrase.ok_or(SealError::PassphraseRequired)?;
                    let (key_material, salt) =
                        self.derive_hmac_key(&passphrase, HashAlgorithm::Sha256)?;

                    let key = GenericArray::from_slice(&key_material[..32]);
                    let cipher: Aes256Gcm = aes_gcm::KeyInit::new(key);
                    let mut nonce_bytes = [0u8; 12];
                    OsRng.fill(&mut nonce_bytes);
                    let nonce_bytes = aes_gcm::Nonce::from(nonce_bytes);

                    let encrypted = cipher
                        .encrypt(&nonce_bytes, manifest_bytes.as_ref())
                        .map_err(|_| SealError::EncryptionFailed)?;

                    let key_record = self.key_manager.generate_key(
                        format!("AES Seal Key - {}", request.sealed_by),
                        crate::models::key::KeyAlgorithm::HmacSha256,
                        request.sealed_by.clone(),
                    )?;

                    (None, Some(key_record.id), Some(salt), Some(100000), Some(encrypted))
                }
            };

        let algorithm_str = match request.mode {
            SealMode::StandardSha256 => "sha256".to_string(),
            SealMode::StandardSha3_256 => "sha3-256".to_string(),
            SealMode::HmacSha256 => "hmac-sha256".to_string(),
            SealMode::HmacSha512 => "hmac-sha512".to_string(),
            SealMode::HmacBlake3 => "hmac-blake3".to_string(),
            SealMode::Aes256Gcm => "aes-256-gcm".to_string(),
        };

        let seal = SealMetadata::new(
            request.mode,
            algorithm_str,
            manifest_hash,
            signature,
            key_id,
            request.sealed_by,
            passphrase_salt,
            passphrase_iterations,
        );

        let evidence = self.storage.list_evidence(&request.project_id)?;
        let evidence_index: Vec<SealedEvidenceRef> = evidence
            .into_iter()
            .filter(|e| manifest.entries.iter().any(|me| me.evidence_id == e.id))
            .map(|e| SealedEvidenceRef {
                evidence_id: e.id,
                name: e.name,
                stored_path: e.stored_path,
                size: e.size,
                mime_type: e.mime_type,
                expected_hashes: e.hash_records,
            })
            .collect();

        let sealed_dossier = SealedDossier {
            dossier_id: Uuid::now_v7().to_string(),
            manifest,
            seal: seal.clone(),
            evidence_index,
        };

        let mut sealed_manifest_json = serde_json::to_string_pretty(&sealed_dossier)?;

        if let Some(encrypted) = encrypted_payload {
            sealed_manifest_json = format!(
                "{}\n---\nencrypted_payload:{}",
                sealed_manifest_json,
                hex::encode(&encrypted)
            );
        }

        Ok(CreateSealResponse { seal, sealed_manifest_json })
    }

    pub fn verify_seal(
        &self,
        input: SealVerificationInput,
    ) -> Result<VerificationResult, SealError> {
        let sealed_dossier: SealedDossier = serde_json::from_str(&input.manifest_json)?;
        let seal = &sealed_dossier.seal;
        let manifest = &sealed_dossier.manifest;

        let mut file_results = Vec::new();
        let mut files_missing = 0;
        let mut files_modified = 0;
        let files_checked = sealed_dossier.evidence_index.len() as u32;

        let evidence_map: std::collections::HashMap<String, &EvidenceFileInput> = input
            .evidence_files
            .iter()
            .map(|f| (f.evidence_id.clone(), f))
            .collect();

        for ref_evidence in &sealed_dossier.evidence_index {
            let result = if let Some(file_input) = evidence_map.get(&ref_evidence.evidence_id) {
                let file_bytes = base64::engine::general_purpose::STANDARD
                    .decode(&file_input.base64_data)
                    .map_err(|_| SealError::InvalidBase64)?;

                let expected_hash = ref_evidence.expected_hashes.iter().find(|h| {
                    h.algorithm == HashAlgorithm::Sha256
                        || h.algorithm == HashAlgorithm::Blake3
                        || h.algorithm == HashAlgorithm::Sha3_256
                        || h.algorithm == HashAlgorithm::Sha512
                });

                if let Some(expected) = expected_hash {
                    let algo = HashAlgorithm::from_str(expected.algorithm.as_str())
                        .unwrap_or(HashAlgorithm::Sha256);
                    let actual_hash = self.compute_file_hash(&file_bytes, algo);
                    if subtle_constant_time_eq(actual_hash.as_bytes(), expected.digest.as_bytes()) {
                        FileVerificationResult {
                            evidence_id: ref_evidence.evidence_id.clone(),
                            name: ref_evidence.name.clone(),
                            status: FileVerificationStatus::Valid,
                            expected_hash: Some(expected.digest.clone()),
                            actual_hash: Some(actual_hash),
                            algorithm: Some(algo.as_str().to_string()),
                            error: None,
                            verified_at: Utc::now(),
                        }
                    } else {
                        files_modified += 1;
                        FileVerificationResult {
                            evidence_id: ref_evidence.evidence_id.clone(),
                            name: ref_evidence.name.clone(),
                            status: FileVerificationStatus::HashMismatch,
                            expected_hash: Some(expected.digest.clone()),
                            actual_hash: Some(actual_hash),
                            algorithm: Some(algo.as_str().to_string()),
                            error: Some("File content has been modified".to_string()),
                            verified_at: Utc::now(),
                        }
                    }
                } else {
                    files_modified += 1;
                    FileVerificationResult {
                        evidence_id: ref_evidence.evidence_id.clone(),
                        name: ref_evidence.name.clone(),
                        status: FileVerificationStatus::Modified,
                        expected_hash: None,
                        actual_hash: None,
                        algorithm: None,
                        error: Some("No hash found in manifest for this file".to_string()),
                        verified_at: Utc::now(),
                    }
                }
            } else {
                files_missing += 1;
                FileVerificationResult {
                    evidence_id: ref_evidence.evidence_id.clone(),
                    name: ref_evidence.name.clone(),
                    status: FileVerificationStatus::Missing,
                    expected_hash: None,
                    actual_hash: None,
                    algorithm: None,
                    error: Some("File not provided for verification".to_string()),
                    verified_at: Utc::now(),
                }
            };
            file_results.push(result);
        }

        let manifest_bytes = ManifestEngine::new()
            .export_manifest(manifest, crate::models::manifest::ManifestFormat::Json)?
            .into_bytes();
        let manifest_hash = self.compute_manifest_hash(&manifest_bytes, &seal.mode);
        let manifest_valid =
            subtle_constant_time_eq(manifest_hash.as_bytes(), seal.manifest_hash.as_bytes());

        let merkle_valid = if let Some(merkle_root) = &manifest.merkle_root {
            let computed = ManifestEngine::new().compute_merkle_root(manifest);
            computed == Some(merkle_root.clone())
        } else {
            false
        };

        let (seal_valid, signature_valid) = match seal.mode {
            SealMode::StandardSha256 => (manifest_valid, false),
            SealMode::StandardSha3_256 => (manifest_valid, false),
            SealMode::HmacSha256 => {
                let passphrase = input.passphrase.ok_or(SealError::PassphraseRequired)?;
                let key_material =
                    self.verify_hmac_key(&passphrase, seal, HashAlgorithm::Sha256)?;

                let mut mac = Hmac::<Sha256>::new_from_slice(&key_material)?;
                mac.update(&manifest_bytes);
                let expected_sig = hex::encode(mac.finalize().into_bytes());

                let sig_match = subtle_constant_time_eq(
                    expected_sig.as_bytes(),
                    seal.signature.as_ref().unwrap_or(&String::new()).as_bytes(),
                );
                (manifest_valid && sig_match, sig_match)
            }
            SealMode::HmacSha512 => {
                let passphrase = input.passphrase.ok_or(SealError::PassphraseRequired)?;
                let key_material =
                    self.verify_hmac_key(&passphrase, seal, HashAlgorithm::Sha512)?;

                let mut mac = Hmac::<Sha512>::new_from_slice(&key_material)?;
                mac.update(&manifest_bytes);
                let expected_sig = hex::encode(mac.finalize().into_bytes());

                let sig_match = subtle_constant_time_eq(
                    expected_sig.as_bytes(),
                    seal.signature.as_ref().unwrap_or(&String::new()).as_bytes(),
                );
                (manifest_valid && sig_match, sig_match)
            }
            SealMode::HmacBlake3 => {
                let passphrase = input.passphrase.ok_or(SealError::PassphraseRequired)?;
                let salt = seal
                    .passphrase_salt
                    .as_ref()
                    .ok_or(SealError::MissingPassphraseSalt)?;
                let salt_bytes = SaltString::from_b64(salt)?;

                let argon2 = Argon2::default();
                let password_hash = argon2
                    .hash_password(passphrase.as_bytes(), &salt_bytes)?
                    .to_string();
                let hash_bytes = argon2::PasswordHash::new(&password_hash)
                    .ok()
                    .and_then(|p| p.hash)
                    .map(|h| h.as_bytes().to_vec())
                    .unwrap_or_default();
                let key_material = &hash_bytes[..32.min(hash_bytes.len())];

                let kb = *blake3::hash(key_material).as_bytes();
                let keyed = blake3::keyed_hash(&kb, &manifest_bytes);
                let expected_sig = hex::encode(keyed.as_bytes());

                let sig_match = subtle_constant_time_eq(
                    expected_sig.as_bytes(),
                    seal.signature.as_ref().unwrap_or(&String::new()).as_bytes(),
                );
                (manifest_valid && sig_match, sig_match)
            }
            SealMode::Aes256Gcm => {
                let passphrase = input.passphrase.ok_or(SealError::PassphraseRequired)?;
                let (key_material, _) = self.derive_hmac_key(&passphrase, HashAlgorithm::Sha256)?;

                let key = GenericArray::from_slice(&key_material[..32]);
                let cipher: Aes256Gcm = aes_gcm::KeyInit::new(key);

                let nonce_slice = GenericArray::from_slice(&[0u8; 12]);
                let decrypted = cipher
                    .decrypt(nonce_slice, manifest_bytes.as_ref())
                    .map_err(|_| SealError::DecryptionFailed)?;

                let decrypted_hash = self.compute_manifest_hash(&decrypted, &seal.mode);
                let sig_match = subtle_constant_time_eq(
                    decrypted_hash.as_bytes(),
                    seal.manifest_hash.as_bytes(),
                );
                (manifest_valid && sig_match, sig_match)
            }
        };

        let overall_valid = seal_valid
            && manifest_valid
            && merkle_valid
            && (files_missing == 0 && files_modified == 0);

        Ok(VerificationResult {
            overall_valid,
            seal_valid,
            manifest_valid,
            merkle_valid,
            signature_valid,
            files_checked,
            files_missing,
            files_modified,
            file_results,
            verified_at: Utc::now(),
            verified_by: "user".to_string(),
        })
    }

    fn compute_manifest_hash(&self, manifest_bytes: &[u8], mode: &SealMode) -> String {
        match mode {
            SealMode::StandardSha256 | SealMode::HmacSha256 | SealMode::Aes256Gcm => {
                let mut hasher = Sha256::new();
                hasher.update(manifest_bytes);
                hex::encode(hasher.finalize())
            }
            SealMode::StandardSha3_256 => {
                let mut hasher = Sha3_256::new();
                hasher.update(manifest_bytes);
                hex::encode(hasher.finalize())
            }
            SealMode::HmacSha512 => {
                let mut hasher = Sha512::new();
                hasher.update(manifest_bytes);
                hex::encode(hasher.finalize())
            }
            SealMode::HmacBlake3 => {
                let hash = blake3::hash(manifest_bytes);
                hex::encode(hash.as_bytes())
            }
        }
    }

    fn compute_file_hash(&self, file_bytes: &[u8], algorithm: HashAlgorithm) -> String {
        match algorithm {
            HashAlgorithm::Sha256 => {
                let mut hasher = Sha256::new();
                hasher.update(file_bytes);
                hex::encode(hasher.finalize())
            }
            HashAlgorithm::Sha512 => {
                let mut hasher = Sha512::new();
                hasher.update(file_bytes);
                hex::encode(hasher.finalize())
            }
            HashAlgorithm::Sha3_256 => {
                let mut hasher = Sha3_256::new();
                hasher.update(file_bytes);
                hex::encode(hasher.finalize())
            }
            HashAlgorithm::Blake3 => {
                let hash = blake3::hash(file_bytes);
                hex::encode(hash.as_bytes())
            }
        }
    }

    fn derive_hmac_key(
        &self,
        passphrase: &str,
        _hash_algo: HashAlgorithm,
    ) -> Result<(Vec<u8>, String), SealError> {
        let salt = SaltString::generate(&mut OsRng);
        let argon2 = Argon2::default();
        let password_hash = argon2
            .hash_password(passphrase.as_bytes(), &salt)?
            .to_string();

        let hash_bytes = argon2::PasswordHash::new(&password_hash)
            .ok()
            .and_then(|p| p.hash)
            .map(|h| h.as_bytes().to_vec())
            .unwrap_or_default();
        let key_material = &hash_bytes[..32.min(hash_bytes.len())];

        Ok((key_material.to_vec(), salt.to_string()))
    }

    fn verify_hmac_key(
        &self,
        passphrase: &str,
        seal: &SealMetadata,
        _hash_algo: HashAlgorithm,
    ) -> Result<Vec<u8>, SealError> {
        let salt = seal
            .passphrase_salt
            .as_ref()
            .ok_or(SealError::MissingPassphraseSalt)?;
        let salt_string = SaltString::from_b64(salt)?;

        let argon2 = Argon2::default();
        let password_hash = argon2
            .hash_password(passphrase.as_bytes(), &salt_string)?
            .to_string();

        let hash_bytes = argon2::PasswordHash::new(&password_hash)
            .ok()
            .and_then(|p| p.hash)
            .map(|h| h.as_bytes().to_vec())
            .unwrap_or_default();
        let key_material = &hash_bytes[..32.min(hash_bytes.len())];

        Ok(key_material.to_vec())
    }
}

fn subtle_constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    subtle::ConstantTimeEq::ct_eq(a, b).into()
}

#[derive(Debug, thiserror::Error)]
pub enum SealError {
    #[error("Storage error: {0}")]
    Storage(#[from] crate::storage::sqlite::StorageError),
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("Manifest not found")]
    ManifestNotFound,
    #[error("Passphrase required for HMAC seal mode")]
    PassphraseRequired,
    #[error("Invalid base64 data")]
    InvalidBase64,
    #[error("Missing passphrase salt")]
    MissingPassphraseSalt,
    #[error("Encryption failed")]
    EncryptionFailed,
    #[error("Decryption failed")]
    DecryptionFailed,
    #[error("Argon2 error: {0}")]
    Argon2(#[from] argon2::password_hash::Error),
    #[error("HMAC error: {0}")]
    Hmac(#[from] hmac::digest::InvalidLength),
    #[error("Hex decode error: {0}")]
    Hex(#[from] hex::FromHexError),
    #[error("Manifest error: {0}")]
    Manifest(#[from] crate::engines::manifest::ManifestError),
    #[error("Key error: {0}")]
    Key(#[from] crate::crypto::keys::KeyError),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::keys::KeyManager;
    use crate::storage::SqliteStorage;
    use std::sync::Arc;

    #[test]
    fn test_compute_manifest_hash() {
        let storage = Arc::new(SqliteStorage::new().unwrap());
        let key_manager = Arc::new(KeyManager::new(storage.clone()).unwrap());
        let engine = SealEngine::new(key_manager, storage);

        let data = b"test manifest";
        let hash = engine.compute_manifest_hash(data, &SealMode::StandardSha256);
        assert!(!hash.is_empty());
        assert_eq!(hash.len(), 64); // SHA-256 = 32 bytes = 64 hex chars
    }

    #[test]
    fn test_derive_hmac_key() {
        let storage = Arc::new(SqliteStorage::new().unwrap());
        let key_manager = Arc::new(KeyManager::new(storage.clone()).unwrap());
        let engine = SealEngine::new(key_manager, storage);

        let (key, salt) = engine
            .derive_hmac_key("test passphrase", HashAlgorithm::Sha256)
            .unwrap();
        assert_eq!(key.len(), 32);
        assert!(!salt.is_empty());
    }

    #[test]
    fn test_constant_time_eq_same() {
        assert!(subtle_constant_time_eq(b"hello", b"hello"));
    }

    #[test]
    fn test_constant_time_eq_different() {
        assert!(!subtle_constant_time_eq(b"hello", b"world"));
    }

    #[test]
    fn test_constant_time_eq_different_length() {
        assert!(!subtle_constant_time_eq(b"hello", b"helloworld"));
    }
}
