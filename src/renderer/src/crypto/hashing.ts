import { invoke } from '@tauri-apps/api/core';
import type { HashRecord } from '../types';
import { HashAlgorithm } from '../types';

export interface HashInput {
  filePath: string;
  algorithm?: HashAlgorithm;
}

export interface BatchHashInput {
  filePaths: string[];
  algorithm?: HashAlgorithm;
}

export const HashingService = {
  async computeHash(input: HashInput): Promise<HashRecord> {
    const algorithm = input.algorithm ?? HashAlgorithm.Sha256;
    return invoke<HashRecord>('compute_hash', {
      evidenceId: '',
      algorithm,
      filePath: input.filePath,
    });
  },

  async computeHashFromBytes(bytes: Uint8Array, algorithm: HashAlgorithm = HashAlgorithm.Sha256): Promise<string> {
    return invoke<string>('compute_hash_bytes', { bytes: Array.from(bytes), algorithm });
  },

  async computeHashesBatch(input: BatchHashInput): Promise<HashRecord[]> {
    const algorithm = input.algorithm ?? HashAlgorithm.Sha256;
    return invoke<HashRecord[]>('compute_hashes_batch', {
      evidenceIds: input.filePaths,
      algorithm,
    });
  },

  async verifyHash(evidenceId: string, algorithm: HashAlgorithm, expectedDigest: string): Promise<boolean> {
    return invoke<boolean>('verify_hash', { evidenceId, algorithm, expectedDigest });
  },

  async getSupportedAlgorithms(): Promise<HashAlgorithm[]> {
    const algorithms = await invoke<string[]>('get_hash_algorithms');
    return algorithms as HashAlgorithm[];
  },
};

export class StreamingHasher {
  private hashes: string[] = [];
  private totalBytes = 0;
  readonly algorithm: HashAlgorithm;
  readonly chunkSize: number;

  constructor(algorithm: HashAlgorithm = HashAlgorithm.Sha256, chunkSize = 64 * 1024) {
    this.algorithm = algorithm;
    this.chunkSize = chunkSize;
  }

  async update(chunk: Uint8Array): Promise<void> {
    this.hashes.push(await HashingService.computeHashFromBytes(chunk, this.algorithm));
    this.totalBytes += chunk.length;
  }

  async finalize(): Promise<{ digest: string; chunkHashes: string[]; totalBytes: number }> {
    const combined = this.hashes.join('');
    const finalHash = await HashingService.computeHashFromBytes(new TextEncoder().encode(combined), this.algorithm);
    return {
      digest: finalHash,
      chunkHashes: [...this.hashes],
      totalBytes: this.totalBytes,
    };
  }

  reset(): void {
    this.hashes = [];
    this.totalBytes = 0;
  }
}

export async function hashFile(file: File, algorithm: HashAlgorithm = HashAlgorithm.Sha256, onProgress?: (progress: number) => void): Promise<HashRecord> {
  const chunkSize = 64 * 1024;
  const hasher = new StreamingHasher(algorithm, chunkSize);
  const totalChunks = Math.max(1, Math.ceil(file.size / chunkSize));

  for (let i = 0; i < totalChunks; i++) {
    const start = i * chunkSize;
    const end = Math.min(start + chunkSize, file.size);
    const chunk = await file.slice(start, end).arrayBuffer();
    await hasher.update(new Uint8Array(chunk));
    onProgress?.((i + 1) / totalChunks);
  }

  const result = await hasher.finalize();
  return {
    id: crypto.randomUUID(),
    evidence_id: '',
    algorithm,
    digest: result.digest,
    computed_at: new Date().toISOString(),
    computed_by: 'frontend',
  };
}

export function formatDigest(digest: string, length = 16): string {
  if (digest.length <= length) return digest;
  return `${digest.slice(0, length)}...${digest.slice(-length)}`;
}

export function validateHexDigest(digest: string): boolean {
  return /^[a-fA-F0-9]+$/.test(digest);
}
