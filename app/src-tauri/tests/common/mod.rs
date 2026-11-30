//! Shared helpers for integration tests.
#![allow(dead_code)]

use schematic_vault_lib::db::{
    Db, NewSchematic, SqliteCategoryRepository, SqliteFieldRepository, SqliteProtectedBlockRepository,
    SqliteSchematicRepository, SqliteSchemeRepository,
};
use schematic_vault_lib::library::sha256_hex;

pub mod api;

pub struct Repos {
    pub db: Db,
    pub schematics: SqliteSchematicRepository,
    pub categories: SqliteCategoryRepository,
    pub fields: SqliteFieldRepository,
    pub schemes: SqliteSchemeRepository,
    pub protected: SqliteProtectedBlockRepository,
}

pub fn repos() -> Repos {
    repos_on(Db::open_in_memory().unwrap())
}

pub fn repos_on(db: Db) -> Repos {
    Repos {
        schematics: SqliteSchematicRepository::new(db.clone()),
        categories: SqliteCategoryRepository::new(db.clone()),
        fields: SqliteFieldRepository::new(db.clone()),
        schemes: SqliteSchemeRepository::new(db.clone()),
        protected: SqliteProtectedBlockRepository::new(db.clone()),
        db,
    }
}

/// Repositories over a database file in a temp dir, so tests can inspect rows directly.
pub fn file_repos() -> (Repos, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let r = repos_on(Db::open(&dir.path().join("vault.db")).unwrap());
    (r, dir)
}

/// Runs a `SELECT COUNT(*) …` against the temp database through a separate connection.
pub fn count(dir: &tempfile::TempDir, sql: &str) -> i64 {
    let conn = rusqlite::Connection::open(dir.path().join("vault.db")).unwrap();
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

/// A schematic with a unique hash derived from `name`.
pub fn sample(name: &str) -> NewSchematic {
    let hash = sha256_hex(name.as_bytes());
    NewSchematic {
        name: name.into(),
        author: "someone".into(),
        description: String::new(),
        mc_data_version: 3953,
        mc_version: "1.21".into(),
        litematic_version: 7,
        size: [10, 20, 30],
        region_count: 1,
        block_count: 1234,
        original_filename: format!("{name}.litematic"),
        file_created_at: None,
        file_modified_at: None,
        stored_path: format!("library/{}/{hash}.litematic", &hash[..2]),
        sha256: hash,
        size_bytes: 999,
        materials: vec![("minecraft:hopper".into(), 4)],
        preview_png: None,
    }
}
