// Mirrors src-tauri/src/models/gap.rs (serde variant names)

export type GapType =
  | 'Temporal' | 'Sequence' | 'HashChain' | 'Custody' | 'Metadata' | 'Redundancy'
  | 'MissingDescription' | 'MissingCategory' | 'DuplicateHash' | 'OrphanFile'
  | 'MissingProofChain' | 'MissingProof' | 'UnverifiedEvidence';

export type GapSeverity = 'Informational' | 'Low' | 'Medium' | 'High' | 'Critical';

export type ReadinessLevel = 'Excellent' | 'Good' | 'NeedsWork' | 'Incomplete';

export interface TimeRange {
  start: string;
  end: string;
  expected_interval: string | null;
  actual_interval: string;
}

export interface SequenceRange {
  expected_start: number;
  expected_end: number;
  actual_start: number;
  actual_end: number;
  missing: number[];
}

export interface Gap {
  id: string;
  project_id: string;
  gap_type: GapType;
  severity: GapSeverity;
  title: string;
  description: string;
  detected_at: string;
  evidence_ids: string[];
  time_range: TimeRange | null;
  sequence_range: SequenceRange | null;
  suggested_resolution: string | null;
  resolved: boolean;
  resolved_at: string | null;
  resolved_by: string | null;
}

export interface GapSummary {
  total: number;
  by_severity: Partial<Record<GapSeverity, number>>;
  by_type: Partial<Record<GapType, number>>;
  resolved: number;
  unresolved: number;
  readiness_score: number;
  readiness_level: ReadinessLevel;
  evidence_count: number;
}

export interface GapReport {
  id: string;
  project_id: string;
  generated_at: string;
  gaps: Gap[];
  summary: GapSummary;
  readiness_score: number;
  readiness_level: ReadinessLevel;
  readiness_risk_label: string;
  evidence_count: number;
}

export interface ReadinessAssessment {
  score: number;
  level: ReadinessLevel;
  risk_label: string;
  evidence_count: number;
  gap_count: number;
  critical_count: number;
  high_count: number;
  medium_count: number;
  low_count: number;
  informational_count: number;
  checks_total: number;
  checks_passed: number;
  explanation: string;
}

export function readinessLabel(level: ReadinessLevel): string {
  return level === 'NeedsWork' ? 'Needs Work' : level;
}

export function readinessFromScore(score: number): ReadinessLevel {
  if (score >= 90) return 'Excellent';
  if (score >= 75) return 'Good';
  if (score >= 50) return 'NeedsWork';
  return 'Incomplete';
}
