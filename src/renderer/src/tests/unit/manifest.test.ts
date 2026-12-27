import { describe, it, expect, vi, beforeEach } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
import { invoke } from '@tauri-apps/api/core';
import {
  sha256Hex, ManifestBuilder, ManifestService, validateManifest,
  generateMerkleProof, verifyMerkleProof, computeManifestMerkleRoot, createManifestEntryFromEvidence,
} from '../../crypto/manifest';
import { ManifestFormat } from '../../types/manifest';
import { HashAlgorithm } from '../../types/hash';
import { DIGEST_A, DIGEST_B, DIGEST_C } from '../helpers';

const mockInvoke = invoke as unknown as ReturnType<typeof vi.fn>;
beforeEach(() => { vi.clearAllMocks(); });

const hashRec = (id: string, digest: string) => ({ id, evidence_id: id, algorithm: HashAlgorithm.Sha256, digest, computed_at: '2024-01-01T00:00:00Z', computed_by: 'u' });
const entry = (evidenceId: string, digest: string) => createManifestEntryFromEvidence(
  evidenceId, `${evidenceId}.pdf`, [hashRec(`h-${evidenceId}`, digest)],
  { filesystem: null, exif: null, document: null, custom: {} },
  [{ id: 'c1', timestamp: '2024-01-01T00:00:00Z', actor: 'u', action: 'Created' as never, location: null, notes: null, signature: null }],
);
function builderWith(n: number) {
  const b = new ManifestBuilder().setProjectId('p1').setName('M').setFormat(ManifestFormat.Json).setCreatedBy('alice');
  const digests = [DIGEST_A, DIGEST_B, DIGEST_C, 'd'.repeat(64), 'e'.repeat(64)];
  for (let i = 0; i < n; i++) b.addEntry(entry(`ev-${i + 1}`, digests[i]!));
  return b;
}

describe('sha256Hex (pure TS)', () => {
  it('matches known vectors incl. multi-block input', () => {
    expect(sha256Hex('')).toBe('e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855');
    expect(sha256Hex('abc')).toBe('ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad');
    expect(sha256Hex('a'.repeat(1000))).toBe('41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3');
  });
  it('agrees with WebCrypto', async () => {
    const buf = await crypto.subtle.digest('SHA-256', new TextEncoder().encode('project_holocron'));
    const hex = Array.from(new Uint8Array(buf)).map(b => b.toString(16).padStart(2, '0')).join('');
    expect(sha256Hex('project_holocron')).toBe(hex);
  });
});

describe('ManifestBuilder', () => {
  it('builds with merkle root, signatures and custom fields', () => {
    const sig: never = { id: 's1', evidence_id: null, manifest_id: null, algorithm: 'Ed25519', key_id: 'k1', signature: 'sig', signed_at: '2024-01-01T00:00:00Z', signed_by: 'alice', payload_hash: 'h', payload_type: 'Manifest' } as never;
    const m = builderWith(2).addSignature(sig).setCustomField('note', 'x').setDescription('desc').build();
    expect(m.merkle_root).toBe(sha256Hex(DIGEST_A + DIGEST_B));
    expect(m.signatures).toHaveLength(1);
    expect(m.custom_fields).toEqual({ note: 'x' });
    expect(m.description).toBe('desc');
    expect(m.previous_manifest_id).toBeNull();
  });
  it('throws when required fields missing', () => {
    expect(() => new ManifestBuilder().build()).toThrow('Project ID required');
    expect(() => new ManifestBuilder().setProjectId('p').build()).toThrow('Manifest name required');
    expect(() => new ManifestBuilder().setProjectId('p').setName('n').build()).toThrow('Manifest format required');
    expect(() => new ManifestBuilder().setProjectId('p').setName('n').setFormat(ManifestFormat.Json).build()).toThrow('Created by required');
  });
  it('empty and hash-less manifests have no merkle root', () => {
    expect(builderWith(0).build().merkle_root).toBeNull();
    const b = new ManifestBuilder().setProjectId('p').setName('n').setFormat(ManifestFormat.Json).setCreatedBy('u');
    b.addEntry({ evidence_id: 'e9', name: 'x', hash_records: [], metadata: { filesystem: null, exif: null, document: null, custom: {} }, custody_snapshot: [] });
    expect(b.build().merkle_root).toBeNull();
    expect(computeManifestMerkleRoot([])).toBeUndefined();
  });
  it('single entry root is its leaf hash; odd leaves duplicate the last', () => {
    expect(builderWith(1).build().merkle_root).toBe(DIGEST_A);
    const three = builderWith(3).build();
    expect(three.merkle_root).toBe(sha256Hex(sha256Hex(DIGEST_A + DIGEST_B) + sha256Hex(DIGEST_C + DIGEST_C)));
  });
  it('tampering with a digest changes the root', () => {
    const a = builderWith(2).build();
    const b = builderWith(2).build();
    (b.entries[0]!.hash_records[0] as { digest: string }).digest = 'f'.repeat(64);
    const rebuilt = computeManifestMerkleRoot(b.entries);
    expect(rebuilt).not.toBe(a.merkle_root);
  });
});

describe('Merkle proofs', () => {
  it('proof for middle leaf verifies against root', () => {
    const m = builderWith(3).build();
    const proof = generateMerkleProof(m, 'ev-2');
    expect(proof).not.toBeNull();
    expect(proof!.leafIndex).toBe(1);
    expect(verifyMerkleProof(proof!)).toBe(true);
  });
  it('proof for tampered leaf fails verification', () => {
    const m = builderWith(3).build();
    const proof = generateMerkleProof(m, 'ev-2')!;
    const tampered = { ...proof, leafHash: 'f'.repeat(64) };
    expect(verifyMerkleProof(tampered)).toBe(false);
  });
  it('returns null for unknown evidence', () => {
    expect(generateMerkleProof(builderWith(1).build(), 'nope')).toBeNull();
  });
});

describe('validateManifest', () => {
  it('accepts a well-formed manifest', () => {
    const r = validateManifest(builderWith(2).build());
    expect(r.valid).toBe(true);
    expect(r.merkle_valid).toBe(true);
    expect(r.entry_results.every(e => e.hash_valid && e.custody_intact)).toBe(true);
  });
  it('flags bad digest length, missing custody and missing merkle root', () => {
    const m = builderWith(1).build();
    (m.entries[0]!.hash_records[0] as { digest: string }).digest = 'short';
    m.entries[0]!.custody_snapshot = [];
    m.merkle_root = null;
    const r = validateManifest(m);
    expect(r.valid).toBe(false);
    expect(r.merkle_valid).toBe(false);
    expect(r.entry_results[0]!.hash_valid).toBe(false);
    expect(r.entry_results[0]!.custody_intact).toBe(false);
    expect(r.entry_results[0]!.errors.length).toBeGreaterThanOrEqual(2);
  });
});

describe('ManifestService (mocked Tauri)', () => {
  it('invokes backend manifest commands', async () => {
    mockInvoke.mockResolvedValue({} as never);
    await ManifestService.create({ projectId: 'p1', name: 'M', createdBy: 'u' });
    expect(mockInvoke).toHaveBeenCalledWith('create_manifest', expect.objectContaining({ format: 'Json' }));
    await ManifestService.get('m1'); await ManifestService.list('p1');
    await ManifestService.update({} as never); await ManifestService.delete('m1');
    await ManifestService.export('m1', ManifestFormat.Json); await ManifestService.import('{}', ManifestFormat.Json);
    mockInvoke.mockResolvedValue(['json'] as never);
    await expect(ManifestService.getFormats()).resolves.toEqual(['json']);
  });
});
