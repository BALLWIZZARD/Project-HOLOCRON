use crate::models::{HashAlgorithm, HashRecord};
use blake3;
use rayon::prelude::*;
use sha2::{Digest, Sha256, Sha512};
use sha3::Sha3_256;
use std::path::Path;
use subtle::ConstantTimeEq;

pub struct HashingEngine;

impl HashingEngine {
    pub fn new() -> Self {
        Self
    }

    pub fn compute_hash(
        &self,
        file_path: &Path,
        algorithm: HashAlgorithm,
    ) -> Result<HashRecord, HashError> {
        let bytes = std::fs::read(file_path)?;

        let digest = match algorithm {
            HashAlgorithm::Blake3 => {
                let hash = blake3::hash(&bytes);
                hex::encode(hash.as_bytes())
            }
            HashAlgorithm::Sha256 => {
                let mut hasher = Sha256::new();
                hasher.update(&bytes);
                hex::encode(hasher.finalize())
            }
            HashAlgorithm::Sha512 => {
                let mut hasher = Sha512::new();
                hasher.update(&bytes);
                hex::encode(hasher.finalize())
            }
            HashAlgorithm::Sha3_256 => {
                let mut hasher = Sha3_256::new();
                hasher.update(&bytes);
                hex::encode(hasher.finalize())
            }
        };

        Ok(HashRecord::new(
            "".to_string(),
            algorithm,
            digest,
            "system".to_string(),
        ))
    }

    pub fn compute_hash_bytes(
        &self,
        bytes: &[u8],
        algorithm: HashAlgorithm,
    ) -> Result<String, HashError> {
        let digest = match algorithm {
            HashAlgorithm::Blake3 => {
                let hash = blake3::hash(bytes);
                hex::encode(hash.as_bytes())
            }
            HashAlgorithm::Sha256 => {
                let mut hasher = Sha256::new();
                hasher.update(bytes);
                hex::encode(hasher.finalize())
            }
            HashAlgorithm::Sha512 => {
                let mut hasher = Sha512::new();
                hasher.update(bytes);
                hex::encode(hasher.finalize())
            }
            HashAlgorithm::Sha3_256 => {
                let mut hasher = Sha3_256::new();
                hasher.update(bytes);
                hex::encode(hasher.finalize())
            }
        };
        Ok(digest)
    }

    pub fn compute_hash_streaming(
        &self,
        file_path: &Path,
        algorithm: HashAlgorithm,
        chunk_size: usize,
    ) -> Result<HashRecord, HashError> {
        use std::fs::File;
        use std::io::{BufReader, Read};

        let file = File::open(file_path)?;
        let mut reader = BufReader::new(file);
        let mut buffer = vec![0u8; chunk_size];
        let mut chunk_hashes = Vec::new();

        match algorithm {
            HashAlgorithm::Blake3 => {
                let mut hasher = blake3::Hasher::new();
                loop {
                    let n = reader.read(&mut buffer)?;
                    if n == 0 {
                        break;
                    }
                    let chunk = &buffer[..n];
                    hasher.update(chunk);
                    let chunk_hash = blake3::hash(chunk);
                    chunk_hashes.push(hex::encode(chunk_hash.as_bytes()));
                }
                let final_hash = hasher.finalize();
                Ok(HashRecord::with_chunks(
                    "".to_string(),
                    algorithm,
                    hex::encode(final_hash.as_bytes()),
                    "system".to_string(),
                    chunk_size,
                    chunk_hashes,
                ))
            }
            HashAlgorithm::Sha256 => {
                let mut hasher = Sha256::new();
                loop {
                    let n = reader.read(&mut buffer)?;
                    if n == 0 {
                        break;
                    }
                    let chunk = &buffer[..n];
                    hasher.update(chunk);
                    let mut chunk_hasher = Sha256::new();
                    chunk_hasher.update(chunk);
                    chunk_hashes.push(hex::encode(chunk_hasher.finalize()));
                }
                Ok(HashRecord::with_chunks(
                    "".to_string(),
                    algorithm,
                    hex::encode(hasher.finalize()),
                    "system".to_string(),
                    chunk_size,
                    chunk_hashes,
                ))
            }
            HashAlgorithm::Sha512 => {
                let mut hasher = Sha512::new();
                loop {
                    let n = reader.read(&mut buffer)?;
                    if n == 0 {
                        break;
                    }
                    let chunk = &buffer[..n];
                    hasher.update(chunk);
                    let mut chunk_hasher = Sha512::new();
                    chunk_hasher.update(chunk);
                    chunk_hashes.push(hex::encode(chunk_hasher.finalize()));
                }
                Ok(HashRecord::with_chunks(
                    "".to_string(),
                    algorithm,
                    hex::encode(hasher.finalize()),
                    "system".to_string(),
                    chunk_size,
                    chunk_hashes,
                ))
            }
            HashAlgorithm::Sha3_256 => {
                let mut hasher = Sha3_256::new();
                loop {
                    let n = reader.read(&mut buffer)?;
                    if n == 0 {
                        break;
                    }
                    let chunk = &buffer[..n];
                    hasher.update(chunk);
                    let mut chunk_hasher = Sha3_256::new();
                    chunk_hasher.update(chunk);
                    chunk_hashes.push(hex::encode(chunk_hasher.finalize()));
                }
                Ok(HashRecord::with_chunks(
                    "".to_string(),
                    algorithm,
                    hex::encode(hasher.finalize()),
                    "system".to_string(),
                    chunk_size,
                    chunk_hashes,
                ))
            }
        }
    }

    pub fn compute_hashes_batch(
        &self,
        file_paths: Vec<&Path>,
        algorithm: HashAlgorithm,
    ) -> Vec<Result<HashRecord, HashError>> {
        file_paths
            .par_iter()
            .map(|path| self.compute_hash(path, algorithm))
            .collect()
    }

    pub fn verify_hash(
        &self,
        file_path: &Path,
        algorithm: HashAlgorithm,
        expected_digest: &str,
    ) -> Result<bool, HashError> {
        let computed = self.compute_hash(file_path, algorithm)?;
        let computed_bytes = computed.digest.as_bytes();
        let expected_bytes = expected_digest.as_bytes();
        if computed_bytes.len() != expected_bytes.len() {
            return Ok(false);
        }
        Ok(computed_bytes.ct_eq(expected_bytes).into())
    }

    pub fn get_supported_algorithms(&self) -> Vec<HashAlgorithm> {
        vec![
            HashAlgorithm::Blake3,
            HashAlgorithm::Sha256,
            HashAlgorithm::Sha512,
            HashAlgorithm::Sha3_256,
        ]
    }
}

#[derive(Debug, thiserror::Error)]
pub enum HashError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Hex decode error: {0}")]
    Hex(#[from] hex::FromHexError),
}

impl Default for HashingEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_blake3_hash() {
        let engine = HashingEngine::new();
        let mut file = NamedTempFile::new().unwrap();
        file.write_all(b"test data").unwrap();

        let result = engine
            .compute_hash(file.path(), HashAlgorithm::Blake3)
            .unwrap();
        assert_eq!(result.algorithm, HashAlgorithm::Blake3);
        assert_eq!(result.digest.len(), 64); // 32 bytes = 64 hex chars
    }

    #[test]
    fn test_sha256_hash() {
        let engine = HashingEngine::new();
        let mut file = NamedTempFile::new().unwrap();
        file.write_all(b"test data").unwrap();

        let result = engine
            .compute_hash(file.path(), HashAlgorithm::Sha256)
            .unwrap();
        assert_eq!(result.algorithm, HashAlgorithm::Sha256);
        assert_eq!(result.digest.len(), 64);
    }

    #[test]
    fn test_verify_hash() {
        let engine = HashingEngine::new();
        let mut file = NamedTempFile::new().unwrap();
        file.write_all(b"test data").unwrap();

        let hash = engine
            .compute_hash(file.path(), HashAlgorithm::Blake3)
            .unwrap();
        let verified = engine
            .verify_hash(file.path(), HashAlgorithm::Blake3, &hash.digest)
            .unwrap();
        assert!(verified);
    }
}
