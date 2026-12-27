import { describe, it, expect, vi, beforeEach } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
import { invoke } from '@tauri-apps/api/core';
import { VerificationService, LocalVerifier, createVerificationIssue, getSeverityColor, getStatusColor, formatVerificationReport } from '../../crypto/verification';
import { HashAlgorithm } from '../../types/hash';
import { VerificationSeverity, VerificationStatus } from '../../types/project';
import { SealCrypto } from '../../crypto/seal';
import { DIGEST_A } from '../helpers';

const mockInvoke = invoke as unknown as ReturnType<typeof vi.fn>;
beforeEach(() => { vi.clearAllMocks(); });
const enc = (s: string) => new TextEncoder().encode(s);

describe('VerificationService (mocked Tauri)', () => {
  it('invokes backend verification commands', async () => {
    mockInvoke.mockResolvedValue({} as never);
    await VerificationService.verifyEvidence({ evidenceId: 'e1' });
    expect(mockInvoke).toHaveBeenCalledWith('verify_evidence', { evidenceId: 'e1' });
    await VerificationService.verifyManifest({ manifestId: 'm1' });
    expect(mockInvoke).toHaveBeenCalledWith('verify_manifest', { manifestId: 'm1' });
    await VerificationService.verifyProject({ projectId: 'p1' });
    await VerificationService.getReport('p1');
    await VerificationService.listTrustAnchors();
    await VerificationService.addTrustAnchor('k1');
    await VerificationService.removeTrustAnchor('k1');
    expect(mockInvoke).toHaveBeenCalledTimes(7);
  });
});

describe('LocalVerifier hash checks', () => {
  it('verifyHashBytes: matching digest (case-insensitive) is valid', async () => {
    mockInvoke.mockResolvedValue(DIGEST_A.toUpperCase());
    const r = await new LocalVerifier().verifyHashBytes(enc('data'), DIGEST_A);
    expect(r.valid).toBe(true);
    expect(r.actual_digest).toBe(DIGEST_A.toUpperCase());
  });
  it('verifyHashBytes: tampered content digest mismatch is invalid', async () => {
    mockInvoke.mockResolvedValue('f'.repeat(64));
    const r = await new LocalVerifier().verifyHashBytes(enc('tampered'), DIGEST_A);
    expect(r.valid).toBe(false);
  });
  it('verifyHash on a File delegates to hashFile', async () => {
    mockInvoke.mockResolvedValue(DIGEST_A);
    const r = await new LocalVerifier().verifyHash(new File(['x'], 'x.txt'), DIGEST_A, HashAlgorithm.Sha256);
    expect(r.valid).toBe(true);
  });
});

describe('LocalVerifier signatures', () => {
  async function hmacKeyAndSig(data: Uint8Array) {
    const key = await crypto.subtle.generateKey({ name: 'HMAC', hash: 'SHA-256', length: 256 }, true, ['sign', 'verify']);
    const sig = await crypto.subtle.sign('HMAC', key, data as unknown as BufferSource);
    return { key, sigB64: SealCrypto.bytesToBase64(new Uint8Array(sig)) };
  }
  it('valid HMAC signature verifies; wrong data fails', async () => {
    const { key, sigB64 } = await hmacKeyAndSig(enc('doc'));
    const v = new LocalVerifier();
    await expect(v.verifySignature(enc('doc'), sigB64, key, 'HMAC').then(r => r.valid)).resolves.toBe(true);
    await expect(v.verifySignature(enc('evil'), sigB64, key, 'HMAC').then(r => r.valid)).resolves.toBe(false);
  });
  it('invalid base64 signature returns error instead of throwing', async () => {
    const { key } = await hmacKeyAndSig(enc('doc'));
    const r = await new LocalVerifier().verifySignature(enc('doc'), '!!!not-base64!!!', key, 'HMAC');
    expect(r.valid).toBe(false);
    expect(r.error).toBeTruthy();
  });
  it('RSA-PSS signature verifies via RSA-PSS branch', async () => {
    const kp = await crypto.subtle.generateKey({ name: 'RSA-PSS', modulusLength: 2048, publicExponent: new Uint8Array([1, 0, 1]), hash: 'SHA-256' }, true, ['sign', 'verify']);
    const sig = await crypto.subtle.sign({ name: 'RSA-PSS', saltLength: 32 }, kp.privateKey, enc('doc'));
    const r = await new LocalVerifier().verifySignature(enc('doc'), SealCrypto.bytesToBase64(new Uint8Array(sig)), kp.publicKey, 'RSA-PSS');
    expect(r.valid).toBe(true);
  }, 30000);
});

describe('LocalVerifier manifest + project integrity', () => {
  const rec = (digest: string) => ({ id: 'h1', evidence_id: 'e1', algorithm: HashAlgorithm.Sha256, digest, computed_at: '2024-01-01T00:00:00Z', computed_by: 'u' });
  it('verifyManifest delegates to validateManifest', async () => {
    const m: never = { id: 'm1', entries: [], merkle_root: 'x'.repeat(64), signatures: [] } as never;
    const r = await new LocalVerifier().verifyManifest(m);
    expect(r.manifest_id).toBe('m1');
  });
  it('all passing hashes → Valid overall', async () => {
    mockInvoke.mockResolvedValue(true);
    const r = await new LocalVerifier().verifyProjectIntegrity('p1', [{ id: 'e1', stored_path: '/s', hash_records: [rec(DIGEST_A)] }]);
    expect(r.overall_status).toBe(VerificationStatus.Valid);
    expect(r.hashes_passed).toBe(1);
  });
  it('one mismatch → Warning with critical issue', async () => {
    mockInvoke.mockResolvedValueOnce(true).mockResolvedValueOnce(false);
    const r = await new LocalVerifier().verifyProjectIntegrity('p1', [
      { id: 'e1', stored_path: '/s', hash_records: [rec(DIGEST_A)] },
      { id: 'e2', stored_path: '/s2', hash_records: [rec('b'.repeat(64))] },
    ]);
    expect(r.overall_status).toBe(VerificationStatus.Warning);
    expect(r.issues.some(i => i.code === 'hash_mismatch')).toBe(true);
  });
  it('backend error and missing hash are reported; zero pass → Invalid', async () => {
    mockInvoke.mockRejectedValue(new Error('boom'));
    const r = await new LocalVerifier().verifyProjectIntegrity('p1', [
      { id: 'e1', stored_path: '/s', hash_records: [rec(DIGEST_A)] },
      { id: 'e2', stored_path: '/s2', hash_records: [] },
    ]);
    expect(r.overall_status).toBe(VerificationStatus.Invalid);
    expect(r.issues.map(i => i.code)).toEqual(expect.arrayContaining(['verification_error', 'missing_hash']));
  });
});

describe('verification helpers', () => {
  it('createVerificationIssue shapes fields', () => {
    const i = createVerificationIssue('e1', 'hash_mismatch', 'bad', VerificationSeverity.Critical);
    expect(i).toMatchObject({ evidence_id: 'e1', code: 'hash_mismatch', message: 'bad', severity: 'Critical', manifest_id: null });
    expect(createVerificationIssue('', 'x', 'y', VerificationSeverity.Low).evidence_id).toBeNull();
  });
  it('severity/status colors cover all values + default', () => {
    for (const s of Object.values(VerificationSeverity)) expect(getSeverityColor(s)).toMatch(/^#/);
    expect(getSeverityColor('Nope' as never)).toBe('#6a6a6a');
    for (const s of Object.values(VerificationStatus)) expect(getStatusColor(s)).toMatch(/^#/);
    expect(getStatusColor('Nope' as never)).toBe('#6a6a6a');
  });
  it('formatVerificationReport renders summary and issues / no-issues', () => {
    const base: never = { project_id: 'p1', verified_at: '2024-01-01T00:00:00Z', overall_status: VerificationStatus.Valid, evidence_results: [], issues: [], total_evidence: 0, total_hashes_checked: 0, hashes_passed: 0, hashes_failed: 0 } as never;
    expect(formatVerificationReport(base)).toContain('No issues found.');
    const withIssue: never = { ...(base as object), issues: [createVerificationIssue('e9', 'hash_mismatch', 'bad hash', VerificationSeverity.High)] } as never;
    const txt = formatVerificationReport(withIssue);
    expect(txt).toContain('[High] hash_mismatch: bad hash');
    expect(txt).toContain('Evidence: e9');
  });
});
