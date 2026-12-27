import type { Manifest } from './manifest';
import type { HashRecord } from './hash';

export enum SealMode {
  StandardSha256 = 'standard-sha256',
  HmacSha256 = 'hmac-sha256',
  HmacSha512 = 'hmac-sha512',
  HmacBlake3 = 'hmac-blake3',
  StandardSha3_256 = 'standard-sha3-256',
  Aes256Gcm = 'aes-256-gcm',
}

export interface SealMetadata {
  seal_id: string;
  mode: SealMode;
  algorithm: string;
  manifest_hash: string;
  signature: string | null;
  key_id: string | null;
  sealed_at: string;
  sealed_by: string;
  passphrase_salt: string | null;
  passphrase_iterations: number | null;
  version: number;
  custom_fields: Record<string, unknown>;
}

export interface SealedDossier {
  dossier_id: string;
  manifest: Manifest;
  seal: SealMetadata;
  evidence_index: SealedEvidenceRef[];
}

export interface SealedEvidenceRef {
  evidence_id: string;
  name: string;
  stored_path: string;
  size: number;
  mime_type: string;
  expected_hashes: HashRecord[];
}

export interface VerificationResult {
  overall_valid: boolean;
  seal_valid: boolean;
  manifest_valid: boolean;
  merkle_valid: boolean;
  signature_valid: boolean;
  files_checked: number;
  files_missing: number;
  files_modified: number;
  file_results: FileVerificationResult[];
  verified_at: string;
  verified_by: string;
}

export interface FileVerificationResult {
  evidence_id: string;
  name: string;
  status: FileVerificationStatus;
  expected_hash: string | null;
  actual_hash: string | null;
  algorithm: string | null;
  error: string | null;
  verified_at: string;
}

export enum FileVerificationStatus {
  Valid = 'valid',
  Missing = 'missing',
  Modified = 'modified',
  HashMismatch = 'hash-mismatch',
  Error = 'error',
}

export interface SealVerificationInput {
  manifest_json: string;
  evidence_files: EvidenceFileInput[];
  passphrase: string | null;
}

export interface EvidenceFileInput {
  evidence_id: string;
  name: string;
  base64_data: string;
  mime_type: string;
  size: number;
}

export interface CreateSealRequest {
  project_id: string;
  manifest_id: string;
  mode: SealMode;
  passphrase: string | null;
  sealed_by: string;
}

export interface CreateSealResponse {
  seal: SealMetadata;
  sealed_manifest_json: string;
}