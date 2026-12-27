use crate::models::{
    CustodyEntry, EvidenceMetadata, HashRecord, Manifest, ManifestEntry, ManifestFormat,
    SignatureRecord,
};
use std::collections::HashMap;

pub struct ManifestEngine;

impl ManifestEngine {
    pub fn new() -> Self {
        Self
    }

    pub fn create_manifest(
        &self,
        project_id: String,
        name: String,
        created_by: String,
        format: ManifestFormat,
    ) -> Manifest {
        Manifest::new(project_id, name, created_by, format)
    }

    pub fn add_entry(
        &self,
        manifest: &mut Manifest,
        evidence_id: String,
        name: String,
        hash_records: Vec<HashRecord>,
        metadata: EvidenceMetadata,
        custody_snapshot: Vec<CustodyEntry>,
    ) {
        let entry = ManifestEntry { evidence_id, name, hash_records, metadata, custody_snapshot };
        manifest.entries.push(entry);
    }

    pub fn compute_merkle_root(&self, manifest: &Manifest) -> Option<String> {
        if manifest.entries.is_empty() {
            return None;
        }

        let leaf_hashes: Vec<String> = manifest
            .entries
            .iter()
            .flat_map(|entry| entry.hash_records.iter().map(|h| h.digest.clone()))
            .collect();

        if leaf_hashes.is_empty() {
            return None;
        }

        Some(self.build_merkle_tree(leaf_hashes))
    }

    fn build_merkle_tree(&self, mut hashes: Vec<String>) -> String {
        use blake3;

        while hashes.len() > 1 {
            let mut next_level = Vec::new();
            for chunk in hashes.chunks(2) {
                let combined = if chunk.len() == 2 {
                    format!("{}{}", chunk[0], chunk[1])
                } else {
                    chunk[0].clone()
                };
                let hash = blake3::hash(combined.as_bytes());
                next_level.push(hex::encode(hash.as_bytes()));
            }
            hashes = next_level;
        }
        hashes[0].clone()
    }

    pub fn finalize_manifest(&self, manifest: &mut Manifest, created_by: &str) {
        manifest.merkle_root = self.compute_merkle_root(manifest);
        manifest.created_by = created_by.to_string();
    }

    pub fn export_manifest(
        &self,
        manifest: &Manifest,
        format: ManifestFormat,
    ) -> Result<String, ManifestError> {
        match format {
            ManifestFormat::Json => Ok(serde_json::to_string_pretty(manifest)?),
            ManifestFormat::JsonLines => {
                let mut lines = Vec::new();
                lines.push(serde_json::to_string(&serde_json::json!({
                    "type": "manifest_header",
                    "id": manifest.id,
                    "version": manifest.version,
                    "created_at": manifest.created_at,
                    "created_by": manifest.created_by,
                    "name": manifest.name,
                    "merkle_root": manifest.merkle_root,
                    "previous_manifest_id": manifest.previous_manifest_id,
                }))?);
                for entry in &manifest.entries {
                    lines.push(serde_json::to_string(&serde_json::json!({
                        "type": "manifest_entry",
                        "evidence_id": entry.evidence_id,
                        "name": entry.name,
                        "hash_records": entry.hash_records,
                        "metadata": entry.metadata,
                        "custody_snapshot": entry.custody_snapshot,
                    }))?);
                }
                for sig in &manifest.signatures {
                    lines.push(serde_json::to_string(&serde_json::json!({
                        "type": "manifest_signature",
                        "signature": sig,
                    }))?);
                }
                Ok(lines.join("\n"))
            }
            ManifestFormat::Csv => {
                let mut wtr = csv::Writer::from_writer(vec![]);
                wtr.write_record(&[
                    "evidence_id",
                    "name",
                    "algorithm",
                    "digest",
                    "computed_at",
                    "computed_by",
                ])?;
                for entry in &manifest.entries {
                    for hash in &entry.hash_records {
                        wtr.write_record(&[
                            &entry.evidence_id,
                            &entry.name,
                            &format!("{:?}", hash.algorithm),
                            &hash.digest,
                            &hash.computed_at.to_rfc3339(),
                            &hash.computed_by,
                        ])?;
                    }
                }
                wtr.flush()?;
                Ok(String::from_utf8(wtr.into_inner().map_err(|e| e.into_error())?)?)
            }
            ManifestFormat::Xml => Ok(quick_xml::se::to_string(manifest)?),
        }
    }

    pub fn import_manifest(
        &self,
        data: &str,
        format: ManifestFormat,
    ) -> Result<Manifest, ManifestError> {
        match format {
            ManifestFormat::Json => Ok(serde_json::from_str(data)?),
            ManifestFormat::JsonLines => {
                let mut manifest = Manifest::new(
                    "".to_string(),
                    "Imported".to_string(),
                    "import".to_string(),
                    ManifestFormat::JsonLines,
                );
                for line in data.lines() {
                    let value: serde_json::Value = serde_json::from_str(line)?;
                    if value["type"] == "manifest_header" {
                        manifest.id = value["id"].as_str().unwrap_or("").to_string();
                        manifest.version = value["version"].as_u64().unwrap_or(1) as u32;
                        manifest.name = value["name"].as_str().unwrap_or("").to_string();
                        manifest.merkle_root = value["merkle_root"].as_str().map(String::from);
                        manifest.previous_manifest_id =
                            value["previous_manifest_id"].as_str().map(String::from);
                    }
                }
                Ok(manifest)
            }
            _ => Err(ManifestError::UnsupportedFormat),
        }
    }

    pub fn chain_manifests(&self, previous: &Manifest, current: &mut Manifest) {
        current.previous_manifest_id = Some(previous.id.clone());
        current.version = previous.version + 1;
    }

    pub fn get_supported_formats(&self) -> Vec<ManifestFormat> {
        vec![
            ManifestFormat::Json,
            ManifestFormat::JsonLines,
            ManifestFormat::Csv,
            ManifestFormat::Xml,
        ]
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ManifestError {
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("CSV error: {0}")]
    Csv(#[from] csv::Error),
    #[error("XML error: {0}")]
    Xml(#[from] quick_xml::Error),
    #[error("XML de error: {0}")]
    XmlDe(#[from] quick_xml::de::DeError),
    #[error("UTF-8 error: {0}")]
    Utf8(#[from] std::string::FromUtf8Error),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Unsupported format")]
    UnsupportedFormat,
}

impl Default for ManifestEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{EvidenceMetadata, HashAlgorithm, HashRecord};

    #[test]
    fn test_create_manifest() {
        let engine = ManifestEngine::new();
        let manifest = engine.create_manifest(
            "project-1".to_string(),
            "Test Manifest".to_string(),
            "user".to_string(),
            ManifestFormat::Json,
        );
        assert_eq!(manifest.name, "Test Manifest");
        assert_eq!(manifest.project_id, "project-1");
    }

    #[test]
    fn test_add_entry() {
        let engine = ManifestEngine::new();
        let mut manifest = engine.create_manifest(
            "project-1".to_string(),
            "Test".to_string(),
            "user".to_string(),
            ManifestFormat::Json,
        );

        let hash = HashRecord::new(
            "evidence-1".to_string(),
            HashAlgorithm::Blake3,
            "abc123".to_string(),
            "user".to_string(),
        );

        engine.add_entry(
            &mut manifest,
            "evidence-1".to_string(),
            "test.txt".to_string(),
            vec![hash],
            EvidenceMetadata::default(),
            vec![],
        );

        assert_eq!(manifest.entries.len(), 1);
    }

    #[test]
    fn test_merkle_root() {
        let engine = ManifestEngine::new();
        let mut manifest = engine.create_manifest(
            "project-1".to_string(),
            "Test".to_string(),
            "user".to_string(),
            ManifestFormat::Json,
        );

        for i in 0..4 {
            let hash = HashRecord::new(
                format!("evidence-{}", i),
                HashAlgorithm::Blake3,
                format!("hash{}", i),
                "user".to_string(),
            );
            engine.add_entry(
                &mut manifest,
                format!("evidence-{}", i),
                format!("file{}.txt", i),
                vec![hash],
                EvidenceMetadata::default(),
                vec![],
            );
        }

        let root = engine.compute_merkle_root(&manifest);
        assert!(root.is_some());
    }

    #[test]
    fn test_export_json() {
        let engine = ManifestEngine::new();
        let manifest = engine.create_manifest(
            "project-1".to_string(),
            "Test".to_string(),
            "user".to_string(),
            ManifestFormat::Json,
        );

        let exported = engine
            .export_manifest(&manifest, ManifestFormat::Json)
            .unwrap();
        assert!(exported.contains("project-1"));
    }
}
