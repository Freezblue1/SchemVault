use std::collections::BTreeSet;

use rusqlite::params;
use uuid::Uuid;

use super::schemes::block_id;
use super::{now, Db, Result};

/// Blocks never recolored in one schematic ("Keep for this farm").
pub trait ProtectedBlockRepository: Send + Sync {
    /// Block ids (no namespace), sorted.
    fn list(&self, schematic_id: Uuid) -> Result<Vec<String>>;
    /// Makes the set exactly `blocks`: removed ids are soft-deleted, new ones added.
    fn set(&self, schematic_id: Uuid, blocks: &[String]) -> Result<()>;
}

#[derive(Clone)]
pub struct SqliteProtectedBlockRepository {
    db: Db,
}

impl SqliteProtectedBlockRepository {
    pub fn new(db: Db) -> Self {
        Self { db }
    }
}

impl ProtectedBlockRepository for SqliteProtectedBlockRepository {
    fn list(&self, schematic_id: Uuid) -> Result<Vec<String>> {
        let conn = self.db.conn();
        let mut stmt = conn.prepare(
            "SELECT block_id FROM protected_blocks WHERE schematic_id = ?1 AND deleted_at IS NULL ORDER BY block_id",
        )?;
        let rows = stmt.query_map([schematic_id.to_string()], |r| r.get(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    fn set(&self, schematic_id: Uuid, blocks: &[String]) -> Result<()> {
        let wanted: BTreeSet<String> = blocks.iter().map(|b| block_id(b)).collect::<Result<_>>()?;
        let current: BTreeSet<String> = self.list(schematic_id)?.into_iter().collect();
        let mut conn = self.db.conn();
        let tx = conn.transaction()?;
        let ts = now();
        let sid = schematic_id.to_string();
        for gone in current.difference(&wanted) {
            tx.execute(
                "UPDATE protected_blocks SET deleted_at = ?1, updated_at = ?1
                 WHERE schematic_id = ?2 AND block_id = ?3 AND deleted_at IS NULL",
                params![ts, sid, gone],
            )?;
        }
        for new in wanted.difference(&current) {
            tx.execute(
                "INSERT INTO protected_blocks (id, schematic_id, block_id, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
                params![Uuid::new_v4().to_string(), sid, new, ts],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}
