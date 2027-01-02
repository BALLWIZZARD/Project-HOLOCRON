use crate::models::dossier::DossierExport;
use crate::models::evidence::{CustodyEntry, EvidenceItem};
use crate::models::gap::GapReport;
use crate::models::key::KeyRecord;
use crate::models::manifest::Manifest;
use crate::models::project::{Project, ProjectSettings};
use crate::models::redaction::RedactionRule;
use crate::models::*;
use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::PathBuf;
use std::sync::Arc;

pub struct SqliteStorage {
    conn: Arc<parking_lot::Mutex<Connection>>,
    #[allow(dead_code)]
    db_path: PathBuf,
}

impl SqliteStorage {
    pub fn new_in(dir: &std::path::Path) -> Result<Self, StorageError> {
        std::fs::create_dir_all(dir)?;

        let db_path = dir.join("project_holocron.db");
        let conn = Connection::open(&db_path)?;

        let storage = Self {
            conn: Arc::new(parking_lot::Mutex::new(conn)),
            db_path,
        };

        storage.initialize_schema()?;
        Ok(storage)
    }

    pub fn new() -> Result<Self, StorageError> {
        let app_dir = dirs::data_dir()
            .ok_or(StorageError::NoDataDir)?
            .join("ProjectHolocron");

        Self::new_in(&app_dir)
    }

    fn initialize_schema(&self) -> Result<(), StorageError> {
        let conn = self.conn.lock();

        // Projects table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS projects (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                created_by TEXT NOT NULL,
                settings TEXT NOT NULL
            )",
            [],
        )?;

        // Evidence table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS evidence (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL,
                name TEXT NOT NULL,
                original_path TEXT NOT NULL,
                stored_path TEXT NOT NULL,
                mime_type TEXT NOT NULL,
                size INTEGER NOT NULL,
                created_at TEXT NOT NULL,
                modified_at TEXT NOT NULL,
                accessed_at TEXT NOT NULL,
                metadata TEXT NOT NULL,
                tags TEXT NOT NULL,
                category TEXT NOT NULL,
                FOREIGN KEY (project_id) REFERENCES projects (id)
            )",
            [],
        )?;

        // Hash records table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS hash_records (
                id TEXT PRIMARY KEY,
                evidence_id TEXT NOT NULL,
                algorithm TEXT NOT NULL,
                digest TEXT NOT NULL,
                computed_at TEXT NOT NULL,
                computed_by TEXT NOT NULL,
                chunk_size INTEGER,
                chunk_hashes TEXT,
                FOREIGN KEY (evidence_id) REFERENCES evidence (id)
            )",
            [],
        )?;

        // Signatures table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS signatures (
                id TEXT PRIMARY KEY,
                evidence_id TEXT,
                manifest_id TEXT,
                algorithm TEXT NOT NULL,
                key_id TEXT NOT NULL,
                signature TEXT NOT NULL,
                signed_at TEXT NOT NULL,
                signed_by TEXT NOT NULL,
                payload_hash TEXT NOT NULL,
                payload_type TEXT NOT NULL,
                FOREIGN KEY (evidence_id) REFERENCES evidence (id)
            )",
            [],
        )?;

        // Chain of custody table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS custody_entries (
                id TEXT PRIMARY KEY,
                evidence_id TEXT NOT NULL,
                timestamp TEXT NOT NULL,
                actor TEXT NOT NULL,
                action TEXT NOT NULL,
                location TEXT,
                notes TEXT,
                signature TEXT,
                FOREIGN KEY (evidence_id) REFERENCES evidence (id)
            )",
            [],
        )?;

        // Redactions table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS redactions (
                id TEXT PRIMARY KEY,
                evidence_id TEXT NOT NULL,
                rule_id TEXT NOT NULL,
                applied_at TEXT NOT NULL,
                applied_by TEXT NOT NULL,
                locations TEXT NOT NULL,
                original_hash TEXT NOT NULL,
                redacted_hash TEXT NOT NULL,
                reversible INTEGER NOT NULL,
                reversal_key TEXT,
                FOREIGN KEY (evidence_id) REFERENCES evidence (id)
            )",
            [],
        )?;

        // Keys table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS keys (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT,
                algorithm TEXT NOT NULL,
                key_data TEXT NOT NULL,
                public_key TEXT,
                created_at TEXT NOT NULL,
                created_by TEXT NOT NULL,
                expires_at TEXT,
                active INTEGER NOT NULL,
                metadata TEXT NOT NULL
            )",
            [],
        )?;

        // Manifests table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS manifests (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL,
                version INTEGER NOT NULL,
                created_at TEXT NOT NULL,
                created_by TEXT NOT NULL,
                name TEXT NOT NULL,
                description TEXT,
                entries TEXT NOT NULL,
                merkle_root TEXT,
                previous_manifest_id TEXT,
                signatures TEXT NOT NULL,
                format TEXT NOT NULL,
                custom_fields TEXT NOT NULL,
                FOREIGN KEY (project_id) REFERENCES projects (id)
            )",
            [],
        )?;

        // Dossiers table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS dossiers (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL,
                name TEXT NOT NULL,
                template_id TEXT NOT NULL,
                format TEXT NOT NULL,
                created_at TEXT NOT NULL,
                created_by TEXT NOT NULL,
                output_path TEXT NOT NULL,
                evidence_ids TEXT NOT NULL,
                manifest_id TEXT,
                verification_report_id TEXT,
                gap_report_id TEXT,
                redaction_log_id TEXT,
                password_protected INTEGER NOT NULL,
                watermark TEXT,
                FOREIGN KEY (project_id) REFERENCES projects (id)
            )",
            [],
        )?;

        // Gap reports table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS gap_reports (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL,
                generated_at TEXT NOT NULL,
                gaps TEXT NOT NULL,
                summary TEXT NOT NULL,
                FOREIGN KEY (project_id) REFERENCES projects (id)
            )",
            [],
        )?;

        // Redaction rules table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS redaction_rules (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT,
                rule_type TEXT NOT NULL,
                pattern TEXT,
                ner_entity_types TEXT,
                mime_types TEXT NOT NULL,
                action TEXT NOT NULL,
                replacement TEXT,
                enabled INTEGER NOT NULL,
                priority INTEGER NOT NULL
            )",
            [],
        )?;

        // Active project setting
        conn.execute(
            "CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            )",
            [],
        )?;

        // Indexes
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_evidence_project ON evidence(project_id)",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_hash_evidence ON hash_records(evidence_id)",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_signatures_evidence ON signatures(evidence_id)",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_custody_evidence ON custody_entries(evidence_id)",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_redactions_evidence ON redactions(evidence_id)",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_manifests_project ON manifests(project_id)",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_dossiers_project ON dossiers(project_id)",
            [],
        )?;

        Ok(())
    }

    pub fn initialize(&self) -> Result<(), StorageError> {
        self.initialize_schema()
    }

    // Project operations
    pub fn create_project(&self, project: &Project) -> Result<(), StorageError> {
        let conn = self.conn.lock();
        let settings_json = serde_json::to_string(&project.settings)?;

        conn.execute(
            "INSERT INTO projects (id, name, description, created_at, updated_at, created_by, settings)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                project.id,
                project.name,
                project.description,
                project.created_at.to_rfc3339(),
                project.updated_at.to_rfc3339(),
                project.created_by,
                settings_json,
            ],
        )?;
        Ok(())
    }

    pub fn get_project(&self, id: &str) -> Result<Option<Project>, StorageError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, name, description, created_at, updated_at, created_by, settings FROM projects WHERE id = ?1"
        )?;

        let project = stmt
            .query_row(params![id], |row| {
                let settings_json: String = row.get(6)?;
                let settings: ProjectSettings = serde_json::from_str(&settings_json)
                    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;

                Ok(Project {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    created_at: DateTime::parse_from_rfc3339(&row.get::<_, String>(3)?)
                        .map(|d| d.with_timezone(&Utc))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    updated_at: DateTime::parse_from_rfc3339(&row.get::<_, String>(4)?)
                        .map(|d| d.with_timezone(&Utc))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    created_by: row.get(5)?,
                    settings,
                })
            })
            .optional()?;

        Ok(project)
    }

    pub fn list_projects(&self) -> Result<Vec<Project>, StorageError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, name, description, created_at, updated_at, created_by, settings FROM projects ORDER BY created_at DESC"
        )?;

        let projects = stmt
            .query_map([], |row| {
                let settings_json: String = row.get(6)?;
                let settings: ProjectSettings = serde_json::from_str(&settings_json)
                    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;

                Ok(Project {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    created_at: DateTime::parse_from_rfc3339(&row.get::<_, String>(3)?)
                        .map(|d| d.with_timezone(&Utc))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    updated_at: DateTime::parse_from_rfc3339(&row.get::<_, String>(4)?)
                        .map(|d| d.with_timezone(&Utc))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    created_by: row.get(5)?,
                    settings,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(projects)
    }

    pub fn delete_project(&self, id: &str) -> Result<(), StorageError> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM projects WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn set_active_project(&self, project_id: &str) -> Result<(), StorageError> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES ('active_project', ?1)",
            params![project_id],
        )?;
        Ok(())
    }

    pub fn get_active_project(&self) -> Result<Option<String>, StorageError> {
        let conn = self.conn.lock();
        let project_id: Option<String> = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'active_project'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        Ok(project_id)
    }

    pub fn get_trust_anchors(&self) -> Result<Vec<String>, StorageError> {
        let conn = self.conn.lock();
        let value: Option<String> = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'trust_anchors'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        match value {
            None => Ok(vec![]),
            Some(v) => Ok(serde_json::from_str(&v)?),
        }
    }

    pub fn set_trust_anchors(&self, anchors: &[String]) -> Result<(), StorageError> {
        let conn = self.conn.lock();
        let anchors_json = serde_json::to_string(anchors)?;
        conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES ('trust_anchors', ?1)",
            params![anchors_json],
        )?;
        Ok(())
    }

    // Evidence operations
    pub fn create_evidence(&self, evidence: &EvidenceItem) -> Result<(), StorageError> {
        let conn = self.conn.lock();
        let metadata_json = serde_json::to_string(&evidence.metadata)?;
        let tags_json = serde_json::to_string(&evidence.tags)?;
        let category_json = serde_json::to_string(&evidence.category)?;

        conn.execute(
            "INSERT INTO evidence (id, project_id, name, original_path, stored_path, mime_type, size,
             created_at, modified_at, accessed_at, metadata, tags, category)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                evidence.id,
                evidence.project_id,
                evidence.name,
                evidence.original_path,
                evidence.stored_path,
                evidence.mime_type,
                evidence.size as i64,
                evidence.created_at.to_rfc3339(),
                evidence.modified_at.to_rfc3339(),
                evidence.accessed_at.to_rfc3339(),
                metadata_json,
                tags_json,
                category_json,
            ],
        )?;
        Ok(())
    }

    pub fn get_evidence(&self, id: &str) -> Result<Option<EvidenceItem>, StorageError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, project_id, name, original_path, stored_path, mime_type, size,
                    created_at, modified_at, accessed_at, metadata, tags, category
             FROM evidence WHERE id = ?1",
        )?;

        let evidence = stmt
            .query_row(params![id], |row| {
                let metadata_json: String = row.get(10)?;
                let tags_json: String = row.get(11)?;
                let category_json: String = row.get(12)?;

                Ok(EvidenceItem {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    name: row.get(2)?,
                    original_path: row.get(3)?,
                    stored_path: row.get(4)?,
                    mime_type: row.get(5)?,
                    size: row.get::<_, i64>(6)? as u64,
                    created_at: DateTime::parse_from_rfc3339(&row.get::<_, String>(7)?)
                        .map(|d| d.with_timezone(&Utc))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    modified_at: DateTime::parse_from_rfc3339(&row.get::<_, String>(8)?)
                        .map(|d| d.with_timezone(&Utc))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    accessed_at: DateTime::parse_from_rfc3339(&row.get::<_, String>(9)?)
                        .map(|d| d.with_timezone(&Utc))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    metadata: serde_json::from_str(&metadata_json)
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    tags: serde_json::from_str(&tags_json)
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    category: serde_json::from_str(&category_json)
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    hash_records: Vec::new(),
                    signatures: Vec::new(),
                    chain_of_custody: Vec::new(),
                    redactions: Vec::new(),
                })
            })
            .optional()?;

        drop(stmt);
        drop(conn);

        if let Some(mut evidence) = evidence {
            evidence.hash_records = self.get_hash_records(&evidence.id)?;
            evidence.signatures = self.get_signatures_for_evidence(&evidence.id)?;
            evidence.chain_of_custody = self.get_custody_entries(&evidence.id)?;
            evidence.redactions = self.get_redactions(&evidence.id)?;
            Ok(Some(evidence))
        } else {
            Ok(None)
        }
    }

    pub fn list_evidence(&self, project_id: &str) -> Result<Vec<EvidenceItem>, StorageError> {
        let conn = self.conn.lock();
        let mut stmt =
            conn.prepare("SELECT id FROM evidence WHERE project_id = ?1 ORDER BY created_at DESC")?;

        let ids: Vec<String> = stmt
            .query_map(params![project_id], |row| row.get(0))?
            .collect::<Result<Vec<_>, _>>()?;

        drop(stmt);
        drop(conn);

        let mut evidence = Vec::new();
        for id in ids {
            if let Some(e) = self.get_evidence(&id)? {
                evidence.push(e);
            }
        }
        Ok(evidence)
    }

    pub fn find_evidence_id_by_hash(
        &self,
        project_id: &str,
        digest: &str,
    ) -> Result<Option<String>, StorageError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT e.id FROM evidence e
             JOIN hash_records h ON h.evidence_id = e.id
             WHERE e.project_id = ?1 AND h.digest = ?2 AND lower(h.algorithm) = 'sha256'
             LIMIT 1",
        )?;

        let found = stmt
            .query_row(params![project_id, digest], |row| row.get::<_, String>(0))
            .optional()?;

        Ok(found)
    }

    pub fn update_evidence(&self, evidence: &EvidenceItem) -> Result<(), StorageError> {
        let conn = self.conn.lock();
        let metadata_json = serde_json::to_string(&evidence.metadata)?;
        let tags_json = serde_json::to_string(&evidence.tags)?;
        let category_json = serde_json::to_string(&evidence.category)?;

        conn.execute(
            "UPDATE evidence SET name = ?1, original_path = ?2, stored_path = ?3, mime_type = ?4,
             size = ?5, modified_at = ?6, accessed_at = ?7, metadata = ?8, tags = ?9, category = ?10
             WHERE id = ?11",
            params![
                evidence.name,
                evidence.original_path,
                evidence.stored_path,
                evidence.mime_type,
                evidence.size as i64,
                evidence.modified_at.to_rfc3339(),
                evidence.accessed_at.to_rfc3339(),
                metadata_json,
                tags_json,
                category_json,
                evidence.id,
            ],
        )?;
        Ok(())
    }

    pub fn delete_evidence(&self, id: &str) -> Result<(), StorageError> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM evidence WHERE id = ?1", params![id])?;
        Ok(())
    }

    // Hash records
    pub fn add_hash_record(&self, hash: &crate::models::HashRecord) -> Result<(), StorageError> {
        let conn = self.conn.lock();
        let chunk_hashes_json = hash
            .chunk_hashes
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;

        conn.execute(
            "INSERT INTO hash_records (id, evidence_id, algorithm, digest, computed_at, computed_by, chunk_size, chunk_hashes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                hash.id,
                hash.evidence_id,
                format!("{:?}", hash.algorithm),
                hash.digest,
                hash.computed_at.to_rfc3339(),
                hash.computed_by,
                hash.chunk_size.map(|s| s as i64),
                chunk_hashes_json,
            ],
        )?;
        Ok(())
    }

    pub fn get_hash_records(
        &self,
        evidence_id: &str,
    ) -> Result<Vec<crate::models::HashRecord>, StorageError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, evidence_id, algorithm, digest, computed_at, computed_by, chunk_size, chunk_hashes
             FROM hash_records WHERE evidence_id = ?1"
        )?;

        let hashes = stmt
            .query_map(params![evidence_id], |row| {
                let chunk_hashes_json: Option<String> = row.get(7)?;
                Ok(crate::models::HashRecord {
                    id: row.get(0)?,
                    evidence_id: row.get(1)?,
                    algorithm: serde_json::from_str(&format!("\"{}\"", row.get::<_, String>(2)?))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    digest: row.get(3)?,
                    computed_at: DateTime::parse_from_rfc3339(&row.get::<_, String>(4)?)
                        .map(|d| d.with_timezone(&Utc))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    computed_by: row.get(5)?,
                    chunk_size: row.get::<_, Option<i64>>(6)?.map(|s| s as usize),
                    chunk_hashes: chunk_hashes_json
                        .map(|j| serde_json::from_str(&j))
                        .transpose()
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(hashes)
    }

    // Signatures
    pub fn add_signature(&self, signature: &SignatureRecord) -> Result<(), StorageError> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO signatures (id, evidence_id, manifest_id, algorithm, key_id, signature, signed_at, signed_by, payload_hash, payload_type)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                signature.id,
                signature.evidence_id,
                signature.manifest_id,
                format!("{:?}", signature.algorithm),
                signature.key_id,
                signature.signature,
                signature.signed_at.to_rfc3339(),
                signature.signed_by,
                signature.payload_hash,
                format!("{:?}", signature.payload_type),
            ],
        )?;
        Ok(())
    }

    pub fn get_signatures_for_evidence(
        &self,
        evidence_id: &str,
    ) -> Result<Vec<SignatureRecord>, StorageError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, evidence_id, manifest_id, algorithm, key_id, signature, signed_at, signed_by, payload_hash, payload_type
             FROM signatures WHERE evidence_id = ?1"
        )?;

        let signatures = stmt
            .query_map(params![evidence_id], |row| {
                Ok(SignatureRecord {
                    id: row.get(0)?,
                    evidence_id: row.get(1)?,
                    manifest_id: row.get(2)?,
                    algorithm: serde_json::from_str(&format!("\"{}\"", row.get::<_, String>(3)?))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    key_id: row.get(4)?,
                    signature: row.get(5)?,
                    signed_at: DateTime::parse_from_rfc3339(&row.get::<_, String>(6)?)
                        .map(|d| d.with_timezone(&Utc))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    signed_by: row.get(7)?,
                    payload_hash: row.get(8)?,
                    payload_type: serde_json::from_str(&format!(
                        "\"{}\"",
                        row.get::<_, String>(9)?
                    ))
                    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(signatures)
    }

    // Custody entries
    pub fn add_custody_entry(
        &self,
        evidence_id: &str,
        entry: &CustodyEntry,
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO custody_entries (id, evidence_id, timestamp, actor, action, location, notes, signature)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                entry.id,
                evidence_id,
                entry.timestamp.to_rfc3339(),
                entry.actor,
                format!("{:?}", entry.action),
                entry.location,
                entry.notes,
                entry.signature,
            ],
        )?;
        Ok(())
    }

    pub fn get_custody_entries(
        &self,
        evidence_id: &str,
    ) -> Result<Vec<CustodyEntry>, StorageError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, timestamp, actor, action, location, notes, signature FROM custody_entries WHERE evidence_id = ?1 ORDER BY timestamp"
        )?;

        let entries = stmt
            .query_map(params![evidence_id], |row| {
                Ok(CustodyEntry {
                    id: row.get(0)?,
                    timestamp: DateTime::parse_from_rfc3339(&row.get::<_, String>(1)?)
                        .map(|d| d.with_timezone(&Utc))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    actor: row.get(2)?,
                    action: serde_json::from_str(&format!("\"{}\"", row.get::<_, String>(3)?))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    location: row.get(4)?,
                    notes: row.get(5)?,
                    signature: row.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(entries)
    }

    // Redactions
    pub fn add_redaction(&self, redaction: &RedactionRecord) -> Result<(), StorageError> {
        let conn = self.conn.lock();
        let locations_json = serde_json::to_string(&redaction.locations)?;

        conn.execute(
            "INSERT INTO redactions (id, evidence_id, rule_id, applied_at, applied_by, locations, original_hash, redacted_hash, reversible, reversal_key)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                redaction.id,
                redaction.evidence_id,
                redaction.rule_id,
                redaction.applied_at.to_rfc3339(),
                redaction.applied_by,
                locations_json,
                redaction.original_hash,
                redaction.redacted_hash,
                redaction.reversible as i32,
                redaction.reversal_key,
            ],
        )?;
        Ok(())
    }

    pub fn get_redactions(&self, evidence_id: &str) -> Result<Vec<RedactionRecord>, StorageError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, evidence_id, rule_id, applied_at, applied_by, locations, original_hash, redacted_hash, reversible, reversal_key
             FROM redactions WHERE evidence_id = ?1"
        )?;

        let redactions = stmt
            .query_map(params![evidence_id], |row| {
                let locations_json: String = row.get(5)?;
                Ok(RedactionRecord {
                    id: row.get(0)?,
                    evidence_id: row.get(1)?,
                    rule_id: row.get(2)?,
                    applied_at: DateTime::parse_from_rfc3339(&row.get::<_, String>(3)?)
                        .map(|d| d.with_timezone(&Utc))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    applied_by: row.get(4)?,
                    locations: serde_json::from_str(&locations_json)
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    original_hash: row.get(6)?,
                    redacted_hash: row.get(7)?,
                    reversible: row.get::<_, i32>(8)? != 0,
                    reversal_key: row.get(9)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(redactions)
    }

    // Keys
    pub fn create_key(&self, key: &KeyRecord) -> Result<(), StorageError> {
        let conn = self.conn.lock();
        let metadata_json = serde_json::to_string(&key.metadata)?;

        conn.execute(
            "INSERT INTO keys (id, name, description, algorithm, key_data, public_key, created_at, created_by, expires_at, active, metadata)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                key.id,
                key.name,
                key.description,
                format!("{:?}", key.algorithm),
                key.key_data,
                key.public_key,
                key.created_at.to_rfc3339(),
                key.created_by,
                key.expires_at.map(|d| d.to_rfc3339()),
                key.active as i32,
                metadata_json,
            ],
        )?;
        Ok(())
    }

    pub fn get_key(&self, id: &str) -> Result<Option<KeyRecord>, StorageError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, name, description, algorithm, key_data, public_key, created_at, created_by, expires_at, active, metadata
             FROM keys WHERE id = ?1"
        )?;

        let key = stmt
            .query_row(params![id], |row| {
                let metadata_json: String = row.get(10)?;
                Ok(KeyRecord {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    algorithm: serde_json::from_str(&format!("\"{}\"", row.get::<_, String>(3)?))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    key_data: row.get(4)?,
                    public_key: row.get(5)?,
                    created_at: DateTime::parse_from_rfc3339(&row.get::<_, String>(6)?)
                        .map(|d| d.with_timezone(&Utc))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    created_by: row.get(7)?,
                    expires_at: row
                        .get::<_, Option<String>>(8)?
                        .map(|s| DateTime::parse_from_rfc3339(&s).map(|d| d.with_timezone(&Utc)))
                        .transpose()
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    active: row.get::<_, i32>(9)? != 0,
                    metadata: serde_json::from_str(&metadata_json)
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                })
            })
            .optional()?;

        Ok(key)
    }

    pub fn list_keys(&self) -> Result<Vec<KeyRecord>, StorageError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, name, description, algorithm, key_data, public_key, created_at, created_by, expires_at, active, metadata
             FROM keys WHERE active = 1 ORDER BY created_at DESC"
        )?;

        let keys = stmt
            .query_map([], |row| {
                let metadata_json: String = row.get(10)?;
                Ok(KeyRecord {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    algorithm: serde_json::from_str(&format!("\"{}\"", row.get::<_, String>(3)?))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    key_data: row.get(4)?,
                    public_key: row.get(5)?,
                    created_at: DateTime::parse_from_rfc3339(&row.get::<_, String>(6)?)
                        .map(|d| d.with_timezone(&Utc))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    created_by: row.get(7)?,
                    expires_at: row
                        .get::<_, Option<String>>(8)?
                        .map(|s| DateTime::parse_from_rfc3339(&s).map(|d| d.with_timezone(&Utc)))
                        .transpose()
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    active: row.get::<_, i32>(9)? != 0,
                    metadata: serde_json::from_str(&metadata_json)
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(keys)
    }

    pub fn delete_key(&self, id: &str) -> Result<(), StorageError> {
        let conn = self.conn.lock();
        conn.execute("UPDATE keys SET active = 0 WHERE id = ?1", params![id])?;
        Ok(())
    }

    // Manifests
    pub fn create_manifest(&self, manifest: &Manifest) -> Result<(), StorageError> {
        let conn = self.conn.lock();
        let entries_json = serde_json::to_string(&manifest.entries)?;
        let signatures_json = serde_json::to_string(&manifest.signatures)?;
        let custom_fields_json = serde_json::to_string(&manifest.custom_fields)?;
        let format_json = serde_json::to_string(&manifest.format)?;

        conn.execute(
            "INSERT INTO manifests (id, project_id, version, created_at, created_by, name, description, entries, merkle_root, previous_manifest_id, signatures, format, custom_fields)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                manifest.id,
                manifest.project_id,
                manifest.version as i32,
                manifest.created_at.to_rfc3339(),
                manifest.created_by,
                manifest.name,
                manifest.description,
                entries_json,
                manifest.merkle_root,
                manifest.previous_manifest_id,
                signatures_json,
                format_json,
                custom_fields_json,
            ],
        )?;
        Ok(())
    }

    pub fn get_manifest(&self, id: &str) -> Result<Option<Manifest>, StorageError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, project_id, version, created_at, created_by, name, description, entries, merkle_root, previous_manifest_id, signatures, format, custom_fields
             FROM manifests WHERE id = ?1"
        )?;

        let manifest = stmt
            .query_row(params![id], |row| {
                let entries_json: String = row.get(7)?;
                let signatures_json: String = row.get(10)?;
                let format_json: String = row.get(11)?;
                let custom_fields_json: String = row.get(12)?;

                Ok(Manifest {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    version: row.get::<_, i32>(2)? as u32,
                    created_at: DateTime::parse_from_rfc3339(&row.get::<_, String>(3)?)
                        .map(|d| d.with_timezone(&Utc))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    created_by: row.get(4)?,
                    name: row.get(5)?,
                    description: row.get(6)?,
                    entries: serde_json::from_str(&entries_json)
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    merkle_root: row.get(8)?,
                    previous_manifest_id: row.get(9)?,
                    signatures: serde_json::from_str(&signatures_json)
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    format: serde_json::from_str(&format_json)
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    custom_fields: serde_json::from_str(&custom_fields_json)
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                })
            })
            .optional()?;

        Ok(manifest)
    }

    pub fn list_manifests(&self, project_id: &str) -> Result<Vec<Manifest>, StorageError> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare("SELECT id FROM manifests WHERE project_id = ?1 ORDER BY created_at DESC")?;

        let ids: Vec<String> = stmt
            .query_map(params![project_id], |row| row.get(0))?
            .collect::<Result<Vec<_>, _>>()?;

        drop(stmt);
        drop(conn);

        let mut manifests = Vec::new();
        for id in ids {
            if let Some(m) = self.get_manifest(&id)? {
                manifests.push(m);
            }
        }
        Ok(manifests)
    }

    // Dossiers
    pub fn create_dossier(&self, dossier: &DossierExport) -> Result<(), StorageError> {
        let conn = self.conn.lock();
        let evidence_ids_json = serde_json::to_string(&dossier.evidence_ids)?;
        let watermark_json = dossier
            .watermark
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;

        conn.execute(
            "INSERT INTO dossiers (id, project_id, name, template_id, format, created_at, created_by, output_path, evidence_ids, manifest_id, verification_report_id, gap_report_id, redaction_log_id, password_protected, watermark)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                dossier.id,
                dossier.project_id,
                dossier.name,
                dossier.template_id,
                format!("{:?}", dossier.format),
                dossier.created_at.to_rfc3339(),
                dossier.created_by,
                dossier.output_path,
                evidence_ids_json,
                dossier.manifest_id,
                dossier.verification_report_id,
                dossier.gap_report_id,
                dossier.redaction_log_id,
                dossier.password_protected as i32,
                watermark_json,
            ],
        )?;
        Ok(())
    }

    pub fn get_dossier(&self, id: &str) -> Result<Option<DossierExport>, StorageError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, project_id, name, template_id, format, created_at, created_by, output_path, evidence_ids, manifest_id, verification_report_id, gap_report_id, redaction_log_id, password_protected, watermark
             FROM dossiers WHERE id = ?1"
        )?;

        let dossier = stmt
            .query_row(params![id], |row| {
                let evidence_ids_json: String = row.get(8)?;
                let watermark_json: Option<String> = row.get(14)?;

                Ok(DossierExport {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    name: row.get(2)?,
                    template_id: row.get(3)?,
                    format: serde_json::from_str(&format!("\"{}\"", row.get::<_, String>(4)?))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    created_at: DateTime::parse_from_rfc3339(&row.get::<_, String>(5)?)
                        .map(|d| d.with_timezone(&Utc))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    created_by: row.get(6)?,
                    output_path: row.get(7)?,
                    evidence_ids: serde_json::from_str(&evidence_ids_json)
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    manifest_id: row.get(9)?,
                    verification_report_id: row.get(10)?,
                    gap_report_id: row.get(11)?,
                    redaction_log_id: row.get(12)?,
                    password_protected: row.get::<_, i32>(13)? != 0,
                    watermark: watermark_json
                        .map(|j| serde_json::from_str(&j))
                        .transpose()
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                })
            })
            .optional()?;

        Ok(dossier)
    }

    pub fn list_dossiers(&self, project_id: &str) -> Result<Vec<DossierExport>, StorageError> {
        let conn = self.conn.lock();
        let mut stmt =
            conn.prepare("SELECT id FROM dossiers WHERE project_id = ?1 ORDER BY created_at DESC")?;

        let ids: Vec<String> = stmt
            .query_map(params![project_id], |row| row.get(0))?
            .collect::<Result<Vec<_>, _>>()?;

        drop(stmt);
        drop(conn);

        let mut dossiers = Vec::new();
        for id in ids {
            if let Some(d) = self.get_dossier(&id)? {
                dossiers.push(d);
            }
        }
        Ok(dossiers)
    }

    // Gap reports
    pub fn create_gap_report(&self, report: &GapReport) -> Result<(), StorageError> {
        let conn = self.conn.lock();
        let gaps_json = serde_json::to_string(&report.gaps)?;
        let summary_json = serde_json::to_string(&report.summary)?;

        conn.execute(
            "INSERT INTO gap_reports (id, project_id, generated_at, gaps, summary)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                report.id,
                report.project_id,
                report.generated_at.to_rfc3339(),
                gaps_json,
                summary_json,
            ],
        )?;
        Ok(())
    }

    pub fn get_latest_gap_report(
        &self,
        project_id: &str,
    ) -> Result<Option<GapReport>, StorageError> {
        let conn = self.conn.lock();
        let row = conn.query_row(
            "SELECT id, project_id, generated_at, gaps, summary FROM gap_reports WHERE project_id = ?1 ORDER BY generated_at DESC LIMIT 1",
            params![project_id],
            |row| {
                let gaps_json: String = row.get(3)?;
                let summary_json: String = row.get(4)?;
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?,
                    serde_json::from_str::<Vec<crate::models::gap::Gap>>(&gaps_json).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    serde_json::from_str::<crate::models::gap::GapSummary>(&summary_json).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?))
            },
        ).optional()?;
        match row {
            Some((id, pid, generated_at, gaps, summary)) => {
                let score = summary.readiness_score;
                let level = summary.readiness_level;
                let count = summary.evidence_count;
                Ok(Some(GapReport {
                    id,
                    project_id: pid,
                    generated_at: DateTime::parse_from_rfc3339(&generated_at)
                        .map(|d| d.with_timezone(&Utc))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    gaps,
                    summary,
                    readiness_score: score,
                    readiness_level: level,
                    readiness_risk_label: String::new(),
                    evidence_count: count,
                }))
            }
            None => Ok(None),
        }
    }

    pub fn resolve_gap(&self, gap_id: &str, resolved_by: &str) -> Result<bool, StorageError> {
        // Find latest report containing this gap, mark resolved, persist back.
        let conn = self.conn.lock();
        let mut stmt =
            conn.prepare("SELECT id, gaps FROM gap_reports ORDER BY generated_at DESC LIMIT 20")?;
        let rows: Vec<(String, String)> = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        drop(stmt);
        for (report_id, gaps_json) in rows {
            let mut gaps: Vec<crate::models::gap::Gap> = serde_json::from_str(&gaps_json)
                .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
            if let Some(g) = gaps.iter_mut().find(|g| g.id == gap_id) {
                g.resolved = true;
                g.resolved_at = Some(Utc::now());
                g.resolved_by = Some(resolved_by.to_string());
                let updated = serde_json::to_string(&gaps)?;
                conn.execute(
                    "UPDATE gap_reports SET gaps = ?1 WHERE id = ?2",
                    params![updated, report_id],
                )?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    // Redaction rules
    pub fn create_redaction_rule(&self, rule: &RedactionRule) -> Result<(), StorageError> {
        let conn = self.conn.lock();
        let ner_types_json = rule
            .ner_entity_types
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        let mime_types_json = serde_json::to_string(&rule.mime_types)?;

        conn.execute(
            "INSERT INTO redaction_rules (id, name, description, rule_type, pattern, ner_entity_types, mime_types, action, replacement, enabled, priority)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                rule.id,
                rule.name,
                rule.description,
                format!("{:?}", rule.rule_type),
                rule.pattern,
                ner_types_json,
                mime_types_json,
                format!("{:?}", rule.action),
                rule.replacement,
                rule.enabled as i32,
                rule.priority,
            ],
        )?;
        Ok(())
    }

    pub fn get_redaction_rules(&self) -> Result<Vec<RedactionRule>, StorageError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, name, description, rule_type, pattern, ner_entity_types, mime_types, action, replacement, enabled, priority
             FROM redaction_rules ORDER BY priority DESC"
        )?;

        let rules = stmt
            .query_map([], |row| {
                let ner_types_json: Option<String> = row.get(5)?;
                let mime_types_json: String = row.get(6)?;

                Ok(RedactionRule {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    rule_type: serde_json::from_str(&format!("\"{}\"", row.get::<_, String>(3)?))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    pattern: row.get(4)?,
                    ner_entity_types: ner_types_json
                        .map(|j| serde_json::from_str(&j))
                        .transpose()
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    mime_types: serde_json::from_str(&mime_types_json)
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    action: serde_json::from_str(&format!("\"{}\"", row.get::<_, String>(7)?))
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    replacement: row.get(8)?,
                    enabled: row.get::<_, i32>(9)? != 0,
                    priority: row.get(10)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(rules)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("No data directory found")]
    NoDataDir,
    #[error("Date parse error: {0}")]
    DateParse(#[from] chrono::ParseError),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

impl Default for SqliteStorage {
    fn default() -> Self {
        Self::new().expect("Failed to create default storage")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trust_anchors_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let storage = SqliteStorage::new_in(dir.path()).unwrap();
        let original = storage.get_trust_anchors().unwrap();
        let result = (|| -> Result<(), StorageError> {
            storage.set_trust_anchors(&["anchor-a".to_string(), "anchor-b".to_string()])?;
            assert_eq!(
                storage.get_trust_anchors()?,
                vec!["anchor-a".to_string(), "anchor-b".to_string()]
            );
            storage.set_trust_anchors(&[])?;
            assert!(storage.get_trust_anchors()?.is_empty());
            Ok(())
        })();
        storage.set_trust_anchors(&original).unwrap();
        result.unwrap();
    }
}
