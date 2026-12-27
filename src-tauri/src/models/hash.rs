use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum HashAlgorithm {
    Blake3,
    Sha256,
    Sha512,
    Sha3_256,
}

impl HashAlgorithm {
    pub fn as_str(&self) -> &'static str {
        match self {
            HashAlgorithm::Blake3 => "blake3",
            HashAlgorithm::Sha256 => "sha256",
            HashAlgorithm::Sha512 => "sha512",
            HashAlgorithm::Sha3_256 => "sha3-256",
        }
    }

    pub fn digest_size(&self) -> usize {
        match self {
            HashAlgorithm::Blake3 => 32,
            HashAlgorithm::Sha256 => 32,
            HashAlgorithm::Sha512 => 64,
            HashAlgorithm::Sha3_256 => 32,
        }
    }
}

impl Default for HashAlgorithm {
    fn default() -> Self {
        HashAlgorithm::Blake3
    }
}

impl std::str::FromStr for HashAlgorithm {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "blake3" => Ok(HashAlgorithm::Blake3),
            "sha256" => Ok(HashAlgorithm::Sha256),
            "sha512" => Ok(HashAlgorithm::Sha512),
            "sha3-256" => Ok(HashAlgorithm::Sha3_256),
            _ => Err(format!("Unknown hash algorithm: {}", s)),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HashRecord {
    pub id: String,
    pub evidence_id: String,
    pub algorithm: HashAlgorithm,
    pub digest: String,
    pub computed_at: DateTime<Utc>,
    pub computed_by: String,
    pub chunk_size: Option<usize>,
    pub chunk_hashes: Option<Vec<String>>,
}

impl HashRecord {
    pub fn new(
        evidence_id: String,
        algorithm: HashAlgorithm,
        digest: String,
        computed_by: String,
    ) -> Self {
        Self {
            id: Uuid::now_v7().to_string(),
            evidence_id,
            algorithm,
            digest,
            computed_at: Utc::now(),
            computed_by,
            chunk_size: None,
            chunk_hashes: None,
        }
    }

    pub fn with_chunks(
        evidence_id: String,
        algorithm: HashAlgorithm,
        digest: String,
        computed_by: String,
        chunk_size: usize,
        chunk_hashes: Vec<String>,
    ) -> Self {
        Self {
            id: Uuid::now_v7().to_string(),
            evidence_id,
            algorithm,
            digest,
            computed_at: Utc::now(),
            computed_by,
            chunk_size: Some(chunk_size),
            chunk_hashes: Some(chunk_hashes),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HashVerificationResult {
    pub evidence_id: String,
    pub algorithm: HashAlgorithm,
    pub expected_digest: String,
    pub actual_digest: String,
    pub matches: bool,
    pub verified_at: DateTime<Utc>,
}
