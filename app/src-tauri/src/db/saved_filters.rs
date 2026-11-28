use rusqlite::params;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::filter::FilterDefinition;
use super::{clean_name, now, parse_id, Db, DbError, Result};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SavedFilter {
    pub id: Uuid,
    pub name: String,
    pub definition: FilterDefinition,
    pub sort_order: i64,
}

pub trait SavedFilterRepository: Send + Sync {
    fn list(&self) -> Result<Vec<SavedFilter>>;
    fn create(&self, name: &str, definition: &FilterDefinition) -> Result<SavedFilter>;
    fn rename(&self, id: Uuid, name: &str) -> Result<()>;
    fn delete(&self, id: Uuid) -> Result<()>;
}

#[derive(Clone)]
pub struct SqliteSavedFilterRepository {
    db: Db,
}

impl SqliteSavedFilterRepository {
    pub fn new(db: Db) -> Self {
        Self { db }
    }
}

impl SavedFilterRepository for SqliteSavedFilterRepository {
    fn list(&self) -> Result<Vec<SavedFilter>> {
        let conn = self.db.conn();
        let mut stmt = conn.prepare(
            "SELECT id, name, definition, sort_order FROM saved_filters WHERE deleted_at IS NULL
             ORDER BY sort_order, name",
        )?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get::<_, String>(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|(id, name, definition, sort_order)| {
                Ok(SavedFilter {
                    id: parse_id(id)?,
                    name,
                    // A definition from a newer or broken format still lists, as "everything".
                    definition: serde_json::from_str(&definition).unwrap_or_default(),
                    sort_order,
                })
            })
            .collect()
    }

    fn create(&self, name: &str, definition: &FilterDefinition) -> Result<SavedFilter> {
        let name = clean_name(name)?;
        let definition = FilterDefinition { ids: None, ..definition.clone() };
        let json = serde_json::to_string(&definition).map_err(|e| DbError::Invalid(e.to_string()))?;
        let conn = self.db.conn();
        let sort_order: i64 = conn.query_row(
            "SELECT COALESCE(MAX(sort_order), 0) + 1 FROM saved_filters WHERE deleted_at IS NULL",
            [],
            |r| r.get(0),
        )?;
        let id = Uuid::new_v4();
        let ts = now();
        conn.execute(
            "INSERT INTO saved_filters (id, name, definition, sort_order, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            params![id.to_string(), name, json, sort_order, ts],
        )?;
        Ok(SavedFilter { id, name, definition, sort_order })
    }

    fn rename(&self, id: Uuid, name: &str) -> Result<()> {
        let name = clean_name(name)?;
        let n = self.db.conn().execute(
            "UPDATE saved_filters SET name = ?1, updated_at = ?2 WHERE id = ?3 AND deleted_at IS NULL",
            params![name, now(), id.to_string()],
        )?;
        if n == 0 {
            return Err(DbError::NotFound);
        }
        Ok(())
    }

    fn delete(&self, id: Uuid) -> Result<()> {
        let ts = now();
        let n = self.db.conn().execute(
            "UPDATE saved_filters SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
            params![ts, id.to_string()],
        )?;
        if n == 0 {
            return Err(DbError::NotFound);
        }
        Ok(())
    }
}
