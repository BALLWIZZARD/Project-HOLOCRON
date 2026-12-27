export enum DossierFormat {
  PdfA2b = 'pdf-a2b',
  Html = 'html',
  Json = 'json',
  Zip = 'zip',
}

export interface WatermarkConfig {
  text: string;
  opacity: number;
  rotation: number;
  font_size: number;
  color: string;
  position: WatermarkPosition;
}

export enum WatermarkPosition {
  Diagonal = 'Diagonal',
  Horizontal = 'Horizontal',
  Vertical = 'Vertical',
  Corners = 'Corners',
}

export interface DossierExport {
  id: string;
  project_id: string;
  name: string;
  template_id: string;
  format: DossierFormat;
  created_at: string;
  created_by: string;
  output_path: string;
  evidence_ids: string[];
  manifest_id: string | null;
  verification_report_id: string | null;
  gap_report_id: string | null;
  redaction_log_id: string | null;
  password_protected: boolean;
  watermark: WatermarkConfig | null;
}

export interface DossierSection {
  id: string;
  title: string;
  section_type: DossierSectionType;
  template: string | null;
  order: number;
  required: boolean;
  condition: string | null;
}

export enum DossierSectionType {
  Cover = 'Cover',
  TableOfContents = 'TableOfContents',
  EvidenceList = 'EvidenceList',
  EvidenceDetail = 'EvidenceDetail',
  Manifest = 'Manifest',
  Verification = 'Verification',
  Gaps = 'Gaps',
  Timeline = 'Timeline',
  RedactionLog = 'RedactionLog',
  Custody = 'Custody',
  Appendix = 'Appendix',
  Custom = 'Custom',
}

export interface DossierTemplate {
  id: string;
  name: string;
  description: string;
  format: DossierFormat;
  handlebars_template: string;
  css: string | null;
  sections: DossierSection[];
}

// --- Dossier package export (HTML + PDF + manifest.json) ---
// Mirrors models/dossier.rs DossierPackageResult.

export interface DossierPackageResult {
  dossier_id: string;
  project_id: string;
  manifest_id: string;
  output_dir: string;
  html_path: string;
  pdf_path: string;
  manifest_path: string;
  seal_type: string;
  seal_id: string | null;
  manifest_hash: string;
  evidence_count: number;
  readiness_score: number;
  readiness_level: string;
  gap_count: number;
  generated_at: string;
}

export type DossierSealMode = 'standard-sha256' | 'standard-sha3-256' | 'hmac-sha256' | 'hmac-sha512' | 'hmac-blake3' | 'aes-256-gcm' | 'none';