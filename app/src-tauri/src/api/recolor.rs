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
use crate::library::{read_part, read_parts, ReadOriginalError};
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

/// The scheme and the farm's kept blocks to recolor it with.
fn prepare(s: &ApiState, id: Uuid, scheme_key: &str) -> ApiResult<(Scheme, Vec<String>)> {
    Ok((scheme_by_key(scheme_key, &s.schemes)?, s.protected.list(id)?))
}

/// `GET /schematics/{id}/recolor?scheme=<key>`.
pub async fn plan(
    State(s): State<ApiState>,
    Path(id): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult<Json<RecolorPlan>> {
    let id = parse_uuid(&id, "schematic id")?;
    let key = q.get("scheme").filter(|k| !k.is_empty()).ok_or_else(|| ApiError::bad_request("scheme is required"))?;
    let (scheme, protected) = prepare(&s, id, key)?;
    let mut plans = Vec::new();
    for (_, bytes) in read_parts(&s.store, &s.repo, id)? {
        let lit = Litematic::from_bytes(&bytes).map_err(internal)?;
        plans.push(recolor::plan(&lit, &scheme, &protected).map_err(internal)?);
    }
    Ok(Json(recolor::merge_plans(plans)))
}

/// `attachment` with an ASCII fallback name and the exact UTF-8 name (RFC 6266 / 5987).
fn disposition(name: &str) -> HeaderValue {
    let keep = |c: char| (c.is_ascii_graphic() && c != '"' && c != '\\') || c == ' ';
    let ascii: String = name.chars().map(|c| if keep(c) { c } else { '_' }).collect();
    let encoded = utf8_percent_encode(name, NON_ALPHANUMERIC);
    HeaderValue::from_str(&format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{encoded}"))
        .unwrap_or_else(|_| HeaderValue::from_static("attachment"))
}

/// `GET /schematics/{id}/file[?part=<id>][&scheme=<key>]`: one part (the first by default), as imported or
/// recolored with the farm's kept blocks.
pub async fn file(
    State(s): State<ApiState>,
    Path(id): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult<Response> {
    let id = parse_uuid(&id, "schematic id")?;
    let detail = s.repo.get(id)?.ok_or_else(|| ApiError::not_found("no schematic with that id"))?;
    let part = match q.get("part").filter(|p| !p.is_empty()) {
        Some(p) => Some(parse_uuid(p, "part id")?),
        None => None,
    };
    let (part, original) = read_part(&s.store, &s.repo, id, part).map_err(|e| match e {
        ReadOriginalError::NotFound => ApiError::not_found("no part with that id in this schematic"),
        other => other.into(),
    })?;
    let multi = detail.parts.len() > 1;
    let (bytes, name) = match q.get("scheme").filter(|k| !k.is_empty()) {
        None if multi => (original, recolor::part_original_name(&detail.name, &part.name)),
        None => (original, detail.original_filename.clone()),
        Some(key) => {
            let (scheme, protected) = prepare(&s, id, key)?;
            let lit = Litematic::from_bytes(&original).map_err(internal)?;
            let (out, _) = recolor::apply(&lit, &scheme, &protected).map_err(internal)?;
            let name = if multi {
                recolor::part_file_name(&detail.name, &part.name, &scheme.name)
            } else {
                download_name(&detail.name, &scheme.name)
            };
            (out.to_bytes().map_err(internal)?, name)
        }
    };
    Ok((
        [(CONTENT_TYPE, HeaderValue::from_static("application/octet-stream")), (CONTENT_DISPOSITION, disposition(&name))],
        bytes,
    )
        .into_response())
}
