use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum GapType {
    Temporal,
    Sequence,
    HashChain,
    Custody,
    Metadata,
    Redundancy,
    MissingDescription,
    MissingCategory,
    DuplicateHash,
    OrphanFile,
    MissingProofChain,
    MissingProof,
    UnverifiedEvidence,
}

impl GapType {
    pub fn as_str(&self) -> &'static str {
        match self {
            GapType::Temporal => "temporal",
            GapType::Sequence => "sequence",
            GapType::HashChain => "hash-chain",
            GapType::Custody => "custody",
            GapType::Metadata => "metadata",
            GapType::Redundancy => "redundancy",
            GapType::MissingDescription => "missing-description",
            GapType::MissingCategory => "missing-category",
            GapType::DuplicateHash => "duplicate-hash",
            GapType::OrphanFile => "orphan-file",
            GapType::MissingProofChain => "missing-proof-chain",
            GapType::MissingProof => "missing-proof",
            GapType::UnverifiedEvidence => "unverified-evidence",
        }
    }

    pub fn parse(input: &str) -> Option<Self> {
        match input.trim().to_lowercase().as_str() {
            "temporal" | "timegap" | "time-gap" => Some(Self::Temporal),
            "sequence" | "sequencegap" | "sequence-gap" => Some(Self::Sequence),
            "hash-chain" | "hashchain" | "missinghash" => Some(Self::HashChain),
            "custody" | "custodybreak" => Some(Self::Custody),
            "metadata" | "missingmetadata" => Some(Self::Metadata),
            "redundancy" => Some(Self::Redundancy),
            "missing-description" | "missingdescription" | "description" => {
                Some(Self::MissingDescription)
            }
            "missing-category" | "missingcategory" | "category" => Some(Self::MissingCategory),
            "duplicate-hash" | "duplicatehash" | "duplicate" => Some(Self::DuplicateHash),
            "orphan-file" | "orphanfile" | "orphan" => Some(Self::OrphanFile),
            "missing-proof-chain" | "missingproofchain" | "proof-chain" | "proofchain" => {
                Some(Self::MissingProofChain)
            }
            "missing-proof" | "missingproof" => Some(Self::MissingProof),
            "unverified-evidence" | "unverifiedevidence" | "unverified" => {
                Some(Self::UnverifiedEvidence)
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum ReadinessLevel {
    Excellent,
    Good,
    NeedsWork,
    Incomplete,
}

impl ReadinessLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            ReadinessLevel::Excellent => "Excellent",
            ReadinessLevel::Good => "Good",
            ReadinessLevel::NeedsWork => "Needs Work",
            ReadinessLevel::Incomplete => "Incomplete",
        }
    }

    pub fn from_score(score: u32) -> Self {
        match score {
            90..=100 => Self::Excellent,
            75..=89 => Self::Good,
            50..=74 => Self::NeedsWork,
            _ => Self::Incomplete,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadinessAssessment {
    pub score: u32,
    pub level: ReadinessLevel,
    pub risk_label: String,
    pub evidence_count: usize,
    pub gap_count: usize,
    pub critical_count: usize,
    pub high_count: usize,
    pub medium_count: usize,
    pub low_count: usize,
    pub informational_count: usize,
    pub checks_total: usize,
    pub checks_passed: usize,
    pub explanation: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GapSeverity {
    Informational,
    Low,
    Medium,
    High,
    Critical,
}

impl GapSeverity {
    pub fn as_str(&self) -> &'static str {
        match self {
            GapSeverity::Informational => "informational",
            GapSeverity::Low => "low",
            GapSeverity::Medium => "medium",
            GapSeverity::High => "high",
            GapSeverity::Critical => "critical",
        }
    }

    pub fn parse(input: &str) -> Option<Self> {
        match input.trim().to_lowercase().as_str() {
            "informational" | "info" => Some(Self::Informational),
            "low" => Some(Self::Low),
            "medium" => Some(Self::Medium),
            "high" => Some(Self::High),
            "critical" => Some(Self::Critical),
            _ => None,
        }
    }

    pub fn deduction(self) -> u32 {
        match self {
            GapSeverity::Critical => 10,
            GapSeverity::High => 7,
            GapSeverity::Medium => 4,
            GapSeverity::Low => 2,
            GapSeverity::Informational => 1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeRange {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub expected_interval: Option<String>,
    pub actual_interval: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SequenceRange {
    pub expected_start: u64,
    pub expected_end: u64,
    pub actual_start: u64,
    pub actual_end: u64,
    pub missing: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gap {
    pub id: String,
    pub project_id: String,
    pub gap_type: GapType,
    pub severity: GapSeverity,
    pub title: String,
    pub description: String,
    pub detected_at: DateTime<Utc>,
    pub evidence_ids: Vec<String>,
    pub time_range: Option<TimeRange>,
    pub sequence_range: Option<SequenceRange>,
    pub suggested_resolution: Option<String>,
    pub resolved: bool,
    pub resolved_at: Option<DateTime<Utc>>,
    pub resolved_by: Option<String>,
}

impl Gap {
    pub fn new(
        project_id: String,
        gap_type: GapType,
        severity: GapSeverity,
        title: String,
        description: String,
        evidence_ids: Vec<String>,
    ) -> Self {
        Self {
            id: Uuid::now_v7().to_string(),
            project_id,
            gap_type,
            severity,
            title,
            description,
            detected_at: Utc::now(),
            evidence_ids,
            time_range: None,
            sequence_range: None,
            suggested_resolution: None,
            resolved: false,
            resolved_at: None,
            resolved_by: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GapSummary {
    pub total: usize,
    pub by_severity: std::collections::HashMap<GapSeverity, usize>,
    pub by_type: std::collections::HashMap<GapType, usize>,
    pub resolved: usize,
    pub unresolved: usize,
    #[serde(default)]
    pub readiness_score: u32,
    #[serde(default = "default_readiness_level")]
    pub readiness_level: ReadinessLevel,
    #[serde(default)]
    pub evidence_count: usize,
}

impl Default for ReadinessLevel {
    fn default() -> Self {
        ReadinessLevel::Incomplete
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GapReport {
    pub id: String,
    pub project_id: String,
    pub generated_at: DateTime<Utc>,
    pub gaps: Vec<Gap>,
    pub summary: GapSummary,
    #[serde(default)]
    pub readiness_score: u32,
    #[serde(default = "default_readiness_level")]
    pub readiness_level: ReadinessLevel,
    #[serde(default)]
    pub readiness_risk_label: String,
    #[serde(default)]
    pub evidence_count: usize,
}

fn default_readiness_level() -> ReadinessLevel {
    ReadinessLevel::Incomplete
}

impl GapReport {
    pub fn readiness(&self) -> ReadinessAssessment {
        let count = |sev: GapSeverity| self.summary.by_severity.get(&sev).copied().unwrap_or(0);
        ReadinessAssessment {
            score: self.readiness_score,
            level: self.readiness_level.clone(),
            risk_label: if self.readiness_risk_label.is_empty() {
                self.readiness_level.as_str().to_string()
            } else {
                self.readiness_risk_label.clone()
            },
            evidence_count: self.evidence_count,
            gap_count: self.summary.total,
            critical_count: count(GapSeverity::Critical),
            high_count: count(GapSeverity::High),
            medium_count: count(GapSeverity::Medium),
            low_count: count(GapSeverity::Low),
            informational_count: count(GapSeverity::Informational),
            checks_total: 0,
            checks_passed: 0,
            explanation: String::new(),
        }
    }
}
