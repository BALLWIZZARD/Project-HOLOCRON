import { describe, it, expect, vi, beforeEach } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
import { invoke } from '@tauri-apps/api/core';
import { SealCrypto, SealService, formatVerificationStatus, createSealedDossierManifest, parseSealedDossierManifest } from '../../crypto/seal';
import { FileVerificationStatus } from '../../types/seal';

const mockInvoke = invoke as unknown as ReturnType<typeof vi.fn>;
beforeEach(() => { vi.clearAllMocks(); });

const SHA256_ABC_HEX = 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad';
const SHA256_EMPTY_HEX = 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855';

describe('SealCrypto hashing', () => {
  it('computeManifestHash matches known SHA-256 vectors', async () => {
    await expect(SealCrypto.computeManifestHash('abc')).resolves.toBe(SHA256_ABC_HEX);
    await expect(SealCrypto.computeManifestHash('')).resolves.toBe(SHA256_EMPTY_HEX);
  });
  it('computeHash returns base64 of the digest', async () => {
    const b64 = await SealCrypto.computeHash(new TextEncoder().encode('abc'), 'SHA-256');
    const hex = Buffer.from(atob(b64), 'binary').toString('hex');
    expect(hex).toBe(SHA256_ABC_HEX);
  });
  it('computeFileHash hashes file contents', async () => {
    const b64 = await SealCrypto.computeFileHash(new File(['abc'], 'a.txt'));
    expect(Buffer.from(atob(b64), 'binary').toString('hex')).toBe(SHA256_ABC_HEX);
  });
  it('base64 helpers round-trip including zero bytes', () => {
    const bytes = new Uint8Array([0, 1, 2, 250, 255]);
    expect(SealCrypto.base64ToBytes(SealCrypto.bytesToBase64(bytes))).toEqual(bytes);
  });
});

describe('SealCrypto passphrase signing', () => {
  it('sign/verify round-trips; wrong passphrase and tampered data fail', async () => {
    const { signature, salt, iterations } = await SealCrypto.signManifest('{"a":1}', 'correct horse battery');
    expect(iterations).toBe(100000);
    expect(salt).toBeTruthy();
    await expect(SealCrypto.verifyManifest('{"a":1}', 'correct horse battery', signature, salt)).resolves.toBe(true);
    await expect(SealCrypto.verifyManifest('{"a":1}', 'wrong passphrase', signature, salt)).resolves.toBe(false);
    await expect(SealCrypto.verifyManifest('{"a":2}', 'correct horse battery', signature, salt)).resolves.toBe(false);
  });
  it('deriveKeyFromPassphrase is deterministic for a fixed salt', async () => {
    const a = await SealCrypto.deriveKeyFromPassphrase('pw123456', 'AAAAAAAAAAAAAAAAAAAAAA==');
    const b = await SealCrypto.deriveKeyFromPassphrase('pw123456', 'AAAAAAAAAAAAAAAAAAAAAA==');
    const ea = await crypto.subtle.exportKey('raw', a.key as CryptoKey);
    const eb = await crypto.subtle.exportKey('raw', b.key as CryptoKey);
    expect(Buffer.from(ea).equals(Buffer.from(eb))).toBe(true);
    expect(a.salt).toBe(b.salt);
  });
});

describe('SealService (mocked Tauri)', () => {
  it('invokes backend seal commands with expected args', async () => {
    mockInvoke.mockResolvedValue({} as never);
    await SealService.createSeal({ project_id: 'p1', manifest_id: 'm1', mode: 'standard-sha256' as never, passphrase: null, sealed_by: 'u' });
    expect(mockInvoke).toHaveBeenCalledWith('create_seal', expect.objectContaining({ request: expect.objectContaining({ manifest_id: 'm1' }) }));
    await SealService.verifySeal({ manifest_json: '{}', evidence_files: [], passphrase: null });
    expect(mockInvoke).toHaveBeenCalledWith('verify_seal', expect.objectContaining({ input: expect.anything() }));
    await SealService.exportSealedDossier('p1', 'm1', '/out.json', 'standard-sha256', undefined, 'u');
    expect(mockInvoke).toHaveBeenCalledWith('export_sealed_dossier', expect.objectContaining({ outputPath: '/out.json', mode: 'standard-sha256' }));
    await SealService.verifySealedDossier('/m.json', '/ev', undefined);
    expect(mockInvoke).toHaveBeenCalledWith('verify_sealed_dossier', expect.objectContaining({ manifestPath: '/m.json', evidenceDir: '/ev' }));
  });
});

describe('seal helpers', () => {
  it('formatVerificationStatus covers every status', () => {
    expect(formatVerificationStatus(FileVerificationStatus.Valid).label).toBe('Valid');
    expect(formatVerificationStatus(FileVerificationStatus.Missing).label).toBe('Missing');
    expect(formatVerificationStatus(FileVerificationStatus.Modified).label).toBe('Modified');
    expect(formatVerificationStatus(FileVerificationStatus.HashMismatch).label).toBe('Hash Mismatch');
    expect(formatVerificationStatus(FileVerificationStatus.Error).label).toBe('Error');
    expect(formatVerificationStatus('unknown' as never).label).toBe('Unknown');
  });
  it('sealed manifest JSON round-trips', () => {
    const d: never = { dossier_id: 'd1' } as never;
    expect(parseSealedDossierManifest(createSealedDossierManifest(d))).toEqual(d);
  });
});
