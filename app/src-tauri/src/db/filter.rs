//! Filter definitions and their compilation into one SQL query.
//!
//! A definition is plain data (it's what saved filters store). Conditions are ANDed; the options
//! ticked inside one condition are ORed. Conditions that refer to a deleted field, or only to
//! deleted options, are dropped and reported back rather than failing the query.

use rusqlite::types::Value;
use rusqlite::{params_from_iter, Connection};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use uuid::Uuid;

use super::fields::{load_fields, Field, FieldKind};
use super::values;
use super::schematics::SchematicSummary;
use super::{parse_id, search, Result};
use crate::mcversion::{data_version_of, range_bounds};

/// Which category to show.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum CategoryFilter {
    /// Every schematic. JSON `null`.
    #[default]
    All,
    /// Schematics without a category. JSON `"none"`.
    None,
    /// JSON: the category's UUID.
    Id(Uuid),
}

impl Serialize for CategoryFilter {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        match self {
            CategoryFilter::All => s.serialize_none(),
            CategoryFilter::None => s.serialize_str("none"),
            CategoryFilter::Id(id) => s.serialize_str(&id.to_string()),
        }
    }
}

impl<'de> Deserialize<'de> for CategoryFilter {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        Ok(match Option::<String>::deserialize(d)? {
            None => CategoryFilter::All,
            Some(s) if s == "none" => CategoryFilter::None,
            Some(s) => CategoryFilter::Id(Uuid::parse_str(&s).map_err(serde::de::Error::custom)?),
        })
    }
}

/// Inclusive bounds; either end may be open. A backwards range is swapped.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Range {
    pub min: Option<f64>,
    pub max: Option<f64>,
}

impl Range {
    fn ordered(self) -> (Option<f64>, Option<f64>) {
        match (self.min, self.max) {
            (Some(a), Some(b)) if a > b => (Some(b), Some(a)),
            other => other,
        }
    }

    fn is_empty(self) -> bool {
        self.min.is_none() && self.max.is_none()
    }
}

/// A span of Minecraft versions by label; either end may be open.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VersionSpan {
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Builtins {
    pub favorite: Option<bool>,
    pub size_x: Range,
    pub size_y: Range,
    pub size_z: Range,
    pub block_count: Range,
    /// The version the file was saved in.
    pub made_in: Option<VersionSpan>,
}

/// One filter on a field. Which operands apply depends on the field's kind.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Condition {
    pub field_id: Uuid,
    /// Text: contains.
    pub text: Option<String>,
    /// Number: inside; number range: overlaps.
    pub range: Option<Range>,
    pub boolean: Option<bool>,
    /// Single choice / tags: any of these.
    pub options: Vec<Uuid>,
    /// Items with rates: any of these item ids.
    pub items: Vec<String>,
    /// Items with rates: minimum items per hour for the picked items (or any item if none picked).
    pub min_rate: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FilterDefinition {
    pub category: CategoryFilter,
    pub search: String,
    /// A release label; matches schematics whose supported range contains it.
    pub compatible_with: Option<String>,
    pub builtins: Builtins,
    pub conditions: Vec<Condition>,
    /// Restricts to these schematics ("Review the new schematics"). Never saved.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SortKey {
    Name,
    Category,
    Author,
    McVersion,
    Volume,
    BlockCount,
    #[default]
    CreatedAt,
    Field(Uuid),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Sort {
    pub key: SortKey,
    pub desc: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryResult {
    pub items: Vec<SchematicSummary>,
    /// Fields of conditions that were ignored because the field or its options were deleted.
    pub dropped_conditions: Vec<Uuid>,
}

/// Collects SQL fragments and their positional parameters in order.
#[derive(Default)]
struct Sql {
    wheres: Vec<String>,
    args: Vec<Value>,
}

impl Sql {
    fn push(&mut self, clause: impl Into<String>, args: impl IntoIterator<Item = Value>) {
        self.wheres.push(clause.into());
        self.args.extend(args);
    }

    fn range(&mut self, expr: &str, r: Range) {
        let (min, max) = r.ordered();
        if let Some(min) = min {
            self.push(format!("{expr} >= ?"), [Value::Real(min)]);
        }
        if let Some(max) = max {
            self.push(format!("{expr} <= ?"), [Value::Real(max)]);
        }
    }
}

fn text(s: impl Into<String>) -> Value {
    Value::Text(s.into())
}

fn placeholders(n: usize) -> String {
    vec!["?"; n].join(", ")
}

fn like_pattern(s: &str) -> String {
    format!("%{}%", s.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"))
}

/// `EXISTS` over the schematic's live values of one field, with an extra predicate on `fv`.
fn exists(predicate: &str) -> String {
    format!(
        "EXISTS (SELECT 1 FROM field_values fv WHERE fv.schematic_id = s.id AND fv.field_id = ?
         AND fv.deleted_at IS NULL AND {predicate})"
    )
}

/// Adds one condition. Returns false when it had to be dropped (dead options only).
fn add_condition(sql: &mut Sql, c: &Condition, field: &Field) -> bool {
    let fid = text(field.id.to_string());
    match field.kind {
        FieldKind::Text => {
            if let Some(t) = c.text.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
                sql.push(exists("fv.text_value LIKE ? ESCAPE '\\'"), [fid, text(like_pattern(t))]);
            }
        }
        FieldKind::Number => {
            if let Some(r) = c.range.filter(|r| !r.is_empty()) {
                let (min, max) = r.ordered();
                sql.push(
                    exists("(? IS NULL OR fv.num_value >= ?) AND (? IS NULL OR fv.num_value <= ?)"),
                    [fid, opt_real(min), opt_real(min), opt_real(max), opt_real(max)],
                );
            }
        }
        FieldKind::NumberRange => {
            if let Some(r) = c.range.filter(|r| !r.is_empty()) {
                let (min, max) = r.ordered();
                sql.push(
                    exists("(? IS NULL OR fv.num_max >= ?) AND (? IS NULL OR fv.num_value <= ?)"),
                    [fid, opt_real(min), opt_real(min), opt_real(max), opt_real(max)],
                );
            }
        }
        FieldKind::Boolean => {
            if let Some(b) = c.boolean {
                sql.push(exists("fv.num_value = ?"), [fid, Value::Real(if b { 1.0 } else { 0.0 })]);
            }
        }
        FieldKind::SingleChoice | FieldKind::Tags => {
            if c.options.is_empty() {
                return true;
            }
            let live: Vec<Value> = c
                .options
                .iter()
                .filter(|o| field.options.iter().any(|fo| fo.id == **o))
                .map(|o| text(o.to_string()))
                .collect();
            if live.is_empty() {
                return false;
            }
            let pred = format!("fv.option_id IN ({})", placeholders(live.len()));
            sql.push(exists(&pred), std::iter::once(fid).chain(live));
        }
        FieldKind::ItemsWithRates => {
            let items: Vec<Value> = c.items.iter().map(|i| i.trim()).filter(|i| !i.is_empty()).map(text).collect();
            if items.is_empty() && c.min_rate.is_none() {
                return true;
            }
            let mut pred = String::from("fv.item_id IS NOT NULL");
            let mut args = vec![fid];
            if !items.is_empty() {
                pred.push_str(&format!(" AND fv.item_id IN ({})", placeholders(items.len())));
                args.extend(items);
            }
            if let Some(rate) = c.min_rate {
                pred.push_str(" AND fv.num_value >= ?");
                args.push(Value::Real(rate));
            }
            sql.push(exists(&pred), args);
        }
        // Covered by "compatible with", which knows which version field belongs to which category.
        FieldKind::VersionRange => {}
    }
    true
}

fn opt_real(v: Option<f64>) -> Value {
    v.map(Value::Real).unwrap_or(Value::Null)
}

/// The first live version-range field for the schematic's category (own fields before
/// all-category ones).
const VERSION_FIELD: &str = "(SELECT f.id FROM fields f WHERE f.deleted_at IS NULL AND f.kind = 'version_range'
      AND (f.category_id = s.category_id OR f.category_id IS NULL)
    ORDER BY f.category_id IS NULL, f.sort_order LIMIT 1)";

/// SQL expression for the sort value of a field (`?` = field id), by kind.
fn field_sort_expr(kind: FieldKind) -> &'static str {
    match kind {
        FieldKind::Number | FieldKind::Boolean | FieldKind::NumberRange | FieldKind::VersionRange => {
            "(SELECT fv.num_value FROM field_values fv WHERE fv.schematic_id = s.id AND fv.field_id = ?
              AND fv.deleted_at IS NULL LIMIT 1)"
        }
        FieldKind::Text => {
            "(SELECT lower(fv.text_value) FROM field_values fv WHERE fv.schematic_id = s.id AND fv.field_id = ?
              AND fv.deleted_at IS NULL LIMIT 1)"
        }
        FieldKind::SingleChoice | FieldKind::Tags => {
            "(SELECT MIN(lower(o.label)) FROM field_values fv
              JOIN field_options o ON o.id = fv.option_id AND o.deleted_at IS NULL
              WHERE fv.schematic_id = s.id AND fv.field_id = ? AND fv.deleted_at IS NULL)"
        }
        FieldKind::ItemsWithRates => {
            "(SELECT MAX(fv.num_value) FROM field_values fv WHERE fv.schematic_id = s.id AND fv.field_id = ?
              AND fv.deleted_at IS NULL)"
        }
    }
}

/// Runs a definition. `include_fields` names fields whose values each summary should carry
/// (deleted or unknown ids are skipped).
pub(crate) fn run(conn: &Connection, f: &FilterDefinition, sort: &Sort, include_fields: &[Uuid]) -> Result<QueryResult> {
    // Look up every field the definition or the sort refers to.
    let mut ids: Vec<String> = f.conditions.iter().map(|c| c.field_id.to_string()).collect();
    if let SortKey::Field(id) = sort.key {
        ids.push(id.to_string());
    }
    let fields = if ids.is_empty() {
        Vec::new()
    } else {
        let refs: Vec<&dyn rusqlite::ToSql> = ids.iter().map(|s| s as &dyn rusqlite::ToSql).collect();
        load_fields(
            conn,
            &format!("WHERE f.deleted_at IS NULL AND f.id IN ({})", placeholders(ids.len())),
            &refs,
        )?
    };

    // Sort value goes in the SELECT list so ORDER BY can refer to it once.
    let mut select_args: Vec<Value> = Vec::new();
    let sort_expr = match sort.key {
        SortKey::Name => "lower(s.name)".to_string(),
        SortKey::Category => "lower(c.name)".to_string(),
        SortKey::Author => "NULLIF(lower(s.author), '')".to_string(),
        SortKey::McVersion => "NULLIF(s.mc_data_version, 0)".to_string(),
        SortKey::Volume => "(abs(s.size_x) * abs(s.size_y) * abs(s.size_z))".to_string(),
        SortKey::BlockCount => "s.block_count".to_string(),
        SortKey::CreatedAt => "s.created_at".to_string(),
        SortKey::Field(id) => match fields.iter().find(|fl| fl.id == id) {
            Some(field) => {
                select_args.push(text(id.to_string()));
                field_sort_expr(field.kind).to_string()
            }
            None => "s.created_at".to_string(),
        },
    };

    let mut sql = Sql::default();
    sql.push("s.deleted_at IS NULL", []);
    match &f.category {
        CategoryFilter::All => {}
        CategoryFilter::None => sql.push("c.id IS NULL", []),
        CategoryFilter::Id(id) => sql.push("s.category_id = ?", [text(id.to_string())]),
    }
    if let Some((clause, args)) = search::where_clause(&f.search) {
        sql.push(clause, args.into_iter().map(Value::Text));
    }

    let b = &f.builtins;
    if let Some(fav) = b.favorite {
        sql.push("s.favorite = ?", [Value::Integer(fav as i64)]);
    }
    sql.range("abs(s.size_x)", b.size_x);
    sql.range("abs(s.size_y)", b.size_y);
    sql.range("abs(s.size_z)", b.size_z);
    sql.range("s.block_count", b.block_count);
    if let Some(span) = &b.made_in {
        if let Some(lo) = span.from.as_deref().and_then(data_version_of) {
            sql.push("s.mc_data_version >= ?", [Value::Integer(lo as i64)]);
        }
        if let Some(Some(hi)) = span.to.as_deref().and_then(|t| range_bounds(t, Some(t))).map(|(_, hi)| hi) {
            sql.push("s.mc_data_version <= ?", [Value::Integer(hi as i64)]);
        }
    }
    if let Some(x) = f.compatible_with.as_deref().and_then(data_version_of) {
        let x = Value::Integer(x as i64);
        sql.push(
            format!(
                "COALESCE(
                    (SELECT CASE WHEN fv.num_value <= ? AND (fv.num_max IS NULL OR fv.num_max >= ?) THEN 1 ELSE 0 END
                     FROM field_values fv WHERE fv.schematic_id = s.id AND fv.deleted_at IS NULL
                       AND fv.field_id = {VERSION_FIELD} LIMIT 1),
                    CASE WHEN s.mc_data_version <= ? THEN 1 ELSE 0 END) = 1"
            ),
            [x.clone(), x.clone(), x],
        );
    }

    let mut dropped = Vec::new();
    for c in &f.conditions {
        match fields.iter().find(|fl| fl.id == c.field_id) {
            Some(field) => {
                if !add_condition(&mut sql, c, field) {
                    dropped.push(c.field_id);
                }
            }
            None => dropped.push(c.field_id),
        }
    }

    if let Some(ids) = &f.ids {
        if ids.is_empty() {
            sql.push("0", []);
        } else {
            sql.push(format!("s.id IN ({})", placeholders(ids.len())), ids.iter().map(|i| text(i.to_string())));
        }
    }

    let dir = if sort.desc { "DESC" } else { "ASC" };
    let query = format!(
        "SELECT s.id, s.name, s.author, s.mc_version, s.size_x, s.size_y, s.size_z, s.block_count,
                s.has_preview, s.created_at, s.category_id, c.name, s.favorite, {sort_expr} AS sort_value,
                (SELECT COUNT(*) FROM schematic_parts sp WHERE sp.schematic_id = s.id AND sp.deleted_at IS NULL)
         FROM schematics s
         LEFT JOIN categories c ON c.id = s.category_id AND c.deleted_at IS NULL
         LEFT JOIN search_text st ON st.schematic_id = s.id
         WHERE {}
         ORDER BY sort_value IS NULL, sort_value {dir}, lower(s.name), s.id",
        sql.wheres.join(" AND ")
    );
    let args: Vec<Value> = select_args.into_iter().chain(sql.args).collect();
    let mut stmt = conn.prepare(&query)?;
    let rows = stmt
        .query_map(params_from_iter(args.iter()), |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(10)?,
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
                    category_name: r.get(11)?,
                    favorite: r.get(12)?,
                    field_values: Vec::new(),
                    part_count: r.get(14)?,
                },
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut items = Vec::with_capacity(rows.len());
    for (id, category_id, mut s) in rows {
        s.id = parse_id(id)?;
        // A category id pointing at a deleted category reads as no category.
        s.category_id = match (&s.category_name, category_id) {
            (Some(_), Some(c)) => Some(parse_id(c)?),
            _ => None,
        };
        items.push(s);
    }

    if !include_fields.is_empty() && !items.is_empty() {
        let ids: Vec<String> = include_fields.iter().map(Uuid::to_string).collect();
        let refs: Vec<&dyn rusqlite::ToSql> = ids.iter().map(|s| s as &dyn rusqlite::ToSql).collect();
        let included = load_fields(
            conn,
            &format!(
                "WHERE f.deleted_at IS NULL AND f.id IN ({}) ORDER BY f.category_id IS NULL, f.sort_order",
                placeholders(ids.len())
            ),
            &refs,
        )?;
        let keys: Vec<String> = items.iter().map(|s| s.id.to_string()).collect();
        let mut values = values::read_many(conn, &keys, &included)?;
        for (s, key) in items.iter_mut().zip(&keys) {
            s.field_values = values.remove(key).unwrap_or_default();
        }
    }
    Ok(QueryResult { items, dropped_conditions: dropped })
}
