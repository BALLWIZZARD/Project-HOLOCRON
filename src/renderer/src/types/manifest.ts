import type { HashRecord } from './hash';
import type { EvidenceMetadata, CustodyEntry } from './evidence';
import type { SignatureRecord, SignatureVerificationResult } from './signature';

export interface ManifestEntry {
  evidence_id: string;
  name: string;
  hash_records: HashRecord[];
  metadata: EvidenceMetadata;
  custody_snapshot: CustodyEntry[];
}

export interface Manifest {
  id: string;
  project_id: string;
  version: number;
  created_at: string;
  created_by: string;
  name: string;
  description: string | null;
  entries: ManifestEntry[];
  merkle_root: string | null;
  previous_manifest_id: string | null;
  signatures: SignatureRecord[];
  format: ManifestFormat;
  custom_fields: Record<string, unknown>;
}

export enum ManifestFormat {
  Json = 'json',
  JsonLines = 'jsonlines',
  Csv = 'csv',
  Xml = 'xml',
}

export interface ManifestValidationResult {
  manifest_id: string;
  valid: boolean;
  entry_results: EntryValidationResult[];
  merkle_valid: boolean;
  signature_results: SignatureVerificationResult[];
  validated_at: string;
}

export interface EntryValidationResult {
  evidence_id: string;
  hash_valid: boolean;
  custody_intact: boolean;
  errors: string[];
}