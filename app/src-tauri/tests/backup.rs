mod common;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use schematic_vault_lib::backup::{clean_leftovers, export, inspect, restore, restore_with, BackupError, FailPoint, FORMAT};
use schematic_vault_lib::db::{Db, FilterDefinition, SchematicRepository, SchematicSummary, Sort};
use schematic_vault_lib::library::FileStore;

const APP: &str = "1.0.0";

/// A library in a fresh data folder: `names` imported, each with a stored file whose bytes are the name.
fn library(names: &[&str]) -> (tempfile::TempDir, Db) {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open(&dir.path().join("vault.db")).unwrap();
    let r = common::repos_on(db.clone());
    let store = FileStore::new(dir.path().to_path_buf());
    for n in names {
        let file = store.store(n.as_bytes()).unwrap();
        let mut s = common::sample(n);
        s.sha256 = file.sha256.clone();
        s.stored_path = file.rel_path.clone();
        r.schematics.insert_imported(&s).unwrap();
    }
    (dir, db)
}

fn all(db: &Db) -> Vec<SchematicSummary> {
    common::repos_on(db.clone()).schematics.query(&FilterDefinition::default(), &Sort::default(), &[]).unwrap().items
}

fn stored_path_of(db: &Db, name: &str) -> String {
    let r = common::repos_on(db.clone());
    let id = all(db).into_iter().find(|s| s.name == name).unwrap().id;
    r.schematics.stored_path(id).unwrap().unwrap()
}

fn names(db: &Db) -> Vec<String> {
    let mut v: Vec<String> = all(db).into_iter().map(|s| s.name).collect();
    v.sort();
    v
}

fn leftovers(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(".restore"))
        .collect()
}

/// A zip with the given (name, bytes) entries.
fn zip_of(path: &Path, entries: &[(&str, &[u8])]) {
    let mut zip = zip::ZipWriter::new(fs::File::create(path).unwrap());
    for (name, bytes) in entries {
        zip.start_file::<_, ()>(*name, zip::write::FileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
}

fn manifest(format: u32) -> Vec<u8> {
    format!(
        r#"{{ "format": {format}, "appVersion": "9.9.9", "createdAt": "2026-12-01T10:00:00.000Z", "schematicCount": 0, "fileCount": 0 }}"#
    )
    .into_bytes()
}

fn exported(names: &[&str]) -> (tempfile::TempDir, PathBuf) {
    let (src, db) = library(names);
    let zip = src.path().join("out").join("backup.zip");
    fs::create_dir_all(zip.parent().unwrap()).unwrap();
    let m = export(&db, src.path(), &zip, APP).unwrap();
    assert_eq!(m.format, FORMAT);
    assert_eq!(m.schematic_count, names.len() as u64);
    assert_eq!(m.file_count, names.len() as u64);
    assert_eq!(m.app_version, APP);
    (src, zip)
}

#[test]
fn export_then_restore_round_trip() {
    let (_src, zip) = exported(&["Iron Farm", "Gold Farm"]);
    let (dest, db) = library(&["Old Farm"]);

    let prepared = inspect(&zip, dest.path()).unwrap();
    assert_eq!(prepared.schematic_count, 2);
    assert_eq!(prepared.manifest.schematic_count, 2);
    restore(&db, dest.path(), prepared, APP).unwrap();

    // The same handle (shared with the window and the API) now sees the restored library.
    assert_eq!(names(&db), vec!["Gold Farm", "Iron Farm"]);
    let rel = stored_path_of(&db, "Iron Farm");
    assert_eq!(fs::read(dest.path().join(rel)).unwrap(), b"Iron Farm");
    assert!(leftovers(dest.path()).is_empty(), "{:?}", leftovers(dest.path()));
    // New writes go to the restored database file.
    common::repos_on(db.clone()).schematics.insert_imported(&common::sample("After")).unwrap();
    drop(db);
    let again = Db::open(&dest.path().join("vault.db")).unwrap();
    assert_eq!(names(&again), vec!["After", "Gold Farm", "Iron Farm"]);
}

#[test]
fn restore_writes_safety_backup_first() {
    let (_src, zip) = exported(&["Iron Farm"]);
    let (dest, db) = library(&["Old Farm", "Older Farm"]);

    let safety = restore(&db, dest.path(), inspect(&zip, dest.path()).unwrap(), APP).unwrap();
    assert!(safety.starts_with(dest.path().join("backups")));
    let file = safety.file_name().unwrap().to_string_lossy().into_owned();
    assert!(file.starts_with("before-restore-") && file.ends_with(".zip"), "{file}");

    // The safety backup holds the library that was replaced.
    let other = tempfile::tempdir().unwrap();
    let p = inspect(&safety, other.path()).unwrap();
    assert_eq!(p.schematic_count, 2);
}

#[test]
fn newer_format_refused() {
    let (dest, db) = library(&["Old Farm"]);
    let zip = dest.path().join("new.zip");
    zip_of(&zip, &[("backup.json", &manifest(FORMAT + 1)), ("vault.db", b"")]);
    match inspect(&zip, dest.path()) {
        Err(BackupError::NewerFormat(f)) => assert_eq!(f, FORMAT + 1),
        other => panic!("expected NewerFormat, got {other:?}"),
    }
    assert!(leftovers(dest.path()).is_empty());
    assert_eq!(names(&db), vec!["Old Farm"]);
}

#[test]
fn not_a_backup_refused() {
    let (dest, _db) = library(&[]);
    let plain = dest.path().join("plain.zip");
    zip_of(&plain, &[("readme.txt", b"hello")]);
    assert!(matches!(inspect(&plain, dest.path()), Err(BackupError::NotABackup)));

    let text = dest.path().join("text.zip");
    fs::write(&text, b"not a zip at all").unwrap();
    assert!(matches!(inspect(&text, dest.path()), Err(BackupError::NotABackup)));

    let no_db = dest.path().join("nodb.zip");
    zip_of(&no_db, &[("backup.json", &manifest(1))]);
    assert!(matches!(inspect(&no_db, dest.path()), Err(BackupError::BadDatabase(_))));

    let bad_db = dest.path().join("baddb.zip");
    zip_of(&bad_db, &[("backup.json", &manifest(1)), ("vault.db", b"garbage garbage garbage garbage")]);
    assert!(matches!(inspect(&bad_db, dest.path()), Err(BackupError::BadDatabase(_))));
    assert!(leftovers(dest.path()).is_empty());
}

#[test]
fn zip_slip_entries_refused() {
    let (dest, _db) = library(&[]);
    let zip = dest.path().join("evil.zip");
    zip_of(&zip, &[("backup.json", &manifest(1)), ("../evil.txt", b"x"), ("vault.db", b"")]);
    assert!(matches!(inspect(&zip, dest.path()), Err(BackupError::UnsafeEntry(_))));
    assert!(!dest.path().parent().unwrap().join("evil.txt").exists());
    assert!(leftovers(dest.path()).is_empty());
}

#[test]
fn failed_swap_restores_old_library() {
    let (_src, zip) = exported(&["Iron Farm"]);
    let (dest, db) = library(&["Old Farm"]);
    let old_rel = stored_path_of(&db, "Old Farm");

    for point in [FailPoint::AfterMoveAside, FailPoint::AfterMoveIn] {
        let before = names(&db);
        let prepared = inspect(&zip, dest.path()).unwrap();
        let err = restore_with(&db, dest.path(), prepared, APP, Some(point));
        assert!(err.is_err(), "{point:?}");
        assert_eq!(names(&db), before, "{point:?}");
        assert!(before.contains(&"Old Farm".to_string()));
        assert_eq!(fs::read(dest.path().join(&old_rel)).unwrap(), b"Old Farm");
        assert!(leftovers(dest.path()).is_empty(), "{point:?}: {:?}", leftovers(dest.path()));
        // Still writable after the rollback.
        common::repos_on(db.clone()).schematics.insert_imported(&common::sample(&format!("w{point:?}"))).unwrap();
    }
    assert_eq!(fs::read_dir(dest.path().join("backups")).unwrap().count(), 2);
}

#[test]
fn cancelling_removes_the_staged_copy() {
    let (_src, zip) = exported(&["Iron Farm"]);
    let (dest, _db) = library(&[]);
    let prepared = inspect(&zip, dest.path()).unwrap();
    assert_eq!(leftovers(dest.path()).len(), 1);
    drop(prepared);
    assert!(leftovers(dest.path()).is_empty());
}

#[test]
fn old_backup_is_migrated() {
    // A database at the first schema version, as an early backup would hold.
    let tmp = tempfile::tempdir().unwrap();
    let old_db = tmp.path().join("old.db");
    {
        let conn = rusqlite::Connection::open(&old_db).unwrap();
        conn.execute_batch(include_str!("../migrations/0001_init.sql")).unwrap();
        conn.pragma_update(None, "user_version", 1).unwrap();
    }
    let zip = tmp.path().join("old.zip");
    zip_of(&zip, &[("backup.json", &manifest(1)), ("vault.db", &fs::read(&old_db).unwrap())]);

    let (dest, db) = library(&["Old Farm"]);
    let prepared = inspect(&zip, dest.path()).unwrap();
    assert_eq!(prepared.schematic_count, 0);
    restore(&db, dest.path(), prepared, APP).unwrap();
    assert!(names(&db).is_empty());
    drop(db);
    let conn = rusqlite::Connection::open(dest.path().join("vault.db")).unwrap();
    let v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    assert_eq!(v, 5);
}

#[test]
fn leftovers_are_cleaned() {
    let (dest, _db) = library(&["Old Farm"]);
    fs::create_dir_all(dest.path().join(".restore-abc/library")).unwrap();
    fs::create_dir_all(dest.path().join(".restore-old-def")).unwrap();
    clean_leftovers(dest.path());
    assert!(leftovers(dest.path()).is_empty());
    assert!(dest.path().join("vault.db").exists());
    assert!(dest.path().join("library").exists());
}
