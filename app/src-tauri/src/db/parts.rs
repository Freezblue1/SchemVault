//! Parts of a schematic: each holds one file with its own size, version, materials and preview.
//! The `schematics` row keeps a summary of its parts (see [`refresh_summary`]).

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use uuid::Uuid;

use super::{parse_id, NewSchematic, Result};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    pub id: Uuid,
    pub name: String,
    pub sort_order: i64,
    pub mc_version: String,
    pub mc_data_version: i32,
    pub size: [i32; 3],
    pub block_count: u64,
    pub region_count: u32,
    pub original_filename: String,
}

pub(crate) const PART_COLS: &str = "p.id, p.name, p.sort_order, p.mc_version, p.mc_data_version, p.size_x, p.size_y,
    p.size_z, p.block_count, p.region_count, p.original_filename";

pub(crate) fn part_from_row(r: &rusqlite::Row) -> rusqlite::Result<(String, Part)> {
    Ok((
        r.get(0)?,
        Part {
            id: Uuid::nil(),
            name: r.get(1)?,
            sort_order: r.get(2)?,
            mc_version: r.get(3)?,
            mc_data_version: r.get(4)?,
            size: [r.get(5)?, r.get(6)?, r.get(7)?],
            block_count: r.get::<_, i64>(8)? as u64,
            region_count: r.get(9)?,
            original_filename: r.get(10)?,
        },
    ))
}

/// Live parts of a schematic, in order.
pub(crate) fn list(conn: &Connection, schematic_id: &str) -> Result<Vec<Part>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {PART_COLS} FROM schematic_parts p
         WHERE p.schematic_id = ?1 AND p.deleted_at IS NULL ORDER BY p.sort_order, p.created_at"
    ))?;
    let rows = stmt.query_map([schematic_id], part_from_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(id, mut p)| {
            p.id = parse_id(id)?;
            Ok(p)
        })
        .collect()
}

/// The schematic a live part belongs to, if both are live.
pub(crate) fn owner(conn: &Connection, part_id: Uuid) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT p.schematic_id FROM schematic_parts p JOIN schematics s ON s.id = p.schematic_id
             WHERE p.id = ?1 AND p.deleted_at IS NULL AND s.deleted_at IS NULL",
            [part_id.to_string()],
            |r| r.get(0),
        )
        .optional()?)
}

pub(crate) fn live_count(conn: &Connection, schematic_id: &str) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM schematic_parts WHERE schematic_id = ?1 AND deleted_at IS NULL",
        [schematic_id],
        |r| r.get(0),
    )?)
}

/// Inserts a part with its file, materials and preview.
pub(crate) fn insert(
    conn: &Connection,
    schematic_id: &str,
    part_id: &str,
    sort_order: i64,
    s: &NewSchematic,
    ts: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO schematic_parts (id, schematic_id, name, sort_order, mc_data_version, mc_version,
            litematic_version, size_x, size_y, size_z, region_count, block_count, original_filename,
            file_created_at, file_modified_at, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?16)",
        params![
            part_id, schematic_id, s.name, sort_order, s.mc_data_version, s.mc_version, s.litematic_version,
            s.size[0], s.size[1], s.size[2], s.region_count, s.block_count as i64, s.original_filename,
            s.file_created_at, s.file_modified_at, ts,
        ],
    )?;
    conn.execute(
        "INSERT INTO schematic_files (id, schematic_id, part_id, kind, sha256, size_bytes, stored_path, created_at, updated_at)
         VALUES (?1, ?2, ?3, 'original', ?4, ?5, ?6, ?7, ?7)",
        params![Uuid::new_v4().to_string(), schematic_id, part_id, s.sha256, s.size_bytes as i64, s.stored_path, ts],
    )?;
    let mut stmt = conn.prepare(
        "INSERT INTO materials (id, schematic_id, part_id, item_id, count, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
    )?;
    for (item, count) in &s.materials {
        stmt.execute(params![Uuid::new_v4().to_string(), schematic_id, part_id, item, *count as i64, ts])?;
    }
    if let Some(png) = &s.preview_png {
        conn.execute(
            "INSERT INTO previews (id, schematic_id, part_id, png, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            params![Uuid::new_v4().to_string(), schematic_id, part_id, png, ts],
        )?;
    }
    Ok(())
}

/// Moves parts (and their files, materials and previews) to another schematic, numbering them from `first_order`.
pub(crate) fn move_parts(conn: &Connection, part_ids: &[String], to: &str, first_order: i64, ts: &str) -> Result<()> {
    for (i, part) in part_ids.iter().enumerate() {
        conn.execute(
            "UPDATE schematic_parts SET schematic_id = ?1, sort_order = ?2, updated_at = ?3 WHERE id = ?4",
            params![to, first_order + i as i64, ts, part],
        )?;
        for table in ["schematic_files", "materials", "previews"] {
            conn.execute(
                &format!("UPDATE {table} SET schematic_id = ?1, updated_at = ?2 WHERE part_id = ?3"),
                params![to, ts, part],
            )?;
        }
    }
    Ok(())
}

/// Soft-deletes a part and its file, materials and preview.
pub(crate) fn soft_delete(conn: &Connection, part_id: &str, ts: &str) -> Result<()> {
    conn.execute(
        "UPDATE schematic_parts SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
        params![ts, part_id],
    )?;
    for table in ["schematic_files", "materials", "previews"] {
        conn.execute(
            &format!("UPDATE {table} SET deleted_at = ?1, updated_at = ?1 WHERE part_id = ?2 AND deleted_at IS NULL"),
            params![ts, part_id],
        )?;
    }
    Ok(())
}

/// Recomputes the schematic's summary from its live parts: size, version, file name and preview from the
/// first part; block and region counts summed.
pub(crate) fn refresh_summary(conn: &Connection, schematic_id: &str, ts: &str) -> Result<()> {
    conn.execute(
        "UPDATE schematics SET
            mc_data_version = f.mc_data_version, mc_version = f.mc_version, litematic_version = f.litematic_version,
            size_x = f.size_x, size_y = f.size_y, size_z = f.size_z, original_filename = f.original_filename,
            file_created_at = f.file_created_at, file_modified_at = f.file_modified_at,
            block_count = t.blocks, region_count = t.regions,
            has_preview = EXISTS (SELECT 1 FROM previews pv WHERE pv.part_id = f.id AND pv.deleted_at IS NULL),
            updated_at = ?2
         FROM (SELECT * FROM schematic_parts WHERE schematic_id = ?1 AND deleted_at IS NULL
               ORDER BY sort_order, created_at LIMIT 1) AS f,
              (SELECT SUM(block_count) AS blocks, SUM(region_count) AS regions FROM schematic_parts
               WHERE schematic_id = ?1 AND deleted_at IS NULL) AS t
         WHERE schematics.id = ?1",
        params![schematic_id, ts],
    )?;
    Ok(())
}

/// The id of the schematic's first live part.
pub(crate) fn first_id(conn: &Connection, schematic_id: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT id FROM schematic_parts WHERE schematic_id = ?1 AND deleted_at IS NULL
             ORDER BY sort_order, created_at LIMIT 1",
            [schematic_id],
            |r| r.get(0),
        )
        .optional()?)
}
