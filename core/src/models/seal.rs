use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
pub enum SealMode {
    #[default]
    StandardSha256,
    HmacSha256,
    HmacSha512,
    HmacBlake3,
    StandardSha3_256,
    Aes256Gcm,
}

impl SealMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            SealMode::StandardSha256 => "standard-sha256",
            SealMode::HmacSha256 => "hmac-sha256",
            SealMode::HmacSha512 => "hmac-sha512",
            SealMode::HmacBlake3 => "hmac-blake3",
            SealMode::StandardSha3_256 => "standard-sha3-256",
            SealMode::Aes256Gcm => "aes-256-gcm",
        }
    }

    pub fn requires_passphrase(&self) -> bool {
        matches!(
            self,
            SealMode::HmacSha256
                | SealMode::HmacSha512
                | SealMode::HmacBlake3
                | SealMode::Aes256Gcm
        )
    }

    pub fn is_encrypted(&self) -> bool {
        matches!(self, SealMode::Aes256Gcm)
    }
}

impl std::str::FromStr for SealMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "standard-sha256" => Ok(SealMode::StandardSha256),
            "hmac-sha256" => Ok(SealMode::HmacSha256),
            "hmac-sha512" => Ok(SealMode::HmacSha512),
            "hmac-blake3" => Ok(SealMode::HmacBlake3),
            "standard-sha3-256" => Ok(SealMode::StandardSha3_256),
            "aes-256-gcm" => Ok(SealMode::Aes256Gcm),
            _ => Err(format!("Unknown seal mode: {}", s)),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SealMetadata {
    pub seal_id: String,
    pub mode: SealMode,
    pub algorithm: String,
    pub manifest_hash: String,
    pub signature: Option<String>,
    pub key_id: Option<String>,
    pub sealed_at: DateTime<Utc>,
    pub sealed_by: String,
    pub passphrase_salt: Option<String>,
    pub passphrase_iterations: Option<u32>,
    pub version: u32,
    pub custom_fields: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone)]
pub struct SealMetadataParams {
    pub mode: SealMode,
    pub algorithm: String,
    pub manifest_hash: String,
    pub signature: Option<String>,
    pub key_id: Option<String>,
    pub sealed_by: String,
    pub passphrase_salt: Option<String>,
    pub passphrase_iterations: Option<u32>,
}

impl SealMetadata {
    pub fn new(params: SealMetadataParams) -> Self {
        Self {
            seal_id: Uuid::now_v7().to_string(),
            mode: params.mode,
            algorithm: params.algorithm,
            manifest_hash: params.manifest_hash,
            signature: params.signature,
            key_id: params.key_id,
            sealed_at: Utc::now(),
            sealed_by: params.sealed_by,
            passphrase_salt: params.passphrase_salt,
            passphrase_iterations: params.passphrase_iterations,
            version: 1,
            custom_fields: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SealedDossier {
    pub dossier_id: String,
    pub manifest: crate::models::manifest::Manifest,
    pub seal: SealMetadata,
    pub evidence_index: Vec<SealedEvidenceRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SealedEvidenceRef {
    pub evidence_id: String,
    pub name: String,
    pub stored_path: String,
    pub size: u64,
    pub mime_type: String,
    pub expected_hashes: Vec<crate::models::hash::HashRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationResult {
    pub overall_valid: bool,
    pub seal_valid: bool,
    pub manifest_valid: bool,
    pub merkle_valid: bool,
    pub signature_valid: bool,
    pub files_checked: u32,
    pub files_missing: u32,
    pub files_modified: u32,
    pub file_results: Vec<FileVerificationResult>,
    pub verified_at: DateTime<Utc>,
    pub verified_by: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileVerificationResult {
    pub evidence_id: String,
    pub name: String,
    pub status: FileVerificationStatus,
    pub expected_hash: Option<String>,
    pub actual_hash: Option<String>,
    pub algorithm: Option<String>,
    pub error: Option<String>,
    pub verified_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum FileVerificationStatus {
    Valid,
    Missing,
    Modified,
    HashMismatch,
    Error,
}

impl FileVerificationStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            FileVerificationStatus::Valid => "valid",
            FileVerificationStatus::Missing => "missing",
            FileVerificationStatus::Modified => "modified",
            FileVerificationStatus::HashMismatch => "hash-mismatch",
            FileVerificationStatus::Error => "error",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SealVerificationInput {
    pub manifest_json: String,
    pub evidence_files: Vec<EvidenceFileInput>,
    pub passphrase: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceFileInput {
    pub evidence_id: String,
    pub name: String,
    pub base64_data: String,
    pub mime_type: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateSealRequest {
    pub project_id: String,
    pub manifest_id: String,
    pub mode: SealMode,
    pub passphrase: Option<String>,
    pub sealed_by: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateSealResponse {
    pub seal: SealMetadata,
    pub sealed_manifest_json: String,
}
