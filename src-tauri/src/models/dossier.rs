use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum DossierFormat {
    PdfA2b,
    Html,
    Json,
    Zip,
}

impl DossierFormat {
    pub fn as_str(&self) -> &'static str {
        match self {
            DossierFormat::PdfA2b => "pdf-a2b",
            DossierFormat::Html => "html",
            DossierFormat::Json => "json",
            DossierFormat::Zip => "zip",
        }
    }

    pub fn extension(&self) -> &'static str {
        match self {
            DossierFormat::PdfA2b => "pdf",
            DossierFormat::Html => "html",
            DossierFormat::Json => "json",
            DossierFormat::Zip => "zip",
        }
    }
}

impl std::str::FromStr for DossierFormat {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "pdf" | "pdfa2b" | "pdf-a2b" | "pdfa" => Ok(DossierFormat::PdfA2b),
            "html" | "htm" => Ok(DossierFormat::Html),
            "json" => Ok(DossierFormat::Json),
            "zip" => Ok(DossierFormat::Zip),
            _ => Err(format!("Unknown dossier format: {}", s)),
        }
    }
}

/// Request to generate the full dossier package (HTML + PDF + manifest.json).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DossierPackageRequest {
    pub project_id: String,
    #[serde(default)]
    pub dossier_name: Option<String>,
    /// Destination directory. None = app-data ProjectHolocron/Export.
    #[serde(default)]
    pub output_dir: Option<String>,
    /// "standard-sha256" (default) | "hmac-sha256" | "none"
    #[serde(default)]
    pub seal_mode: Option<String>,
    #[serde(default)]
    pub seal_passphrase: Option<String>,
    #[serde(default)]
    pub created_by: Option<String>,
}

/// Result of a dossier package export: the three generated files.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DossierPackageResult {
    pub dossier_id: String,
    pub project_id: String,
    pub manifest_id: String,
    pub output_dir: String,
    pub html_path: String,
    pub pdf_path: String,
    pub manifest_path: String,
    pub seal_type: String,
    pub seal_id: Option<String>,
    pub manifest_hash: String,
    pub evidence_count: usize,
    pub readiness_score: u32,
    pub readiness_level: String,
    pub gap_count: usize,
    pub generated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatermarkConfig {
    pub text: String,
    pub opacity: f64,
    pub rotation: f64,
    pub font_size: u32,
    pub color: String,
    pub position: WatermarkPosition,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum WatermarkPosition {
    Diagonal,
    Horizontal,
    Vertical,
    Corners,
}

impl Default for WatermarkConfig {
    fn default() -> Self {
        Self {
            text: "PROOF PACK - CONFIDENTIAL".to_string(),
            opacity: 0.15,
            rotation: -45.0,
            font_size: 48,
            color: "#000000".to_string(),
            position: WatermarkPosition::Diagonal,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DossierExport {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub template_id: String,
    pub format: DossierFormat,
    pub created_at: DateTime<Utc>,
    pub created_by: String,
    pub output_path: String,
    pub evidence_ids: Vec<String>,
    pub manifest_id: Option<String>,
    pub verification_report_id: Option<String>,
    pub gap_report_id: Option<String>,
    pub redaction_log_id: Option<String>,
    pub password_protected: bool,
    pub watermark: Option<WatermarkConfig>,
}

impl DossierExport {
    pub fn new(
        project_id: String,
        name: String,
        template_id: String,
        format: DossierFormat,
        created_by: String,
        output_path: String,
        evidence_ids: Vec<String>,
    ) -> Self {
        Self {
            id: Uuid::now_v7().to_string(),
            project_id,
            name,
            template_id,
            format,
            created_at: Utc::now(),
            created_by,
            output_path,
            evidence_ids,
            manifest_id: None,
            verification_report_id: None,
            gap_report_id: None,
            redaction_log_id: None,
            password_protected: false,
            watermark: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DossierSection {
    pub id: String,
    pub title: String,
    pub section_type: DossierSectionType,
    pub template: Option<String>,
    pub order: u32,
    pub required: bool,
    pub condition: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum DossierSectionType {
    Cover,
    TableOfContents,
    EvidenceList,
    EvidenceDetail,
    Manifest,
    Verification,
    Gaps,
    Timeline,
    RedactionLog,
    Custody,
    Appendix,
    Custom,
}

impl DossierSectionType {
    pub fn as_str(&self) -> &'static str {
        match self {
            DossierSectionType::Cover => "cover",
            DossierSectionType::TableOfContents => "toc",
            DossierSectionType::EvidenceList => "evidence-list",
            DossierSectionType::EvidenceDetail => "evidence-detail",
            DossierSectionType::Manifest => "manifest",
            DossierSectionType::Verification => "verification",
            DossierSectionType::Gaps => "gaps",
            DossierSectionType::Timeline => "timeline",
            DossierSectionType::RedactionLog => "redaction-log",
            DossierSectionType::Custody => "custody",
            DossierSectionType::Appendix => "appendix",
            DossierSectionType::Custom => "custom",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DossierTemplate {
    pub id: String,
    pub name: String,
    pub description: String,
    pub format: DossierFormat,
    pub handlebars_template: String,
    pub css: Option<String>,
    pub sections: Vec<DossierSection>,
}

impl DossierTemplate {
    pub fn default_pdf_template() -> Self {
        Self {
            id: "default-pdf".to_string(),
            name: "Standard PDF Report".to_string(),
            description: "Court-ready PDF/A-2b dossier with all sections".to_string(),
            format: DossierFormat::PdfA2b,
            handlebars_template: include_str!("../../../templates/default_pdf.hbs").to_string(),
            css: Some(include_str!("../../../templates/default_pdf.css").to_string()),
            sections: vec![
                DossierSection {
                    id: "cover".to_string(),
                    title: "Cover Page".to_string(),
                    section_type: DossierSectionType::Cover,
                    template: None,
                    order: 1,
                    required: true,
                    condition: None,
                },
                DossierSection {
                    id: "toc".to_string(),
                    title: "Table of Contents".to_string(),
                    section_type: DossierSectionType::TableOfContents,
                    template: None,
                    order: 2,
                    required: true,
                    condition: None,
                },
                DossierSection {
                    id: "evidence-list".to_string(),
                    title: "Evidence Inventory".to_string(),
                    section_type: DossierSectionType::EvidenceList,
                    template: None,
                    order: 3,
                    required: true,
                    condition: None,
                },
                DossierSection {
                    id: "manifest".to_string(),
                    title: "Manifest".to_string(),
                    section_type: DossierSectionType::Manifest,
                    template: None,
                    order: 4,
                    required: true,
                    condition: None,
                },
                DossierSection {
                    id: "verification".to_string(),
                    title: "Verification Report".to_string(),
                    section_type: DossierSectionType::Verification,
                    template: None,
                    order: 5,
                    required: true,
                    condition: None,
                },
                DossierSection {
                    id: "gaps".to_string(),
                    title: "Gap Analysis".to_string(),
                    section_type: DossierSectionType::Gaps,
                    template: None,
                    order: 6,
                    required: false,
                    condition: None,
                },
                DossierSection {
                    id: "timeline".to_string(),
                    title: "Timeline".to_string(),
                    section_type: DossierSectionType::Timeline,
                    template: None,
                    order: 7,
                    required: false,
                    condition: None,
                },
                DossierSection {
                    id: "redaction-log".to_string(),
                    title: "Redaction Log".to_string(),
                    section_type: DossierSectionType::RedactionLog,
                    template: None,
                    order: 8,
                    required: false,
                    condition: None,
                },
                DossierSection {
                    id: "custody".to_string(),
                    title: "Chain of Custody".to_string(),
                    section_type: DossierSectionType::Custody,
                    template: None,
                    order: 9,
                    required: true,
                    condition: None,
                },
            ],
        }
    }
}
