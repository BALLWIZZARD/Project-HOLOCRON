import type { HashVerificationResult } from './hash';
import type { SignatureVerificationResult } from './signature';

export interface Project {
  id: string;
  name: string;
  description: string | null;
  created_at: string;
  updated_at: string;
  settings: ProjectSettings;
}

export interface ProjectSettings {
  default_hash_algorithm: string;
  auto_hash_on_import: boolean;
  retention_days: number | null;
  encryption_enabled: boolean;
}

export interface ProjectVerificationReport {
  id: string;
  project_id: string;
  verified_at: string;
  verified_by: string;
  overall_status: VerificationStatus;
  evidence_results: EvidenceVerificationResult[];
  manifest_results: ManifestVerificationResult[];
  issues: VerificationIssue[];
}

export interface EvidenceVerificationResult {
  evidence_id: string;
  status: VerificationStatus;
  hash_results: HashVerificationResult[];
  signature_results: SignatureVerificationResult[];
  issues: VerificationIssue[];
}

export interface ManifestVerificationResult {
  manifest_id: string;
  status: VerificationStatus;
  entry_results: EntryVerificationResult[];
  merkle_valid: boolean;
  signature_results: SignatureVerificationResult[];
  issues: VerificationIssue[];
}

export interface EntryVerificationResult {
  evidence_id: string;
  hash_valid: boolean;
  custody_intact: boolean;
  errors: string[];
}

export enum VerificationStatus {
  Valid = 'Valid',
  Invalid = 'Invalid',
  Warning = 'Warning',
  Error = 'Error',
  Unknown = 'Unknown',
  Verified = 'Verified',
  Partial = 'Partial',
  Failed = 'Failed',
}

export enum VerificationSeverity {
  Critical = 'Critical',
  High = 'High',
  Medium = 'Medium',
  Low = 'Low',
  Info = 'Info',
}

export interface VerificationIssue {
  id: string;
  severity: VerificationSeverity;
  code: string;
  message: string;
  evidence_id: string | null;
  manifest_id: string | null;
  details: Record<string, unknown>;
}