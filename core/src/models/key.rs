use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum KeyType {
    Symmetric,
    Asymmetric,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum KeyAlgorithm {
    HmacSha256,
    HmacSha512,
    HmacBlake3,
    Ed25519,
    Rsa2048,
    Rsa4096,
}

impl KeyAlgorithm {
    pub fn key_type(&self) -> KeyType {
        match self {
            KeyAlgorithm::HmacSha256 | KeyAlgorithm::HmacSha512 | KeyAlgorithm::HmacBlake3 => {
                KeyType::Symmetric
            }
            KeyAlgorithm::Ed25519 | KeyAlgorithm::Rsa2048 | KeyAlgorithm::Rsa4096 => {
                KeyType::Asymmetric
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyRecord {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub algorithm: KeyAlgorithm,
    pub key_data: String,
    pub public_key: Option<String>,
    pub created_at: DateTime<Utc>,
    pub created_by: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub active: bool,
    pub metadata: std::collections::HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicKeyRecord {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub algorithm: KeyAlgorithm,
    pub public_key: Option<String>,
    pub created_at: DateTime<Utc>,
    pub created_by: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub active: bool,
    pub metadata: std::collections::HashMap<String, serde_json::Value>,
}

impl From<&KeyRecord> for PublicKeyRecord {
    fn from(key: &KeyRecord) -> Self {
        Self {
            id: key.id.clone(),
            name: key.name.clone(),
            description: key.description.clone(),
            algorithm: key.algorithm,
            public_key: key.public_key.clone(),
            created_at: key.created_at,
            created_by: key.created_by.clone(),
            expires_at: key.expires_at,
            active: key.active,
            metadata: key.metadata.clone(),
        }
    }
}

impl From<KeyRecord> for PublicKeyRecord {
    fn from(key: KeyRecord) -> Self {
        PublicKeyRecord::from(&key)
    }
}

impl std::str::FromStr for KeyAlgorithm {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().replace(['-', '_'], "").as_str() {
            "hmacsha256" => Ok(KeyAlgorithm::HmacSha256),
            "hmacsha512" => Ok(KeyAlgorithm::HmacSha512),
            "hmacblake3" => Ok(KeyAlgorithm::HmacBlake3),
            "ed25519" => Ok(KeyAlgorithm::Ed25519),
            "rsa2048" | "rsapsssha256" | "rsapss" => Ok(KeyAlgorithm::Rsa2048),
            "rsa4096" => Ok(KeyAlgorithm::Rsa4096),
            _ => Err(format!("Unknown key algorithm: {}", s)),
        }
    }
}

impl std::fmt::Display for KeyAlgorithm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            KeyAlgorithm::HmacSha256 => "HmacSha256",
            KeyAlgorithm::HmacSha512 => "HmacSha512",
            KeyAlgorithm::HmacBlake3 => "HmacBlake3",
            KeyAlgorithm::Ed25519 => "Ed25519",
            KeyAlgorithm::Rsa2048 => "Rsa2048",
            KeyAlgorithm::Rsa4096 => "Rsa4096",
        };
        write!(f, "{}", s)
    }
}

impl KeyRecord {
    pub fn new(
        name: String,
        algorithm: KeyAlgorithm,
        key_data: String,
        public_key: Option<String>,
        created_by: String,
    ) -> Self {
        Self {
            id: Uuid::now_v7().to_string(),
            name,
            description: None,
            algorithm,
            key_data,
            public_key,
            created_at: Utc::now(),
            created_by,
            expires_at: None,
            active: true,
            metadata: std::collections::HashMap::new(),
        }
    }
}
