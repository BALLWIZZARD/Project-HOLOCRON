import { invoke } from '@tauri-apps/api/core';
import type {
  SealedDossier,
  VerificationResult,
  FileVerificationStatus,
  CreateSealRequest,
  CreateSealResponse,
  SealVerificationInput,
} from '../types';

export interface DeriveKeyResult {
  key: CryptoKey;
  salt: string;
  iterations: number;
}

export const subtleConstantTimeEq = (a: Uint8Array, b: Uint8Array): boolean => {
  if (a.length !== b.length) return false;
  let result = 0;
  for (let i = 0; i < a.length; i++) {
    result |= a[i] ^ b[i];
  }
  return result === 0;
};

export const SealCrypto = {
  async deriveKeyFromPassphrase(passphrase: string, salt?: string, hashAlgorithm: string = 'SHA-256'): Promise<DeriveKeyResult> {
    const encoder = new TextEncoder();
    const passphraseBuffer = encoder.encode(passphrase);
    
    const saltBuffer = salt 
      ? Uint8Array.from(atob(salt), c => c.charCodeAt(0))
      : crypto.getRandomValues(new Uint8Array(16));
    
    const saltString = btoa(String.fromCharCode(...saltBuffer));
    
    const keyMaterial = await crypto.subtle.importKey(
      'raw',
      passphraseBuffer,
      { name: 'PBKDF2' },
      false,
      ['deriveBits', 'deriveKey']
    );
    
    const key = await crypto.subtle.deriveKey(
      {
        name: 'PBKDF2',
        salt: saltBuffer,
        iterations: 100000,
        hash: hashAlgorithm as any,
      },
      keyMaterial,
      { name: 'HMAC', hash: hashAlgorithm as any, length: 256 },
      true,
      ['sign', 'verify']
    );
    
    return { key, salt: saltString, iterations: 100000 };
  },

  async signManifest(manifestJson: string, passphrase: string, algorithm: string = 'HMAC-SHA-256', salt?: string): Promise<{ signature: string; salt: string; iterations: number }> {
    const { key, salt: saltStr, iterations } = await this.deriveKeyFromPassphrase(passphrase, salt, algorithm === 'HMAC-SHA-512' ? 'SHA-512' : 'SHA-256');
    const encoder = new TextEncoder();
    const data = encoder.encode(manifestJson);
    
    const signature = await crypto.subtle.sign('HMAC', key, data);
    return {
      signature: btoa(String.fromCharCode(...new Uint8Array(signature))),
      salt: saltStr,
      iterations,
    };
  },

  async verifyManifest(manifestJson: string, passphrase: string, expectedSignature: string, salt: string, algorithm: string = 'HMAC-SHA-256'): Promise<boolean> {
    const { key } = await this.deriveKeyFromPassphrase(passphrase, salt, algorithm === 'HMAC-SHA-512' ? 'SHA-512' : 'SHA-256');
    const encoder = new TextEncoder();
    const data = encoder.encode(manifestJson);
    
    const expectedBytes = Uint8Array.from(atob(expectedSignature), c => c.charCodeAt(0));
    return crypto.subtle.verify('HMAC', key, expectedBytes, data);
  },

  async computeHash(data: Uint8Array, algorithm: string = 'SHA-256'): Promise<string> {
    const hash = await crypto.subtle.digest(algorithm as any, data.buffer.slice(data.byteOffset, data.byteOffset + data.byteLength) as ArrayBuffer);
    return btoa(String.fromCharCode(...new Uint8Array(hash)));
  },

  async computeFileHash(file: File, algorithm: string = 'SHA-256'): Promise<string> {
    const buffer = await file.arrayBuffer();
    return this.computeHash(new Uint8Array(buffer), algorithm);
  },

  async computeManifestHash(manifestJson: string, algorithm: string = 'SHA-256'): Promise<string> {
    const encoder = new TextEncoder();
    const data = encoder.encode(manifestJson);
    const hash = await crypto.subtle.digest(algorithm as any, data);
    return Array.from(new Uint8Array(hash))
      .map(b => b.toString(16).padStart(2, '0'))
      .join('');
  },

  async encryptAes256Gcm(plaintext: Uint8Array, passphrase: string): Promise<{ ciphertext: string; nonce: string; salt: string }> {
    const { key, salt, iterations } = await this.deriveKeyFromPassphrase(passphrase, undefined, 'SHA-256');
    const nonce = crypto.getRandomValues(new Uint8Array(12));
    
    const aesKey = await crypto.subtle.importKey(
      'raw',
      await crypto.subtle.deriveBits({
        name: 'PBKDF2',
        salt: Uint8Array.from(atob(salt), c => c.charCodeAt(0)),
        iterations,
        hash: 'SHA-256',
      }, key, 256),
      { name: 'AES-GCM' },
      false,
      ['encrypt', 'decrypt']
    );
    
    const ciphertext = await crypto.subtle.encrypt(
      { name: 'AES-GCM', iv: nonce },
      aesKey,
      plaintext.buffer.slice(plaintext.byteOffset, plaintext.byteOffset + plaintext.byteLength) as ArrayBuffer
    );
    
    return {
      ciphertext: btoa(String.fromCharCode(...new Uint8Array(ciphertext))),
      nonce: btoa(String.fromCharCode(...nonce)),
      salt,
    };
  },

  async decryptAes256Gcm(ciphertext: string, passphrase: string, nonce: string, salt: string): Promise<Uint8Array> {
    const { key } = await this.deriveKeyFromPassphrase(passphrase, salt, 'SHA-256');
    
    const aesKey = await crypto.subtle.importKey(
      'raw',
      await crypto.subtle.deriveBits({
        name: 'PBKDF2',
        salt: Uint8Array.from(atob(salt), c => c.charCodeAt(0)),
        iterations: 100000,
        hash: 'SHA-256',
      }, key, 256),
      { name: 'AES-GCM' },
      false,
      ['encrypt', 'decrypt']
    );
    
    const nonceBytes = Uint8Array.from(atob(nonce), c => c.charCodeAt(0));
    const ciphertextBytes = Uint8Array.from(atob(ciphertext), c => c.charCodeAt(0));
    
    const plaintext = await crypto.subtle.decrypt(
      { name: 'AES-GCM', iv: nonceBytes.buffer.slice(nonceBytes.byteOffset, nonceBytes.byteOffset + nonceBytes.byteLength) as ArrayBuffer },
      aesKey,
      ciphertextBytes.buffer.slice(ciphertextBytes.byteOffset, ciphertextBytes.byteOffset + ciphertextBytes.byteLength) as ArrayBuffer
    );
    
    return new Uint8Array(plaintext);
  },

  base64ToBytes(base64: string): Uint8Array {
    const binary = atob(base64);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i++) {
      bytes[i] = binary.charCodeAt(i);
    }
    return bytes;
  },

  bytesToBase64(bytes: Uint8Array): string {
    let binary = '';
    for (let i = 0; i < bytes.length; i++) {
      binary += String.fromCharCode(bytes[i]);
    }
    return btoa(binary);
  },
};

export const SealService = {
  async createSeal(request: CreateSealRequest): Promise<CreateSealResponse> {
    return invoke('create_seal', { request });
  },

  async verifySeal(input: SealVerificationInput): Promise<VerificationResult> {
    return invoke('verify_seal', { input });
  },

  async exportSealedDossier(
    projectId: string,
    manifestId: string,
    outputPath: string,
    mode: string,
    passphrase: string | undefined,
    sealedBy: string
  ): Promise<string> {
    return invoke('export_sealed_dossier', {
      projectId,
      manifestId,
      outputPath,
      mode,
      passphrase,
      sealedBy,
    });
  },

  async verifySealedDossier(
    manifestPath: string,
    evidenceDir: string,
    passphrase: string | undefined
  ): Promise<VerificationResult> {
    return invoke('verify_sealed_dossier', {
      manifestPath,
      evidenceDir,
      passphrase,
    });
  },
};

export function formatVerificationStatus(status: FileVerificationStatus): { label: string; color: string } {
  switch (status) {
    case 'valid':
      return { label: 'Valid', color: 'text-success' };
    case 'missing':
      return { label: 'Missing', color: 'text-error' };
    case 'modified':
      return { label: 'Modified', color: 'text-warning' };
    case 'hash-mismatch':
      return { label: 'Hash Mismatch', color: 'text-error' };
    case 'error':
      return { label: 'Error', color: 'text-error' };
    default:
      return { label: 'Unknown', color: 'text-text-tertiary' };
  }
}

export function formatSealMode(mode: string): { label: string; color: string; encrypted: boolean } {
  switch (mode) {
    case 'standard-sha256':
      return { label: 'SHA-256', color: 'text-text-secondary', encrypted: false };
    case 'standard-sha3-256':
      return { label: 'SHA3-256', color: 'text-text-secondary', encrypted: false };
    case 'hmac-sha256':
      return { label: 'HMAC-SHA256', color: 'text-warning', encrypted: false };
    case 'hmac-sha512':
      return { label: 'HMAC-SHA512', color: 'text-warning', encrypted: false };
    case 'hmac-blake3':
      return { label: 'HMAC-Blake3', color: 'text-warning', encrypted: false };
    case 'aes-256-gcm':
      return { label: 'AES-256-GCM', color: 'text-success', encrypted: true };
    default:
      return { label: 'Unknown', color: 'text-text-tertiary', encrypted: false };
  }
}

export function formatHashAlgorithm(algo: string): { label: string; color: string } {
  switch (algo) {
    case 'sha256': return { label: 'SHA-256', color: 'text-text-secondary' };
    case 'sha3-256': return { label: 'SHA3-256', color: 'text-text-secondary' };
    case 'sha512': return { label: 'SHA-512', color: 'text-text-secondary' };
    case 'blake3': return { label: 'Blake3', color: 'text-text-secondary' };
    case 'hmac-sha256': return { label: 'HMAC-SHA256', color: 'text-warning' };
    case 'hmac-sha512': return { label: 'HMAC-SHA512', color: 'text-warning' };
    case 'hmac-blake3': return { label: 'HMAC-Blake3', color: 'text-warning' };
    default: return { label: algo, color: 'text-text-tertiary' };
  }
}

export function createSealedDossierManifest(
  sealedDossier: SealedDossier
): string {
  return JSON.stringify(sealedDossier, null, 2);
}

export function parseSealedDossierManifest(json: string): SealedDossier {
  return JSON.parse(json);
}
