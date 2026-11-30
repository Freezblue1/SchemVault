//! Color schemes, recolor plans and file downloads.

use std::collections::HashMap;

use axum::extract::{Path, Query, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::HeaderValue;
use axum::response::{IntoResponse, Response};
use axum::Json;
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use uuid::Uuid;

use super::{parse_uuid, ApiError, ApiResult, ApiState};
use crate::db::{ProtectedBlockRepository, SchematicRepository, SchemeRepository};
use crate::library::{read_original, ReadOriginalError};
use crate::litematic::Litematic;
use crate::recolor::{self, download_name, scheme_by_key, RecolorPlan, Scheme, SchemeLookupError};

impl From<SchemeLookupError> for ApiError {
    fn from(e: SchemeLookupError) -> Self {
        match e {
            SchemeLookupError::NotFound => ApiError::not_found("no color scheme with that key"),
            SchemeLookupError::Invalid(m) => ApiError::bad_request(m),
            SchemeLookupError::Db(d) => d.into(),
        }
    }
}

impl From<ReadOriginalError> for ApiError {
    fn from(e: ReadOriginalError) -> Self {
        match e {
            ReadOriginalError::NotFound => ApiError::not_found("no schematic with that id"),
            ReadOriginalError::Db(d) => d.into(),
            other => ApiError::internal(other.to_string()),
        }
    }
}

fn internal(e: impl std::fmt::Display) -> ApiError {
    ApiError::internal(e.to_string())
}

/// `GET /schemes`: built-in colors first, then the user's.
pub async fn schemes(State(s): State<ApiState>) -> ApiResult<Json<Vec<Scheme>>> {
    let mut all = recolor::builtin_schemes();
    all.extend(s.schemes.list()?);
    Ok(Json(all))
}

/// The schematic's original file plus the scheme and kept blocks to recolor it with.
fn prepare(s: &ApiState, id: Uuid, scheme_key: &str) -> ApiResult<(Litematic, Scheme, Vec<String>)> {
    let scheme = scheme_by_key(scheme_key, &s.schemes)?;
    let protected = s.protected.list(id)?;
    let lit = Litematic::from_bytes(&read_original(&s.store, &s.repo, id)?).map_err(internal)?;
    Ok((lit, scheme, protected))
}

/// `GET /schematics/{id}/recolor?scheme=<key>`.
pub async fn plan(
    State(s): State<ApiState>,
    Path(id): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult<Json<RecolorPlan>> {
    let id = parse_uuid(&id, "schematic id")?;
    let key = q.get("scheme").filter(|k| !k.is_empty()).ok_or_else(|| ApiError::bad_request("scheme is required"))?;
    let (lit, scheme, protected) = prepare(&s, id, key)?;
    Ok(Json(recolor::plan(&lit, &scheme, &protected).map_err(internal)?))
}

/// `attachment` with an ASCII fallback name and the exact UTF-8 name (RFC 6266 / 5987).
fn disposition(name: &str) -> HeaderValue {
    let keep = |c: char| (c.is_ascii_graphic() && c != '"' && c != '\\') || c == ' ';
    let ascii: String = name.chars().map(|c| if keep(c) { c } else { '_' }).collect();
    let encoded = utf8_percent_encode(name, NON_ALPHANUMERIC);
    HeaderValue::from_str(&format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{encoded}"))
        .unwrap_or_else(|_| HeaderValue::from_static("attachment"))
}

/// `GET /schematics/{id}/file[?scheme=<key>]`: the original, or recolored with the farm's kept blocks.
pub async fn file(
    State(s): State<ApiState>,
    Path(id): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult<Response> {
    let id = parse_uuid(&id, "schematic id")?;
    let detail = s.repo.get(id)?.ok_or_else(|| ApiError::not_found("no schematic with that id"))?;
    let (bytes, name) = match q.get("scheme").filter(|k| !k.is_empty()) {
        None => (read_original(&s.store, &s.repo, id)?, detail.original_filename.clone()),
        Some(key) => {
            let (lit, scheme, protected) = prepare(&s, id, key)?;
            let (out, _) = recolor::apply(&lit, &scheme, &protected).map_err(internal)?;
            (out.to_bytes().map_err(internal)?, download_name(&detail.name, &scheme.name))
        }
    };
    Ok((
        [(CONTENT_TYPE, HeaderValue::from_static("application/octet-stream")), (CONTENT_DISPOSITION, disposition(&name))],
        bytes,
    )
        .into_response())
}
