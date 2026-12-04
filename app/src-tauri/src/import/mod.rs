//! Import dropped files and folders into the library.

use std::path::{Path, PathBuf};

use serde::Serialize;
use uuid::Uuid;
use walkdir::WalkDir;

use crate::db::{NewSchematic, SchematicRepository};
use crate::library::{sha256_hex, FileStore};
use crate::litematic::{block_count, material_list, preview_png, Litematic};
use crate::mcversion::mc_version_label;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ImportProgress {
    pub done: usize,
    pub total: usize,
    pub current: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ImportedItem {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateItem {
    pub path: String,
    pub existing_id: Uuid,
    pub previously_deleted: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FailedItem {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub imported: Vec<ImportedItem>,
    pub duplicates: Vec<DuplicateItem>,
    /// Files that are not `.litematic`.
    pub skipped: usize,
    pub failed: Vec<FailedItem>,
}

enum Outcome {
    Imported(ImportedItem),
    Duplicate(DuplicateItem),
}

fn is_litematic(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("litematic"))
}

/// Import every `.litematic` under `paths` (folders are walked recursively).
/// One bad file never stops the rest; each problem is reported per file.
pub fn import_paths(
    paths: &[PathBuf],
    repo: &dyn SchematicRepository,
    store: &FileStore,
    on_progress: &mut dyn FnMut(ImportProgress),
) -> ImportReport {
    let mut report = ImportReport::default();
    let mut files = Vec::new();
    for path in paths {
        if path.is_dir() {
            let mut found: Vec<PathBuf> = WalkDir::new(path)
                .into_iter()
                .filter_map(|e| match e {
                    Ok(e) if e.file_type().is_file() => Some(e.into_path()),
                    Ok(_) => None,
                    Err(err) => {
                        report.failed.push(FailedItem {
                            path: err.path().map(|p| p.display().to_string()).unwrap_or_default(),
                            reason: format!("could not read folder: {err}"),
                        });
                        None
                    }
                })
                .collect();
            found.sort();
            for f in found {
                if is_litematic(&f) { files.push(f) } else { report.skipped += 1 }
            }
        } else if path.is_file() {
            if is_litematic(path) { files.push(path.clone()) } else { report.skipped += 1 }
        } else {
            report.failed.push(FailedItem {
                path: path.display().to_string(),
                reason: "file or folder not found".into(),
            });
        }
    }

    let total = files.len();
    for (i, file) in files.iter().enumerate() {
        match import_file(file, repo, store) {
            Ok(Outcome::Imported(item)) => report.imported.push(item),
            Ok(Outcome::Duplicate(dup)) => report.duplicates.push(dup),
            Err(reason) => report.failed.push(FailedItem { path: file.display().to_string(), reason }),
        }
        on_progress(ImportProgress {
            done: i + 1,
            total,
            current: file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        });
    }
    report
}

fn import_file(path: &Path, repo: &dyn SchematicRepository, store: &FileStore) -> Result<Outcome, String> {
    let (bytes, sha256) = read_file(path)?;
    if let Some(m) = repo.find_by_hash(&sha256).map_err(|e| e.to_string())? {
        return Ok(Outcome::Duplicate(DuplicateItem {
            path: path.display().to_string(),
            existing_id: m.schematic_id,
            previously_deleted: m.deleted,
        }));
    }
    let new = store_file(path, &bytes, store)?;
    let name = new.name.clone();
    let id = repo.insert_imported(&new).map_err(|e| e.to_string())?;
    Ok(Outcome::Imported(ImportedItem { id, name }))
}

/// Adds a `.litematic` file as the last part of `schematic`. A file that is already in the library (as a
/// part of this farm or of another one) is refused; one that only belonged to a deleted schematic is fine.
pub fn add_part_from_file(
    path: &Path,
    schematic: Uuid,
    repo: &dyn SchematicRepository,
    store: &FileStore,
) -> Result<Uuid, String> {
    let (bytes, sha256) = read_file(path)?;
    if let Some(m) = repo.find_by_hash(&sha256).map_err(|e| e.to_string())?
        && !m.deleted
    {
        if m.schematic_id == schematic {
            return Err("That file is already a part of this farm".into());
        }
        let name = repo.get(m.schematic_id).map_err(|e| e.to_string())?.map(|d| d.name).unwrap_or_default();
        return Err(format!("That file is already in your library as {name}. Use Join instead."));
    }
    let new = store_file(path, &bytes, store)?;
    repo.add_part(schematic, &new).map_err(|e| e.to_string())
}

fn read_file(path: &Path) -> Result<(Vec<u8>, String), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("could not read file: {e}"))?;
    let sha256 = sha256_hex(&bytes);
    Ok((bytes, sha256))
}

/// Reads a schematic's details and copies the file into the library.
fn store_file(path: &Path, bytes: &[u8], store: &FileStore) -> Result<NewSchematic, String> {
    let lit = Litematic::from_bytes(bytes).map_err(|e| e.to_string())?;
    let header = lit.header().map_err(|e| e.to_string())?;
    let regions = lit.regions().map_err(|e| e.to_string())?;
    // A malformed embedded preview shouldn't block the import.
    let preview = header.preview.as_deref().and_then(|p| preview_png(p).ok());

    let stored = store.store(bytes).map_err(|e| format!("could not copy into library: {e}"))?;
    let filename = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(NewSchematic {
        name: display_name(&header.name, path),
        author: header.author,
        description: header.description,
        mc_data_version: header.data_version,
        mc_version: mc_version_label(header.data_version),
        litematic_version: header.version,
        size: header.enclosing_size,
        region_count: regions.len() as u32,
        block_count: block_count(&regions),
        original_filename: filename,
        file_created_at: header.time_created.and_then(iso_from_millis),
        file_modified_at: header.time_modified.and_then(iso_from_millis),
        sha256: stored.sha256,
        size_bytes: stored.size_bytes,
        stored_path: stored.rel_path,
        materials: material_list(&regions).into_iter().collect(),
        preview_png: preview,
    })
}

/// The metadata name, unless it is empty or Litematica's default "Unnamed".
fn display_name(meta_name: &str, path: &Path) -> String {
    let trimmed = meta_name.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("unnamed") {
        path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
    } else {
        trimmed.to_string()
    }
}

fn iso_from_millis(ms: i64) -> Option<String> {
    chrono::DateTime::from_timestamp_millis(ms).map(|t| t.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string())
}
