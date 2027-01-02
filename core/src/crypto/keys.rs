use crate::models::key::{KeyAlgorithm, KeyRecord};
use crate::storage::SqliteStorage;
use argon2::password_hash::{
    rand_core::{OsRng, RngCore},
    SaltString,
};
use argon2::{Argon2, PasswordHasher, PasswordVerifier};
use ed25519_dalek::{Signer, SigningKey, Verifier, VerifyingKey};
use parking_lot::RwLock;
use rsa::{
    pkcs8::{DecodePrivateKey, DecodePublicKey, EncodePrivateKey, EncodePublicKey},
    sha2::Sha256,
    Pss, RsaPrivateKey, RsaPublicKey,
};
use std::sync::Arc;
use subtle::ConstantTimeEq;

pub struct KeyManager {
    storage: Arc<SqliteStorage>,
    cache: RwLock<std::collections::HashMap<String, KeyRecord>>,
}

impl KeyManager {
    pub fn new(storage: Arc<SqliteStorage>) -> Result<Self, KeyError> {
        let manager = Self {
            storage,
            cache: RwLock::new(std::collections::HashMap::new()),
        };
        manager.load_keys()?;
        Ok(manager)
    }

    fn load_keys(&self) -> Result<(), KeyError> {
        let keys = self.storage.list_keys()?;
        let mut cache = self.cache.write();
        for key in keys {
            cache.insert(key.id.clone(), key);
        }
        Ok(())
    }

    pub fn generate_key(
        &self,
        name: String,
        algorithm: KeyAlgorithm,
        created_by: String,
    ) -> Result<KeyRecord, KeyError> {
        let (key_data, public_key) = match algorithm {
            KeyAlgorithm::HmacSha256 | KeyAlgorithm::HmacSha512 | KeyAlgorithm::HmacBlake3 => {
                let mut bytes = vec![0u8; 64];
                OsRng.fill_bytes(&mut bytes[..]);
                (hex::encode(bytes), None)
            }
            KeyAlgorithm::Ed25519 => {
                let signing_key = SigningKey::generate(&mut OsRng);
                let verifying_key = signing_key.verifying_key();
                (
                    hex::encode(signing_key.to_bytes()),
                    Some(hex::encode(verifying_key.to_bytes())),
                )
            }
            KeyAlgorithm::Rsa2048 => {
                let private_key = RsaPrivateKey::new(&mut OsRng, 2048)?;
                let public_key = RsaPublicKey::from(&private_key);
                let pkcs8_private = private_key.to_pkcs8_der()?.as_bytes().to_vec();
                let pkcs8_public = public_key.to_public_key_der()?.as_bytes().to_vec();
                (hex::encode(pkcs8_private), Some(hex::encode(pkcs8_public)))
            }
            KeyAlgorithm::Rsa4096 => {
                let private_key = RsaPrivateKey::new(&mut OsRng, 4096)?;
                let public_key = RsaPublicKey::from(&private_key);
                let pkcs8_private = private_key.to_pkcs8_der()?.as_bytes().to_vec();
                let pkcs8_public = public_key.to_public_key_der()?.as_bytes().to_vec();
                (hex::encode(pkcs8_private), Some(hex::encode(pkcs8_public)))
            }
        };

        let key = KeyRecord::new(name, algorithm, key_data, public_key, created_by);

        self.storage.create_key(&key)?;
        self.cache.write().insert(key.id.clone(), key.clone());

        Ok(key)
    }

    pub fn import_key(
        &self,
        name: String,
        algorithm: KeyAlgorithm,
        key_data: String,
        public_key: Option<String>,
        created_by: String,
    ) -> Result<KeyRecord, KeyError> {
        // Validate key data
        self.validate_key_data(&key_data, &public_key, algorithm)?;

        let key = KeyRecord::new(name, algorithm, key_data, public_key, created_by);

        self.storage.create_key(&key)?;
        self.cache.write().insert(key.id.clone(), key.clone());

        Ok(key)
    }

    fn validate_key_data(
        &self,
        key_data: &str,
        public_key: &Option<String>,
        algorithm: KeyAlgorithm,
    ) -> Result<(), KeyError> {
        let _ = hex::decode(key_data)?;

        match algorithm {
            KeyAlgorithm::Ed25519 => {
                if key_data.len() != 64 {
                    // 32 bytes = 64 hex chars
                    return Err(KeyError::InvalidKeyFormat(
                        "Ed25519 private key must be 32 bytes".to_string(),
                    ));
                }
                if let Some(pub_key) = public_key {
                    if pub_key.len() != 64 {
                        return Err(KeyError::InvalidKeyFormat(
                            "Ed25519 public key must be 32 bytes".to_string(),
                        ));
                    }
                }
            }
            KeyAlgorithm::Rsa2048 | KeyAlgorithm::Rsa4096 => {
                // PKCS8 format validation would go here
            }
            _ => {}
        }
        Ok(())
    }

    pub fn derive_key_from_password(
        &self,
        password: &str,
        salt: Option<&str>,
    ) -> Result<(String, String), KeyError> {
        let salt = salt.map(String::from).unwrap_or_else(|| {
            let salt = SaltString::generate(&mut OsRng);
            salt.to_string()
        });

        let argon2 = Argon2::default();
        let password_hash = argon2
            .hash_password(password.as_bytes(), &SaltString::from_b64(&salt)?)?
            .to_string();

        // Use the hash as key material (first 32 bytes for HMAC)
        let hash_bytes = argon2::PasswordHash::new(&password_hash)
            .ok()
            .and_then(|p| p.hash)
            .map(|h| h.as_bytes().to_vec())
            .unwrap_or_default();
        let key_material = &hash_bytes[..32.min(hash_bytes.len())];

        Ok((hex::encode(key_material), salt))
    }

    pub fn verify_password(&self, password: &str, password_hash: &str) -> Result<bool, KeyError> {
        let argon2 = Argon2::default();
        let parsed_hash = argon2::PasswordHash::new(password_hash)?;
        Ok(argon2
            .verify_password(password.as_bytes(), &parsed_hash)
            .is_ok())
    }

    pub fn get_key(&self, id: &str) -> Option<KeyRecord> {
        self.cache.read().get(id).cloned()
    }

    pub fn list_keys(&self) -> Vec<KeyRecord> {
        self.cache.read().values().cloned().collect()
    }

    pub fn delete_key(&self, id: &str) -> Result<(), KeyError> {
        self.storage.delete_key(id)?;
        self.cache.write().remove(id);
        Ok(())
    }

    pub fn sign_with_key(&self, key_id: &str, payload: &[u8]) -> Result<String, KeyError> {
        let key = self.get_key(key_id).ok_or(KeyError::KeyNotFound)?;

        let key_bytes = hex::decode(&key.key_data)?;

        match key.algorithm {
            KeyAlgorithm::HmacSha256 => {
                use hmac::{Hmac, Mac};
                use sha2::Sha256;
                type HmacSha256 = Hmac<Sha256>;
                let mut mac = HmacSha256::new_from_slice(&key_bytes)?;
                mac.update(payload);
                Ok(hex::encode(mac.finalize().into_bytes()))
            }
            KeyAlgorithm::HmacSha512 => {
                use hmac::{Hmac, Mac};
                use sha2::Sha512;
                type HmacSha512 = Hmac<Sha512>;
                let mut mac = HmacSha512::new_from_slice(&key_bytes)?;
                mac.update(payload);
                Ok(hex::encode(mac.finalize().into_bytes()))
            }
            KeyAlgorithm::HmacBlake3 => {
                let kb = *blake3::hash(&key_bytes).as_bytes();
                let keyed_hash = blake3::keyed_hash(&kb, payload);
                Ok(hex::encode(keyed_hash.as_bytes()))
            }
            KeyAlgorithm::Ed25519 => {
                let key_array: &[u8; 32] = key_bytes
                    .get(..32)
                    .and_then(|s| s.try_into().ok())
                    .ok_or_else(|| {
                        KeyError::InvalidKeyFormat(
                            "Ed25519 private key must be at least 32 bytes".to_string(),
                        )
                    })?;
                let signing_key = SigningKey::from_bytes(key_array);
                let signature = signing_key.sign(payload);
                Ok(hex::encode(signature.to_bytes()))
            }
            KeyAlgorithm::Rsa2048 | KeyAlgorithm::Rsa4096 => {
                let private_key = RsaPrivateKey::from_pkcs8_der(&key_bytes)?;
                let mut rng = OsRng;
                let signature =
                    private_key.sign_with_rng(&mut rng, Pss::new::<Sha256>(), payload)?;
                Ok(hex::encode(signature))
            }
        }
    }

    pub fn verify_with_key(
        &self,
        key_id: &str,
        payload: &[u8],
        signature: &str,
    ) -> Result<bool, KeyError> {
        let key = self.get_key(key_id).ok_or(KeyError::KeyNotFound)?;
        let sig_bytes = hex::decode(signature)?;

        match key.algorithm {
            KeyAlgorithm::HmacSha256 => {
                use hmac::{Hmac, Mac};
                use sha2::Sha256;
                type HmacSha256 = Hmac<Sha256>;
                let mut mac = HmacSha256::new_from_slice(&hex::decode(&key.key_data)?)?;
                mac.update(payload);
                Ok(mac.verify_slice(&sig_bytes).is_ok())
            }
            KeyAlgorithm::HmacSha512 => {
                use hmac::{Hmac, Mac};
                use sha2::Sha512;
                type HmacSha512 = Hmac<Sha512>;
                let mut mac = HmacSha512::new_from_slice(&hex::decode(&key.key_data)?)?;
                mac.update(payload);
                Ok(mac.verify_slice(&sig_bytes).is_ok())
            }
            KeyAlgorithm::HmacBlake3 => {
                let kb_src = hex::decode(&key.key_data)?;
                let kb = *blake3::hash(&kb_src).as_bytes();
                let keyed_hash = blake3::keyed_hash(&kb, payload);
                let computed = hex::encode(keyed_hash.as_bytes());
                let expected = signature;
                if computed.len() != expected.len() {
                    Ok(false)
                } else {
                    Ok(computed.as_bytes().ct_eq(expected.as_bytes()).into())
                }
            }
            KeyAlgorithm::Ed25519 => {
                let public_key = key.public_key.as_ref().ok_or(KeyError::MissingPublicKey)?;
                let pub_bytes = hex::decode(public_key)?;
                let pub_array: &[u8; 32] = pub_bytes
                    .get(..32)
                    .and_then(|s| s.try_into().ok())
                    .ok_or_else(|| {
                        KeyError::InvalidKeyFormat(
                            "Ed25519 public key must be at least 32 bytes".to_string(),
                        )
                    })?;
                let verifying_key = VerifyingKey::from_bytes(pub_array)?;
                let sig_array: &[u8; 64] = sig_bytes
                    .get(..64)
                    .and_then(|s| s.try_into().ok())
                    .ok_or_else(|| {
                        KeyError::InvalidKeyFormat(
                            "Ed25519 signature must be at least 64 bytes".to_string(),
                        )
                    })?;
                Ok(verifying_key
                    .verify(payload, &ed25519_dalek::Signature::from_bytes(sig_array))
                    .is_ok())
            }
            KeyAlgorithm::Rsa2048 | KeyAlgorithm::Rsa4096 => {
                let public_key = key.public_key.as_ref().ok_or(KeyError::MissingPublicKey)?;
                let rsa_public = RsaPublicKey::from_public_key_der(&hex::decode(public_key)?)?;
                Ok(rsa_public
                    .verify(Pss::new::<Sha256>(), payload, &sig_bytes)
                    .is_ok())
            }
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum KeyError {
    #[error("Storage error: {0}")]
    Storage(#[from] crate::storage::sqlite::StorageError),
    #[error("Hex decode error: {0}")]
    Hex(#[from] hex::FromHexError),
    #[error("Argon2 error: {0}")]
    Argon2(#[from] argon2::password_hash::Error),
    #[error("RSA error: {0}")]
    Rsa(#[from] rsa::Error),
    #[error("RSA PKCS8 error: {0}")]
    RsaPkcs8(#[from] rsa::pkcs8::Error),
    #[error("RSA SPKI error: {0}")]
    RsaSpki(#[from] rsa::pkcs8::spki::Error),
    #[error("Invalid key length: {0}")]
    InvalidLength(#[from] sha2::digest::InvalidLength),
    #[error("Ed25519 error: {0}")]
    Ed25519(#[from] ed25519_dalek::SignatureError),
    #[error("Invalid key format: {0}")]
    InvalidKeyFormat(String),
    #[error("Key not found")]
    KeyNotFound,
    #[error("Missing public key")]
    MissingPublicKey,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::SqliteStorage;
    use std::sync::Arc;

    #[test]
    fn test_generate_hmac_key() {
        let storage = Arc::new(SqliteStorage::new().unwrap());
        let manager = KeyManager::new(storage).unwrap();

        let key = manager
            .generate_key(
                "Test HMAC Key".to_string(),
                KeyAlgorithm::HmacSha256,
                "user".to_string(),
            )
            .unwrap();

        assert_eq!(key.algorithm, KeyAlgorithm::HmacSha256);
        assert!(key.active);
    }

    #[test]
    fn test_generate_ed25519_key() {
        let storage = Arc::new(SqliteStorage::new().unwrap());
        let manager = KeyManager::new(storage).unwrap();

        let key = manager
            .generate_key(
                "Test Ed25519 Key".to_string(),
                KeyAlgorithm::Ed25519,
                "user".to_string(),
            )
            .unwrap();

        assert_eq!(key.algorithm, KeyAlgorithm::Ed25519);
        assert!(key.public_key.is_some());
    }

    #[test]
    fn test_sign_verify_hmac() {
        let storage = Arc::new(SqliteStorage::new().unwrap());
        let manager = KeyManager::new(storage).unwrap();

        let key = manager
            .generate_key(
                "Test Key".to_string(),
                KeyAlgorithm::HmacSha256,
                "user".to_string(),
            )
            .unwrap();

        let payload = b"test payload";
        let signature = manager.sign_with_key(&key.id, payload).unwrap();
        let verified = manager
            .verify_with_key(&key.id, payload, &signature)
            .unwrap();

        assert!(verified);
    }

    #[test]
    fn test_sign_verify_ed25519() {
        let storage = Arc::new(SqliteStorage::new().unwrap());
        let manager = KeyManager::new(storage).unwrap();

        let key = manager
            .generate_key(
                "Test Ed25519".to_string(),
                KeyAlgorithm::Ed25519,
                "user".to_string(),
            )
            .unwrap();

        let payload = b"test payload";
        let signature = manager.sign_with_key(&key.id, payload).unwrap();
        let verified = manager
            .verify_with_key(&key.id, payload, &signature)
            .unwrap();

        assert!(verified);
    }
}
