//! Tauri command handlers. Thin: no SQL or file logic lives here.

use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

use crate::db::{
    Category, CategoryRepository, Field, FieldOption, FieldRepository, FieldValue, FilterDefinition, NewField,
    QueryResult, SavedFilter, SavedFilterRepository, SchematicDetail, SchematicEdit, SchematicRepository, Sort,
    SqliteCategoryRepository, SqliteFieldRepository, SqliteSavedFilterRepository, SqliteSchematicRepository,
};
use crate::gamedata::{ItemCatalog, ItemInfo};
use crate::import::{self, ImportReport};
use crate::library::FileStore;
use crate::mcversion::{version_choices, VersionChoice};

pub struct AppState {
    pub repo: SqliteSchematicRepository,
    pub categories: SqliteCategoryRepository,
    pub fields: SqliteFieldRepository,
    pub saved_filters: SqliteSavedFilterRepository,
    pub store: FileStore,
    /// Filled in the background at startup; empty until then or when no game jar is found.
    pub items: Arc<RwLock<ItemCatalog>>,
}

pub const IMPORT_PROGRESS_EVENT: &str = "import://progress";

type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn id(s: &str) -> CmdResult<Uuid> {
    Uuid::parse_str(s).map_err(|_| format!("invalid id: {s}"))
}

// ---- Schematics ----

#[tauri::command]
pub async fn import_paths(app: AppHandle, state: State<'_, AppState>, paths: Vec<String>) -> CmdResult<ImportReport> {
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
pub fn query_schematics(
    state: State<'_, AppState>,
    filter: FilterDefinition,
    sort: Sort,
    include_fields: Option<Vec<String>>,
) -> CmdResult<QueryResult> {
    let include = include_fields.unwrap_or_default().iter().map(|s| id(s)).collect::<CmdResult<Vec<_>>>()?;
    state.repo.query(&filter, &sort, &include).map_err(err)
}

#[tauri::command]
pub fn get_schematic(state: State<'_, AppState>, id: String) -> CmdResult<Option<SchematicDetail>> {
    state.repo.get(self::id(&id)?).map_err(err)
}

#[tauri::command]
pub fn update_schematic(state: State<'_, AppState>, id: String, edit: SchematicEdit) -> CmdResult<()> {
    state.repo.update(self::id(&id)?, &edit).map_err(err)
}

#[tauri::command]
pub fn set_field_value(
    state: State<'_, AppState>,
    schematic_id: String,
    field_id: String,
    value: Option<FieldValue>,
) -> CmdResult<()> {
    state.repo.set_field_value(id(&schematic_id)?, id(&field_id)?, value.as_ref()).map_err(err)
}

#[tauri::command]
pub fn set_favorite(state: State<'_, AppState>, id: String, favorite: bool) -> CmdResult<()> {
    state.repo.set_favorite(self::id(&id)?, favorite).map_err(err)
}

#[tauri::command]
pub fn delete_schematic(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    state.repo.soft_delete(self::id(&id)?).map_err(err)
}

// ---- Categories ----

#[tauri::command]
pub fn list_categories(state: State<'_, AppState>) -> CmdResult<Vec<Category>> {
    state.categories.list().map_err(err)
}

#[tauri::command]
pub fn create_category(state: State<'_, AppState>, name: String) -> CmdResult<Category> {
    state.categories.create(&name).map_err(err)
}

#[tauri::command]
pub fn rename_category(state: State<'_, AppState>, id: String, name: String) -> CmdResult<()> {
    state.categories.rename(self::id(&id)?, &name).map_err(err)
}

#[tauri::command]
pub fn reorder_categories(state: State<'_, AppState>, ids: Vec<String>) -> CmdResult<()> {
    let ids = ids.iter().map(|s| id(s)).collect::<CmdResult<Vec<_>>>()?;
    state.categories.reorder(&ids).map_err(err)
}

#[tauri::command]
pub fn delete_category(state: State<'_, AppState>, id: String) -> CmdResult<u64> {
    state.categories.delete(self::id(&id)?).map_err(err)
}

// ---- Fields and options ----

#[tauri::command]
pub fn list_fields(state: State<'_, AppState>, category_id: Option<String>) -> CmdResult<Vec<Field>> {
    let category = category_id.as_deref().map(id).transpose()?;
    state.fields.list_for(category).map_err(err)
}

#[tauri::command]
pub fn list_all_fields(state: State<'_, AppState>) -> CmdResult<Vec<Field>> {
    state.fields.list_all().map_err(err)
}

#[tauri::command]
pub fn create_field(state: State<'_, AppState>, field: NewField) -> CmdResult<Field> {
    state.fields.create(&field).map_err(err)
}

#[tauri::command]
pub fn rename_field(state: State<'_, AppState>, id: String, name: String) -> CmdResult<()> {
    state.fields.rename(self::id(&id)?, &name).map_err(err)
}

#[tauri::command]
pub fn update_field_config(state: State<'_, AppState>, id: String, config: serde_json::Value) -> CmdResult<()> {
    state.fields.update_config(self::id(&id)?, config).map_err(err)
}

#[tauri::command]
pub fn reorder_fields(state: State<'_, AppState>, ids: Vec<String>) -> CmdResult<()> {
    let ids = ids.iter().map(|s| id(s)).collect::<CmdResult<Vec<_>>>()?;
    state.fields.reorder(&ids).map_err(err)
}

#[tauri::command]
pub fn delete_field(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    state.fields.delete(self::id(&id)?).map_err(err)
}

#[tauri::command]
pub fn add_option(
    state: State<'_, AppState>,
    field_id: String,
    label: String,
    color: Option<String>,
    icon_item: Option<String>,
) -> CmdResult<FieldOption> {
    state.fields.add_option(id(&field_id)?, &label, color.as_deref(), icon_item.as_deref()).map_err(err)
}

#[tauri::command]
pub fn update_option(
    state: State<'_, AppState>,
    id: String,
    label: String,
    color: Option<String>,
    icon_item: Option<String>,
) -> CmdResult<()> {
    state.fields.update_option(self::id(&id)?, &label, color.as_deref(), icon_item.as_deref()).map_err(err)
}

#[tauri::command]
pub fn reorder_options(state: State<'_, AppState>, field_id: String, ids: Vec<String>) -> CmdResult<()> {
    let ids = ids.iter().map(|s| id(s)).collect::<CmdResult<Vec<_>>>()?;
    state.fields.reorder_options(id(&field_id)?, &ids).map_err(err)
}

#[tauri::command]
pub fn delete_option(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    state.fields.delete_option(self::id(&id)?).map_err(err)
}

// ---- Saved filters ----

#[tauri::command]
pub fn list_saved_filters(state: State<'_, AppState>) -> CmdResult<Vec<SavedFilter>> {
    state.saved_filters.list().map_err(err)
}

#[tauri::command]
pub fn save_filter(state: State<'_, AppState>, name: String, definition: FilterDefinition) -> CmdResult<SavedFilter> {
    state.saved_filters.create(&name, &definition).map_err(err)
}

#[tauri::command]
pub fn rename_saved_filter(state: State<'_, AppState>, id: String, name: String) -> CmdResult<()> {
    state.saved_filters.rename(self::id(&id)?, &name).map_err(err)
}

#[tauri::command]
pub fn delete_saved_filter(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    state.saved_filters.delete(self::id(&id)?).map_err(err)
}

// ---- Minecraft data ----

#[tauri::command]
pub fn list_version_choices() -> Vec<VersionChoice> {
    version_choices()
}

#[tauri::command]
pub fn search_items(state: State<'_, AppState>, query: String, limit: Option<usize>) -> Vec<ItemInfo> {
    let items = state.items.read().unwrap_or_else(|e| e.into_inner());
    items.search(&query, limit.unwrap_or(20).min(200))
}
