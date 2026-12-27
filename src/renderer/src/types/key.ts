export interface KeyRecord {
  id: string;
  name: string;
  description: string | null;
  algorithm: KeyAlgorithm;
  public_key: string | null;
  created_at: string;
  created_by: string;
  expires_at: string | null;
  active: boolean;
  metadata: Record<string, unknown>;
}

export enum KeyAlgorithm {
  HmacSha256 = 'HmacSha256',
  HmacSha512 = 'HmacSha512',
  HmacBlake3 = 'HmacBlake3',
  Ed25519 = 'Ed25519',
  Rsa2048 = 'Rsa2048',
  Rsa4096 = 'Rsa4096',
}

export enum KeyType {
  Symmetric = 'Symmetric',
  AsymmetricPrivate = 'AsymmetricPrivate',
  AsymmetricPublic = 'AsymmetricPublic',
}