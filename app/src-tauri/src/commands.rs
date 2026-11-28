//! Tauri command handlers. Thin: no SQL or file logic lives here.

use std::path::PathBuf;

use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

use crate::db::{FilterDefinition, SchematicDetail, SchematicRepository, SchematicSummary, Sort, SqliteSchematicRepository};
use crate::import::{self, ImportReport};
use crate::library::FileStore;

pub struct AppState {
    pub repo: SqliteSchematicRepository,
    pub store: FileStore,
}

pub const IMPORT_PROGRESS_EVENT: &str = "import://progress";

#[tauri::command]
pub async fn import_paths(
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> Result<ImportReport, String> {
    let repo = state.repo.clone();
    let store = state.store.clone();
    let paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    tauri::async_runtime::spawn_blocking(move || {
        import::import_paths(&paths, &repo, &store, &mut |p| {
            let _ = app.emit(IMPORT_PROGRESS_EVENT, p);
        })
    })
    .await
    .map_err(|e| format!("import crashed: {e}"))
}

#[tauri::command]
pub fn list_schematics(state: State<'_, AppState>) -> Result<Vec<SchematicSummary>, String> {
    state
        .repo
        .query(&FilterDefinition::default(), &Sort::default())
        .map(|r| r.items)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_schematic(state: State<'_, AppState>, id: String) -> Result<Option<SchematicDetail>, String> {
    let id = Uuid::parse_str(&id).map_err(|_| format!("invalid id: {id}"))?;
    state.repo.get(id).map_err(|e| e.to_string())
}
