//! Custom fields and their options. The pre-made Farm/Building/Tree fields are ordinary rows.

use rusqlite::{params, params_from_iter, Connection};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{clean_name, now, parse_id, search, Db, DbError, Result};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    Text,
    Number,
    NumberRange,
    Boolean,
    SingleChoice,
    Tags,
    ItemsWithRates,
    VersionRange,
}

impl FieldKind {
    pub fn as_str(self) -> &'static str {
        match self {
            FieldKind::Text => "text",
            FieldKind::Number => "number",
            FieldKind::NumberRange => "number_range",
            FieldKind::Boolean => "boolean",
            FieldKind::SingleChoice => "single_choice",
            FieldKind::Tags => "tags",
            FieldKind::ItemsWithRates => "items_with_rates",
            FieldKind::VersionRange => "version_range",
        }
    }

    pub fn parse(s: &str) -> Option<FieldKind> {
        Some(match s {
            "text" => FieldKind::Text,
            "number" => FieldKind::Number,
            "number_range" => FieldKind::NumberRange,
            "boolean" => FieldKind::Boolean,
            "single_choice" => FieldKind::SingleChoice,
            "tags" => FieldKind::Tags,
            "items_with_rates" => FieldKind::ItemsWithRates,
            "version_range" => FieldKind::VersionRange,
            _ => return None,
        })
    }

    pub fn has_options(self) -> bool {
        matches!(self, FieldKind::SingleChoice | FieldKind::Tags)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FieldOption {
    pub id: Uuid,
    pub label: String,
    pub color: Option<String>,
    pub icon_item: Option<String>,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    pub id: Uuid,
    /// `None` = applies to all categories.
    pub category_id: Option<Uuid>,
    pub name: String,
    pub kind: FieldKind,
    pub sort_order: i64,
    pub config: serde_json::Value,
    pub options: Vec<FieldOption>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NewField {
    pub category_id: Option<Uuid>,
    pub name: String,
    pub kind: FieldKind,
    #[serde(default = "empty_config")]
    pub config: serde_json::Value,
}

fn empty_config() -> serde_json::Value {
    serde_json::json!({})
}

pub trait FieldRepository: Send + Sync {
    /// That category's fields, then the all-category fields. `None` → all-category fields only.
    fn list_for(&self, category: Option<Uuid>) -> Result<Vec<Field>>;
    /// Every live field: categories in display order, then the all-category fields.
    fn list_all(&self) -> Result<Vec<Field>>;
    fn get(&self, id: Uuid) -> Result<Option<Field>>;
    fn create(&self, field: &NewField) -> Result<Field>;
    fn rename(&self, id: Uuid, name: &str) -> Result<()>;
    fn update_config(&self, id: Uuid, config: serde_json::Value) -> Result<()>;
    fn reorder(&self, ids: &[Uuid]) -> Result<()>;
    fn delete(&self, id: Uuid) -> Result<()>;
    /// Adds an option, or returns the live option whose label matches case-insensitively.
    fn add_option(&self, field_id: Uuid, label: &str, color: Option<&str>, icon_item: Option<&str>)
        -> Result<FieldOption>;
    fn update_option(&self, id: Uuid, label: &str, color: Option<&str>, icon_item: Option<&str>) -> Result<()>;
    fn reorder_options(&self, field_id: Uuid, ids: &[Uuid]) -> Result<()>;
    fn delete_option(&self, id: Uuid) -> Result<()>;
}

#[derive(Clone)]
pub struct SqliteFieldRepository {
    db: Db,
}

impl SqliteFieldRepository {
    pub fn new(db: Db) -> Self {
        Self { db }
    }
}

const FIELD_COLS: &str = "f.id, f.category_id, f.name, f.kind, f.sort_order, f.config";

/// Loads fields matching `where_sql` (over alias `f`), in the given order, with their options.
pub(crate) fn load_fields(
    conn: &Connection,
    where_order_sql: &str,
    args: &[&dyn rusqlite::ToSql],
) -> Result<Vec<Field>> {
    let mut stmt = conn.prepare(&format!("SELECT {FIELD_COLS} FROM fields f {where_order_sql}"))?;
    let rows = stmt
        .query_map(args, |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, String>(5)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut fields = Vec::with_capacity(rows.len());
    for (id, category_id, name, kind, sort_order, config) in rows {
        fields.push(Field {
            id: parse_id(id)?,
            category_id: category_id.map(parse_id).transpose()?,
            name,
            kind: FieldKind::parse(&kind).ok_or_else(|| DbError::Invalid(format!("unknown field kind {kind}")))?,
            sort_order,
            config: serde_json::from_str(&config).unwrap_or_else(|_| empty_config()),
            options: Vec::new(),
        });
    }
    if fields.is_empty() {
        return Ok(fields);
    }
    let placeholders = vec!["?"; fields.len()].join(", ");
    let mut stmt = conn.prepare(&format!(
        "SELECT field_id, id, label, color, icon_item, sort_order FROM field_options
         WHERE deleted_at IS NULL AND field_id IN ({placeholders}) ORDER BY sort_order, label"
    ))?;
    let keys: Vec<String> = fields.iter().map(|f| f.id.to_string()).collect();
    let opts = stmt
        .query_map(params_from_iter(keys.iter()), |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, i64>(5)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (field_id, id, label, color, icon_item, sort_order) in opts {
        let field_id = parse_id(field_id)?;
        if let Some(f) = fields.iter_mut().find(|f| f.id == field_id) {
            f.options.push(FieldOption { id: parse_id(id)?, label, color, icon_item, sort_order });
        }
    }
    Ok(fields)
}

/// That category's live fields, then the all-category ones. `None` → all-category fields only.
pub(crate) fn fields_for(conn: &Connection, category: Option<Uuid>) -> Result<Vec<Field>> {
    match category {
        Some(c) => {
            let key = c.to_string();
            load_fields(
                conn,
                "WHERE f.deleted_at IS NULL AND (f.category_id = ?1 OR f.category_id IS NULL)
                 ORDER BY f.category_id IS NULL, f.sort_order, f.name",
                &[&key],
            )
        }
        None => load_fields(
            conn,
            "WHERE f.deleted_at IS NULL AND f.category_id IS NULL ORDER BY f.sort_order, f.name",
            &[],
        ),
    }
}

/// A live field by id.
pub(crate) fn field_by_id(conn: &Connection, id: Uuid) -> Result<Option<Field>> {
    let key = id.to_string();
    Ok(load_fields(conn, "WHERE f.id = ?1 AND f.deleted_at IS NULL", &[&key])?.into_iter().next())
}

fn normalize_label(s: &str) -> String {
    s.trim().to_lowercase()
}

fn require_updated(n: usize) -> Result<()> {
    if n == 0 {
        Err(DbError::NotFound)
    } else {
        Ok(())
    }
}

impl SqliteFieldRepository {
    fn get_with(conn: &Connection, id: Uuid) -> Result<Option<Field>> {
        field_by_id(conn, id)
    }
}

impl FieldRepository for SqliteFieldRepository {
    fn list_for(&self, category: Option<Uuid>) -> Result<Vec<Field>> {
        fields_for(&self.db.conn(), category)
    }

    fn list_all(&self) -> Result<Vec<Field>> {
        let conn = self.db.conn();
        load_fields(
            &conn,
            "LEFT JOIN categories c ON c.id = f.category_id
             WHERE f.deleted_at IS NULL AND (f.category_id IS NULL OR c.deleted_at IS NULL)
             ORDER BY f.category_id IS NULL, c.sort_order, f.sort_order, f.name",
            &[],
        )
    }

    fn get(&self, id: Uuid) -> Result<Option<Field>> {
        Self::get_with(&self.db.conn(), id)
    }

    fn create(&self, field: &NewField) -> Result<Field> {
        let name = clean_name(&field.name)?;
        let conn = self.db.conn();
        let category = field.category_id.map(|c| c.to_string());
        let sort_order: i64 = conn.query_row(
            "SELECT COALESCE(MAX(sort_order), 0) + 1 FROM fields WHERE deleted_at IS NULL AND category_id IS ?1",
            [&category],
            |r| r.get(0),
        )?;
        let id = Uuid::new_v4();
        let ts = now();
        conn.execute(
            "INSERT INTO fields (id, category_id, name, kind, sort_order, config, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![id.to_string(), category, name, field.kind.as_str(), sort_order, field.config.to_string(), ts],
        )?;
        Self::get_with(&conn, id)?.ok_or(DbError::NotFound)
    }

    fn rename(&self, id: Uuid, name: &str) -> Result<()> {
        let name = clean_name(name)?;
        require_updated(self.db.conn().execute(
            "UPDATE fields SET name = ?1, updated_at = ?2 WHERE id = ?3 AND deleted_at IS NULL",
            params![name, now(), id.to_string()],
        )?)
    }

    fn update_config(&self, id: Uuid, config: serde_json::Value) -> Result<()> {
        require_updated(self.db.conn().execute(
            "UPDATE fields SET config = ?1, updated_at = ?2 WHERE id = ?3 AND deleted_at IS NULL",
            params![config.to_string(), now(), id.to_string()],
        )?)
    }

    fn reorder(&self, ids: &[Uuid]) -> Result<()> {
        let ts = now();
        let mut conn = self.db.conn();
        let tx = conn.transaction()?;
        for (i, id) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE fields SET sort_order = ?1, updated_at = ?2 WHERE id = ?3 AND deleted_at IS NULL",
                params![i as i64 + 1, ts, id.to_string()],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    fn delete(&self, id: Uuid) -> Result<()> {
        let ts = now();
        let key = id.to_string();
        let conn = self.db.conn();
        require_updated(conn.execute(
            "UPDATE fields SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
            params![ts, key],
        )?)?;
        search::rebuild_where(
            &conn,
            "SELECT DISTINCT schematic_id FROM field_values WHERE field_id = ?1 AND deleted_at IS NULL",
            &key,
        )
    }

    fn add_option(
        &self,
        field_id: Uuid,
        label: &str,
        color: Option<&str>,
        icon_item: Option<&str>,
    ) -> Result<FieldOption> {
        let label = clean_name(label)?;
        let conn = self.db.conn();
        let field = Self::get_with(&conn, field_id)?.ok_or(DbError::NotFound)?;
        if !field.kind.has_options() {
            return Err(DbError::Invalid(format!("{} has no options", field.name)));
        }
        let wanted = normalize_label(&label);
        if let Some(existing) = field.options.iter().find(|o| normalize_label(&o.label) == wanted) {
            return Ok(existing.clone());
        }
        let sort_order = field.options.iter().map(|o| o.sort_order).max().unwrap_or(0) + 1;
        let id = Uuid::new_v4();
        let ts = now();
        conn.execute(
            "INSERT INTO field_options (id, field_id, label, color, icon_item, sort_order, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![id.to_string(), field_id.to_string(), label, color, icon_item, sort_order, ts],
        )?;
        Ok(FieldOption {
            id,
            label,
            color: color.map(String::from),
            icon_item: icon_item.map(String::from),
            sort_order,
        })
    }

    fn update_option(&self, id: Uuid, label: &str, color: Option<&str>, icon_item: Option<&str>) -> Result<()> {
        let label = clean_name(label)?;
        let key = id.to_string();
        let conn = self.db.conn();
        require_updated(conn.execute(
            "UPDATE field_options SET label = ?1, color = ?2, icon_item = ?3, updated_at = ?4
             WHERE id = ?5 AND deleted_at IS NULL",
            params![label, color, icon_item, now(), key],
        )?)?;
        search::rebuild_where(&conn, "SELECT DISTINCT schematic_id FROM field_values WHERE option_id = ?1 AND deleted_at IS NULL", &key)
    }

    fn reorder_options(&self, field_id: Uuid, ids: &[Uuid]) -> Result<()> {
        let ts = now();
        let mut conn = self.db.conn();
        let tx = conn.transaction()?;
        for (i, id) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE field_options SET sort_order = ?1, updated_at = ?2
                 WHERE id = ?3 AND field_id = ?4 AND deleted_at IS NULL",
                params![i as i64 + 1, ts, id.to_string(), field_id.to_string()],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    fn delete_option(&self, id: Uuid) -> Result<()> {
        let ts = now();
        let key = id.to_string();
        let conn = self.db.conn();
        require_updated(conn.execute(
            "UPDATE field_options SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
            params![ts, key],
        )?)?;
        search::rebuild_where(&conn, "SELECT DISTINCT schematic_id FROM field_values WHERE option_id = ?1 AND deleted_at IS NULL", &key)
    }
}
