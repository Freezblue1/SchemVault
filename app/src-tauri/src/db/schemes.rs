use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

use super::{clean_name, now, Db, DbError, Result};
use crate::recolor::{Scheme, SchemeLine};

/// A block id as stored: namespace (only `minecraft:`) removed, lowercase, `[a-z0-9_]+`.
pub(crate) fn block_id(raw: &str) -> Result<String> {
    let t = raw.trim().to_lowercase();
    let short = match t.split_once(':') {
        Some(("minecraft", rest)) => rest.to_string(),
        Some(_) => return Err(DbError::Invalid(format!("only Minecraft blocks can be used: {}", raw.trim()))),
        None => t,
    };
    if short.is_empty() || !short.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') {
        return Err(DbError::Invalid(format!("not a block id: {}", raw.trim())));
    }
    Ok(short)
}

pub trait SchemeRepository: Send + Sync {
    /// The user's schemes (not the built-ins), in display order, with their lines.
    fn list(&self) -> Result<Vec<Scheme>>;
    fn get(&self, id: Uuid) -> Result<Scheme>;
    fn create(&self, name: &str) -> Result<Scheme>;
    fn rename(&self, id: Uuid, name: &str) -> Result<()>;
    fn delete(&self, id: Uuid) -> Result<()>;
    /// Replaces all lines; the old ones are soft-deleted.
    fn set_lines(&self, id: Uuid, lines: &[SchemeLine]) -> Result<()>;
}

#[derive(Clone)]
pub struct SqliteSchemeRepository {
    db: Db,
}

impl SqliteSchemeRepository {
    pub fn new(db: Db) -> Self {
        Self { db }
    }
}

fn lines_of(conn: &rusqlite::Connection, id: &str) -> Result<Vec<SchemeLine>> {
    let mut stmt = conn.prepare(
        "SELECT source, target, fallback FROM color_scheme_lines
         WHERE scheme_id = ?1 AND deleted_at IS NULL ORDER BY sort_order",
    )?;
    let rows = stmt
        .query_map([id], |r| Ok(SchemeLine { source: r.get(0)?, target: r.get(1)?, fallback: r.get(2)? }))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

impl SchemeRepository for SqliteSchemeRepository {
    fn list(&self) -> Result<Vec<Scheme>> {
        let conn = self.db.conn();
        let mut stmt =
            conn.prepare("SELECT id, name FROM color_schemes WHERE deleted_at IS NULL ORDER BY sort_order, name")?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|(key, name)| {
                let lines = lines_of(&conn, &key)?;
                Ok(Scheme { key, name, builtin: false, lines })
            })
            .collect()
    }

    fn get(&self, id: Uuid) -> Result<Scheme> {
        let conn = self.db.conn();
        let key = id.to_string();
        let name: String = conn
            .query_row("SELECT name FROM color_schemes WHERE id = ?1 AND deleted_at IS NULL", [&key], |r| r.get(0))
            .optional()?
            .ok_or(DbError::NotFound)?;
        let lines = lines_of(&conn, &key)?;
        Ok(Scheme { key, name, builtin: false, lines })
    }

    fn create(&self, name: &str) -> Result<Scheme> {
        let name = clean_name(name)?;
        let conn = self.db.conn();
        let sort_order: i64 = conn.query_row(
            "SELECT COALESCE(MAX(sort_order), 0) + 1 FROM color_schemes WHERE deleted_at IS NULL",
            [],
            |r| r.get(0),
        )?;
        let id = Uuid::new_v4();
        let ts = now();
        conn.execute(
            "INSERT INTO color_schemes (id, name, sort_order, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![id.to_string(), name, sort_order, ts],
        )?;
        Ok(Scheme { key: id.to_string(), name, builtin: false, lines: Vec::new() })
    }

    fn rename(&self, id: Uuid, name: &str) -> Result<()> {
        let name = clean_name(name)?;
        let n = self.db.conn().execute(
            "UPDATE color_schemes SET name = ?1, updated_at = ?2 WHERE id = ?3 AND deleted_at IS NULL",
            params![name, now(), id.to_string()],
        )?;
        if n == 0 {
            return Err(DbError::NotFound);
        }
        Ok(())
    }

    fn delete(&self, id: Uuid) -> Result<()> {
        let mut conn = self.db.conn();
        let tx = conn.transaction()?;
        let ts = now();
        let n = tx.execute(
            "UPDATE color_schemes SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
            params![ts, id.to_string()],
        )?;
        if n == 0 {
            return Err(DbError::NotFound);
        }
        tx.execute(
            "UPDATE color_scheme_lines SET deleted_at = ?1, updated_at = ?1 WHERE scheme_id = ?2 AND deleted_at IS NULL",
            params![ts, id.to_string()],
        )?;
        tx.commit()?;
        Ok(())
    }

    fn set_lines(&self, id: Uuid, lines: &[SchemeLine]) -> Result<()> {
        let clean = lines
            .iter()
            .map(|l| {
                let fallback = match l.fallback.as_deref().map(str::trim) {
                    None | Some("") => None,
                    Some(f) => Some(block_id(f)?),
                };
                Ok(SchemeLine { source: block_id(&l.source)?, target: block_id(&l.target)?, fallback })
            })
            .collect::<Result<Vec<_>>>()?;
        let mut conn = self.db.conn();
        let tx = conn.transaction()?;
        let key = id.to_string();
        let exists: Option<i64> = tx
            .query_row("SELECT 1 FROM color_schemes WHERE id = ?1 AND deleted_at IS NULL", [&key], |r| r.get(0))
            .optional()?;
        if exists.is_none() {
            return Err(DbError::NotFound);
        }
        let ts = now();
        tx.execute(
            "UPDATE color_scheme_lines SET deleted_at = ?1, updated_at = ?1 WHERE scheme_id = ?2 AND deleted_at IS NULL",
            params![ts, key],
        )?;
        for (i, l) in clean.iter().enumerate() {
            tx.execute(
                "INSERT INTO color_scheme_lines (id, scheme_id, source, target, fallback, sort_order, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
                params![Uuid::new_v4().to_string(), key, l.source, l.target, l.fallback, i as i64, ts],
            )?;
        }
        tx.execute("UPDATE color_schemes SET updated_at = ?1 WHERE id = ?2", params![ts, key])?;
        tx.commit()?;
        Ok(())
    }
}
