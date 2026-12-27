import { describe, it, expect, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
import { LocalSigner } from '../../crypto/signing';
import { LocalVerifier } from '../../crypto/verification';
import { SignatureAlgorithm } from '../../types/signature';
import { ManifestBuilder, createManifestEntryFromEvidence } from '../../crypto/manifest';
import { ManifestFormat } from '../../types/manifest';
import { HashAlgorithm } from '../../types/hash';
import { SealCrypto } from '../../crypto/seal';
import { parseFlexibleTimestamp, primaryTimestamp } from '../../utils/evidenceAnalysis';
import { buildManifestPackage, previewForEvidence, summarizeEvidence, buildDossierManifestJson } from '../../utils/exportPackage';
import { formatVerificationReport } from '../../crypto/verification';
import { VerificationStatus } from '../../types/project';
import { makeEvidence, DIGEST_A } from '../helpers';

const enc = (s: string) => new TextEncoder().encode(s);
const hashRec = () => ({ id: 'h1', evidence_id: 'e1', algorithm: HashAlgorithm.Sha256, digest: DIGEST_A, computed_at: '', computed_by: 'u' });
const meta = { filesystem: null, exif: null, document: null, custom: {} } as never;

describe('branch coverage: Ed25519 signer + verifier', () => {
  it('LocalSigner Ed25519 round-trips and imports raw/pkcs8 keys', async () => {
    const s = new LocalSigner(SignatureAlgorithm.Ed25519);
    const kp = await s.generateKeyPair();
    const sig = await s.sign(enc('doc'));
    await expect(s.verify(enc('doc'), sig)).resolves.toBe(true);
    await expect(s.verify(enc('evil'), sig)).resolves.toBe(false);
    await expect(s.exportPublicKey()).resolves.toBeTruthy();
    const pkcs8 = await crypto.subtle.exportKey('pkcs8', kp.privateKey);
    const imported = await s.importKey(SealCrypto.bytesToBase64(new Uint8Array(pkcs8)), 'pkcs8');
    expect(imported.algorithm.name).toBe('Ed25519');
  });
  it('LocalVerifier Ed25519 branch verifies a real signature', async () => {
    const kp = await crypto.subtle.generateKey({ name: 'Ed25519' }, true, ['sign', 'verify']);
    const sig = await crypto.subtle.sign('Ed25519', kp.privateKey, enc('doc'));
    const v = new LocalVerifier();
    const r = await v.verifySignature(enc('doc'), SealCrypto.bytesToBase64(new Uint8Array(sig)), kp.publicKey, 'Ed25519');
    expect(r.valid).toBe(true);
    const bad = await v.verifySignature(enc('evil'), SealCrypto.bytesToBase64(new Uint8Array(sig)), kp.publicKey, 'Ed25519');
    expect(bad.valid).toBe(false);
  });
  it('LocalVerifier unknown algorithm falls into RSA-PSS branch and errors gracefully', async () => {
    const key = await crypto.subtle.generateKey({ name: 'HMAC', hash: 'SHA-256', length: 256 }, true, ['sign']);
    const r = await new LocalVerifier().verifySignature(enc('doc'), SealCrypto.bytesToBase64(new Uint8Array(32)), key, 'SomethingElse');
    expect(r.valid).toBe(false);
    expect(r.error).toBeTruthy();
  });
});

describe('branch coverage: RSA importKey + defaults', () => {
  it('importKey RSA-PSS pkcs8 branch', async () => {
    const kp = await crypto.subtle.generateKey({ name: 'RSA-PSS', modulusLength: 2048, publicExponent: new Uint8Array([1, 0, 1]), hash: 'SHA-256' }, true, ['sign', 'verify']);
    const pkcs8 = await crypto.subtle.exportKey('pkcs8', kp.privateKey);
    const s = new LocalSigner(SignatureAlgorithm.RsaPssSha256);
    const imported = await s.importKey(SealCrypto.bytesToBase64(new Uint8Array(pkcs8)), 'pkcs8');
    expect(imported.algorithm.name).toBe('RSA-PSS');
  }, 30000);
  it('default LocalSigner constructor uses HmacSha256', async () => {
    const s = new LocalSigner();
    await s.generateKeyPair();
    const sig = await s.sign(enc('x'));
    await expect(s.verify(enc('x'), sig)).resolves.toBe(true);
  });
  it('HmacSha512/HmacBlake3 sign via HMAC-SHA256 params (default branch parity)', async () => {
    for (const alg of [SignatureAlgorithm.HmacSha512, SignatureAlgorithm.HmacBlake3]) {
      const s = new LocalSigner(alg);
      await s.generateKeyPair();
      const sig = await s.sign(enc('x'));
      await expect(s.verify(enc('x'), sig)).resolves.toBe(true);
    }
  });
});

describe('branch coverage: manifest builder addEntries', () => {
  it('addEntries appends multiple entries', () => {
    const e1 = createManifestEntryFromEvidence('e1', 'a.pdf', [hashRec()], meta, []);
    const e2 = createManifestEntryFromEvidence('e2', 'b.pdf', [hashRec()], meta, []);
    const m = new ManifestBuilder().setProjectId('p').setName('n').setFormat(ManifestFormat.Json).setCreatedBy('u').addEntries([e1, e2]).build();
    expect(m.entries).toHaveLength(2);
  });
});

describe('branch coverage: timestamps', () => {
  it('space-separated and slash dates parse via fallback; exif null falls back to creation', () => {
    expect(parseFlexibleTimestamp('2024-01-02 03:04:05')).not.toBeNull();
    expect(parseFlexibleTimestamp('2024/01/02')).not.toBeNull();
    const item = makeEvidence({ metadata: { filesystem: null, exif: null, document: null, custom: {} } });
    expect(primaryTimestamp(item, 'Capture')?.getFullYear()).toBe(2024);
    const noExifKeys = makeEvidence({ metadata: { filesystem: null, exif: { Make: 'Canon' }, document: null, custom: {} } });
    expect(primaryTimestamp(noExifKeys, 'Capture')?.getFullYear()).toBe(2024);
  });
});

describe('branch coverage: export defaults', () => {
  it('defaults for createdBy/sealMode/generatedAt; preview edge sizes', () => {
    const pkg = buildManifestPackage({ projectId: 'p1', projectName: 'P', evidence: [makeEvidence()] });
    expect(pkg.manifest.created_by).toBe('user');
    expect(pkg.manifest.seal_mode).toBe('standard-sha256');
    expect(typeof pkg.manifest.generated_at).toBe('string');
    expect(previewForEvidence(makeEvidence({ mime_type: 'image/png', size: 1_500_000 })).include).toBe(true);
    expect(previewForEvidence(makeEvidence({ mime_type: '' })).reason).toContain('Not an image');
    expect(previewForEvidence(makeEvidence({ mime_type: 'image/png', size: 10 })).reason).toBeNull();
  });
});

describe('branch coverage: more fallbacks', () => {
  it('export with missing optional arrays and summarize fallbacks', () => {
    const sparse = makeEvidence({ hash_records: undefined as never, chain_of_custody: undefined as never, signatures: undefined as never, redactions: undefined as never, mime_type: '', size: undefined as never });
    const m = buildDossierManifestJson({ projectId: 'p1', projectName: 'P', evidence: [sparse] });
    expect(m.evidence_count).toBe(1);
    expect(summarizeEvidence(sparse)).toContain('0 hashes');
    expect(summarizeEvidence(makeEvidence({ mime_type: '', size: 0 }))).toContain('unknown');
  });
  it('DocumentDate falls back to modified_date then creation; default sort mode', () => {
    const docMod = makeEvidence({ metadata: { filesystem: null, exif: {}, document: { author: null, title: null, subject: null, keywords: null, creator_tool: null, created_date: null, modified_date: '2020-05-05T00:00:00Z', page_count: null }, custom: {} } });
    expect(primaryTimestamp(docMod, 'DocumentDate')?.getFullYear()).toBe(2020);
    const weird = makeEvidence({ metadata: { filesystem: null, exif: {}, document: null, custom: {} } });
    expect(primaryTimestamp(weird, 'Bogus' as never)?.getFullYear()).toBe(2024);
  });
  it('formatVerificationReport without precomputed totals derives them from results', () => {
    const report: never = {
      project_id: 'p1', verified_at: '2024-01-01T00:00:00Z', overall_status: VerificationStatus.Warning,
      evidence_results: [{ evidence_id: 'e1', status: VerificationStatus.Warning, hash_results: [{ evidence_id: 'e1', algorithm: 'Sha256', expected_digest: 'a', actual_digest: 'a', valid: true, verified_at: '' }], signature_results: [], issues: [] }],
      issues: [],
    } as never;
    const txt = formatVerificationReport(report);
    expect(txt).toContain('Hashes Checked: 1');
    expect(txt).toContain('Passed: 1');
  });
});
