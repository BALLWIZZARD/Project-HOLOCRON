import { invoke } from '@tauri-apps/api/core';
import type {
  HashRecord,
  HashVerificationResult,
  Manifest,
  ManifestValidationResult,
  ProjectVerificationReport,
  VerificationIssue,
} from '../types';
import { HashAlgorithm, VerificationSeverity, VerificationStatus } from '../types';
import { HashingService, hashFile } from './hashing';
import { validateManifest } from './manifest';

export type { VerificationSeverity, VerificationStatus };

export interface VerifyEvidenceInput { evidenceId: string; hashRecords?: HashRecord[] }
export interface VerifyManifestInput { manifestId: string }
export interface VerifyProjectInput { projectId: string }

function toBuf(u: Uint8Array): ArrayBuffer {
  return u.buffer.slice(u.byteOffset, u.byteOffset + u.byteLength) as ArrayBuffer;
}

export const VerificationService = {
  async verifyEvidence(input: VerifyEvidenceInput): Promise<ProjectVerificationReport> {
    return invoke<ProjectVerificationReport>('verify_evidence', { evidenceId: input.evidenceId });
  },
  async verifyManifest(input: VerifyManifestInput): Promise<ManifestValidationResult> {
    return invoke<ManifestValidationResult>('verify_manifest', { manifestId: input.manifestId });
  },
  async verifyProject(input: VerifyProjectInput): Promise<ProjectVerificationReport> {
    return invoke<ProjectVerificationReport>('verify_project', { projectId: input.projectId });
  },
  async getReport(projectId: string): Promise<ProjectVerificationReport> {
    return invoke<ProjectVerificationReport>('get_verification_report', { projectId });
  },
  async listTrustAnchors(): Promise<string[]> { return invoke<string[]>('list_trust_anchors'); },
  async addTrustAnchor(keyId: string): Promise<void> { return invoke<void>('add_trust_anchor', { keyId }); },
  async removeTrustAnchor(keyId: string): Promise<void> { return invoke<void>('remove_trust_anchor', { keyId }); },
};

export interface HashCheck { evidence_id: string; total: number; passed: number }

export class LocalVerifier {
  async verifyHash(file: File, expectedDigest: string, algorithm: HashAlgorithm = HashAlgorithm.Sha256): Promise<HashVerificationResult> {
    const hashRecord = await hashFile(file, algorithm);
    const matches = hashRecord.digest.toLowerCase() === expectedDigest.toLowerCase();
    return { evidence_id: '', algorithm, expected_digest: expectedDigest, actual_digest: hashRecord.digest, valid: matches, verified_at: new Date().toISOString() };
  }

  async verifyHashBytes(data: Uint8Array, expectedDigest: string, algorithm: HashAlgorithm = HashAlgorithm.Sha256): Promise<HashVerificationResult> {
    const digest = await HashingService.computeHashFromBytes(data, algorithm);
    const matches = digest.toLowerCase() === expectedDigest.toLowerCase();
    return { evidence_id: '', algorithm, expected_digest: expectedDigest, actual_digest: digest, valid: matches, verified_at: new Date().toISOString() };
  }

  async verifySignature(data: Uint8Array, signature: string, publicKey: CryptoKey, algorithm: string = 'Ed25519') {
    let valid = false; let error: string | null = null;
    try {
      const sigBytes = this.base64ToBytes(signature);
      if (algorithm === 'HMAC') valid = await crypto.subtle.verify({ name: 'HMAC' }, publicKey, toBuf(sigBytes), toBuf(data));
      else if (algorithm === 'Ed25519') valid = await crypto.subtle.verify('Ed25519', publicKey, toBuf(sigBytes), toBuf(data));
      else valid = await crypto.subtle.verify({ name: 'RSA-PSS', saltLength: 32 }, publicKey, toBuf(sigBytes), toBuf(data));
    } catch (e) { error = e instanceof Error ? e.message : 'Verification failed'; }
    return { signature_id: '', valid, key_id: '', algorithm: algorithm as never, verified_at: new Date().toISOString(), error };
  }

  async verifyManifest(manifest: Manifest): Promise<ManifestValidationResult> { return validateManifest(manifest); }

  async verifyProjectIntegrity(projectId: string, evidenceItems: Array<{ id: string; stored_path: string; hash_records: HashRecord[] }>): Promise<ProjectVerificationReport & { total_hashes_checked: number; hashes_passed: number; hashes_failed: number; total_evidence: number }> {
    const issues: VerificationIssue[] = [];
    let totalHashesChecked = 0; let hashesPassed = 0;
    const evidence_results = [];
    for (const evidence of evidenceItems) {
      const hash_results: HashVerificationResult[] = [];
      for (const hashRecord of evidence.hash_records) {
        totalHashesChecked++;
        try {
          const result = await invoke<boolean>('verify_hash', { evidenceId: evidence.id, algorithm: hashRecord.algorithm, expectedDigest: hashRecord.digest });
          hash_results.push({ evidence_id: evidence.id, algorithm: hashRecord.algorithm, expected_digest: hashRecord.digest, actual_digest: hashRecord.digest, valid: !!result, verified_at: new Date().toISOString() });
          if (result) hashesPassed++;
          else issues.push(createVerificationIssue(evidence.id, 'hash_mismatch', `Hash mismatch for ${hashRecord.algorithm}: expected ${hashRecord.digest}`, VerificationSeverity.Critical));
        } catch {
          issues.push(createVerificationIssue(evidence.id, 'verification_error', `Failed to verify ${hashRecord.algorithm} hash`, VerificationSeverity.High));
        }
      }
      if (evidence.hash_records.length === 0) issues.push(createVerificationIssue(evidence.id, 'missing_hash', 'No hash records computed for this evidence', VerificationSeverity.High));
      evidence_results.push({ evidence_id: evidence.id, status: hash_results.length && hash_results.every(h => h.valid) ? VerificationStatus.Valid : (hash_results.some(h => h.valid) ? VerificationStatus.Warning : VerificationStatus.Invalid), hash_results, signature_results: [], issues: [] });
    }
    const hashesFailed = totalHashesChecked - hashesPassed;
    const overall_status: VerificationStatus = hashesFailed === 0 && totalHashesChecked > 0 ? VerificationStatus.Valid : hashesPassed > 0 ? VerificationStatus.Warning : VerificationStatus.Invalid;
    return {
      id: crypto.randomUUID(), project_id: projectId, verified_at: new Date().toISOString(), verified_by: 'frontend',
      overall_status, evidence_results, manifest_results: [], issues,
      total_evidence: evidenceItems.length, total_hashes_checked: totalHashesChecked, hashes_passed: hashesPassed, hashes_failed: hashesFailed,
      // legacy aliases for UI compatibility
      ...({ overallStatus: overall_status } as Record<string, unknown>),
    } as ProjectVerificationReport & { total_hashes_checked: number; hashes_passed: number; hashes_failed: number; total_evidence: number };
  }

  private base64ToBytes(base64: string): Uint8Array {
    const binary = atob(base64); const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
    return bytes;
  }
}

export function createVerificationIssue(evidenceId: string, issueType: string, description: string, severity: VerificationSeverity): VerificationIssue {
  return { id: crypto.randomUUID(), severity, code: issueType, message: description, evidence_id: evidenceId || null, manifest_id: null, details: {} };
}

export function getSeverityColor(severity: VerificationSeverity): string {
  switch (severity) {
    case VerificationSeverity.Critical: return '#ff4757';
    case VerificationSeverity.High: return '#ff6b35';
    case VerificationSeverity.Medium: return '#f5a623';
    case VerificationSeverity.Low: return '#3742fa';
    case VerificationSeverity.Info: return '#2ed573';
    default: return '#6a6a6a';
  }
}

export function getStatusColor(status: VerificationStatus): string {
  switch (status) {
    case VerificationStatus.Valid:
    case VerificationStatus.Verified: return '#2ed573';
    case VerificationStatus.Warning:
    case VerificationStatus.Partial: return '#f5a623';
    case VerificationStatus.Invalid:
    case VerificationStatus.Failed:
    case VerificationStatus.Error: return '#ff4757';
    default: return '#6a6a6a';
  }
}

export function formatVerificationReport(report: ProjectVerificationReport & { total_hashes_checked?: number; hashes_passed?: number; hashes_failed?: number; total_evidence?: number }): string {
  const totalEvidence = report.total_evidence ?? report.evidence_results?.length ?? 0;
  const checked = report.total_hashes_checked ?? report.evidence_results?.reduce((a, e) => a + e.hash_results.length, 0) ?? 0;
  const passed = report.hashes_passed ?? report.evidence_results?.reduce((a, e) => a + e.hash_results.filter(h => h.valid).length, 0) ?? 0;
  const failed = report.hashes_failed ?? Math.max(0, checked - passed);
  const lines = [
    `Verification Report: ${report.project_id}`,
    `Verified at: ${new Date(report.verified_at).toLocaleString()}`,
    `Overall Status: ${report.overall_status}`,
    '', `Total Evidence: ${totalEvidence}`, `Hashes Checked: ${checked}`, `Passed: ${passed}`, `Failed: ${failed}`, '', 'Issues:',
  ];
  if (report.issues.length === 0) lines.push('  No issues found.');
  else for (const issue of report.issues) { lines.push(`  [${issue.severity}] ${issue.code}: ${issue.message}`); lines.push(`    Evidence: ${issue.evidence_id ?? ''}`); }
  return lines.join('\n');
}
