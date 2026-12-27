import { describe, it, expect, vi, beforeEach } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
import { invoke } from '@tauri-apps/api/core';
import { SigningService, LocalSigner, createSignatureRecord, formatSignature } from '../../crypto/signing';
import { SignatureAlgorithm, SignaturePayloadType } from '../../types/signature';
import { SealCrypto } from '../../crypto/seal';

const mockInvoke = invoke as unknown as ReturnType<typeof vi.fn>;
beforeEach(() => { vi.clearAllMocks(); });
const enc = (s: string) => new TextEncoder().encode(s);

describe('SigningService (mocked Tauri)', () => {
  it('invokes key and sign commands', async () => {
    mockInvoke.mockResolvedValue({} as never);
    await SigningService.generateKey({ name: 'k', algorithm: 'HmacSha256', createdBy: 'u' });
    expect(mockInvoke).toHaveBeenCalledWith('generate_key', expect.objectContaining({ name: 'k' }));
    await SigningService.importKey({ name: 'k2', algorithm: 'raw', keyData: 'AA==' , createdBy: 'u' });
    expect(mockInvoke).toHaveBeenCalledWith('import_key', expect.objectContaining({ publicKey: null }));
    await SigningService.exportKey('k1'); await SigningService.listKeys(); await SigningService.deleteKey('k1');
    await SigningService.signEvidence({ evidenceId: 'e1', keyId: 'k1', algorithm: SignatureAlgorithm.HmacSha256, signedBy: 'u' });
    expect(mockInvoke).toHaveBeenCalledWith('sign_evidence', expect.objectContaining({ evidenceId: 'e1' }));
    await SigningService.signManifest({ manifestId: 'm1', keyId: 'k1', algorithm: SignatureAlgorithm.HmacSha256, signedBy: 'u' });
    expect(mockInvoke).toHaveBeenCalledWith('sign_manifest', expect.objectContaining({ manifestId: 'm1' }));
    mockInvoke.mockResolvedValue(true as never);
    await expect(SigningService.verifySignature('s1')).resolves.toBe(true);
    mockInvoke.mockResolvedValue(['HmacSha256'] as never);
    await expect(SigningService.getAlgorithms()).resolves.toEqual(['HmacSha256']);
  });
});

describe('LocalSigner HMAC', () => {
  it('signs and verifies; tampered data fails', async () => {
    const s = new LocalSigner(SignatureAlgorithm.HmacSha256);
    await s.generateKeyPair();
    const sig = await s.sign(enc('evidence-bytes'));
    await expect(s.verify(enc('evidence-bytes'), sig)).resolves.toBe(true);
    await expect(s.verify(enc('tampered-bytes'), sig)).resolves.toBe(false);
    expect(s.getPublicKey()).not.toBeNull();
    await expect(s.exportPublicKey()).resolves.toBeTruthy();
  });
  it('throws when no key pair generated', async () => {
    const s = new LocalSigner(SignatureAlgorithm.HmacSha256);
    await expect(s.sign(enc('x'))).rejects.toThrow('No key pair');
    await expect(s.verify(enc('x'), 'AA==')).rejects.toThrow('No key pair');
    await expect(s.exportPublicKey()).rejects.toThrow('No key pair');
  });
  it('imports a raw HMAC key and can verify with it', async () => {
    const raw = SealCrypto.bytesToBase64(new Uint8Array(32).fill(7));
    const signer = new LocalSigner(SignatureAlgorithm.HmacSha256);
    await signer.importKey(raw);
    // sign via imported key by assigning keyPair through generate+import equivalence: use subtle directly
    const key = await signer.importKey(raw);
    const sig = await crypto.subtle.sign('HMAC', key, enc('data'));
    const verifier = new LocalSigner(SignatureAlgorithm.HmacSha256);
    (verifier as unknown as { keyPair: unknown }).keyPair = { publicKey: key, privateKey: key };
    await expect(verifier.verify(enc('data'), SealCrypto.bytesToBase64(new Uint8Array(sig)))).resolves.toBe(true);
  });
});

describe('LocalSigner RSA-PSS', () => {
  it('signs and verifies; tampered data fails', async () => {
    const s = new LocalSigner(SignatureAlgorithm.RsaPssSha256);
    await s.generateKeyPair();
    const sig = await s.sign(enc('manifest'));
    await expect(s.verify(enc('manifest'), sig)).resolves.toBe(true);
    await expect(s.verify(enc('other'), sig)).resolves.toBe(false);
  }, 30000);
});

describe('signature helpers', () => {
  it('createSignatureRecord maps fields and nulls undefined ids', () => {
    const r = createSignatureRecord(undefined, 'm1', SignatureAlgorithm.Ed25519, 'k1', 'sig', 'alice', 'hash123', SignaturePayloadType.Manifest);
    expect(r.evidence_id).toBeNull();
    expect(r.manifest_id).toBe('m1');
    expect(r.payload_hash).toBe('hash123');
    expect(r.id).toBeTruthy();
  });
  it('formatSignature truncates long signatures', () => {
    expect(formatSignature('short')).toBe('short');
    expect(formatSignature('x'.repeat(60))).toBe(`${'x'.repeat(24)}...${'x'.repeat(24)}`);
  });
});
