import type { EvidenceItem } from '../types/evidence';
import { computeManifestMerkleRoot } from '../crypto/manifest';
import { detectDuplicateHashes, assessReadinessLocal } from './evidenceAnalysis';
import { formatBytes } from './index';

export const MAX_PREVIEW_BYTES = 1_500_000;
export const DOSSIER_FILES = ['ProjectHolocron_Dossier.html', 'ProjectHolocron_Dossier.pdf', 'manifest.json'] as const;

export function escapeHtml(s: string): string {
  return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;').replace(/'/g, '&#39;');
}

export function expectedExportFiles(): string[] { return [...DOSSIER_FILES]; }

export function previewForEvidence(item: EvidenceItem): { include: boolean; reason: string | null } {
  if (!item.mime_type?.startsWith('image/')) return { include: false, reason: 'Not an image — preview omitted' };
  if (item.size > MAX_PREVIEW_BYTES) return { include: false, reason: `Image exceeds ${formatBytes(MAX_PREVIEW_BYTES)} preview limit` };
  return { include: true, reason: null };
}

export interface DossierManifestInput {
  projectId: string; projectName: string; evidence: EvidenceItem[];
  createdBy?: string; sealMode?: string; generatedAt?: string;
}

export function buildDossierManifestJson(input: DossierManifestInput): Record<string, unknown> {
  const entries = input.evidence.map(ev => ({
    evidence_id: ev.id, name: ev.name, mime_type: ev.mime_type, size: ev.size, category: ev.category,
    hashes: (ev.hash_records ?? []).map(h => ({ algorithm: String(h.algorithm), digest: h.digest })),
    custody_count: ev.chain_of_custody?.length ?? 0,
    signature_count: ev.signatures?.length ?? 0,
    redaction_count: ev.redactions?.length ?? 0,
  }));
  const merkleRoot = computeManifestMerkleRoot(input.evidence.map(ev => ({
    evidence_id: ev.id, name: ev.name, hash_records: ev.hash_records ?? [], metadata: ev.metadata, custody_snapshot: ev.chain_of_custody ?? [],
  })));
  const readiness = assessReadinessLocal(input.evidence);
  return {
    project_id: input.projectId, project_name: input.projectName,
    generated_at: input.generatedAt ?? new Date().toISOString(),
    created_by: input.createdBy ?? 'user',
    seal_mode: input.sealMode ?? 'standard-sha256',
    evidence_count: entries.length, entries,
    merkle_root: merkleRoot ?? null,
    readiness_score: readiness.score, readiness_level: readiness.level, gap_count: readiness.gap_count,
    files: expectedExportFiles(),
  };
}

export interface ManifestPackage { manifest: Record<string, unknown>; manifestJson: string; files: string[]; merkleRoot: string | null; evidenceCount: number; duplicateCount: number; readinessScore: number }

export function buildManifestPackage(input: DossierManifestInput): ManifestPackage {
  const manifest = buildDossierManifestJson(input);
  return {
    manifest, manifestJson: JSON.stringify(manifest, null, 2), files: expectedExportFiles(),
    merkleRoot: (manifest.merkle_root as string | null) ?? null,
    evidenceCount: input.evidence.length,
    duplicateCount: detectDuplicateHashes(input.evidence).length,
    readinessScore: manifest.readiness_score as number,
  };
}

export function summarizeEvidence(item: EvidenceItem): string {
  const hashes = item.hash_records?.length ?? 0;
  return `${item.name} (${item.mime_type || 'unknown'}, ${formatBytes(item.size ?? 0)}, ${hashes} hash${hashes === 1 ? '' : 'es'})`;
}
