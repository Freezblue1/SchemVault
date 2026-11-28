//! Field values: one row per value in `field_values`, mapped to and from [`FieldValue`].

use std::collections::HashMap;

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::fields::{Field, FieldKind};
use super::{DbError, Result};
use crate::mcversion::range_bounds;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ItemRate {
    pub item_id: String,
    /// Items per hour; `None` when unknown.
    pub rate: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum FieldValue {
    Text(String),
    Number(f64),
    NumberRange { min: f64, max: f64 },
    Boolean(bool),
    SingleChoice(Uuid),
    Tags(Vec<Uuid>),
    ItemsWithRates(Vec<ItemRate>),
    VersionRange { from: String, to: Option<String> },
}

impl FieldValue {
    pub fn kind(&self) -> FieldKind {
        match self {
            FieldValue::Text(_) => FieldKind::Text,
            FieldValue::Number(_) => FieldKind::Number,
            FieldValue::NumberRange { .. } => FieldKind::NumberRange,
            FieldValue::Boolean(_) => FieldKind::Boolean,
            FieldValue::SingleChoice(_) => FieldKind::SingleChoice,
            FieldValue::Tags(_) => FieldKind::Tags,
            FieldValue::ItemsWithRates(_) => FieldKind::ItemsWithRates,
            FieldValue::VersionRange { .. } => FieldKind::VersionRange,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FieldValueEntry {
    pub field_id: Uuid,
    pub value: FieldValue,
}

/// Column values of one single-valued row.
#[derive(Default)]
struct Cols {
    text_value: Option<String>,
    text_max: Option<String>,
    num_value: Option<f64>,
    num_max: Option<f64>,
    option_id: Option<String>,
}

fn finite(n: f64) -> Result<f64> {
    if n.is_finite() {
        Ok(n)
    } else {
        Err(DbError::Invalid("numbers must be finite".into()))
    }
}

fn check_option(field: &Field, id: Uuid) -> Result<()> {
    if field.options.iter().any(|o| o.id == id) {
        Ok(())
    } else {
        Err(DbError::Invalid(format!("that option doesn't belong to {}", field.name)))
    }
}

/// Writes (or clears, with `None` or an empty text/list) the value of `field` for a schematic.
/// Single-valued kinds update their live row in place; tags and items are diffed row by row.
pub(crate) fn write(
    conn: &Connection,
    schematic_id: &str,
    field: &Field,
    value: Option<&FieldValue>,
    ts: &str,
) -> Result<()> {
    if let Some(v) = value
        && v.kind() != field.kind
    {
        return Err(DbError::Invalid(format!(
            "{} expects a {} value, not {}",
            field.name,
            field.kind.as_str(),
            v.kind().as_str()
        )));
    }
    let field_key = field.id.to_string();
    match value {
        Some(FieldValue::Tags(ids)) if !ids.is_empty() => {
            for id in ids {
                check_option(field, *id)?;
            }
            let live = live_rows(conn, schematic_id, &field_key, "option_id")?;
            for (row_id, opt) in &live {
                if !ids.iter().any(|i| Some(i.to_string()) == *opt) {
                    soft_delete_row(conn, row_id, ts)?;
                }
            }
            let mut seen = Vec::new();
            for id in ids {
                let key = id.to_string();
                if seen.contains(&key) || live.iter().any(|(_, o)| o.as_deref() == Some(key.as_str())) {
                    continue;
                }
                insert_row(conn, schematic_id, &field_key, &Cols { option_id: Some(key.clone()), ..Cols::default() }, None, ts)?;
                seen.push(key);
            }
            Ok(())
        }
        Some(FieldValue::ItemsWithRates(items)) if !items.is_empty() => {
            // Last entry wins for a repeated item.
            let mut wanted: Vec<(String, Option<f64>)> = Vec::new();
            for it in items {
                let id = it.item_id.trim().to_string();
                if id.is_empty() {
                    return Err(DbError::Invalid("an item id is required".into()));
                }
                let rate = it.rate.map(finite).transpose()?;
                wanted.retain(|(i, _)| *i != id);
                wanted.push((id, rate));
            }
            let live = live_rows(conn, schematic_id, &field_key, "item_id")?;
            for (row_id, item) in &live {
                match wanted.iter().find(|(i, _)| Some(i) == item.as_ref()) {
                    Some((_, rate)) => {
                        conn.execute(
                            "UPDATE field_values SET num_value = ?1, updated_at = ?2 WHERE id = ?3",
                            params![rate, ts, row_id],
                        )?;
                    }
                    None => soft_delete_row(conn, row_id, ts)?,
                }
            }
            for (id, rate) in &wanted {
                if live.iter().any(|(_, i)| i.as_ref() == Some(id)) {
                    continue;
                }
                insert_row(conn, schematic_id, &field_key, &Cols { num_value: *rate, ..Cols::default() }, Some(id), ts)?;
            }
            Ok(())
        }
        Some(FieldValue::Tags(_)) | Some(FieldValue::ItemsWithRates(_)) | None => clear(conn, schematic_id, &field_key, ts),
        Some(FieldValue::Text(t)) if t.trim().is_empty() => clear(conn, schematic_id, &field_key, ts),
        Some(single) => {
            let cols = match single {
                FieldValue::Text(t) => Cols { text_value: Some(t.trim().to_string()), ..Cols::default() },
                FieldValue::Number(n) => Cols { num_value: Some(finite(*n)?), ..Cols::default() },
                FieldValue::NumberRange { min, max } => {
                    let (a, b) = (finite(*min)?, finite(*max)?);
                    Cols { num_value: Some(a.min(b)), num_max: Some(a.max(b)), ..Cols::default() }
                }
                FieldValue::Boolean(b) => Cols { num_value: Some(if *b { 1.0 } else { 0.0 }), ..Cols::default() },
                FieldValue::SingleChoice(id) => {
                    check_option(field, *id)?;
                    Cols { option_id: Some(id.to_string()), ..Cols::default() }
                }
                FieldValue::VersionRange { from, to } => {
                    let (lo, hi) = range_bounds(from, to.as_deref())
                        .ok_or_else(|| DbError::Invalid("that version range isn't valid".into()))?;
                    Cols {
                        text_value: Some(from.clone()),
                        text_max: to.clone(),
                        num_value: Some(lo as f64),
                        num_max: hi.map(|h| h as f64),
                        option_id: None,
                    }
                }
                FieldValue::Tags(_) | FieldValue::ItemsWithRates(_) => unreachable!("handled above"),
            };
            let live = live_rows(conn, schematic_id, &field_key, "id")?;
            match live.split_first() {
                Some(((row_id, _), extra)) => {
                    conn.execute(
                        "UPDATE field_values SET text_value = ?1, text_max = ?2, num_value = ?3, num_max = ?4,
                            option_id = ?5, item_id = NULL, updated_at = ?6 WHERE id = ?7",
                        params![cols.text_value, cols.text_max, cols.num_value, cols.num_max, cols.option_id, ts, row_id],
                    )?;
                    for (row_id, _) in extra {
                        soft_delete_row(conn, row_id, ts)?;
                    }
                }
                None => insert_row(conn, schematic_id, &field_key, &cols, None, ts)?,
            }
            Ok(())
        }
    }
}

/// (row id, value of `col`) for the live rows of one schematic's field, oldest first.
fn live_rows(conn: &Connection, schematic_id: &str, field_id: &str, col: &str) -> Result<Vec<(String, Option<String>)>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT id, {col} FROM field_values
         WHERE schematic_id = ?1 AND field_id = ?2 AND deleted_at IS NULL ORDER BY rowid"
    ))?;
    let rows = stmt
        .query_map([schematic_id, field_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

fn insert_row(conn: &Connection, schematic_id: &str, field_id: &str, c: &Cols, item_id: Option<&String>, ts: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO field_values (id, schematic_id, field_id, text_value, text_max, num_value, num_max,
            option_id, item_id, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
        params![
            Uuid::new_v4().to_string(), schematic_id, field_id, c.text_value, c.text_max, c.num_value,
            c.num_max, c.option_id, item_id, ts,
        ],
    )?;
    Ok(())
}

fn soft_delete_row(conn: &Connection, row_id: &str, ts: &str) -> Result<()> {
    conn.execute("UPDATE field_values SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2", params![ts, row_id])?;
    Ok(())
}

fn clear(conn: &Connection, schematic_id: &str, field_id: &str, ts: &str) -> Result<()> {
    conn.execute(
        "UPDATE field_values SET deleted_at = ?1, updated_at = ?1
         WHERE schematic_id = ?2 AND field_id = ?3 AND deleted_at IS NULL",
        params![ts, schematic_id, field_id],
    )?;
    Ok(())
}

struct Row {
    field_id: String,
    text_value: Option<String>,
    text_max: Option<String>,
    num_value: Option<f64>,
    num_max: Option<f64>,
    option_id: Option<String>,
    item_id: Option<String>,
}

const ROW_COLS: &str = "field_id, text_value, text_max, num_value, num_max, option_id, item_id";

/// Maps columns `offset..offset + 7` (in `ROW_COLS` order) to a `Row`.
fn row_at(r: &rusqlite::Row, offset: usize) -> rusqlite::Result<Row> {
    Ok(Row {
        field_id: r.get(offset)?,
        text_value: r.get(offset + 1)?,
        text_max: r.get(offset + 2)?,
        num_value: r.get(offset + 3)?,
        num_max: r.get(offset + 4)?,
        option_id: r.get(offset + 5)?,
        item_id: r.get(offset + 6)?,
    })
}

/// Values of `fields` (in their order) for one schematic. Values of other fields stay hidden.
pub(crate) fn read(conn: &Connection, schematic_id: &str, fields: &[Field]) -> Result<Vec<FieldValueEntry>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {ROW_COLS} FROM field_values WHERE schematic_id = ?1 AND deleted_at IS NULL ORDER BY rowid"
    ))?;
    let rows = stmt.query_map([schematic_id], |r| row_at(r, 0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let mut by_field: HashMap<String, Vec<Row>> = HashMap::new();
    for row in rows {
        by_field.entry(row.field_id.clone()).or_default().push(row);
    }
    Ok(entries(&by_field, fields))
}

/// Values of `fields` for many schematics at once, keyed by schematic id. Schematics without any
/// value are left out. Fetches by field rather than by schematic so the parameter count stays
/// small however many schematics there are.
pub(crate) fn read_many(
    conn: &Connection,
    schematic_ids: &[String],
    fields: &[Field],
) -> Result<HashMap<String, Vec<FieldValueEntry>>> {
    if fields.is_empty() || schematic_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let wanted: std::collections::HashSet<&str> = schematic_ids.iter().map(String::as_str).collect();
    let field_ids: Vec<String> = fields.iter().map(|f| f.id.to_string()).collect();
    let mut stmt = conn.prepare(&format!(
        "SELECT schematic_id, {ROW_COLS} FROM field_values
         WHERE deleted_at IS NULL AND field_id IN ({}) ORDER BY rowid",
        vec!["?"; field_ids.len()].join(", ")
    ))?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(field_ids.iter()), |r| Ok((r.get::<_, String>(0)?, row_at(r, 1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut by_schematic: HashMap<String, HashMap<String, Vec<Row>>> = HashMap::new();
    for (schematic_id, row) in rows {
        if wanted.contains(schematic_id.as_str()) {
            by_schematic.entry(schematic_id).or_default().entry(row.field_id.clone()).or_default().push(row);
        }
    }
    Ok(by_schematic
        .into_iter()
        .map(|(id, by_field)| (id, entries(&by_field, fields)))
        .filter(|(_, e)| !e.is_empty())
        .collect())
}

/// Turns one schematic's rows, grouped by field id, into values for `fields` (in their order).
fn entries(by_field: &HashMap<String, Vec<Row>>, fields: &[Field]) -> Vec<FieldValueEntry> {
    let mut out = Vec::new();
    for field in fields {
        let Some(rows) = by_field.get(&field.id.to_string()) else { continue };
        let first = &rows[0];
        let value = match field.kind {
            FieldKind::Text => first.text_value.clone().map(FieldValue::Text),
            FieldKind::Number => first.num_value.map(FieldValue::Number),
            FieldKind::NumberRange => match (first.num_value, first.num_max) {
                (Some(min), Some(max)) => Some(FieldValue::NumberRange { min, max }),
                _ => None,
            },
            FieldKind::Boolean => first.num_value.map(|n| FieldValue::Boolean(n != 0.0)),
            FieldKind::SingleChoice => first
                .option_id
                .as_ref()
                .and_then(|o| field.options.iter().find(|opt| opt.id.to_string() == *o))
                .map(|o| FieldValue::SingleChoice(o.id)),
            FieldKind::Tags => {
                // In the field's option order; options deleted since are dropped.
                let picked: Vec<Uuid> = field
                    .options
                    .iter()
                    .filter(|o| rows.iter().any(|r| r.option_id.as_deref() == Some(o.id.to_string().as_str())))
                    .map(|o| o.id)
                    .collect();
                (!picked.is_empty()).then_some(FieldValue::Tags(picked))
            }
            FieldKind::ItemsWithRates => {
                let items: Vec<ItemRate> = rows
                    .iter()
                    .filter_map(|r| r.item_id.clone().map(|item_id| ItemRate { item_id, rate: r.num_value }))
                    .collect();
                (!items.is_empty()).then_some(FieldValue::ItemsWithRates(items))
            }
            FieldKind::VersionRange => first
                .text_value
                .clone()
                .map(|from| FieldValue::VersionRange { from, to: first.text_max.clone() }),
        };
        if let Some(value) = value {
            out.push(FieldValueEntry { field_id: field.id, value });
        }
    }
    out
}
