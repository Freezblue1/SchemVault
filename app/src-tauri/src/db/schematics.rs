use base64::Engine;
use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::fields::{field_by_id, fields_for};
use super::values::{self, FieldValue, FieldValueEntry};
use super::filter::{self, FilterDefinition, QueryResult, Sort};
use super::search;
use super::{clean_name, now, parse_id, Db, DbError, Result};

/// Everything import knows about a new schematic; inserted in one transaction.
#[derive(Debug, Clone)]
pub struct NewSchematic {
    pub name: String,
    pub author: String,
    pub description: String,
    pub mc_data_version: i32,
    pub mc_version: String,
    pub litematic_version: i32,
    pub size: [i32; 3],
    pub region_count: u32,
    pub block_count: u64,
    pub original_filename: String,
    pub file_created_at: Option<String>,
    pub file_modified_at: Option<String>,
    pub sha256: String,
    pub size_bytes: u64,
    pub stored_path: String,
    pub materials: Vec<(String, u64)>,
    pub preview_png: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SchematicSummary {
    pub id: Uuid,
    pub name: String,
    pub author: String,
    pub mc_version: String,
    pub size: [i32; 3],
    pub block_count: u64,
    pub has_preview: bool,
    pub created_at: String,
    pub category_id: Option<Uuid>,
    pub category_name: Option<String>,
    pub favorite: bool,
    /// Values of the fields the query asked for; empty otherwise.
    pub field_values: Vec<FieldValueEntry>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Material {
    pub item_id: String,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SchematicDetail {
    pub id: Uuid,
    pub name: String,
    pub author: String,
    pub mc_version: String,
    pub size: [i32; 3],
    pub block_count: u64,
    pub has_preview: bool,
    pub created_at: String,
    pub updated_at: String,
    pub description: String,
    pub notes: String,
    pub source_url: String,
    pub favorite: bool,
    pub category_id: Option<Uuid>,
    pub category_name: Option<String>,
    pub litematic_version: i32,
    pub mc_data_version: i32,
    pub region_count: u32,
    pub original_filename: String,
    pub file_created_at: Option<String>,
    pub file_modified_at: Option<String>,
    pub sha256: String,
    pub materials: Vec<Material>,
    pub preview_png_base64: Option<String>,
    /// Values of the fields that apply to the current category, in field order.
    pub field_values: Vec<FieldValueEntry>,
}

/// The editable built-in fields of a schematic.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SchematicEdit {
    pub name: String,
    pub category_id: Option<Uuid>,
    pub description: String,
    pub author: String,
    pub source_url: String,
    pub notes: String,
    pub favorite: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HashMatch {
    pub schematic_id: Uuid,
    pub deleted: bool,
}

pub trait SchematicRepository: Send + Sync {
    fn insert_imported(&self, s: &NewSchematic) -> Result<Uuid>;
    /// Schematics matching a filter, sorted, each carrying the values of `include_fields`.
    fn query(&self, filter: &FilterDefinition, sort: &Sort, include_fields: &[Uuid]) -> Result<QueryResult>;
    /// The stored preview image, if the schematic has one and isn't deleted.
    fn preview_png(&self, id: Uuid) -> Result<Option<Vec<u8>>>;
    fn get(&self, id: Uuid) -> Result<Option<SchematicDetail>>;
    fn find_by_hash(&self, sha256: &str) -> Result<Option<HashMatch>>;
    fn soft_delete(&self, id: Uuid) -> Result<()>;
    /// Where the original file is kept, relative to the data folder; `None` once deleted.
    fn stored_path(&self, id: Uuid) -> Result<Option<String>>;
    /// Saves the editable built-in fields. Changing the category keeps the old category's values.
    fn update(&self, id: Uuid, edit: &SchematicEdit) -> Result<()>;
    /// Sets or clears (`None`, empty text or empty list) one field's value.
    fn set_field_value(&self, id: Uuid, field_id: Uuid, value: Option<&FieldValue>) -> Result<()>;
    fn set_favorite(&self, id: Uuid, favorite: bool) -> Result<()>;
}

#[derive(Clone)]
pub struct SqliteSchematicRepository {
    db: Db,
}

impl SqliteSchematicRepository {
    pub fn new(db: Db) -> Self {
        Self { db }
    }
}

const SUMMARY_COLS: &str =
    "id, name, author, mc_version, size_x, size_y, size_z, block_count, has_preview, created_at";

fn summary_from_row(r: &Row) -> rusqlite::Result<(String, SchematicSummary)> {
    Ok((
        r.get(0)?,
        SchematicSummary {
            id: Uuid::nil(),
            name: r.get(1)?,
            author: r.get(2)?,
            mc_version: r.get(3)?,
            size: [r.get(4)?, r.get(5)?, r.get(6)?],
            block_count: r.get::<_, i64>(7)? as u64,
            has_preview: r.get(8)?,
            created_at: r.get(9)?,
            category_id: None,
            category_name: None,
            favorite: false,
            field_values: Vec::new(),
        },
    ))
}

impl SchematicRepository for SqliteSchematicRepository {
    fn insert_imported(&self, s: &NewSchematic) -> Result<Uuid> {
        let id = Uuid::new_v4();
        let ts = now();
        let mut conn = self.db.conn();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO schematics (id, name, description, author, mc_data_version, mc_version,
                litematic_version, size_x, size_y, size_z, region_count, block_count, has_preview,
                original_filename, file_created_at, file_modified_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?17)",
            params![
                id.to_string(), s.name, s.description, s.author, s.mc_data_version, s.mc_version,
                s.litematic_version, s.size[0], s.size[1], s.size[2], s.region_count,
                s.block_count as i64, s.preview_png.is_some(), s.original_filename,
                s.file_created_at, s.file_modified_at, ts,
            ],
        )?;
        tx.execute(
            "INSERT INTO schematic_files (id, schematic_id, kind, sha256, size_bytes, stored_path, created_at, updated_at)
             VALUES (?1, ?2, 'original', ?3, ?4, ?5, ?6, ?6)",
            params![Uuid::new_v4().to_string(), id.to_string(), s.sha256, s.size_bytes as i64, s.stored_path, ts],
        )?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO materials (id, schematic_id, item_id, count, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            )?;
            for (item, count) in &s.materials {
                stmt.execute(params![Uuid::new_v4().to_string(), id.to_string(), item, *count as i64, ts])?;
            }
        }
        if let Some(png) = &s.preview_png {
            tx.execute(
                "INSERT INTO previews (id, schematic_id, png, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
                params![Uuid::new_v4().to_string(), id.to_string(), png, ts],
            )?;
        }
        search::rebuild(&tx, &id.to_string())?;
        tx.commit()?;
        Ok(id)
    }

    fn query(&self, filter: &FilterDefinition, sort: &Sort, include_fields: &[Uuid]) -> Result<QueryResult> {
        filter::run(&self.db.conn(), filter, sort, include_fields)
    }

    fn stored_path(&self, id: Uuid) -> Result<Option<String>> {
        Ok(self
            .db
            .conn()
            .query_row(
                "SELECT f.stored_path FROM schematic_files f JOIN schematics s ON s.id = f.schematic_id
                 WHERE f.schematic_id = ?1 AND f.kind = 'original' AND f.deleted_at IS NULL AND s.deleted_at IS NULL",
                [id.to_string()],
                |r| r.get(0),
            )
            .optional()?)
    }

    fn preview_png(&self, id: Uuid) -> Result<Option<Vec<u8>>> {
        Ok(self
            .db
            .conn()
            .query_row(
                "SELECT p.png FROM previews p JOIN schematics s ON s.id = p.schematic_id
                 WHERE p.schematic_id = ?1 AND p.deleted_at IS NULL AND s.deleted_at IS NULL LIMIT 1",
                [id.to_string()],
                |r| r.get(0),
            )
            .optional()?)
    }

    fn get(&self, id: Uuid) -> Result<Option<SchematicDetail>> {
        let conn = self.db.conn();
        let base = conn
            .query_row(
                &format!(
                    "SELECT {SUMMARY_COLS}, updated_at, description, notes, source_url, favorite,
                        category_id, litematic_version, mc_data_version, region_count,
                        original_filename, file_created_at, file_modified_at,
                        (SELECT name FROM categories c WHERE c.id = schematics.category_id AND c.deleted_at IS NULL)
                     FROM schematics WHERE id = ?1 AND deleted_at IS NULL"
                ),
                [id.to_string()],
                |r| {
                    let (_, s) = summary_from_row(r)?;
                    Ok(SchematicDetail {
                        id,
                        name: s.name,
                        author: s.author,
                        mc_version: s.mc_version,
                        size: s.size,
                        block_count: s.block_count,
                        has_preview: s.has_preview,
                        created_at: s.created_at,
                        updated_at: r.get(10)?,
                        description: r.get(11)?,
                        notes: r.get(12)?,
                        source_url: r.get(13)?,
                        favorite: r.get(14)?,
                        category_id: r
                            .get::<_, Option<String>>(15)?
                            .and_then(|c| Uuid::parse_str(&c).ok()),
                        category_name: r.get(22)?,
                        litematic_version: r.get(16)?,
                        mc_data_version: r.get(17)?,
                        region_count: r.get(18)?,
                        original_filename: r.get(19)?,
                        file_created_at: r.get(20)?,
                        file_modified_at: r.get(21)?,
                        sha256: String::new(),
                        materials: Vec::new(),
                        preview_png_base64: None,
                        field_values: Vec::new(),
                    })
                },
            )
            .optional()?;
        let Some(mut d) = base else { return Ok(None) };

        let key = id.to_string();
        d.sha256 = conn
            .query_row(
                "SELECT sha256 FROM schematic_files
                 WHERE schematic_id = ?1 AND kind = 'original' AND deleted_at IS NULL",
                [&key],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or_default();
        let mut stmt = conn.prepare(
            "SELECT item_id, count FROM materials WHERE schematic_id = ?1 AND deleted_at IS NULL
             ORDER BY count DESC, item_id",
        )?;
        d.materials = stmt
            .query_map([&key], |r| Ok(Material { item_id: r.get(0)?, count: r.get::<_, i64>(1)? as u64 }))?
            .collect::<rusqlite::Result<_>>()?;
        d.preview_png_base64 = conn
            .query_row(
                "SELECT png FROM previews WHERE schematic_id = ?1 AND deleted_at IS NULL",
                [&key],
                |r| r.get::<_, Vec<u8>>(0),
            )
            .optional()?
            .map(|png| base64::engine::general_purpose::STANDARD.encode(png));
        let fields = fields_for(&conn, d.category_id)?;
        d.field_values = values::read(&conn, &key, &fields)?;
        Ok(Some(d))
    }

    fn find_by_hash(&self, sha256: &str) -> Result<Option<HashMatch>> {
        let conn = self.db.conn();
        // Prefer a live match over a deleted one.
        let row: Option<(String, bool)> = conn
            .query_row(
                "SELECT f.schematic_id, (s.deleted_at IS NOT NULL OR f.deleted_at IS NOT NULL) AS gone
                 FROM schematic_files f JOIN schematics s ON s.id = f.schematic_id
                 WHERE f.sha256 = ?1 AND f.kind = 'original'
                 ORDER BY gone ASC, f.created_at DESC LIMIT 1",
                [sha256],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        row.map(|(id, deleted)| Ok(HashMatch { schematic_id: parse_id(id)?, deleted }))
            .transpose()
    }

    fn soft_delete(&self, id: Uuid) -> Result<()> {
        let ts = now();
        let mut conn = self.db.conn();
        let tx = conn.transaction()?;
        let key = id.to_string();
        tx.execute(
            "UPDATE schematics SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
            params![ts, key],
        )?;
        tx.execute("DELETE FROM search_text WHERE schematic_id = ?1", [&key])?;
        for table in ["schematic_files", "materials", "previews", "field_values", "protected_blocks"] {
            tx.execute(
                &format!("UPDATE {table} SET deleted_at = ?1, updated_at = ?1 WHERE schematic_id = ?2 AND deleted_at IS NULL"),
                params![ts, key],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    fn update(&self, id: Uuid, edit: &SchematicEdit) -> Result<()> {
        let name = clean_name(&edit.name)?;
        let conn = self.db.conn();
        if let Some(c) = edit.category_id {
            let live: bool = conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM categories WHERE id = ?1 AND deleted_at IS NULL)",
                [c.to_string()],
                |r| r.get(0),
            )?;
            if !live {
                return Err(DbError::Invalid("that category no longer exists".into()));
            }
        }
        let n = conn.execute(
            "UPDATE schematics SET name = ?1, category_id = ?2, description = ?3, author = ?4,
                source_url = ?5, notes = ?6, favorite = ?7, updated_at = ?8
             WHERE id = ?9 AND deleted_at IS NULL",
            params![
                name, edit.category_id.map(|c| c.to_string()), edit.description.trim(), edit.author.trim(),
                edit.source_url.trim(), edit.notes, edit.favorite, now(), id.to_string(),
            ],
        )?;
        if n == 0 {
            return Err(DbError::NotFound);
        }
        search::rebuild(&conn, &id.to_string())?;
        Ok(())
    }

    fn set_field_value(&self, id: Uuid, field_id: Uuid, value: Option<&FieldValue>) -> Result<()> {
        let ts = now();
        let key = id.to_string();
        let mut conn = self.db.conn();
        let tx = conn.transaction()?;
        let field = field_by_id(&tx, field_id)?.ok_or(DbError::NotFound)?;
        let n = tx.execute(
            "UPDATE schematics SET updated_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
            params![ts, key],
        )?;
        if n == 0 {
            return Err(DbError::NotFound);
        }
        values::write(&tx, &key, &field, value, &ts)?;
        search::rebuild(&tx, &key)?;
        tx.commit()?;
        Ok(())
    }

    fn set_favorite(&self, id: Uuid, favorite: bool) -> Result<()> {
        let n = self.db.conn().execute(
            "UPDATE schematics SET favorite = ?1, updated_at = ?2 WHERE id = ?3 AND deleted_at IS NULL",
            params![favorite, now(), id.to_string()],
        )?;
        if n == 0 {
            return Err(DbError::NotFound);
        }
        Ok(())
    }
}
