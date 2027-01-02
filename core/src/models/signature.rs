use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
pub enum SignatureAlgorithm {
    #[default]
    HmacSha256,
    HmacSha512,
    HmacBlake3,
    Ed25519,
    RsaPssSha256,
}

impl SignatureAlgorithm {
    pub fn as_str(&self) -> &'static str {
        match self {
            SignatureAlgorithm::HmacSha256 => "hmac-sha256",
            SignatureAlgorithm::HmacSha512 => "hmac-sha512",
            SignatureAlgorithm::HmacBlake3 => "hmac-blake3",
            SignatureAlgorithm::Ed25519 => "ed25519",
            SignatureAlgorithm::RsaPssSha256 => "rsa-pss-sha256",
        }
    }

    pub fn is_hmac(&self) -> bool {
        matches!(
            self,
            SignatureAlgorithm::HmacSha256
                | SignatureAlgorithm::HmacSha512
                | SignatureAlgorithm::HmacBlake3
        )
    }

    pub fn is_asymmetric(&self) -> bool {
        matches!(
            self,
            SignatureAlgorithm::Ed25519 | SignatureAlgorithm::RsaPssSha256
        )
    }
}

impl std::str::FromStr for SignatureAlgorithm {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "hmac-sha256" => Ok(SignatureAlgorithm::HmacSha256),
            "hmac-sha512" => Ok(SignatureAlgorithm::HmacSha512),
            "hmac-blake3" => Ok(SignatureAlgorithm::HmacBlake3),
            "ed25519" => Ok(SignatureAlgorithm::Ed25519),
            "rsa-pss-sha256" => Ok(SignatureAlgorithm::RsaPssSha256),
            _ => Err(format!("Unknown signature algorithm: {}", s)),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SignaturePayloadType {
    Evidence,
    Manifest,
    Timeline,
    Dossier,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignatureRecord {
    pub id: String,
    pub evidence_id: Option<String>,
    pub manifest_id: Option<String>,
    pub algorithm: SignatureAlgorithm,
    pub key_id: String,
    pub signature: String,
    pub signed_at: DateTime<Utc>,
    pub signed_by: String,
    pub payload_hash: String,
    pub payload_type: SignaturePayloadType,
}

#[derive(Debug, Clone)]
pub struct SignatureRecordParams {
    pub evidence_id: Option<String>,
    pub manifest_id: Option<String>,
    pub algorithm: SignatureAlgorithm,
    pub key_id: String,
    pub signature: String,
    pub signed_by: String,
    pub payload_hash: String,
    pub payload_type: SignaturePayloadType,
}

impl SignatureRecord {
    pub fn new(params: SignatureRecordParams) -> Self {
        Self {
            id: Uuid::now_v7().to_string(),
            evidence_id: params.evidence_id,
            manifest_id: params.manifest_id,
            algorithm: params.algorithm,
            key_id: params.key_id,
            signature: params.signature,
            signed_at: Utc::now(),
            signed_by: params.signed_by,
            payload_hash: params.payload_hash,
            payload_type: params.payload_type,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignatureVerificationResult {
    pub signature_id: String,
    pub valid: bool,
    pub key_id: String,
    pub algorithm: SignatureAlgorithm,
    pub verified_at: DateTime<Utc>,
    pub error: Option<String>,
}
