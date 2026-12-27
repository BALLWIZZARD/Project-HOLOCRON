use crate::models::evidence::EvidenceCategory;
use crate::models::{
    EvidenceItem, Gap, GapReport, GapSeverity, GapSummary, GapType, ReadinessAssessment,
    ReadinessLevel, SequenceRange, TimeRange, Timeline,
};
use std::collections::{HashMap, HashSet};

pub struct GapEngine {
    temporal_threshold_hours: f64,
    sequence_pattern_regex: regex::Regex,
}

impl GapEngine {
    pub fn new() -> Self {
        Self {
            temporal_threshold_hours: 24.0,
            sequence_pattern_regex: regex::Regex::new(r"(\d+)").unwrap(),
        }
    }
    pub fn with_temporal_threshold(mut self, hours: f64) -> Self {
        self.temporal_threshold_hours = hours;
        self
    }

    pub fn detect_gaps(
        &self,
        project_id: String,
        timeline: &Timeline,
        evidence: &[EvidenceItem],
    ) -> GapReport {
        self.detect_gaps_with_orphans(project_id, timeline, evidence, &[])
    }

    pub fn detect_gaps_with_orphans(
        &self,
        project_id: String,
        timeline: &Timeline,
        evidence: &[EvidenceItem],
        orphan_ids: &[String],
    ) -> GapReport {
        let mut gaps = Vec::new();
        gaps.extend(self.detect_temporal_gaps(&project_id, timeline));
        gaps.extend(self.detect_sequence_gaps(&project_id, evidence));
        gaps.extend(self.detect_hash_chain_gaps(&project_id, evidence));
        gaps.extend(self.detect_custody_gaps(&project_id, evidence));
        gaps.extend(self.detect_metadata_gaps(&project_id, evidence));
        gaps.extend(self.detect_duplicate_hash_gaps(&project_id, evidence));
        gaps.extend(self.detect_missing_description_gaps(&project_id, evidence));
        gaps.extend(self.detect_missing_category_gaps(&project_id, evidence));
        gaps.extend(self.detect_orphan_gaps(&project_id, evidence, orphan_ids));
        gaps.extend(self.detect_proof_chain_gaps(&project_id, evidence));
        gaps.sort_by(|a, b| {
            b.severity
                .cmp(&a.severity)
                .then_with(|| a.title.cmp(&b.title))
        });
        let readiness = self.assess_readiness(evidence, orphan_ids, &gaps);
        let mut summary = self.compute_summary(&gaps);
        summary.readiness_score = readiness.score;
        summary.readiness_level = readiness.level.clone();
        summary.evidence_count = evidence.len();
        GapReport {
            id: uuid::Uuid::now_v7().to_string(),
            project_id,
            generated_at: chrono::Utc::now(),
            gaps,
            summary,
            readiness_score: readiness.score,
            readiness_level: readiness.level.clone(),
            readiness_risk_label: readiness.risk_label.clone(),
            evidence_count: evidence.len(),
        }
    }

    pub fn evidence_description(item: &EvidenceItem) -> Option<String> {
        for key in ["description", "summary", "desc"] {
            if let Some(v) = item.metadata.custom.get(key).and_then(|v| v.as_str()) {
                if !v.trim().is_empty() {
                    return Some(v.trim().to_string());
                }
            }
        }
        if let Some(doc) = &item.metadata.document {
            for cand in [doc.subject.as_deref(), doc.title.as_deref()] {
                if let Some(v) = cand {
                    if !v.trim().is_empty() {
                        return Some(v.trim().to_string());
                    }
                }
            }
        }
        None
    }

    pub fn has_category(item: &EvidenceItem) -> bool {
        if item.category != EvidenceCategory::Other {
            return true;
        }
        item.metadata
            .custom
            .get("category")
            .and_then(|v| v.as_str())
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false)
    }

    fn haystack(item: &EvidenceItem) -> String {
        let mut s =
            format!("{} {} {:?} {}", item.name, item.tags.join(" "), item.category, item.mime_type)
                .to_lowercase();
        for key in ["proof_type", "proofType", "type", "category", "kind"] {
            if let Some(v) = item.metadata.custom.get(key).and_then(|v| v.as_str()) {
                s.push(' ');
                s.push_str(&v.to_lowercase());
            }
        }
        s
    }
    fn contains_any(hay: &str, needles: &[&str]) -> bool {
        needles.iter().any(|n| hay.contains(n))
    }

    fn proof_rules(evidence: &[EvidenceItem]) -> Vec<ProofRule> {
        let receipt: Vec<&EvidenceItem> = evidence
            .iter()
            .filter(|e| {
                Self::contains_any(
                    &Self::haystack(e),
                    &["receipt", "invoice", "payment", "paid-invoice", "billing"],
                )
            })
            .collect();
        let delivery: Vec<&EvidenceItem> = evidence
            .iter()
            .filter(|e| {
                Self::contains_any(
                    &Self::haystack(e),
                    &[
                        "delivery",
                        "shipment",
                        "dispatch",
                        "proof-of-delivery",
                        "proof of delivery",
                        "handover",
                        "hand-over",
                        "delivered",
                        "tracking",
                    ],
                )
            })
            .collect();
        let contracts: Vec<&EvidenceItem> = evidence
            .iter()
            .filter(|e| Self::contains_any(&Self::haystack(e), &["contract", "agreement"]))
            .collect();
        let any_signed = evidence.iter().any(|e| !e.signatures.is_empty());
        let mut rules = Vec::new();
        if !receipt.is_empty() {
            rules.push(ProofRule { passed: !delivery.is_empty(), ids: receipt.iter().map(|e| e.id.clone()).collect(),
                title: "Receipt/payment present but no delivery evidence".into(),
                description: "A receipt, invoice or payment record exists, but no delivery, shipment or handover evidence completes the proof chain.".into(),
                suggestion: "Add delivery evidence (delivery note, proof-of-delivery, handover photo/record) linked to this receipt.".into() });
        }
        if !delivery.is_empty() {
            rules.push(ProofRule { passed: !receipt.is_empty(), ids: delivery.iter().map(|e| e.id.clone()).collect(),
                title: "Delivery evidence present but no receipt/payment proof".into(),
                description: "Delivery or shipment evidence exists, but no receipt, invoice or payment record completes the proof chain.".into(),
                suggestion: "Add the matching receipt, invoice or payment record for this delivery.".into() });
        }
        if !contracts.is_empty() {
            rules.push(ProofRule { passed: any_signed, ids: contracts.iter().map(|e| e.id.clone()).collect(),
                title: "Contract/agreement present but nothing is signed".into(),
                description: "A contract or agreement is in the project, but no evidence item carries a signature.".into(),
                suggestion: "Sign the contract/agreement (and related evidence) so the proof chain is verifiable.".into() });
        }
        rules
    }

    pub fn assess_readiness(
        &self,
        evidence: &[EvidenceItem],
        orphan_ids: &[String],
        gaps: &[Gap],
    ) -> ReadinessAssessment {
        let orphan_set: HashSet<&str> = orphan_ids.iter().map(|s| s.as_str()).collect();
        let mut digest_counts: HashMap<String, usize> = HashMap::new();
        let mut per_item_digests: Vec<HashSet<String>> = Vec::new();
        for item in evidence {
            let digests: HashSet<String> =
                item.hash_records.iter().map(|h| h.digest.clone()).collect();
            for d in &digests {
                *digest_counts.entry(d.clone()).or_insert(0) += 1;
            }
            per_item_digests.push(digests);
        }
        let mut total = 0usize;
        let mut passed = 0usize;
        let mut failed = Vec::new();
        for (idx, item) in evidence.iter().enumerate() {
            let checks: Vec<(bool, &'static str)> = vec![
                (Self::evidence_description(item).is_some(), "missing description"),
                (Self::has_category(item), "missing category"),
                (!item.hash_records.is_empty(), "missing hash"),
                (!item.chain_of_custody.is_empty(), "missing custody chain"),
                (
                    !orphan_set.contains(item.id.as_str()) && !item.stored_path.trim().is_empty(),
                    "orphan/missing stored file",
                ),
                (
                    !per_item_digests[idx]
                        .iter()
                        .any(|d| digest_counts.get(d).copied().unwrap_or(0) > 1),
                    "duplicate hash",
                ),
            ];
            for (ok, label) in checks {
                total += 1;
                if ok {
                    passed += 1;
                } else if !failed.contains(&label) {
                    failed.push(label);
                }
            }
        }
        for rule in Self::proof_rules(evidence) {
            total += 1;
            if rule.passed {
                passed += 1;
            } else if !failed.contains(&"incomplete proof chain") {
                failed.push("incomplete proof chain");
            }
        }
        let score = if total == 0 || evidence.is_empty() {
            0
        } else {
            ((passed as f64 / total as f64) * 100.0).round() as u32
        };
        let level = if evidence.is_empty() {
            ReadinessLevel::Incomplete
        } else {
            ReadinessLevel::from_score(score)
        };
        let count = |sev: GapSeverity| {
            gaps.iter()
                .filter(|g| g.severity == sev && !g.resolved)
                .count()
        };
        let explanation = if evidence.is_empty() {
            "No evidence in this project yet — add evidence to compute readiness.".to_string()
        } else if failed.is_empty() {
            format!("All {total} readiness checks passed for {} evidence item(s).", evidence.len())
        } else {
            format!("{passed}/{total} readiness checks passed. Failing: {}.", failed.join(", "))
        };
        ReadinessAssessment {
            risk_label: level.as_str().to_string(),
            level,
            score,
            evidence_count: evidence.len(),
            gap_count: gaps.iter().filter(|g| !g.resolved).count(),
            critical_count: count(GapSeverity::Critical),
            high_count: count(GapSeverity::High),
            medium_count: count(GapSeverity::Medium),
            low_count: count(GapSeverity::Low),
            informational_count: count(GapSeverity::Informational),
            checks_total: total,
            checks_passed: passed,
            explanation,
        }
    }

    fn gap(
        project_id: &str,
        ty: GapType,
        sev: GapSeverity,
        title: String,
        desc: String,
        ids: Vec<String>,
        suggestion: &str,
    ) -> Gap {
        Gap::new(project_id.to_string(), ty, sev, title, desc, ids)
            .with_suggested_resolution(suggestion.to_string())
    }

    fn detect_missing_description_gaps(
        &self,
        project_id: &str,
        evidence: &[EvidenceItem],
    ) -> Vec<Gap> {
        evidence.iter().filter(|e| Self::evidence_description(e).is_none())
            .map(|e| Self::gap(project_id, GapType::MissingDescription, GapSeverity::Low,
                format!("Missing description: {}", e.name),
                "Evidence has no description (custom description, document title or subject is empty).".into(),
                vec![e.id.clone()], "Add a description explaining what this item proves and where it came from."))
            .collect()
    }

    fn detect_missing_category_gaps(
        &self,
        project_id: &str,
        evidence: &[EvidenceItem],
    ) -> Vec<Gap> {
        evidence.iter().filter(|e| !Self::has_category(e))
            .map(|e| Self::gap(project_id, GapType::MissingCategory, GapSeverity::Low,
                format!("Missing category: {}", e.name),
                "Evidence category is 'Other' (uncategorized).".into(),
                vec![e.id.clone()], "Assign a category (Document, Image, Receipt, Delivery, Contract, ...) to this item."))
            .collect()
    }

    fn detect_orphan_gaps(
        &self,
        project_id: &str,
        evidence: &[EvidenceItem],
        orphan_ids: &[String],
    ) -> Vec<Gap> {
        let set: HashSet<&str> = orphan_ids.iter().map(|s| s.as_str()).collect();
        let mut out = Vec::new();
        for e in evidence {
            if set.contains(e.id.as_str()) || e.stored_path.trim().is_empty() {
                out.push(Self::gap(
                    project_id,
                    GapType::OrphanFile,
                    GapSeverity::High,
                    format!("Orphan file: {}", e.name),
                    format!("Stored evidence file is missing or unreferenced: {}", e.stored_path),
                    vec![e.id.clone()],
                    "Re-import the file or remove the orphaned evidence record, then re-hash it.",
                ));
            }
        }
        out
    }

    fn detect_proof_chain_gaps(&self, project_id: &str, evidence: &[EvidenceItem]) -> Vec<Gap> {
        Self::proof_rules(evidence)
            .into_iter()
            .filter(|r| !r.passed)
            .map(|r| {
                Self::gap(
                    project_id,
                    GapType::MissingProofChain,
                    GapSeverity::Medium,
                    r.title,
                    r.description,
                    r.ids,
                    &r.suggestion,
                )
            })
            .collect()
    }

    fn detect_temporal_gaps(&self, project_id: &str, timeline: &Timeline) -> Vec<Gap> {
        let mut gaps = Vec::new();
        let threshold = chrono::Duration::hours(self.temporal_threshold_hours as i64);
        let mut sorted = timeline.events.clone();
        sorted.sort_by(|a, b| a.timestamp.cmp(&b.timestamp));
        for w in sorted.windows(2) {
            let diff = w[1].timestamp - w[0].timestamp;
            if diff > threshold {
                let mut ids = vec![];
                if let Some(id) = &w[0].evidence_id {
                    ids.push(id.clone());
                }
                if let Some(id) = &w[1].evidence_id {
                    ids.push(id.clone());
                }
                gaps.push(Self::gap(project_id, GapType::Temporal, Self::calculate_temporal_severity(diff),
                    "Temporal gap detected".into(), format!("Gap of {} between events", Self::format_duration(diff)), ids,
                    "Check whether evidence from the gap period is missing, or document why no evidence exists for that period.")
                    .with_time_range(TimeRange { start: w[0].timestamp, end: w[1].timestamp,
                        expected_interval: Some(format!("{} hours", self.temporal_threshold_hours)), actual_interval: Self::format_duration(diff) }));
            }
        }
        gaps
    }

    fn calculate_temporal_severity(diff: chrono::Duration) -> GapSeverity {
        let h = diff.num_hours() as f64;
        if h > 168.0 {
            GapSeverity::Critical
        } else if h > 72.0 {
            GapSeverity::High
        } else if h > 24.0 {
            GapSeverity::Medium
        } else {
            GapSeverity::Low
        }
    }
    fn format_duration(d: chrono::Duration) -> String {
        let h = d.num_hours();
        let days = h / 24;
        if days > 0 {
            format!("{}d {}h", days, h % 24)
        } else {
            format!("{}h", h)
        }
    }

    fn detect_sequence_gaps(&self, project_id: &str, evidence: &[EvidenceItem]) -> Vec<Gap> {
        let mut sequences: HashMap<String, Vec<u64>> = HashMap::new();
        for item in evidence {
            if let Some(num) = self.extract_sequence_number(&item.name) {
                sequences
                    .entry(format!("{:?}", item.category))
                    .or_default()
                    .push(num);
            }
        }
        let mut gaps = Vec::new();
        for (category, mut nums) in sequences {
            nums.sort();
            nums.dedup();
            for w in nums.windows(2) {
                if w[1] > w[0] + 1 {
                    let missing: Vec<u64> = (w[0] + 1..w[1]).collect();
                    gaps.push(Self::gap(project_id, GapType::Sequence, GapSeverity::Medium,
                        format!("Sequence gap in {}", category), format!("Missing sequence numbers: {:?}", missing), vec![],
                        "Locate the missing numbered item(s) or note why the number was skipped.")
                        .with_sequence_range(SequenceRange { expected_start: w[0], expected_end: w[1], actual_start: w[0], actual_end: w[1], missing }));
                }
            }
        }
        gaps
    }

    fn extract_sequence_number(&self, name: &str) -> Option<u64> {
        self.sequence_pattern_regex
            .find_iter(name)
            .filter_map(|m| m.as_str().parse().ok())
            .last()
    }

    fn detect_hash_chain_gaps(&self, project_id: &str, evidence: &[EvidenceItem]) -> Vec<Gap> {
        let mut gaps = Vec::new();
        for item in evidence {
            if item.hash_records.is_empty() {
                gaps.push(Self::gap(
                    project_id,
                    GapType::HashChain,
                    GapSeverity::High,
                    format!("Missing hash for evidence: {}", item.name),
                    "Evidence has no computed hashes".into(),
                    vec![item.id.clone()],
                    "Compute a hash (e.g. Blake3/SHA-256) for this item.",
                ));
            }
            let algos: HashSet<_> = item.hash_records.iter().map(|h| h.algorithm).collect();
            if !item.hash_records.is_empty() && algos.len() < 2 && item.size > 1024 * 1024 {
                gaps.push(Self::gap(
                    project_id,
                    GapType::HashChain,
                    GapSeverity::Low,
                    format!("Single hash algorithm for large file: {}", item.name),
                    "Consider computing multiple hash algorithms for large files".into(),
                    vec![item.id.clone()],
                    "Compute a second hash algorithm for redundancy on large files.",
                ));
            }
        }
        gaps
    }

    fn detect_custody_gaps(&self, project_id: &str, evidence: &[EvidenceItem]) -> Vec<Gap> {
        let mut gaps = Vec::new();
        for item in evidence {
            let custody = &item.chain_of_custody;
            if custody.is_empty() {
                gaps.push(Self::gap(
                    project_id,
                    GapType::Custody,
                    GapSeverity::High,
                    format!("No custody chain for: {}", item.name),
                    "Evidence has no chain of custody entries".into(),
                    vec![item.id.clone()],
                    "Record how this item was collected, by whom, and when.",
                ));
                continue;
            }
            for w in custody.windows(2) {
                let diff = w[1].timestamp - w[0].timestamp;
                if diff > chrono::Duration::hours(24) {
                    gaps.push(Self::gap(
                        project_id,
                        GapType::Custody,
                        GapSeverity::Medium,
                        format!("Custody gap for: {}", item.name),
                        format!("{} gap between custody entries", Self::format_duration(diff)),
                        vec![item.id.clone()],
                        "Document where the item was held during the gap between custody entries.",
                    ));
                }
            }
            if let Some(last) = custody.last() {
                if !matches!(
                    last.action,
                    crate::models::evidence::CustodyAction::Stored
                        | crate::models::evidence::CustodyAction::Destroyed
                ) {
                    gaps.push(Self::gap(
                        project_id,
                        GapType::Custody,
                        GapSeverity::Informational,
                        format!("Open custody chain for: {}", item.name),
                        format!("Last action was {:?}, consider closing chain", last.action),
                        vec![item.id.clone()],
                        "Close the custody chain once the item is stored.",
                    ));
                }
            }
        }
        gaps
    }

    fn detect_metadata_gaps(&self, project_id: &str, evidence: &[EvidenceItem]) -> Vec<Gap> {
        let mut gaps = Vec::new();
        for item in evidence {
            let mut missing = Vec::new();
            if item.metadata.filesystem.is_none() {
                missing.push("filesystem metadata");
            }
            if item.metadata.exif.is_none()
                && matches!(item.category, EvidenceCategory::Image | EvidenceCategory::Video)
            {
                missing.push("EXIF metadata");
            }
            if item.metadata.document.is_none()
                && matches!(item.category, EvidenceCategory::Document)
            {
                missing.push("document properties");
            }
            if !missing.is_empty() {
                gaps.push(Self::gap(
                    project_id,
                    GapType::Metadata,
                    GapSeverity::Low,
                    format!("Incomplete metadata for: {}", item.name),
                    format!("Missing: {}", missing.join(", ")),
                    vec![item.id.clone()],
                    "Re-extract metadata for this item, or add the missing properties manually.",
                ));
            }
        }
        gaps
    }

    fn detect_duplicate_hash_gaps(&self, project_id: &str, evidence: &[EvidenceItem]) -> Vec<Gap> {
        let mut map: HashMap<String, Vec<String>> = HashMap::new();
        for item in evidence {
            let mut seen = HashSet::new();
            for h in &item.hash_records {
                if seen.insert(h.digest.clone()) {
                    map.entry(h.digest.clone())
                        .or_default()
                        .push(item.id.clone());
                }
            }
        }
        map.into_iter().filter(|(_, ids)| ids.len() > 1)
            .map(|(digest, ids)| Self::gap(project_id, GapType::DuplicateHash, GapSeverity::Medium,
                "Duplicate evidence detected (same hash)".into(),
                format!("Multiple files share the same hash ({}…): {} item(s). Keep one canonical copy or document why both exist.", &digest[..digest.len().min(16)], ids.len()),
                ids, "Remove the duplicate or document why the duplicate copy is retained."))
            .collect()
    }
    // Back-compat alias used by older internal callers/tests.
    fn detect_redundancy_gaps(&self, project_id: &str, evidence: &[EvidenceItem]) -> Vec<Gap> {
        self.detect_duplicate_hash_gaps(project_id, evidence)
    }

    fn compute_summary(&self, gaps: &[Gap]) -> GapSummary {
        let mut by_severity = HashMap::new();
        let mut by_type = HashMap::new();
        for gap in gaps {
            *by_severity.entry(gap.severity).or_insert(0) += 1;
            *by_type.entry(gap.gap_type).or_insert(0) += 1;
        }
        GapSummary {
            total: gaps.len(),
            by_severity,
            by_type,
            resolved: gaps.iter().filter(|g| g.resolved).count(),
            unresolved: gaps.iter().filter(|g| !g.resolved).count(),
            readiness_score: 0,
            readiness_level: ReadinessLevel::Incomplete,
            evidence_count: 0,
        }
    }
}

struct ProofRule {
    passed: bool,
    ids: Vec<String>,
    title: String,
    description: String,
    suggestion: String,
}

impl Default for GapEngine {
    fn default() -> Self {
        Self::new()
    }
}

trait GapExt {
    fn with_time_range(self, range: TimeRange) -> Self;
    fn with_sequence_range(self, range: SequenceRange) -> Self;
    fn with_suggested_resolution(self, s: String) -> Self;
}
impl GapExt for Gap {
    fn with_time_range(mut self, range: TimeRange) -> Self {
        self.time_range = Some(range);
        self
    }
    fn with_sequence_range(mut self, range: SequenceRange) -> Self {
        self.sequence_range = Some(range);
        self
    }
    fn with_suggested_resolution(mut self, s: String) -> Self {
        self.suggested_resolution = Some(s);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{
        HashAlgorithm, HashRecord, TimelineEvent, TimelineEventType, TimestampSource,
    };
    use chrono::Utc;

    fn ev(name: &str) -> EvidenceItem {
        let mut e = EvidenceItem::new(
            "p1".into(),
            name.into(),
            format!("/{}", name),
            format!("/s/{}", name),
            "text/plain".into(),
            100,
        );
        e.category = EvidenceCategory::Document;
        e
    }
    fn with_hash(e: &mut EvidenceItem, digest: &str) {
        e.hash_records.push(HashRecord::new(
            e.id.clone(),
            HashAlgorithm::Blake3,
            digest.into(),
            "user".into(),
        ));
    }

    #[test]
    fn missing_description_category_and_proof_chain() {
        let engine = GapEngine::new();
        let mut receipt = ev("receipt-001.pdf");
        with_hash(&mut receipt, "aaa");
        let report =
            engine.detect_gaps("p1".into(), &Timeline::new("p1".into(), vec![]), &[receipt]);
        assert!(report
            .gaps
            .iter()
            .any(|g| g.gap_type == GapType::MissingDescription));
        assert!(report
            .gaps
            .iter()
            .any(|g| g.gap_type == GapType::MissingProofChain));
        assert!(report.readiness_score < 100);
        assert_eq!(report.readiness_level, ReadinessLevel::from_score(report.readiness_score));
    }

    #[test]
    fn ready_project_scores_high_and_duplicate_detected() {
        let engine = GapEngine::new();
        let mut a = ev("delivery-note.pdf");
        with_hash(&mut a, "dup");
        a.metadata
            .custom
            .insert("description".into(), serde_json::json!("Delivery of laptops"));
        let mut b = ev("receipt.pdf");
        with_hash(&mut b, "dup");
        b.metadata
            .custom
            .insert("description".into(), serde_json::json!("Payment receipt"));
        let report = engine.detect_gaps(
            "p1".into(),
            &Timeline::new("p1".into(), vec![]),
            &[a.clone(), b.clone()],
        );
        assert!(report
            .gaps
            .iter()
            .any(|g| g.gap_type == GapType::DuplicateHash));
        assert!(!report
            .gaps
            .iter()
            .any(|g| g.gap_type == GapType::MissingProofChain));
        // duplicate fails 2 checks of 14 (6*2 + 2 proof) => 12/14 = 86
        assert_eq!(report.readiness_score, 86);
        assert_eq!(report.readiness_level, ReadinessLevel::Good);
    }

    #[test]
    fn orphan_and_temporal() {
        let engine = GapEngine::new().with_temporal_threshold(1.0);
        let now = Utc::now();
        let tl = Timeline::new(
            "p1".into(),
            vec![
                TimelineEvent::new(
                    "p1".into(),
                    now,
                    TimestampSource::FilesystemCreated,
                    Some("e1".into()),
                    TimelineEventType::FileCreated,
                    "1".into(),
                    None,
                    serde_json::json!({}),
                    1.0,
                ),
                TimelineEvent::new(
                    "p1".into(),
                    now + chrono::Duration::hours(3),
                    TimestampSource::FilesystemModified,
                    Some("e2".into()),
                    TimelineEventType::FileModified,
                    "2".into(),
                    None,
                    serde_json::json!({}),
                    1.0,
                ),
            ],
        );
        let mut e = ev("x.pdf");
        e.id = "e1".into();
        let report = engine.detect_gaps_with_orphans("p1".into(), &tl, &[e], &["e1".to_string()]);
        assert!(report.gaps.iter().any(|g| g.gap_type == GapType::Temporal));
        assert!(report
            .gaps
            .iter()
            .any(|g| g.gap_type == GapType::OrphanFile));
    }

    #[test]
    fn empty_project_is_incomplete_zero() {
        let engine = GapEngine::new();
        let r = engine.detect_gaps("p1".into(), &Timeline::new("p1".into(), vec![]), &[]);
        assert_eq!(r.readiness_score, 0);
        assert_eq!(r.readiness_level, ReadinessLevel::Incomplete);
    }
}
