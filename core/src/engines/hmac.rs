use crate::crypto::keys::KeyManager;
use crate::models::{
    SignatureAlgorithm, SignaturePayloadType, SignatureRecord, SignatureRecordParams,
};
use blake3;
use hmac::{Hmac, Mac};
use sha2::{Sha256, Sha512};
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;
type HmacSha512 = Hmac<Sha512>;

pub struct HmacEngine;

#[derive(Debug, Clone)]
pub struct CreateSignatureParams<'a> {
    pub key_id: &'a str,
    pub algorithm: SignatureAlgorithm,
    pub payload: &'a [u8],
    pub payload_hash: &'a str,
    pub payload_type: SignaturePayloadType,
    pub signed_by: &'a str,
    pub evidence_id: Option<String>,
    pub manifest_id: Option<String>,
}

impl HmacEngine {
    pub fn new() -> Self {
        Self
    }

    pub fn sign(
        &self,
        key: &[u8],
        algorithm: SignatureAlgorithm,
        payload: &[u8],
    ) -> Result<String, HmacError> {
        let signature = match algorithm {
            SignatureAlgorithm::HmacSha256 => {
                let mut mac = HmacSha256::new_from_slice(key)?;
                mac.update(payload);
                hex::encode(mac.finalize().into_bytes())
            }
            SignatureAlgorithm::HmacSha512 => {
                let mut mac = HmacSha512::new_from_slice(key)?;
                mac.update(payload);
                hex::encode(mac.finalize().into_bytes())
            }
            SignatureAlgorithm::HmacBlake3 => {
                let kb = *blake3::hash(key).as_bytes();
                let keyed_hash = blake3::keyed_hash(&kb, payload);
                hex::encode(keyed_hash.as_bytes())
            }
            _ => return Err(HmacError::UnsupportedAlgorithm),
        };
        Ok(signature)
    }

    pub fn verify(
        &self,
        key: &[u8],
        algorithm: SignatureAlgorithm,
        payload: &[u8],
        expected_signature: &str,
    ) -> Result<bool, HmacError> {
        let computed = self.sign(key, algorithm, payload)?;
        let computed_bytes = hex::decode(&computed)?;
        let expected_bytes = hex::decode(expected_signature)?;

        if computed_bytes.len() != expected_bytes.len() {
            return Ok(false);
        }

        Ok(computed_bytes.ct_eq(&expected_bytes).into())
    }

    pub fn create_signature_record(
        &self,
        key_manager: &KeyManager,
        params: CreateSignatureParams<'_>,
    ) -> Result<SignatureRecord, HmacError> {
        let key_record = key_manager
            .get_key(params.key_id)
            .ok_or(HmacError::KeyNotFound)?;

        if !key_record.active {
            return Err(HmacError::KeyInactive);
        }

        let key_bytes = hex::decode(&key_record.key_data)?;
        let signature = self.sign(&key_bytes, params.algorithm, params.payload)?;

        Ok(SignatureRecord::new(SignatureRecordParams {
            evidence_id: params.evidence_id,
            manifest_id: params.manifest_id,
            algorithm: params.algorithm,
            key_id: params.key_id.to_string(),
            signature,
            signed_by: params.signed_by.to_string(),
            payload_hash: params.payload_hash.to_string(),
            payload_type: params.payload_type,
        }))
    }

    pub fn verify_signature_record(
        &self,
        key_manager: &KeyManager,
        record: &SignatureRecord,
        payload: &[u8],
    ) -> Result<bool, HmacError> {
        let key_record = key_manager
            .get_key(&record.key_id)
            .ok_or(HmacError::KeyNotFound)?;

        let key_bytes = hex::decode(&key_record.key_data)?;
        self.verify(&key_bytes, record.algorithm, payload, &record.signature)
    }

    pub fn get_supported_algorithms(&self) -> Vec<SignatureAlgorithm> {
        vec![
            SignatureAlgorithm::HmacSha256,
            SignatureAlgorithm::HmacSha512,
            SignatureAlgorithm::HmacBlake3,
        ]
    }
}

#[derive(Debug, thiserror::Error)]
pub enum HmacError {
    #[error("HMAC error: {0}")]
    Hmac(#[from] hmac::digest::InvalidLength),
    #[error("Hex decode error: {0}")]
    Hex(#[from] hex::FromHexError),
    #[error("Unsupported algorithm")]
    UnsupportedAlgorithm,
    #[error("Key not found")]
    KeyNotFound,
    #[error("Key is inactive")]
    KeyInactive,
}

impl Default for HmacEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hmac_sha256_sign_verify() {
        let engine = HmacEngine::new();
        let key = b"test secret key";
        let payload = b"test payload";

        let sig = engine
            .sign(key, SignatureAlgorithm::HmacSha256, payload)
            .unwrap();
        let verified = engine
            .verify(key, SignatureAlgorithm::HmacSha256, payload, &sig)
            .unwrap();
        assert!(verified);
    }

    #[test]
    fn test_hmac_sha512_sign_verify() {
        let engine = HmacEngine::new();
        let key = b"test secret key";
        let payload = b"test payload";

        let sig = engine
            .sign(key, SignatureAlgorithm::HmacSha512, payload)
            .unwrap();
        let verified = engine
            .verify(key, SignatureAlgorithm::HmacSha512, payload, &sig)
            .unwrap();
        assert!(verified);
    }

    #[test]
    fn test_hmac_blake3_sign_verify() {
        let engine = HmacEngine::new();
        let key = b"test secret key";
        let payload = b"test payload";

        let sig = engine
            .sign(key, SignatureAlgorithm::HmacBlake3, payload)
            .unwrap();
        let verified = engine
            .verify(key, SignatureAlgorithm::HmacBlake3, payload, &sig)
            .unwrap();
        assert!(verified);
    }

    #[test]
    fn test_wrong_signature_fails() {
        let engine = HmacEngine::new();
        let key = b"test secret key";
        let payload = b"test payload";
        let wrong_payload = b"wrong payload";

        let sig = engine
            .sign(key, SignatureAlgorithm::HmacSha256, payload)
            .unwrap();
        let verified = engine
            .verify(key, SignatureAlgorithm::HmacSha256, wrong_payload, &sig)
            .unwrap();
        assert!(!verified);
    }
}
