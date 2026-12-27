import { describe, it, expect, vi, beforeEach } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
import { invoke } from '@tauri-apps/api/core';
import { HashingService, StreamingHasher, hashFile, formatDigest, validateHexDigest } from '../../crypto/hashing';
import { HashAlgorithm } from '../../types/hash';

const mockInvoke = invoke as unknown as ReturnType<typeof vi.fn>;
beforeEach(() => { vi.clearAllMocks(); });

describe('HashingService', () => {
  it('computeHash defaults to Sha256 and passes empty evidenceId', async () => {
    mockInvoke.mockResolvedValue({ id: 'h1' } as never);
    await HashingService.computeHash({ filePath: '/x.pdf' });
    expect(mockInvoke).toHaveBeenCalledWith('compute_hash', expect.objectContaining({ evidenceId: '', algorithm: HashAlgorithm.Sha256, filePath: '/x.pdf' }));
  });
  it('computeHash respects explicit algorithm', async () => {
    mockInvoke.mockResolvedValue({ id: 'h2' } as never);
    await HashingService.computeHash({ filePath: '/x.pdf', algorithm: HashAlgorithm.Blake3 });
    expect(mockInvoke).toHaveBeenCalledWith('compute_hash', expect.objectContaining({ algorithm: 'Blake3' }));
  });
  it('computeHashFromBytes sends byte array', async () => {
    mockInvoke.mockResolvedValue('deadbeef');
    const out = await HashingService.computeHashFromBytes(new Uint8Array([1, 2, 3]));
    expect(out).toBe('deadbeef');
    expect(mockInvoke).toHaveBeenCalledWith('compute_hash_bytes', { bytes: [1, 2, 3], algorithm: 'Sha256' });
  });
  it('computeHashesBatch and verifyHash and getSupportedAlgorithms', async () => {
    mockInvoke.mockResolvedValue([] as never);
    await HashingService.computeHashesBatch({ filePaths: ['a', 'b'] });
    expect(mockInvoke).toHaveBeenCalledWith('compute_hashes_batch', expect.objectContaining({ evidenceIds: ['a', 'b'] }));
    mockInvoke.mockResolvedValue(true as never);
    await expect(HashingService.verifyHash('ev1', HashAlgorithm.Sha256, 'abc')).resolves.toBe(true);
    mockInvoke.mockResolvedValue(['Sha256', 'Blake3'] as never);
    await expect(HashingService.getSupportedAlgorithms()).resolves.toEqual(['Sha256', 'Blake3']);
  });
});

describe('StreamingHasher', () => {
  it('combines chunk hashes and tracks bytes; reset clears', async () => {
    mockInvoke.mockResolvedValue('aa'.repeat(32));
    const h = new StreamingHasher();
    await h.update(new Uint8Array([1, 2]));
    await h.update(new Uint8Array([3]));
    const r = await h.finalize();
    expect(r.totalBytes).toBe(3);
    expect(r.chunkHashes).toHaveLength(2);
    expect(r.digest).toBe('aa'.repeat(32));
    h.reset();
    const r2 = await h.finalize();
    expect(r2.totalBytes).toBe(0);
    expect(r2.chunkHashes).toEqual([]);
  });
});

describe('hashFile', () => {
  it('hashes a small file and reports progress to 1', async () => {
    mockInvoke.mockResolvedValue('bb'.repeat(32));
    const progress: number[] = [];
    const rec = await hashFile(new File(['hello'], 'hello.txt', { type: 'text/plain' }), HashAlgorithm.Sha256, (p) => progress.push(p));
    expect(rec.digest).toBe('bb'.repeat(32));
    expect(rec.algorithm).toBe('Sha256');
    expect(progress[progress.length - 1]).toBe(1);
  });
  it('hashes an empty file without dividing by zero', async () => {
    mockInvoke.mockResolvedValue('cc'.repeat(32));
    const rec = await hashFile(new File([], 'empty.txt'));
    expect(rec.digest).toBe('cc'.repeat(32));
  });
});

describe('formatDigest / validateHexDigest', () => {
  it('truncates long digests, passes short through', () => {
    expect(formatDigest('abc')).toBe('abc');
    expect(formatDigest('a'.repeat(64))).toBe(`${'a'.repeat(16)}...${'a'.repeat(16)}`);
    expect(formatDigest('a'.repeat(64), 4)).toBe('aaaa...aaaa');
  });
  it('validates hex', () => {
    expect(validateHexDigest('deadBEEF0123')).toBe(true);
    expect(validateHexDigest('xyz')).toBe(false);
    expect(validateHexDigest('')).toBe(false);
  });
});
