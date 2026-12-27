import type { EvidenceItem } from '../types/evidence';
import { EvidenceCategory } from '../types/evidence';
import { HashAlgorithm } from '../types/hash';

export const DIGEST_A = 'a'.repeat(64);
export const DIGEST_B = 'b'.repeat(64);
export const DIGEST_C = 'c'.repeat(64);

export function makeEvidence(over: Partial<EvidenceItem> = {}): EvidenceItem {
  return {
    id: 'ev-1', project_id: 'p1', name: 'receipt.pdf', original_path: '/in/receipt.pdf',
    stored_path: '/store/abc123', mime_type: 'application/pdf', size: 2048,
    created_at: '2024-01-02T10:00:00Z', modified_at: '2024-01-03T10:00:00Z', accessed_at: '2024-01-04T10:00:00Z',
    metadata: { filesystem: null, exif: {}, document: null, custom: { description: 'Supplier receipt for equipment' } },
    tags: ['receipt'], category: EvidenceCategory.Document,
    hash_records: [{ id: 'h1', evidence_id: 'ev-1', algorithm: HashAlgorithm.Sha256, digest: DIGEST_A, computed_at: '2024-01-02T10:01:00Z', computed_by: 'user' }],
    signatures: [], chain_of_custody: [{ id: 'c1', timestamp: '2024-01-02T10:00:00Z', actor: 'user', action: 'Created' as never, location: null, notes: null, signature: null }],
    redactions: [],
    ...over,
  } as EvidenceItem;
}

export function makeEvent(over: Record<string, unknown> = {}) {
  return {
    id: 't1', project_id: 'p1', timestamp: '2024-01-02T10:00:00Z', timestamp_source: 'FilesystemCreated',
    evidence_id: 'ev-1', evidence_name: 'receipt.pdf', event_type: 'FileCreated',
    title: 'Receipt created', description: 'A receipt file', metadata: {}, confidence: 0.9,
    ...over,
  } as never;
}
