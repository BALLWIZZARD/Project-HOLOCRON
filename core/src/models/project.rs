use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub created_by: String,
    pub settings: ProjectSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectSettings {
    pub default_hash_algorithm: String,
    pub default_signature_algorithm: String,
    pub auto_hash_on_import: bool,
    pub auto_timestamp: bool,
    pub retention_days: Option<u32>,
    pub encryption_enabled: bool,
}

impl Default for ProjectSettings {
    fn default() -> Self {
        Self {
            default_hash_algorithm: "blake3".to_string(),
            default_signature_algorithm: "hmac-sha256".to_string(),
            auto_hash_on_import: true,
            auto_timestamp: true,
            retention_days: None,
            encryption_enabled: false,
        }
    }
}

impl Project {
    pub fn new(name: String) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::now_v7().to_string(),
            name,
            description: None,
            created_at: now,
            updated_at: now,
            created_by: "user".to_string(),
            settings: ProjectSettings::default(),
        }
    }
}
