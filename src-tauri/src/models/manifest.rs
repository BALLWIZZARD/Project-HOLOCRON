use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

use crate::models::{CustodyEntry, EvidenceMetadata, HashRecord, SignatureRecord};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum ManifestFormat {
    Json,
    JsonLines,
    Csv,
    Xml,
}

impl ManifestFormat {
    pub fn as_str(&self) -> &'static str {
        match self {
            ManifestFormat::Json => "json",
            ManifestFormat::JsonLines => "jsonl",
            ManifestFormat::Csv => "csv",
            ManifestFormat::Xml => "xml",
        }
    }

    pub fn extension(&self) -> &'static str {
        match self {
            ManifestFormat::Json => "json",
            ManifestFormat::JsonLines => "jsonl",
            ManifestFormat::Csv => "csv",
            ManifestFormat::Xml => "xml",
        }
    }

    pub fn mime_type(&self) -> &'static str {
        match self {
            ManifestFormat::Json => "application/json",
            ManifestFormat::JsonLines => "application/jsonlines",
            ManifestFormat::Csv => "text/csv",
            ManifestFormat::Xml => "application/xml",
        }
    }
}

impl Default for ManifestFormat {
    fn default() -> Self {
        ManifestFormat::Json
    }
}

impl std::str::FromStr for ManifestFormat {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "json" => Ok(ManifestFormat::Json),
            "jsonl" | "jsonlines" => Ok(ManifestFormat::JsonLines),
            "csv" => Ok(ManifestFormat::Csv),
            "xml" => Ok(ManifestFormat::Xml),
            _ => Err(format!("Unknown manifest format: {}", s)),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestEntry {
    pub evidence_id: String,
    pub name: String,
    pub hash_records: Vec<HashRecord>,
    pub metadata: EvidenceMetadata,
    pub custody_snapshot: Vec<CustodyEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub id: String,
    pub project_id: String,
    pub version: u32,
    pub created_at: DateTime<Utc>,
    pub created_by: String,
    pub name: String,
    pub description: Option<String>,
    pub entries: Vec<ManifestEntry>,
    pub merkle_root: Option<String>,
    pub previous_manifest_id: Option<String>,
    pub signatures: Vec<SignatureRecord>,
    pub format: ManifestFormat,
    pub custom_fields: HashMap<String, serde_json::Value>,
}

impl Manifest {
    pub fn new(
        project_id: String,
        name: String,
        created_by: String,
        format: ManifestFormat,
    ) -> Self {
        Self {
            id: Uuid::now_v7().to_string(),
            project_id,
            version: 1,
            created_at: Utc::now(),
            created_by,
            name,
            description: None,
            entries: Vec::new(),
            merkle_root: None,
            previous_manifest_id: None,
            signatures: Vec::new(),
            format,
            custom_fields: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestValidationResult {
    pub manifest_id: String,
    pub valid: bool,
    pub entry_results: Vec<EntryValidationResult>,
    pub merkle_valid: bool,
    pub signature_results: Vec<crate::models::SignatureVerificationResult>,
    pub validated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntryValidationResult {
    pub evidence_id: String,
    pub hash_valid: bool,
    pub custody_intact: bool,
    pub errors: Vec<String>,
}
