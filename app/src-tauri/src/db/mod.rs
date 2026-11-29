//! SQLite storage. All data access goes through the repositories in this module.

mod categories;
mod fields;
mod filter;
mod protected;
mod saved_filters;
mod schemes;
mod schematics;
mod search;
mod values;

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use rusqlite::Connection;
use rusqlite_migration::{Migrations, M};
use uuid::Uuid;

pub use categories::{Category, CategoryRepository, SqliteCategoryRepository};
pub use fields::{Field, FieldKind, FieldOption, FieldRepository, NewField, SqliteFieldRepository};
pub use filter::{
    Builtins, CategoryFilter, Condition, FilterDefinition, QueryResult, Range, Sort, SortKey, VersionSpan,
};
pub use protected::{ProtectedBlockRepository, SqliteProtectedBlockRepository};
pub use saved_filters::{SavedFilter, SavedFilterRepository, SqliteSavedFilterRepository};
pub use schemes::{SchemeRepository, SqliteSchemeRepository};
pub use values::{FieldValue, FieldValueEntry, ItemRate};
pub use schematics::{
    HashMatch, Material, NewSchematic, SchematicDetail, SchematicEdit, SchematicRepository, SchematicSummary,
    SqliteSchematicRepository,
};

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("migration failed: {0}")]
    Migration(#[from] rusqlite_migration::Error),
    #[error("invalid stored id: {0}")]
    BadId(String),
    #[error("{0}")]
    Invalid(String),
    #[error("not found")]
    NotFound,
}

pub type Result<T> = std::result::Result<T, DbError>;

fn migrations() -> Migrations<'static> {
    Migrations::new(vec![
        M::up(include_str!("../../migrations/0001_init.sql")),
        M::up(include_str!("../../migrations/0002_fields.sql")),
        M::up(include_str!("../../migrations/0003_value_lookup.sql")),
        M::up(include_str!("../../migrations/0004_color_schemes.sql")),
    ])
}

/// Shared handle to the database connection.
#[derive(Clone)]
pub struct Db {
    conn: Arc<Mutex<Connection>>,
}

impl Db {
    pub fn open(path: &Path) -> Result<Db> {
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Db> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Db> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        migrations().to_latest(&mut conn)?;
        search::backfill(&conn)?;
        Ok(Db { conn: Arc::new(Mutex::new(conn)) })
    }

    pub(crate) fn conn(&self) -> MutexGuard<'_, Connection> {
        // A panic while holding the lock leaves the connection usable; recover it.
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Live category names in display order.
    pub fn category_names(&self) -> Result<Vec<String>> {
        let conn = self.conn();
        let mut stmt = conn
            .prepare("SELECT name FROM categories WHERE deleted_at IS NULL ORDER BY sort_order")?;
        let names = stmt.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(names)
    }

    /// Live field names of the named category, in display order.
    pub fn field_names(&self, category_name: &str) -> Result<Vec<String>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT f.name FROM fields f JOIN categories c ON c.id = f.category_id
             WHERE c.name = ?1 AND c.deleted_at IS NULL AND f.deleted_at IS NULL
             ORDER BY f.sort_order",
        )?;
        let names = stmt.query_map([category_name], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(names)
    }
}

pub(crate) fn parse_id(s: String) -> Result<Uuid> {
    Uuid::parse_str(&s).map_err(|_| DbError::BadId(s))
}

/// Trimmed, non-empty name.
pub(crate) fn clean_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(DbError::Invalid("a name is required".into()));
    }
    Ok(name.to_string())
}

/// Current time as UTC ISO-8601 with milliseconds, e.g. `2026-11-27T10:15:00.123Z`.
pub fn now() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn migrations_are_valid() {
        super::migrations().validate().unwrap();
    }
}
