export interface SignatureRecord {
  id: string;
  evidence_id: string | null;
  manifest_id: string | null;
  algorithm: SignatureAlgorithm;
  key_id: string;
  signature: string;
  signed_at: string;
  signed_by: string;
  payload_hash: string;
  payload_type: SignaturePayloadType;
}

export enum SignatureAlgorithm {
  HmacSha256 = 'HmacSha256',
  HmacSha512 = 'HmacSha512',
  HmacBlake3 = 'HmacBlake3',
  Ed25519 = 'Ed25519',
  RsaPssSha256 = 'RsaPssSha256',
}

export enum SignaturePayloadType {
  Evidence = 'Evidence',
  Manifest = 'Manifest',
  Timeline = 'Timeline',
  Dossier = 'Dossier',
}

export interface SignatureVerificationResult {
  signature_id: string;
  valid: boolean;
  key_id: string;
  algorithm: SignatureAlgorithm;
  verified_at: string;
  error: string | null;
}