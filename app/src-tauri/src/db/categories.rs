use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{clean_name, now, parse_id, search, Db, DbError, Result};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: Uuid,
    pub name: String,
    pub sort_order: i64,
    /// Live schematics in this category.
    pub schematic_count: u64,
}

pub trait CategoryRepository: Send + Sync {
    fn list(&self) -> Result<Vec<Category>>;
    fn create(&self, name: &str) -> Result<Category>;
    fn rename(&self, id: Uuid, name: &str) -> Result<()>;
    /// Sets the display order to the order of `ids`.
    fn reorder(&self, ids: &[Uuid]) -> Result<()>;
    /// Soft-deletes the category and its fields; its schematics move to No category.
    /// Returns how many schematics moved.
    fn delete(&self, id: Uuid) -> Result<u64>;
}

#[derive(Clone)]
pub struct SqliteCategoryRepository {
    db: Db,
}

impl SqliteCategoryRepository {
    pub fn new(db: Db) -> Self {
        Self { db }
    }
}

impl CategoryRepository for SqliteCategoryRepository {
    fn list(&self) -> Result<Vec<Category>> {
        let conn = self.db.conn();
        let mut stmt = conn.prepare(
            "SELECT c.id, c.name, c.sort_order,
                (SELECT COUNT(*) FROM schematics s WHERE s.category_id = c.id AND s.deleted_at IS NULL)
             FROM categories c WHERE c.deleted_at IS NULL ORDER BY c.sort_order, c.name",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, r.get::<_, i64>(3)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|(id, name, sort_order, count)| {
                Ok(Category { id: parse_id(id)?, name, sort_order, schematic_count: count as u64 })
            })
            .collect()
    }

    fn create(&self, name: &str) -> Result<Category> {
        let name = clean_name(name)?;
        let conn = self.db.conn();
        let sort_order: i64 = conn.query_row(
            "SELECT COALESCE(MAX(sort_order), 0) + 1 FROM categories WHERE deleted_at IS NULL",
            [],
            |r| r.get(0),
        )?;
        let id = Uuid::new_v4();
        let ts = now();
        conn.execute(
            "INSERT INTO categories (id, name, sort_order, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![id.to_string(), name, sort_order, ts],
        )?;
        Ok(Category { id, name, sort_order, schematic_count: 0 })
    }

    fn rename(&self, id: Uuid, name: &str) -> Result<()> {
        let name = clean_name(name)?;
        let n = self.db.conn().execute(
            "UPDATE categories SET name = ?1, updated_at = ?2 WHERE id = ?3 AND deleted_at IS NULL",
            params![name, now(), id.to_string()],
        )?;
        if n == 0 {
            return Err(DbError::NotFound);
        }
        Ok(())
    }

    fn reorder(&self, ids: &[Uuid]) -> Result<()> {
        let ts = now();
        let mut conn = self.db.conn();
        let tx = conn.transaction()?;
        for (i, id) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE categories SET sort_order = ?1, updated_at = ?2 WHERE id = ?3 AND deleted_at IS NULL",
                params![i as i64 + 1, ts, id.to_string()],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    fn delete(&self, id: Uuid) -> Result<u64> {
        let ts = now();
        let key = id.to_string();
        let mut conn = self.db.conn();
        let tx = conn.transaction()?;
        let live: Option<String> = tx
            .query_row("SELECT id FROM categories WHERE id = ?1 AND deleted_at IS NULL", [&key], |r| r.get(0))
            .optional()?;
        if live.is_none() {
            return Err(DbError::NotFound);
        }
        let moved = tx.execute(
            "UPDATE schematics SET category_id = NULL, updated_at = ?1 WHERE category_id = ?2 AND deleted_at IS NULL",
            params![ts, key],
        )?;
        tx.execute(
            "UPDATE fields SET deleted_at = ?1, updated_at = ?1 WHERE category_id = ?2 AND deleted_at IS NULL",
            params![ts, key],
        )?;
        tx.execute("UPDATE categories SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2", params![ts, key])?;
        search::rebuild_where(
            &tx,
            "SELECT DISTINCT fv.schematic_id FROM field_values fv JOIN fields f ON f.id = fv.field_id
             WHERE f.category_id = ?1 AND fv.deleted_at IS NULL",
            &key,
        )?;
        tx.commit()?;
        Ok(moved as u64)
    }
}
