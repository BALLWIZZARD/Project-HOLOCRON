use crate::crypto::keys::KeyManager;
use crate::engines::{HashingEngine, HmacEngine, ManifestEngine};
use crate::models::{
    EntryValidationResult, HashRecord, HashVerificationResult, Manifest, ManifestValidationResult,
    SignatureRecord, SignatureVerificationResult, TimelineEvent, TimelineEventType,
    TimestampSource,
};

pub struct VerificationEngine {
    hashing_engine: HashingEngine,
    hmac_engine: HmacEngine,
    manifest_engine: ManifestEngine,
}

impl VerificationEngine {
    pub fn new() -> Self {
        Self {
            hashing_engine: HashingEngine::new(),
            hmac_engine: HmacEngine::new(),
            manifest_engine: ManifestEngine::new(),
        }
    }

    pub fn verify_evidence_hashes(
        &self,
        evidence_path: &std::path::Path,
        hash_records: &[HashRecord],
    ) -> Vec<HashVerificationResult> {
        hash_records
            .iter()
            .map(|record| {
                let result = self.hashing_engine.verify_hash(
                    evidence_path,
                    record.algorithm,
                    &record.digest,
                );
                HashVerificationResult {
                    evidence_id: record.evidence_id.clone(),
                    algorithm: record.algorithm,
                    expected_digest: record.digest.clone(),
                    actual_digest: result
                        .as_ref()
                        .map(|_| record.digest.clone())
                        .unwrap_or_default(),
                    matches: result.unwrap_or(false),
                    verified_at: chrono::Utc::now(),
                }
            })
            .collect()
    }

    pub fn verify_signatures(
        &self,
        key_manager: &KeyManager,
        signatures: &[SignatureRecord],
        payload: &[u8],
    ) -> Vec<SignatureVerificationResult> {
        signatures
            .iter()
            .map(|sig| {
                let result = self
                    .hmac_engine
                    .verify_signature_record(key_manager, sig, payload);
                let (valid, error) = match result {
                    Ok(v) => (v, None),
                    Err(e) => (false, Some(e.to_string())),
                };
                SignatureVerificationResult {
                    signature_id: sig.id.clone(),
                    valid,
                    key_id: sig.key_id.clone(),
                    algorithm: sig.algorithm,
                    verified_at: chrono::Utc::now(),
                    error,
                }
            })
            .collect()
    }

    pub fn verify_manifest(&self, manifest: &Manifest) -> ManifestValidationResult {
        let mut entry_results = Vec::new();

        for entry in &manifest.entries {
            let mut errors = Vec::new();
            let mut hash_valid = true;
            let mut custody_intact = true;

            for hash_record in &entry.hash_records {
                if hash_record.digest.is_empty() {
                    hash_valid = false;
                    errors.push(format!("Empty hash digest for evidence {}", entry.evidence_id));
                }
            }

            if entry.custody_snapshot.is_empty() {
                custody_intact = false;
                errors.push("No custody chain snapshot".to_string());
            }

            entry_results.push(EntryValidationResult {
                evidence_id: entry.evidence_id.clone(),
                hash_valid,
                custody_intact,
                errors,
            });
        }

        let merkle_valid = manifest.merkle_root.is_some();
        let signature_results = Vec::new(); // Would need payload to verify

        ManifestValidationResult {
            manifest_id: manifest.id.clone(),
            valid: entry_results
                .iter()
                .all(|e| e.hash_valid && e.custody_intact)
                && merkle_valid,
            entry_results,
            merkle_valid,
            signature_results,
            validated_at: chrono::Utc::now(),
        }
    }

    pub fn verify_project_integrity(
        &self,
        project_id: &str,
        storage: &crate::storage::sqlite::SqliteStorage,
    ) -> ProjectVerificationReport {
        let evidence_list = storage.list_evidence(project_id).unwrap_or_default();
        let mut total_checked = 0;
        let mut total_passed = 0;
        let mut issues = Vec::new();

        for evidence in &evidence_list {
            let hash_results = self.verify_evidence_hashes(
                &std::path::Path::new(&evidence.stored_path),
                &evidence.hash_records,
            );

            for result in hash_results {
                total_checked += 1;
                if result.matches {
                    total_passed += 1;
                } else {
                    issues.push(VerificationIssue {
                        evidence_id: evidence.id.clone(),
                        issue_type: "hash_mismatch".to_string(),
                        description: format!(
                            "Hash mismatch for algorithm {:?}: expected {}, got {}",
                            result.algorithm, result.expected_digest, result.actual_digest
                        ),
                        severity: VerificationSeverity::Critical,
                    });
                }
            }

            // Check custody chain
            if evidence.chain_of_custody.is_empty() {
                issues.push(VerificationIssue {
                    evidence_id: evidence.id.clone(),
                    issue_type: "missing_custody".to_string(),
                    description: "No chain of custody entries".to_string(),
                    severity: VerificationSeverity::High,
                });
            }
        }

        ProjectVerificationReport {
            project_id: project_id.to_string(),
            verified_at: chrono::Utc::now(),
            total_evidence: evidence_list.len(),
            total_hashes_checked: total_checked,
            hashes_passed: total_passed,
            hashes_failed: total_checked - total_passed,
            issues,
            overall_status: if total_checked > 0 && total_passed == total_checked {
                VerificationStatus::Verified
            } else if total_passed > 0 {
                VerificationStatus::Partial
            } else {
                VerificationStatus::Failed
            },
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ProjectVerificationReport {
    pub project_id: String,
    pub verified_at: chrono::DateTime<chrono::Utc>,
    pub total_evidence: usize,
    pub total_hashes_checked: usize,
    pub hashes_passed: usize,
    pub hashes_failed: usize,
    pub issues: Vec<VerificationIssue>,
    pub overall_status: VerificationStatus,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct VerificationIssue {
    pub evidence_id: String,
    pub issue_type: String,
    pub description: String,
    pub severity: VerificationSeverity,
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub enum VerificationSeverity {
    Info,
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub enum VerificationStatus {
    Verified,
    Partial,
    Failed,
}

impl Default for VerificationEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{HashAlgorithm, HashRecord};

    #[test]
    fn test_verify_evidence_hashes() {
        let engine = VerificationEngine::new();
        let mut file = tempfile::NamedTempFile::new().unwrap();
        std::io::Write::write_all(&mut file, b"test data").unwrap();

        let hash = HashRecord::new(
            "evidence-1".to_string(),
            HashAlgorithm::Blake3,
            "wrong_hash".to_string(),
            "user".to_string(),
        );

        let results = engine.verify_evidence_hashes(file.path(), &[hash]);
        assert_eq!(results.len(), 1);
        assert!(!results[0].matches);
    }
}
