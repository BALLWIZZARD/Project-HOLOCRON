export interface RedactionRule {
  id: string;
  name: string;
  description: string;
  rule_type: RedactionRuleType;
  pattern: string;
  mime_types: string[];
  action: RedactionAction;
  replacement: string;
  enabled: boolean;
  priority: number;
  created_at: string;
  created_by: string;
}

export enum RedactionRuleType {
  Regex = 'Regex',
  Keyword = 'Keyword',
  PiiEntity = 'PiiEntity',
  Custom = 'Custom',
}

export enum RedactionAction {
  Redact = 'Redact',
  Mask = 'Mask',
  Remove = 'Remove',
  Hash = 'Hash',
}

export interface RedactionRecord {
  id: string;
  rule_id: string;
  evidence_id: string;
  applied_at: string;
  applied_by: string;
  locations: RedactionLocation[];
  original_hash: string;
  redacted_hash: string;
}

export interface RedactionLocation {
  type: 'text' | 'image' | 'pdf';
  page?: number;
  bounds: { x: number; y: number; width: number; height: number };
  text?: string;
}

export interface PIIDetectionResult {
  evidence_id: string;
  detections: PIIDetection[];
  scanned_at: string;
}

export interface PIIDetection {
  type: string;
  value: string;
  confidence: number;
  location: RedactionLocation;
}

// --- Privacy Redaction Studio (image editor) --- mirrors models/redaction.rs

export type ImageRedactionMode = 'Black' | 'Blur';

export interface ImageRedactionRect {
  id: string;
  /** normalized 0..=1 relative to image width */
  x: number;
  /** normalized 0..=1 relative to image height */
  y: number;
  width: number;
  height: number;
  mode: ImageRedactionMode;
  label?: string | null;
}

import type { EvidenceItem } from './evidence';

export interface ApplyImageRedactionResponse {
  evidence: EvidenceItem;
  redaction_id: string;
  original_hash: string;
  redacted_hash: string;
  rect_count: number;
}
