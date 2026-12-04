//! Substring search. Each live schematic has one lowercase document of everything searchable in
//! `search_text`, rebuilt whenever something in it changes. Substring matching (rather than a
//! word-splitting full-text index) is what lets "岩浆" find "72k岩浆机v2".

use rusqlite::{params, Connection, OptionalExtension};

use super::{now, Result};

/// Rebuilds the search document of one schematic (or removes it if the schematic is gone).
pub(crate) fn rebuild(conn: &Connection, schematic_id: &str) -> Result<()> {
    let base: Option<[String; 5]> = conn
        .query_row(
            "SELECT name, author, description, notes, original_filename FROM schematics
             WHERE id = ?1 AND deleted_at IS NULL",
            [schematic_id],
            |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?]),
        )
        .optional()?;
    let Some(base) = base else {
        conn.execute("DELETE FROM search_text WHERE schematic_id = ?1", [schematic_id])?;
        return Ok(());
    };
    let mut parts: Vec<String> = base.into_iter().collect();
    // Part names ("Nether") find the farm too.
    let mut stmt = conn.prepare("SELECT name FROM schematic_parts WHERE schematic_id = ?1 AND deleted_at IS NULL")?;
    for name in stmt.query_map([schematic_id], |r| r.get::<_, String>(0))? {
        parts.push(name?);
    }
    drop(stmt);

    // Values of live fields: text, labels of live options, and output item ids.
    let mut stmt = conn.prepare(
        "SELECT f.kind, fv.text_value, o.label, fv.item_id
         FROM field_values fv
         JOIN fields f ON f.id = fv.field_id AND f.deleted_at IS NULL
         LEFT JOIN field_options o ON o.id = fv.option_id AND o.deleted_at IS NULL
         WHERE fv.schematic_id = ?1 AND fv.deleted_at IS NULL",
    )?;
    let rows = stmt.query_map([schematic_id], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, Option<String>>(3)?))
    })?;
    for row in rows {
        let (kind, text, label, item) = row?;
        match kind.as_str() {
            "text" => parts.extend(text),
            "single_choice" | "tags" => parts.extend(label),
            "items_with_rates" => {
                if let Some(item) = item {
                    let id = item.split_once(':').map(|(_, id)| id.to_string()).unwrap_or(item);
                    parts.push(id.replace('_', " "));
                    parts.push(id);
                }
            }
            _ => {}
        }
    }

    let doc = parts.iter().filter(|p| !p.is_empty()).map(|p| p.to_lowercase()).collect::<Vec<_>>().join("\n");
    conn.execute(
        "INSERT INTO search_text (schematic_id, doc, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT (schematic_id) DO UPDATE SET doc = excluded.doc, updated_at = excluded.updated_at",
        params![schematic_id, doc, now()],
    )?;
    Ok(())
}

/// Rebuilds the documents of every schematic id returned by `ids_sql` (one `?1` parameter).
pub(crate) fn rebuild_where(conn: &Connection, ids_sql: &str, arg: &str) -> Result<()> {
    let ids: Vec<String> = {
        let mut stmt = conn.prepare(ids_sql)?;
        let rows = stmt.query_map([arg], |r| r.get(0))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    for id in ids {
        rebuild(conn, &id)?;
    }
    Ok(())
}

/// Indexes live schematics that have no document yet (libraries from before search existed).
pub(crate) fn backfill(conn: &Connection) -> Result<()> {
    rebuild_where(
        conn,
        "SELECT s.id FROM schematics s LEFT JOIN search_text st ON st.schematic_id = s.id
         WHERE s.deleted_at IS NULL AND st.schematic_id IS NULL AND ?1 = ?1",
        "",
    )
}

/// SQL condition over `st.doc` requiring every word of `query` as a substring, with its parameters.
/// `None` when the query is blank.
pub(crate) fn where_clause(query: &str) -> Option<(String, Vec<String>)> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return None;
    }
    let clause = vec!["st.doc LIKE ? ESCAPE '\\'"; words.len()].join(" AND ");
    let args = words
        .iter()
        .map(|w| format!("%{}%", w.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")))
        .collect();
    Some((clause, args))
}
