//! Backing up and restoring the whole library.
//!
//! A backup is a zip with `backup.json` (the manifest), `vault.db` (a consistent copy of the database) and
//! `library/**` (every stored schematic file). Restoring replaces the library: the backup is unpacked and
//! checked in a staging folder first, the current library is saved as a safety backup, and then the files
//! are swapped while the database is closed. If any step of the swap fails the old files are put back.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::db::{self, Db, DbError};

/// The backup format this app writes; it reads this one and older ones.
pub const FORMAT: u32 = 1;

const MANIFEST: &str = "backup.json";
const DB_FILE: &str = "vault.db";
const LIBRARY: &str = "library";
const DB_SIDE_FILES: [&str; 2] = ["vault.db-wal", "vault.db-shm"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupManifest {
    pub format: u32,
    pub app_version: String,
    pub created_at: String,
    pub schematic_count: u64,
    pub file_count: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    #[error("This file isn't a Schematic Vault backup.")]
    NotABackup,
    #[error("This backup was made by a newer version of Schematic Vault (backup format {0}). Update the app to restore it.")]
    NewerFormat(u32),
    #[error("This backup contains an unsafe file path ({0}), so it wasn't opened.")]
    UnsafeEntry(String),
    #[error("The backup's database couldn't be opened: {0}")]
    BadDatabase(String),
    #[error("File error: {0}")]
    Io(#[from] io::Error),
    #[error(transparent)]
    Db(#[from] DbError),
    #[error("Zip error: {0}")]
    Zip(#[from] zip::result::ZipError),
}

pub type Result<T> = std::result::Result<T, BackupError>;

/// Every file under `<data_dir>/library`, as (path on disk, name in the zip with forward slashes).
fn library_files(data_dir: &Path) -> Vec<(PathBuf, String)> {
    let root = data_dir.join(LIBRARY);
    let mut files: Vec<(PathBuf, String)> = walkdir::WalkDir::new(&root)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| {
            let rel = e.path().strip_prefix(data_dir).ok()?;
            let name = rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
            Some((e.path().to_path_buf(), name))
        })
        .collect();
    files.sort_by(|a, b| a.1.cmp(&b.1));
    files
}

/// Writes a backup of the library in `data_dir` (database `db`) to `dest`.
pub fn export(db: &Db, data_dir: &Path, dest: &Path, app_version: &str) -> Result<BackupManifest> {
    let work = tempfile::tempdir_in(data_dir)?;
    let snapshot = work.path().join(DB_FILE);
    db.snapshot_to(&snapshot)?;
    let snap = Db::open(&snapshot)?;
    let schematic_count = snap.schematic_count()?;
    drop(snap);
    for side in DB_SIDE_FILES {
        let _ = fs::remove_file(work.path().join(side));
    }

    let files = library_files(data_dir);
    let manifest = BackupManifest {
        format: FORMAT,
        app_version: app_version.to_string(),
        created_at: db::now(),
        schematic_count,
        file_count: files.len() as u64,
    };

    let dest_dir = match dest.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    fs::create_dir_all(&dest_dir)?;
    let tmp = tempfile::NamedTempFile::new_in(&dest_dir)?;
    {
        let mut zip = zip::ZipWriter::new(io::BufWriter::new(tmp.as_file()));
        let deflated = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .large_file(true);
        // Schematic files are already compressed.
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored)
            .large_file(true);
        zip.start_file(MANIFEST, deflated)?;
        zip.write_all(&serde_json::to_vec_pretty(&manifest).expect("manifest serializes"))?;
        zip.start_file(DB_FILE, deflated)?;
        io::copy(&mut fs::File::open(&snapshot)?, &mut zip)?;
        for (path, name) in &files {
            zip.start_file(name.as_str(), stored)?;
            io::copy(&mut fs::File::open(path)?, &mut zip)?;
        }
        zip.finish()?.flush()?;
    }
    tmp.as_file().sync_all()?;
    tmp.persist(dest).map_err(|e| e.error)?;
    Ok(manifest)
}

/// A checked backup, unpacked into a staging folder inside the data folder, ready to restore.
/// Dropping it (cancelling) removes the staging folder.
#[derive(Debug)]
pub struct Prepared {
    pub manifest: BackupManifest,
    /// Schematics in the backup's database (after bringing it up to date).
    pub schematic_count: u64,
    pub staging_dir: PathBuf,
}

impl Drop for Prepared {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.staging_dir);
    }
}

fn unpack(archive: &Path, staging: &Path) -> Result<BackupManifest> {
    let file = fs::File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| BackupError::NotABackup)?;
    let manifest: BackupManifest = {
        let entry = zip.by_name(MANIFEST).map_err(|_| BackupError::NotABackup)?;
        serde_json::from_reader(entry).map_err(|_| BackupError::NotABackup)?
    };
    if manifest.format > FORMAT {
        return Err(BackupError::NewerFormat(manifest.format));
    }
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let raw = entry.name().to_string();
        let Some(rel) = entry.enclosed_name() else { return Err(BackupError::UnsafeEntry(raw)) };
        let first = rel.components().next().map(|c| c.as_os_str().to_string_lossy().into_owned());
        // Only the database and the library are restored.
        let wanted = rel == Path::new(DB_FILE) || first.as_deref() == Some(LIBRARY);
        if !wanted || entry.is_dir() {
            continue;
        }
        let out = staging.join(&rel);
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent)?;
        }
        io::copy(&mut entry, &mut fs::File::create(&out)?)?;
    }
    Ok(manifest)
}

/// Unpacks and checks a backup. Refuses anything that isn't a backup, a newer format, unsafe paths and a
/// database that won't open; opening it runs migrations, so an older backup comes up to date.
pub fn inspect(archive: &Path, data_dir: &Path) -> Result<Prepared> {
    let staging_dir = data_dir.join(format!(".restore-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&staging_dir)?;
    // From here on, dropping `prepared` removes the staging folder.
    let mut prepared = Prepared {
        manifest: BackupManifest {
            format: 0,
            app_version: String::new(),
            created_at: String::new(),
            schematic_count: 0,
            file_count: 0,
        },
        schematic_count: 0,
        staging_dir,
    };
    prepared.manifest = unpack(archive, &prepared.staging_dir)?;
    let db_path = prepared.staging_dir.join(DB_FILE);
    if !db_path.is_file() {
        return Err(BackupError::BadDatabase("the backup has no database".into()));
    }
    let staged = Db::open(&db_path).map_err(|e| BackupError::BadDatabase(e.to_string()))?;
    prepared.schematic_count = staged.schematic_count().map_err(|e| BackupError::BadDatabase(e.to_string()))?;
    drop(staged);
    Ok(prepared)
}

/// Removes staging folders a crashed restore left in the data folder.
pub fn clean_leftovers(data_dir: &Path) {
    let Ok(entries) = fs::read_dir(data_dir) else { return };
    for e in entries.flatten() {
        if e.file_name().to_string_lossy().starts_with(".restore-") && e.path().is_dir() {
            let _ = fs::remove_dir_all(e.path());
        }
    }
}

/// A step after which the test-only failure hook fails a restore.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailPoint {
    /// The current files are moved aside, the backup's aren't in place yet.
    AfterMoveAside,
    /// The backup's files are in place.
    AfterMoveIn,
}

/// Replaces the library in `data_dir` with a prepared backup. The current library is saved to
/// `<data_dir>/backups/before-restore-<time>.zip` first; that path is returned.
pub fn restore(db: &Db, data_dir: &Path, prepared: Prepared, app_version: &str) -> Result<PathBuf> {
    restore_with(db, data_dir, prepared, app_version, None)
}

fn safety_backup_path(data_dir: &Path) -> PathBuf {
    let dir = data_dir.join("backups");
    let stamp = chrono::Local::now().format("%Y-%m-%d-%H%M%S").to_string();
    let mut path = dir.join(format!("before-restore-{stamp}.zip"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("before-restore-{stamp}-{n}.zip"));
        n += 1;
    }
    path
}

fn injected(point: FailPoint, fail_at: Option<FailPoint>) -> io::Result<()> {
    if fail_at == Some(point) { Err(io::Error::other(format!("simulated failure {point:?}"))) } else { Ok(()) }
}

#[doc(hidden)]
pub fn restore_with(
    db: &Db,
    data_dir: &Path,
    prepared: Prepared,
    app_version: &str,
    fail_at: Option<FailPoint>,
) -> Result<PathBuf> {
    let safety = safety_backup_path(data_dir);
    export(db, data_dir, &safety, app_version)?;

    let aside = data_dir.join(format!(".restore-old-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&aside)?;
    let db_path = data_dir.join(DB_FILE);
    let staging = prepared.staging_dir.clone();
    let names: Vec<&str> = std::iter::once(DB_FILE).chain(DB_SIDE_FILES).chain([LIBRARY]).collect();

    // What has actually moved, so undo puts back exactly that.
    let moved_aside = std::cell::RefCell::new(Vec::new());
    let moved_in = std::cell::RefCell::new(Vec::new());
    let swap = || -> io::Result<()> {
        for name in &names {
            let current = data_dir.join(name);
            if current.exists() {
                fs::rename(&current, aside.join(name))?;
                moved_aside.borrow_mut().push(*name);
            }
        }
        injected(FailPoint::AfterMoveAside, fail_at)?;
        for name in &names {
            let staged = staging.join(name);
            if staged.exists() {
                fs::rename(&staged, data_dir.join(name))?;
                moved_in.borrow_mut().push(*name);
            }
        }
        injected(FailPoint::AfterMoveIn, fail_at)
    };
    let undo = || {
        for name in moved_in.borrow().iter() {
            let current = data_dir.join(name);
            let _ = if current.is_dir() { fs::remove_dir_all(&current) } else { fs::remove_file(&current) };
        }
        // Opening the restored database may have left fresh side files.
        for side in DB_SIDE_FILES {
            if !moved_in.borrow().contains(&side) && !moved_aside.borrow().contains(&side) {
                continue;
            }
            let _ = fs::remove_file(data_dir.join(side));
        }
        for name in moved_aside.borrow().iter() {
            let _ = fs::rename(aside.join(name), data_dir.join(name));
        }
    };
    let result = db.swap_files(&db_path, swap, undo);
    let _ = fs::remove_dir_all(&aside);
    drop(prepared);
    result?;
    Ok(safety)
}
