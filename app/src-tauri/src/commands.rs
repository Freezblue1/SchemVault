//! Tauri command handlers. Thin: no SQL or file logic lives here.

use std::path::PathBuf;
use std::sync::Arc;

use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

use crate::blocks::{self, BlockChoice};
use crate::db::{
    Category, CategoryRepository, Field, FieldOption, FieldRepository, FieldValue, FilterDefinition, NewField,
    ProtectedBlockRepository, QueryResult, SavedFilter, SavedFilterRepository, SchematicDetail, SchematicEdit,
    SchematicRepository, SchemeRepository, Sort, SqliteCategoryRepository, SqliteFieldRepository,
    SqliteProtectedBlockRepository, SqliteSavedFilterRepository, SqliteSchematicRepository, SqliteSchemeRepository,
};
use crate::litematic::Litematic;
use crate::recolor::{self, RecolorPlan, Scheme, SchemeLine};
use crate::gamedata::{ItemInfo, SharedCatalog};
use crate::import::{self, ImportReport};
use crate::library::FileStore;
use crate::mcversion::{version_choices, VersionChoice};

pub struct AppState {
    pub repo: SqliteSchematicRepository,
    pub categories: SqliteCategoryRepository,
    pub fields: SqliteFieldRepository,
    pub saved_filters: SqliteSavedFilterRepository,
    pub schemes: SqliteSchemeRepository,
    pub protected: SqliteProtectedBlockRepository,
    pub store: FileStore,
    /// Filled in the background at startup; empty until then or when no game jar is found.
    pub items: Arc<SharedCatalog>,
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

// ---- Parts ----

fn detail_of(state: &AppState, id: Uuid) -> CmdResult<SchematicDetail> {
    state.repo.get(id).map_err(err)?.ok_or_else(|| "This schematic is no longer in the library.".to_string())
}

#[tauri::command]
pub async fn add_part(state: State<'_, AppState>, schematic_id: String, path: String) -> CmdResult<SchematicDetail> {
    let sid = id(&schematic_id)?;
    let repo = state.repo.clone();
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        import::add_part_from_file(std::path::Path::new(&path), sid, &repo, &store)
    })
    .await
    .map_err(err)??;
    detail_of(&state, sid)
}

#[tauri::command]
pub fn join_schematics(state: State<'_, AppState>, target_id: String, other_id: String) -> CmdResult<SchematicDetail> {
    let target = id(&target_id)?;
    state.repo.join(target, id(&other_id)?).map_err(err)?;
    detail_of(&state, target)
}

#[tauri::command]
pub fn rename_part(state: State<'_, AppState>, part_id: String, name: String) -> CmdResult<()> {
    state.repo.rename_part(id(&part_id)?, &name).map_err(err)
}

#[tauri::command]
pub fn remove_part(state: State<'_, AppState>, part_id: String) -> CmdResult<()> {
    state.repo.remove_part(id(&part_id)?).map_err(err)
}

#[tauri::command]
pub fn split_part(state: State<'_, AppState>, part_id: String) -> CmdResult<String> {
    state.repo.split_part(id(&part_id)?).map(|u| u.to_string()).map_err(err)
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

// ---- Color schemes ----

/// A built-in scheme or one of the user's.
fn scheme_for(state: &AppState, key: &str) -> CmdResult<Scheme> {
    recolor::scheme_by_key(key, &state.schemes).map_err(err)
}

/// The id of a user scheme; built-in schemes can't be changed.
fn user_scheme(key: &str) -> CmdResult<Uuid> {
    if key.starts_with("builtin:") {
        return Err("Built-in schemes can't be changed. Duplicate one to make an editable copy.".into());
    }
    id(key)
}

#[tauri::command]
pub fn list_color_schemes(state: State<'_, AppState>) -> CmdResult<Vec<Scheme>> {
    let mut all = recolor::builtin_schemes();
    all.extend(state.schemes.list().map_err(err)?);
    Ok(all)
}

#[tauri::command]
pub fn create_color_scheme(state: State<'_, AppState>, name: String) -> CmdResult<Scheme> {
    state.schemes.create(&name).map_err(err)
}

#[tauri::command]
pub fn rename_color_scheme(state: State<'_, AppState>, key: String, name: String) -> CmdResult<()> {
    state.schemes.rename(user_scheme(&key)?, &name).map_err(err)
}

#[tauri::command]
pub fn duplicate_color_scheme(state: State<'_, AppState>, key: String) -> CmdResult<Scheme> {
    let source = scheme_for(&state, &key)?;
    let copy = state.schemes.create(&format!("{} copy", source.name)).map_err(err)?;
    let copy_id = id(&copy.key)?;
    state.schemes.set_lines(copy_id, &source.lines).map_err(err)?;
    state.schemes.get(copy_id).map_err(err)
}

#[tauri::command]
pub fn delete_color_scheme(state: State<'_, AppState>, key: String) -> CmdResult<()> {
    state.schemes.delete(user_scheme(&key)?).map_err(err)
}

#[tauri::command]
pub fn set_scheme_lines(state: State<'_, AppState>, key: String, lines: Vec<SchemeLine>) -> CmdResult<()> {
    state.schemes.set_lines(user_scheme(&key)?, &lines).map_err(err)
}

#[tauri::command]
pub fn get_protected_blocks(state: State<'_, AppState>, schematic_id: String) -> CmdResult<Vec<String>> {
    state.protected.list(id(&schematic_id)?).map_err(err)
}

#[tauri::command]
pub fn set_protected_blocks(state: State<'_, AppState>, schematic_id: String, blocks: Vec<String>) -> CmdResult<()> {
    state.protected.set(id(&schematic_id)?, &blocks).map_err(err)
}

/// The original file's bytes, read from the library.
fn original_bytes(state: &AppState, schematic: Uuid) -> CmdResult<Vec<u8>> {
    crate::library::read_original(&state.store, &state.repo, schematic).map_err(err)
}

/// The plan for every part of the farm, merged.
#[tauri::command]
pub async fn plan_recolor(state: State<'_, AppState>, schematic_id: String, scheme_key: String) -> CmdResult<RecolorPlan> {
    let sid = id(&schematic_id)?;
    let scheme = scheme_for(&state, &scheme_key)?;
    let protected = state.protected.list(sid).map_err(err)?;
    let parts = crate::library::read_parts(&state.store, &state.repo, sid).map_err(err)?;
    let mut plans = Vec::new();
    for (_, bytes) in parts {
        let lit = Litematic::from_bytes(&bytes).map_err(err)?;
        plans.push(recolor::plan(&lit, &scheme, &protected).map_err(err)?);
    }
    Ok(recolor::merge_plans(plans))
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedParts {
    pub plan: RecolorPlan,
    pub files: Vec<String>,
}

/// Recolors every part of a multi-part farm into `folder`, one file per part.
#[tauri::command]
pub async fn save_recolor_parts(
    state: State<'_, AppState>,
    schematic_id: String,
    scheme_key: String,
    folder: String,
) -> CmdResult<SavedParts> {
    let sid = id(&schematic_id)?;
    let scheme = scheme_for(&state, &scheme_key)?;
    let protected = state.protected.list(sid).map_err(err)?;
    let farm = state.repo.get(sid).map_err(err)?.ok_or("This schematic is no longer in the library.")?.name;
    let parts = crate::library::read_parts(&state.store, &state.repo, sid).map_err(err)?;
    let library = state.store.root().join("library");
    let (plan, files) = recolor::save_parts_to(&parts, &farm, &scheme, &protected, std::path::Path::new(&folder), &library)
        .map_err(err)?;
    Ok(SavedParts { plan, files: files.into_iter().map(|f| f.to_string_lossy().into_owned()).collect() })
}

#[tauri::command]
pub async fn save_recolor(
    state: State<'_, AppState>,
    schematic_id: String,
    scheme_key: String,
    path: String,
) -> CmdResult<RecolorPlan> {
    let sid = id(&schematic_id)?;
    let scheme = scheme_for(&state, &scheme_key)?;
    let protected = state.protected.list(sid).map_err(err)?;
    let original = original_bytes(&state, sid)?;
    let library = state.store.root().join("library");
    recolor::save_to(&original, &scheme, &protected, std::path::Path::new(&path), &library).map_err(err)
}

#[tauri::command]
pub fn search_blocks(state: State<'_, AppState>, query: String, limit: Option<usize>) -> Vec<BlockChoice> {
    let items = state.items.read();
    blocks::search(&query, limit.unwrap_or(20).min(200), |id| items.name_of(id).map(String::from))
}

#[tauri::command]
pub fn unknown_blocks(ids: Vec<String>) -> Vec<String> {
    blocks::unknown_in_newest(&ids)
}

#[tauri::command]
pub fn search_items(state: State<'_, AppState>, query: String, limit: Option<usize>) -> Vec<ItemInfo> {
    let items = state.items.read();
    items.search(&query, limit.unwrap_or(20).min(200))
}
