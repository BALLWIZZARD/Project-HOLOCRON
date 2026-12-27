use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum TimestampSource {
    FilesystemCreated,
    FilesystemModified,
    FilesystemAccessed,
    ExifDateTimeOriginal,
    ExifDateTimeDigitized,
    DocumentCreated,
    DocumentModified,
    ManifestEntry,
    CustodyEntry,
    UserAnnotated,
    HashComputed,
    Signed,
}

impl TimestampSource {
    pub fn as_str(&self) -> &'static str {
        match self {
            TimestampSource::FilesystemCreated => "filesystem-created",
            TimestampSource::FilesystemModified => "filesystem-modified",
            TimestampSource::FilesystemAccessed => "filesystem-accessed",
            TimestampSource::ExifDateTimeOriginal => "exif-datetime-original",
            TimestampSource::ExifDateTimeDigitized => "exif-datetime-digitized",
            TimestampSource::DocumentCreated => "document-created",
            TimestampSource::DocumentModified => "document-modified",
            TimestampSource::ManifestEntry => "manifest-entry",
            TimestampSource::CustodyEntry => "custody-entry",
            TimestampSource::UserAnnotated => "user-annotated",
            TimestampSource::HashComputed => "hash-computed",
            TimestampSource::Signed => "signed",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum TimelineEventType {
    FileCreated,
    FileModified,
    FileAccessed,
    EvidenceCollected,
    EvidenceHashed,
    EvidenceSigned,
    EvidenceRedacted,
    ManifestCreated,
    CustodyTransfer,
    AnalysisPerformed,
    ExportGenerated,
    Custom,
}

impl TimelineEventType {
    pub fn as_str(&self) -> &'static str {
        match self {
            TimelineEventType::FileCreated => "file-created",
            TimelineEventType::FileModified => "file-modified",
            TimelineEventType::FileAccessed => "file-accessed",
            TimelineEventType::EvidenceCollected => "evidence-collected",
            TimelineEventType::EvidenceHashed => "evidence-hashed",
            TimelineEventType::EvidenceSigned => "evidence-signed",
            TimelineEventType::EvidenceRedacted => "evidence-redacted",
            TimelineEventType::ManifestCreated => "manifest-created",
            TimelineEventType::CustodyTransfer => "custody-transfer",
            TimelineEventType::AnalysisPerformed => "analysis-performed",
            TimelineEventType::ExportGenerated => "export-generated",
            TimelineEventType::Custom => "custom",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum TimelineSortMode {
    Chronological,
    Creation,
    Capture,
    DocumentDate,
}

impl TimelineSortMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            TimelineSortMode::Chronological => "chronological",
            TimelineSortMode::Creation => "creation",
            TimelineSortMode::Capture => "capture",
            TimelineSortMode::DocumentDate => "document-date",
        }
    }

    pub fn parse(input: &str) -> Option<Self> {
        match input.trim().to_lowercase().as_str() {
            "chronological" | "chrono" | "all" => Some(Self::Chronological),
            "creation" | "created" | "filesystem-created" => Some(Self::Creation),
            "capture" | "captured" | "exif" => Some(Self::Capture),
            "document-date" | "document_date" | "documentdate" | "document" => {
                Some(Self::DocumentDate)
            }
            _ => None,
        }
    }
}

impl Default for TimelineSortMode {
    fn default() -> Self {
        Self::Chronological
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum TimelineGroupBy {
    Day,
    Week,
    Month,
    EventType,
    Evidence,
    Source,
}

impl TimelineGroupBy {
    pub fn as_str(&self) -> &'static str {
        match self {
            TimelineGroupBy::Day => "day",
            TimelineGroupBy::Week => "week",
            TimelineGroupBy::Month => "month",
            TimelineGroupBy::EventType => "event-type",
            TimelineGroupBy::Evidence => "evidence",
            TimelineGroupBy::Source => "source",
        }
    }

    pub fn parse(input: &str) -> Option<Self> {
        match input.trim().to_lowercase().as_str() {
            "day" | "daily" => Some(Self::Day),
            "week" | "weekly" => Some(Self::Week),
            "month" | "monthly" => Some(Self::Month),
            "event-type" | "event_type" | "eventtype" | "type" => Some(Self::EventType),
            "evidence" => Some(Self::Evidence),
            "source" => Some(Self::Source),
            _ => None,
        }
    }
}

impl Default for TimelineGroupBy {
    fn default() -> Self {
        Self::Day
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineGroup {
    pub label: String,
    pub start: Option<DateTime<Utc>>,
    pub end: Option<DateTime<Utc>>,
    pub event_ids: Vec<String>,
    pub evidence_ids: Vec<String>,
    pub events: Vec<TimelineEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineEvent {
    pub id: String,
    pub project_id: String,
    pub timestamp: DateTime<Utc>,
    pub timestamp_source: TimestampSource,
    pub evidence_id: Option<String>,
    #[serde(default)]
    pub evidence_name: Option<String>,
    pub event_type: TimelineEventType,
    pub title: String,
    pub description: Option<String>,
    pub metadata: serde_json::Value,
    pub confidence: f64,
}

impl TimelineEvent {
    pub fn new(
        project_id: String,
        timestamp: DateTime<Utc>,
        timestamp_source: TimestampSource,
        evidence_id: Option<String>,
        event_type: TimelineEventType,
        title: String,
        description: Option<String>,
        metadata: serde_json::Value,
        confidence: f64,
    ) -> Self {
        Self {
            id: Uuid::now_v7().to_string(),
            project_id,
            timestamp,
            timestamp_source,
            evidence_id,
            evidence_name: None,
            event_type,
            title,
            description,
            metadata,
            confidence: confidence.clamp(0.0, 1.0),
        }
    }

    pub fn with_evidence_name(mut self, name: Option<String>) -> Self {
        self.evidence_name = name;
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Timeline {
    pub project_id: String,
    pub events: Vec<TimelineEvent>,
    pub generated_at: DateTime<Utc>,
    pub time_range: Option<(DateTime<Utc>, DateTime<Utc>)>,
    #[serde(default)]
    pub sort_mode: TimelineSortMode,
    #[serde(default)]
    pub group_by: TimelineGroupBy,
    #[serde(default)]
    pub groups: Vec<TimelineGroup>,
}

impl Timeline {
    pub fn new(project_id: String, events: Vec<TimelineEvent>) -> Self {
        let time_range = match (events.first(), events.last()) {
            (Some(first), Some(last)) => Some((first.timestamp, last.timestamp)),
            _ => None,
        };
        Self {
            project_id,
            events,
            generated_at: Utc::now(),
            time_range,
            sort_mode: TimelineSortMode::default(),
            group_by: TimelineGroupBy::default(),
            groups: Vec::new(),
        }
    }
}
