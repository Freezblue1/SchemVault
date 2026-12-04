//! SQLite storage. All data access goes through the repositories in this module.

mod categories;
mod fields;
mod filter;
mod parts;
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
pub use parts::Part;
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
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, DbError>;

fn migrations() -> Migrations<'static> {
    Migrations::new(vec![
        M::up(include_str!("../../migrations/0001_init.sql")),
        M::up(include_str!("../../migrations/0002_fields.sql")),
        M::up(include_str!("../../migrations/0003_value_lookup.sql")),
        M::up(include_str!("../../migrations/0004_color_schemes.sql")),
        M::up(include_str!("../../migrations/0005_parts.sql")),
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

    fn init(conn: Connection) -> Result<Db> {
        Ok(Db { conn: Arc::new(Mutex::new(Self::prepare(conn)?)) })
    }

    /// Settings, migrations (an older database is brought up to date) and the search index.
    fn prepare(mut conn: Connection) -> Result<Connection> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        migrations().to_latest(&mut conn)?;
        search::backfill(&conn)?;
        Ok(conn)
    }

    /// Writes a consistent copy of the whole database to `path` (which must not exist yet).
    pub fn snapshot_to(&self, path: &Path) -> Result<()> {
        let target = path.to_str().ok_or_else(|| DbError::Invalid("the backup path isn't valid text".into()))?;
        self.conn().execute("VACUUM INTO ?1", [target])?;
        Ok(())
    }

    /// Schematics in the library (not deleted).
    pub fn schematic_count(&self) -> Result<u64> {
        let n: i64 =
            self.conn().query_row("SELECT COUNT(*) FROM schematics WHERE deleted_at IS NULL", [], |r| r.get(0))?;
        Ok(n as u64)
    }

    /// Closes the database file, runs `swap` (which may move database files around), and opens the file
    /// at `path`. Everyone sharing this handle waits meanwhile and then sees the new database.
    ///
    /// If `swap` or opening fails, `undo` runs and `path` is opened again, so the handle is back on the
    /// original files; the first error is returned. (If even that fails, the handle is left on an empty
    /// in-memory database so the app keeps running.)
    pub fn swap_files(
        &self,
        path: &Path,
        swap: impl FnOnce() -> std::io::Result<()>,
        undo: impl FnOnce(),
    ) -> Result<()> {
        let mut guard = self.conn();
        // Windows can't move an open database file, so close it first.
        let old = std::mem::replace(&mut *guard, Connection::open_in_memory()?);
        if let Err((_, e)) = old.close() {
            *guard = Self::prepare(Connection::open(path)?)?;
            return Err(e.into());
        }
        let attempt = swap().map_err(DbError::from).and_then(|_| Self::prepare(Connection::open(path)?));
        match attempt {
            Ok(conn) => {
                *guard = conn;
                Ok(())
            }
            Err(e) => {
                undo();
                if let Ok(conn) = Connection::open(path).map_err(DbError::from).and_then(Self::prepare) {
                    *guard = conn;
                }
                Err(e)
            }
        }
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
