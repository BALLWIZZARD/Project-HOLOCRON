use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum ImageRedactionMode {
    Black,
    Blur,
}

impl ImageRedactionMode {
    pub fn parse(input: &str) -> Option<Self> {
        match input.trim().to_lowercase().as_str() {
            "black" | "blackbox" | "black-box" | "mask" => Some(Self::Black),
            "blur" | "blurred" => Some(Self::Blur),
            _ => None,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            ImageRedactionMode::Black => "black",
            ImageRedactionMode::Blur => "blur",
        }
    }
}

/// One manually drawn redaction rectangle. Coordinates are normalized
/// (0.0..=1.0 relative to image width/height) so they survive zoom/resize.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageRedactionRect {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub mode: ImageRedactionMode,
    #[serde(default)]
    pub label: Option<String>,
}

impl ImageRedactionRect {
    pub fn clamp_to_image(
        &self,
        image_width: u32,
        image_height: u32,
    ) -> Option<(u32, u32, u32, u32)> {
        let x0 = (self.x.clamp(0.0, 1.0) * image_width as f64).floor() as i64;
        let y0 = (self.y.clamp(0.0, 1.0) * image_height as f64).floor() as i64;
        let x1 = ((self.x + self.width).clamp(0.0, 1.0) * image_width as f64).ceil() as i64;
        let y1 = ((self.y + self.height).clamp(0.0, 1.0) * image_height as f64).ceil() as i64;
        let x0 = x0.clamp(0, image_width as i64);
        let y0 = y0.clamp(0, image_height as i64);
        let x1 = x1.clamp(0, image_width as i64);
        let y1 = y1.clamp(0, image_height as i64);
        if x1 <= x0 || y1 <= y0 {
            None
        } else {
            Some((x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32))
        }
    }

    pub fn normalized(&self) -> Self {
        let x = self.x.clamp(0.0, 1.0);
        let y = self.y.clamp(0.0, 1.0);
        Self {
            id: self.id.clone(),
            x,
            y,
            width: self.width.clamp(0.0, 1.0 - x),
            height: self.height.clamp(0.0, 1.0 - y),
            mode: self.mode,
            label: self.label.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyImageRedactionResponse {
    pub evidence: crate::models::evidence::EvidenceItem,
    pub redaction_id: String,
    pub original_hash: String,
    pub redacted_hash: String,
    pub rect_count: usize,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum RedactionRuleType {
    Regex,
    NER,
    Metadata,
    Custom,
}

impl RedactionRuleType {
    pub fn as_str(&self) -> &'static str {
        match self {
            RedactionRuleType::Regex => "regex",
            RedactionRuleType::NER => "ner",
            RedactionRuleType::Metadata => "metadata",
            RedactionRuleType::Custom => "custom",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum RedactionAction {
    Pixelate,
    Replace,
    Remove,
    Mask,
    Blur,
}

impl RedactionAction {
    pub fn as_str(&self) -> &'static str {
        match self {
            RedactionAction::Pixelate => "pixelate",
            RedactionAction::Replace => "replace",
            RedactionAction::Remove => "remove",
            RedactionAction::Mask => "mask",
            RedactionAction::Blur => "blur",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedactionRule {
    pub id: String,
    pub name: String,
    pub description: String,
    pub rule_type: RedactionRuleType,
    pub pattern: Option<String>,
    pub ner_entity_types: Option<Vec<String>>,
    pub mime_types: Vec<String>,
    pub action: RedactionAction,
    pub replacement: Option<String>,
    pub enabled: bool,
    pub priority: i32,
}

impl RedactionRule {
    pub fn new(
        name: String,
        description: String,
        rule_type: RedactionRuleType,
        mime_types: Vec<String>,
        action: RedactionAction,
    ) -> Self {
        Self {
            id: Uuid::now_v7().to_string(),
            name,
            description,
            rule_type,
            pattern: None,
            ner_entity_types: None,
            mime_types,
            action,
            replacement: None,
            enabled: true,
            priority: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedactionLocation {
    pub page: Option<u32>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub offset: Option<usize>,
    pub length: Option<usize>,
    pub metadata_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedactionRecord {
    pub id: String,
    pub evidence_id: String,
    pub rule_id: String,
    pub applied_at: DateTime<Utc>,
    pub applied_by: String,
    pub locations: Vec<RedactionLocation>,
    pub original_hash: String,
    pub redacted_hash: String,
    pub reversible: bool,
    pub reversal_key: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RedactionRecordParams {
    pub evidence_id: String,
    pub rule_id: String,
    pub applied_by: String,
    pub locations: Vec<RedactionLocation>,
    pub original_hash: String,
    pub redacted_hash: String,
    pub reversible: bool,
    pub reversal_key: Option<String>,
}

impl RedactionRecord {
    pub fn new(params: RedactionRecordParams) -> Self {
        Self {
            id: Uuid::now_v7().to_string(),
            evidence_id: params.evidence_id,
            rule_id: params.rule_id,
            applied_at: Utc::now(),
            applied_by: params.applied_by,
            locations: params.locations,
            original_hash: params.original_hash,
            redacted_hash: params.redacted_hash,
            reversible: params.reversible,
            reversal_key: params.reversal_key,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PIIDetectionResult {
    pub evidence_id: String,
    pub detections: Vec<PIIDetection>,
    pub scanned_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PIIDetection {
    pub rule_id: String,
    pub rule_name: String,
    pub matched_text: String,
    pub location: RedactionLocation,
    pub confidence: f64,
}
