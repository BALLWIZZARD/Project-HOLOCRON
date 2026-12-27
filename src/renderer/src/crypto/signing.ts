import { invoke } from '@tauri-apps/api/core';
import { SignatureAlgorithm } from '../types';
import type {
  SignatureRecord,
  SignaturePayloadType,
  KeyRecord,
} from '../types';

const toBuf = (u: Uint8Array): ArrayBuffer => u.buffer.slice(u.byteOffset, u.byteOffset + u.byteLength) as ArrayBuffer;

export const constantTimeEq = (a: Uint8Array, b: Uint8Array): boolean => {
  if (a.length !== b.length) return false;
  let result = 0;
  for (let i = 0; i < a.length; i++) {
    result |= a[i] ^ b[i];
  }
  return result === 0;
};

export interface SignEvidenceInput {
  evidenceId: string;
  keyId: string;
  algorithm: SignatureAlgorithm;
  signedBy: string;
}

export interface SignManifestInput {
  manifestId: string;
  keyId: string;
  algorithm: SignatureAlgorithm;
  signedBy: string;
}

export interface GenerateKeyInput {
  name: string;
  algorithm: string;
  createdBy: string;
}

export interface ImportKeyInput {
  name: string;
  algorithm: string;
  keyData: string;
  publicKey?: string;
  createdBy: string;
}

export const SigningService = {
  async generateKey(input: GenerateKeyInput): Promise<KeyRecord> {
    return invoke<KeyRecord>('generate_key', {
      name: input.name,
      algorithm: input.algorithm,
      createdBy: input.createdBy,
    });
  },

  async importKey(input: ImportKeyInput): Promise<KeyRecord> {
    return invoke<KeyRecord>('import_key', {
      name: input.name,
      algorithm: input.algorithm,
      keyData: input.keyData,
      publicKey: input.publicKey ?? null,
      createdBy: input.createdBy,
    });
  },

  async exportKey(keyId: string): Promise<KeyRecord> {
    return invoke<KeyRecord>('export_key', { keyId });
  },

  async listKeys(): Promise<KeyRecord[]> {
    return invoke<KeyRecord[]>('list_keys');
  },

  async deleteKey(keyId: string): Promise<void> {
    return invoke<void>('delete_key', { keyId });
  },

  async signEvidence(input: SignEvidenceInput): Promise<SignatureRecord> {
    return invoke<SignatureRecord>('sign_evidence', {
      evidenceId: input.evidenceId,
      keyId: input.keyId,
      algorithm: input.algorithm,
      signedBy: input.signedBy,
    });
  },

  async signManifest(input: SignManifestInput): Promise<SignatureRecord> {
    return invoke<SignatureRecord>('sign_manifest', {
      manifestId: input.manifestId,
      keyId: input.keyId,
      algorithm: input.algorithm,
      signedBy: input.signedBy,
    });
  },

  async verifySignature(signatureId: string): Promise<boolean> {
    return invoke<boolean>('verify_signature', { signatureId });
  },

  async getAlgorithms(): Promise<SignatureAlgorithm[]> {
    const algorithms = await invoke<string[]>('get_signing_algorithms');
    return algorithms as SignatureAlgorithm[];
  },
};

export class LocalSigner {
  private keyPair: CryptoKeyPair | null = null;
  private algorithm: SignatureAlgorithm;

  constructor(algorithm: SignatureAlgorithm = SignatureAlgorithm.HmacSha256) {
    this.algorithm = algorithm;
  }

  async generateKeyPair(): Promise<CryptoKeyPair> {
    if (this.algorithm === 'Ed25519') {
      this.keyPair = await crypto.subtle.generateKey(
        { name: 'Ed25519' },
        true,
        ['sign', 'verify']
      );
    } else if (this.algorithm.startsWith('Hmac')) {
      const hashName = this.algorithm === 'HmacSha512' ? 'SHA-512' : 'SHA-256';
      const key = await crypto.subtle.generateKey(
        { name: 'HMAC', hash: { name: hashName }, length: 256 },
        true,
        ['sign', 'verify']
      );
      this.keyPair = { publicKey: key, privateKey: key } as unknown as CryptoKeyPair;
    } else {
      this.keyPair = await crypto.subtle.generateKey(
        { name: 'RSA-PSS', modulusLength: 2048, publicExponent: new Uint8Array([1, 0, 1]), hash: 'SHA-256' },
        true,
        ['sign', 'verify']
      );
    }
    return this.keyPair!;
  }

  async importKey(keyData: string, format: 'raw' | 'pkcs8' | 'spki' = 'raw'): Promise<CryptoKey> {
    const keyBytes = this.base64ToBytes(keyData);
    // Ed25519/RSA private keys only accept ['sign'], public keys ['verify'] on import.
    const usages: KeyUsage[] = format === 'spki' ? ['verify'] : ['sign'];
    if (this.algorithm === 'Ed25519') {
      return crypto.subtle.importKey(
        format === 'raw' ? 'raw' : format,
        toBuf(keyBytes),
        { name: 'Ed25519' },
        true,
        usages
      );
    } else if (this.algorithm.startsWith('Hmac')) {
      const hashName = this.algorithm === 'HmacSha512' ? 'SHA-512' : 'SHA-256';
      return crypto.subtle.importKey(
        'raw',
        toBuf(keyBytes),
        { name: 'HMAC', hash: hashName },
        true,
        ['sign', 'verify']
      );
    } else {
      return crypto.subtle.importKey(
        format,
        toBuf(keyBytes),
        { name: 'RSA-PSS', hash: 'SHA-256' },
        true,
        usages
      );
    }
  }

  async sign(data: Uint8Array): Promise<string> {
    if (!this.keyPair) throw new Error('No key pair available');
    const signature = await crypto.subtle.sign(
      this.getSignAlgorithm(),
      this.keyPair.privateKey,
      toBuf(data)
    );
    return this.bytesToBase64(new Uint8Array(signature));
  }

  async verify(data: Uint8Array, signature: string): Promise<boolean> {
    if (!this.keyPair) throw new Error('No key pair available');
    const sigBytes = this.base64ToBytes(signature);
    return crypto.subtle.verify(
      this.getSignAlgorithm(),
      this.keyPair.publicKey,
      toBuf(sigBytes),
      toBuf(data)
    );
  }

  getPublicKey(): CryptoKey | null {
    return this.keyPair?.publicKey ?? null;
  }

  async exportPublicKey(): Promise<string> {
    if (!this.keyPair) throw new Error('No key pair');
    // HMAC keys have no SPKI encoding — export raw key bytes instead.
    const format = this.algorithm.startsWith('Hmac') ? 'raw' : 'spki';
    const key = await crypto.subtle.exportKey(format, this.keyPair.publicKey);
    return this.bytesToBase64(new Uint8Array(key));
  }

  private getSignAlgorithm(): Algorithm {
    switch (this.algorithm) {
      case 'Ed25519':
        return { name: 'Ed25519' } as Algorithm;
      case 'HmacSha256':
      case 'HmacSha512':
      case 'HmacBlake3':
        return { name: 'HMAC' } as HmacImportParams;
      case 'RsaPssSha256':
        return { name: 'RSA-PSS', saltLength: 32 } as RsaPssParams;
      default:
        return { name: 'HMAC' } as HmacImportParams;
    }
  }

  private base64ToBytes(base64: string): Uint8Array {
    const binary = atob(base64);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i++) {
      bytes[i] = binary.charCodeAt(i);
    }
    return bytes;
  }

  private bytesToBase64(bytes: Uint8Array): string {
    let binary = '';
    for (let i = 0; i < bytes.length; i++) {
      binary += String.fromCharCode(bytes[i]);
    }
    return btoa(binary);
  }
}

export function createSignatureRecord(
  evidenceId: string | undefined,
  manifestId: string | undefined,
  algorithm: SignatureAlgorithm,
  keyId: string,
  signature: string,
  signedBy: string,
  payloadHash: string,
  payloadType: SignaturePayloadType
): SignatureRecord {
  return {
    id: crypto.randomUUID(),
    evidence_id: evidenceId ?? null,
    manifest_id: manifestId ?? null,
    algorithm,
    key_id: keyId,
    signature,
    signed_at: new Date().toISOString(),
    signed_by: signedBy,
    payload_hash: payloadHash,
    payload_type: payloadType,
  };
}

export function formatSignature(signature: string, length = 24): string {
  if (signature.length <= length) return signature;
  return `${signature.slice(0, length)}...${signature.slice(-length)}`;
}