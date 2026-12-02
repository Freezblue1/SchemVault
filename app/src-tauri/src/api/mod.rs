//! The local REST API the companion mod uses: read-only, on 127.0.0.1, with a per-launch token.
//! See `docs/api.md`.

pub mod connection;
mod error;
mod server;
mod recolor;
mod schematics;

use std::sync::Arc;

use axum::extract::{Query, Request, State};
use axum::http::header::{AUTHORIZATION, HOST};
use axum::http::StatusCode;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use uuid::Uuid;

pub use connection::{ConnectionInfo, CONNECTION_FILE};
pub use error::{ApiError, ApiResult};
pub use server::{new_token, start, ApiControl, ApiHandle};

use crate::db::{
    Category, CategoryRepository, Field, FieldRepository, FilterDefinition, SavedFilter, SavedFilterRepository,
    SchematicRepository, Sort, SqliteCategoryRepository, SqliteFieldRepository, SqliteProtectedBlockRepository,
    SqliteSavedFilterRepository, SqliteSchematicRepository, SqliteSchemeRepository,
};
use crate::library::FileStore;

pub const API_VERSION: u32 = 1;

/// Every route under `/api/v1`, as (method, path). `docs/api.md` must document each one; a test
/// checks that, and that each is actually routed.
pub const ROUTES: [(&str, &str); 12] = [
    ("GET", "/status"),
    ("GET", "/categories"),
    ("GET", "/fields"),
    ("GET", "/saved-filters"),
    ("GET", "/schematics"),
    ("POST", "/schematics/query"),
    ("GET", "/schematics/{id}"),
    ("GET", "/schematics/{id}/preview.png"),
    ("GET", "/schemes"),
    ("GET", "/schematics/{id}/recolor"),
    ("GET", "/schematics/{id}/file"),
    ("GET", "/schematics/{id}/file?scheme={scheme}"),
];

/// What the handlers read from; clones of the repositories the window uses.
#[derive(Clone)]
pub struct ApiState {
    pub repo: SqliteSchematicRepository,
    pub categories: SqliteCategoryRepository,
    pub fields: SqliteFieldRepository,
    pub saved_filters: SqliteSavedFilterRepository,
    pub schemes: SqliteSchemeRepository,
    pub protected: SqliteProtectedBlockRepository,
    pub store: FileStore,
    pub app_version: String,
}

#[derive(Clone)]
struct Guard {
    expected_auth: Arc<str>,
    hosts: Arc<[String; 2]>,
}

/// Constant-time comparison, so the token can't be guessed byte by byte from response times.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Refuses requests not addressed to this server (a browser page reaching us through DNS
/// rebinding sends its own host name) and requests without the token.
async fn guard(State(g): State<Guard>, req: Request, next: Next) -> Response {
    let host = req.headers().get(HOST).and_then(|h| h.to_str().ok()).unwrap_or("");
    if !g.hosts.iter().any(|h| h == host) {
        return ApiError::new(StatusCode::FORBIDDEN, "forbidden", "requests must be addressed to 127.0.0.1 or localhost")
            .into_response();
    }
    let auth = req.headers().get(AUTHORIZATION).map(|v| v.as_bytes()).unwrap_or_default();
    if !same(auth, g.expected_auth.as_bytes()) {
        return ApiError::new(StatusCode::UNAUTHORIZED, "unauthorized", "missing or wrong token (see connection.json)")
            .into_response();
    }
    next.run(req).await
}

async fn not_found() -> ApiError {
    ApiError::not_found("no such endpoint")
}

pub(crate) fn parse_uuid(s: &str, what: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(s.trim()).map_err(|_| ApiError::bad_request(format!("{what} is not a valid id: {s}")))
}

async fn status(State(s): State<ApiState>) -> ApiResult<Json<serde_json::Value>> {
    let count = s.repo.query(&FilterDefinition::default(), &Sort::default(), &[])?.items.len();
    Ok(Json(serde_json::json!({
        "app": "Schematic Vault",
        "appVersion": s.app_version,
        "apiVersion": API_VERSION,
        "schematicCount": count,
    })))
}

async fn categories(State(s): State<ApiState>) -> ApiResult<Json<Vec<Category>>> {
    Ok(Json(s.categories.list()?))
}

#[derive(Deserialize)]
struct FieldsQuery {
    category: Option<String>,
}

async fn fields(State(s): State<ApiState>, Query(q): Query<FieldsQuery>) -> ApiResult<Json<Vec<Field>>> {
    let category = q.category.as_deref().filter(|c| !c.is_empty()).map(|c| parse_uuid(c, "category")).transpose()?;
    Ok(Json(s.fields.list_for(category)?))
}

async fn saved_filters(State(s): State<ApiState>) -> ApiResult<Json<Vec<SavedFilter>>> {
    Ok(Json(s.saved_filters.list()?))
}

/// The API under `/api/v1`, guarded by `token` and the `Host` header for `port`.
pub fn router(state: ApiState, token: String, port: u16) -> Router {
    let guard_state = Guard {
        expected_auth: format!("Bearer {token}").into(),
        hosts: Arc::new([format!("127.0.0.1:{port}"), format!("localhost:{port}")]),
    };
    let v1 = Router::new()
        .route("/status", get(status))
        .route("/categories", get(categories))
        .route("/fields", get(fields))
        .route("/saved-filters", get(saved_filters))
        .route("/schematics", get(schematics::list))
        .route("/schematics/query", post(schematics::query))
        .route("/schematics/{id}", get(schematics::detail))
        .route("/schematics/{id}/preview.png", get(schematics::preview))
        .route("/schemes", get(recolor::schemes))
        .route("/schematics/{id}/recolor", get(recolor::plan))
        .route("/schematics/{id}/file", get(recolor::file));
    Router::new()
        .nest("/api/v1", v1)
        .fallback(not_found)
        .with_state(state)
        .layer(middleware::from_fn_with_state(guard_state, guard))
}
