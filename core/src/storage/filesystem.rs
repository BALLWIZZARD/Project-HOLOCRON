use crate::models::evidence::EvidenceItem;
use blake3;
use std::fs;
use std::path::{Path, PathBuf};

pub struct FilesystemStorage {
    base_path: PathBuf,
}

impl FilesystemStorage {
    pub fn new(base_path: PathBuf) -> Result<Self, FilesystemError> {
        fs::create_dir_all(&base_path)?;
        Ok(Self { base_path })
    }

    pub fn store_evidence(
        &self,
        _evidence: &EvidenceItem,
        source_path: &Path,
    ) -> Result<PathBuf, FilesystemError> {
        let hash = self.compute_content_address(source_path)?;
        let stored_path = self
            .base_path
            .join(&hash[0..2])
            .join(&hash[2..4])
            .join(&hash);

        fs::create_dir_all(stored_path.parent().unwrap())?;
        fs::copy(source_path, &stored_path)?;

        Ok(stored_path)
    }

    pub fn get_evidence_path(&self, hash: &str) -> PathBuf {
        self.base_path
            .join(&hash[0..2])
            .join(&hash[2..4])
            .join(hash)
    }

    pub fn evidence_exists(&self, hash: &str) -> bool {
        self.get_evidence_path(hash).exists()
    }

    pub fn delete_evidence(&self, hash: &str) -> Result<(), FilesystemError> {
        let path = self.get_evidence_path(hash);
        if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }

    pub fn compute_content_address(&self, path: &Path) -> Result<String, FilesystemError> {
        let bytes = fs::read(path)?;
        let hash = blake3::hash(&bytes);
        Ok(hex::encode(hash.as_bytes()))
    }

    pub fn compute_content_address_bytes(&self, bytes: &[u8]) -> Result<String, FilesystemError> {
        let hash = blake3::hash(bytes);
        Ok(hex::encode(hash.as_bytes()))
    }

    pub fn compute_sha256_content_address(&self, path: &Path) -> Result<String, FilesystemError> {
        use sha2::{Digest, Sha256};
        use std::io::{BufReader, Read};

        let file = std::fs::File::open(path)?;
        let mut reader = BufReader::new(file);
        let mut hasher = Sha256::new();
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let count = reader.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            hasher.update(&buffer[..count]);
        }
        Ok(hex::encode(hasher.finalize()))
    }

    pub fn compute_sha256_content_address_bytes(
        &self,
        bytes: &[u8],
    ) -> Result<String, FilesystemError> {
        use sha2::{Digest, Sha256};

        let mut hasher = Sha256::new();
        hasher.update(bytes);
        Ok(hex::encode(hasher.finalize()))
    }

    pub fn get_evidence_path_sha256(&self, hash: &str) -> PathBuf {
        let first = &hash[..2.min(hash.len())];
        let second = &hash[2.min(hash.len())..4.min(hash.len())];
        self.base_path.join(first).join(second).join(hash)
    }

    pub fn evidence_exists_sha256(&self, hash: &str) -> bool {
        self.get_evidence_path_sha256(hash).exists()
    }

    pub fn verify_content_sha256(&self, hash: &str) -> Result<bool, FilesystemError> {
        let path = self.get_evidence_path_sha256(hash);
        if !path.exists() {
            return Ok(false);
        }
        Ok(self.compute_sha256_content_address(&path)? == hash)
    }

    pub fn store_evidence_by_sha256(
        &self,
        source: &Path,
        sha256: &str,
    ) -> Result<PathBuf, FilesystemError> {
        let stored_path = self.get_evidence_path_sha256(sha256);
        if stored_path.exists() {
            if self.verify_content_sha256(sha256)? {
                return Ok(stored_path);
            }
            std::fs::remove_file(&stored_path)?;
        }
        if let Some(parent) = stored_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(source, &stored_path)?;
        Ok(stored_path)
    }

    pub fn delete_evidence_sha256(&self, hash: &str) -> Result<(), FilesystemError> {
        let path = self.get_evidence_path_sha256(hash);
        if path.exists() {
            std::fs::remove_file(path)?;
        }
        Ok(())
    }

    pub fn verify_content(&self, hash: &str) -> Result<bool, FilesystemError> {
        let path = self.get_evidence_path(hash);
        if !path.exists() {
            return Ok(false);
        }
        let computed = self.compute_content_address(&path)?;
        Ok(computed == hash)
    }

    pub fn list_stored_files(&self) -> Result<Vec<PathBuf>, FilesystemError> {
        let mut files = Vec::new();
        for entry in walkdir::WalkDir::new(&self.base_path) {
            let entry = entry?;
            if entry.file_type().is_file() {
                files.push(entry.path().to_path_buf());
            }
        }
        Ok(files)
    }

    pub fn get_storage_stats(&self) -> Result<StorageStats, FilesystemError> {
        let mut total_size = 0u64;
        let mut file_count = 0u64;

        for entry in walkdir::WalkDir::new(&self.base_path) {
            let entry = entry?;
            if entry.file_type().is_file() {
                total_size += entry.metadata()?.len();
                file_count += 1;
            }
        }

        Ok(StorageStats {
            total_files: file_count,
            total_size_bytes: total_size,
            base_path: self.base_path.clone(),
        })
    }
}

#[derive(Debug, Clone)]
pub struct StorageStats {
    pub total_files: u64,
    pub total_size_bytes: u64,
    pub base_path: PathBuf,
}

#[derive(Debug, thiserror::Error)]
pub enum FilesystemError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Walkdir error: {0}")]
    Walkdir(#[from] walkdir::Error),
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_store_and_verify() {
        let temp_dir = TempDir::new().unwrap();
        let storage = FilesystemStorage::new(temp_dir.path().to_path_buf()).unwrap();

        let source = temp_dir.path().join("test.txt");
        fs::write(&source, b"test content").unwrap();

        let stored = storage
            .store_evidence(
                &EvidenceItem::new(
                    "p1".to_string(),
                    "test.txt".to_string(),
                    source.to_string_lossy().to_string(),
                    "".to_string(),
                    "text/plain".to_string(),
                    12,
                ),
                &source,
            )
            .unwrap();

        assert!(stored.exists());

        // Compute hash
        let hash = storage.compute_content_address(&source).unwrap();
        assert!(storage.verify_content(&hash).unwrap());
    }
}
