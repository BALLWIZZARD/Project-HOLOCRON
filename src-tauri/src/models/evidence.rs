use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono::{DateTime, Utc};
use std::collections::HashMap;
use super::hash::HashRecord;
use super::signature::SignatureRecord;
use super::redaction::RedactionRecord;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceItem {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub original_path: String,
    pub stored_path: String,
    pub mime_type: String,
    pub size: u64,
    pub created_at: DateTime<Utc>,
    pub modified_at: DateTime<Utc>,
    pub accessed_at: DateTime<Utc>,
    pub metadata: EvidenceMetadata,
    pub tags: Vec<String>,
    pub category: EvidenceCategory,
    pub hash_records: Vec<HashRecord>,
    pub signatures: Vec<SignatureRecord>,
    pub chain_of_custody: Vec<CustodyEntry>,
    pub redactions: Vec<RedactionRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceMetadata {
    pub filesystem: Option<FilesystemMetadata>,
    pub exif: Option<HashMap<String, serde_json::Value>>,
    pub document: Option<DocumentMetadata>,
    pub custom: HashMap<String, serde_json::Value>,
}

impl Default for EvidenceMetadata {
    fn default() -> Self {
        Self { filesystem: None, exif: None, document: None, custom: HashMap::new() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilesystemMetadata {
    pub permissions: String,
    pub owner: String,
    pub inode: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentMetadata {
    pub author: Option<String>,
    pub title: Option<String>,
    pub subject: Option<String>,
    pub keywords: Option<Vec<String>>,
    pub creator_tool: Option<String>,
    pub created_date: Option<DateTime<Utc>>,
    pub modified_date: Option<DateTime<Utc>>,
    pub page_count: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum EvidenceCategory {
    Document,
    Image,
    Video,
    Audio,
    Archive,
    DiskImage,
    Log,
    Database,
    SourceCode,
    Other,
}

impl Default for EvidenceCategory {
    fn default() -> Self {
        EvidenceCategory::Other
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustodyEntry {
    pub id: String,
    pub timestamp: DateTime<Utc>,
    pub actor: String,
    pub action: CustodyAction,
    pub location: Option<String>,
    pub notes: Option<String>,
    pub signature: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CustodyAction {
    Created,
    Collected,
    Transferred,
    Analyzed,
    Stored,
    Accessed,
    Redacted,
    Exported,
    Destroyed,
}

impl EvidenceItem {
    pub fn new(
        project_id: String,
        name: String,
        original_path: String,
        stored_path: String,
        mime_type: String,
        size: u64,
    ) -> Self {
        let now = Utc::now();
        let id = Uuid::now_v7().to_string();
        
        Self {
            id,
            project_id,
            name,
            original_path,
            stored_path,
            mime_type,
            size,
            created_at: now,
            modified_at: now,
            accessed_at: now,
            metadata: EvidenceMetadata {
                filesystem: None,
                exif: None,
                document: None,
                custom: HashMap::new(),
            },
            tags: Vec::new(),
            category: EvidenceCategory::Other,
            hash_records: Vec::new(),
            signatures: Vec::new(),
            chain_of_custody: vec![CustodyEntry {
                id: Uuid::now_v7().to_string(),
                timestamp: now,
                actor: "system".to_string(),
                action: CustodyAction::Created,
                location: None,
                notes: Some("Evidence ingested into Project Holocron".to_string()),
                signature: None,
            }],
            redactions: Vec::new(),
        }
    }
}