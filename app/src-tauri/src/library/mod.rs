//! Content-addressed storage for schematic files.

use std::fs;
use std::io::Write;
use std::path::PathBuf;

use sha2::{Digest, Sha256};

#[derive(Debug, thiserror::Error)]
pub enum ReadOriginalError {
    #[error("this schematic is no longer in the library")]
    NotFound,
    #[error("the schematic's file couldn't be read: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Db(#[from] crate::db::DbError),
}

/// The stored original file of a schematic.
pub fn read_original(
    store: &FileStore,
    repo: &impl crate::db::SchematicRepository,
    id: uuid::Uuid,
) -> Result<Vec<u8>, ReadOriginalError> {
    let rel = repo.stored_path(id)?.ok_or(ReadOriginalError::NotFound)?;
    Ok(fs::read(store.root().join(rel))?)
}

/// One part's stored file (the first part when `part` is `None`).
pub fn read_part(
    store: &FileStore,
    repo: &impl crate::db::SchematicRepository,
    id: uuid::Uuid,
    part: Option<uuid::Uuid>,
) -> Result<(crate::db::Part, Vec<u8>), ReadOriginalError> {
    let (p, rel) = repo.part_stored_path(id, part)?.ok_or(ReadOriginalError::NotFound)?;
    Ok((p, fs::read(store.root().join(rel))?))
}

/// Every part's stored file, in order, with the part's name.
pub fn read_parts(
    store: &FileStore,
    repo: &impl crate::db::SchematicRepository,
    id: uuid::Uuid,
) -> Result<Vec<(String, Vec<u8>)>, ReadOriginalError> {
    let parts = repo.parts(id)?;
    if parts.is_empty() {
        return Err(ReadOriginalError::NotFound);
    }
    parts.into_iter().map(|p| Ok((p.name.clone(), read_part(store, repo, id, Some(p.id))?.1))).collect()
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFile {
    pub sha256: String,
    /// Relative to the store root, with forward slashes: `library/<aa>/<hash>.litematic`.
    pub rel_path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct FileStore {
    root: PathBuf,
}

impl FileStore {
    /// `root` is the app data directory; files go under `root/library/`.
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn root(&self) -> &PathBuf {
        &self.root
    }

    /// Store a byte-identical copy. A no-op if the same content is already stored.
    pub fn store(&self, bytes: &[u8]) -> std::io::Result<StoredFile> {
        let sha256 = sha256_hex(bytes);
        let rel_path = format!("library/{}/{}.litematic", &sha256[..2], sha256);
        let path = self.root.join(&rel_path);
        if !path.exists() {
            let dir = path.parent().expect("stored path has a parent");
            fs::create_dir_all(dir)?;
            // Write to a temp file in the same folder, then rename, so a crash never
            // leaves a partial file under the real name.
            let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
            tmp.write_all(bytes)?;
            tmp.as_file().sync_all()?;
            tmp.persist(&path).map_err(|e| e.error)?;
        }
        Ok(StoredFile { sha256, rel_path, size_bytes: bytes.len() as u64 })
    }
}
