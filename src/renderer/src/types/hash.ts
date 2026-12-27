export interface HashRecord {
  id: string;
  evidence_id: string;
  algorithm: HashAlgorithm;
  digest: string;
  computed_at: string;
  computed_by: string;
}

export enum HashAlgorithm {
  Blake3 = 'Blake3',
  Sha256 = 'Sha256',
  Sha512 = 'Sha512',
  Sha3_256 = 'Sha3_256',
  Sha3_512 = 'Sha3_512',
  Sha3_384 = 'Sha3_384',
  Sha3_224 = 'Sha3_224',
  Keccak256 = 'Keccak256',
  Keccak512 = 'Keccak512',
  HmacSha256 = 'HmacSha256',
  HmacSha512 = 'HmacSha512',
  HmacBlake3 = 'HmacBlake3',
}

export interface HashVerificationResult {
  evidence_id: string;
  algorithm: HashAlgorithm;
  expected_digest: string;
  actual_digest: string;
  valid: boolean;
  verified_at: string;
}