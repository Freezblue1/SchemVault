//! Schematic search, details and previews.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{parse_uuid, ApiError, ApiResult, ApiState};
use crate::db::{
    CategoryFilter, FilterDefinition, QueryResult, SavedFilterRepository, SchematicRepository, SchematicSummary, Sort,
    SortKey,
};
use crate::mcversion::data_version_of;

const DEFAULT_LIMIT: i64 = 50;
const MAX_LIMIT: i64 = 500;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    items: Vec<SchematicSummary>,
    total: usize,
    limit: i64,
    offset: i64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    dropped_conditions: Vec<Uuid>,
}

fn bool_param(v: &str, name: &str) -> ApiResult<bool> {
    match v {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(ApiError::bad_request(format!("{name} must be true or false"))),
    }
}

fn int_param(v: Option<&str>, name: &str) -> ApiResult<Option<i64>> {
    match v.filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) => match v.parse::<i64>() {
            Ok(n) if n >= 0 => Ok(Some(n)),
            _ => Err(ApiError::bad_request(format!("{name} must be a whole number of 0 or more"))),
        },
    }
}

fn sort_key(v: &str) -> ApiResult<SortKey> {
    Ok(match v {
        "name" => SortKey::Name,
        "category" => SortKey::Category,
        "author" => SortKey::Author,
        "mcVersion" => SortKey::McVersion,
        "volume" => SortKey::Volume,
        "blockCount" => SortKey::BlockCount,
        "createdAt" => SortKey::CreatedAt,
        other => match other.strip_prefix("field:") {
            Some(id) => SortKey::Field(parse_uuid(id, "sort field")?),
            None => return Err(ApiError::bad_request(format!("unknown sort: {other}"))),
        },
    })
}

fn version_label(v: &str) -> ApiResult<String> {
    if data_version_of(v).is_none() {
        return Err(ApiError::bad_request(format!("unknown Minecraft version: {v}")));
    }
    Ok(v.to_string())
}

fn paged(result: QueryResult, limit: Option<i64>, offset: Option<i64>) -> Page {
    let limit = limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let offset = offset.unwrap_or(0);
    let total = result.items.len();
    let items = result.items.into_iter().skip(offset as usize).take(limit as usize).collect();
    Page { items, total, limit, offset, dropped_conditions: result.dropped_conditions }
}

/// `GET /schematics`: the main filters as query parameters. With `savedFilter`, that filter is
/// the base: `search` words are added to its search; other parameters replace its values.
pub async fn list(State(s): State<ApiState>, Query(q): Query<HashMap<String, String>>) -> ApiResult<Json<Page>> {
    let get = |k: &str| q.get(k).map(String::as_str).filter(|v| !v.is_empty());
    let mut f = match get("savedFilter") {
        Some(id) => {
            let id = parse_uuid(id, "savedFilter")?;
            s.saved_filters
                .list()?
                .into_iter()
                .find(|sf| sf.id == id)
                .ok_or_else(|| ApiError::not_found("no saved filter with that id"))?
                .definition
        }
        None => FilterDefinition::default(),
    };
    if let Some(words) = get("search") {
        f.search = format!("{} {words}", f.search).trim().to_string();
    }
    if let Some(c) = get("category") {
        f.category = if c == "none" { CategoryFilter::None } else { CategoryFilter::Id(parse_uuid(c, "category")?) };
    }
    if let Some(v) = get("compatibleWith") {
        f.compatible_with = Some(version_label(v)?);
    }
    if let Some(v) = get("favorite") {
        f.builtins.favorite = Some(bool_param(v, "favorite")?);
    }
    let sort = Sort {
        key: get("sort").map(sort_key).transpose()?.unwrap_or(SortKey::Name),
        desc: get("desc").map(|v| bool_param(v, "desc")).transpose()?.unwrap_or(false),
    };
    let limit = int_param(q.get("limit").map(String::as_str), "limit")?;
    let offset = int_param(q.get("offset").map(String::as_str), "offset")?;
    Ok(Json(paged(s.repo.query(&f, &sort, &[])?, limit, offset)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct QueryBody {
    #[serde(default)]
    filter: FilterDefinition,
    sort: Option<Sort>,
    #[serde(default)]
    include_fields: Vec<Uuid>,
    limit: Option<i64>,
    offset: Option<i64>,
}

/// `POST /schematics/query`: the app's own filter format, for full filtering.
pub async fn query(State(s): State<ApiState>, body: Bytes) -> ApiResult<Json<Page>> {
    let b: QueryBody =
        serde_json::from_slice(&body).map_err(|e| ApiError::bad_request(format!("invalid query body: {e}")))?;
    if b.limit.is_some_and(|n| n < 0) || b.offset.is_some_and(|n| n < 0) {
        return Err(ApiError::bad_request("limit and offset must be 0 or more"));
    }
    if let Some(v) = &b.filter.compatible_with {
        version_label(v)?;
    }
    let sort = b.sort.unwrap_or(Sort { key: SortKey::Name, desc: false });
    Ok(Json(paged(s.repo.query(&b.filter, &sort, &b.include_fields)?, b.limit, b.offset)))
}

/// `GET /schematics/{id}`: the detail, with `previewUrl` instead of the embedded image.
pub async fn detail(State(s): State<ApiState>, Path(id): Path<String>) -> ApiResult<Json<serde_json::Value>> {
    let id = parse_uuid(&id, "schematic id")?;
    let d = s.repo.get(id)?.ok_or_else(|| ApiError::not_found("no schematic with that id"))?;
    let has_preview = d.preview_png_base64.is_some();
    let mut v = serde_json::to_value(d).map_err(|e| ApiError::internal(e.to_string()))?;
    if let Some(obj) = v.as_object_mut() {
        obj.remove("previewPngBase64");
        let url = has_preview.then(|| format!("/api/v1/schematics/{id}/preview.png"));
        obj.insert("previewUrl".into(), serde_json::json!(url));
    }
    Ok(Json(v))
}

/// `GET /schematics/{id}/preview.png`.
pub async fn preview(State(s): State<ApiState>, Path(id): Path<String>) -> ApiResult<Response> {
    let id = parse_uuid(&id, "schematic id")?;
    let png = s.repo.preview_png(id)?.ok_or_else(|| ApiError::not_found("this schematic has no preview"))?;
    Ok(([(CONTENT_TYPE, "image/png")], png).into_response())
}
