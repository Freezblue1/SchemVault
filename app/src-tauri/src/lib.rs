pub mod commands;
pub mod db;
pub mod api;
pub mod blocks;
pub mod gamedata;
pub mod import;
pub mod library;
pub mod litematic;
pub mod mcversion;
pub mod protocols;
pub mod recolor;

use std::sync::Arc;

use tauri::Manager;

use commands::AppState;
use gamedata::{ItemCatalog, SharedCatalog};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol("icon", protocols::icon)
        .register_asynchronous_uri_scheme_protocol("preview", protocols::preview)
        .setup(|app| {
            // SCHEMATIC_VAULT_DATA_DIR points the app at another library (for trying changes
            // without touching the real one).
            let data_dir = match std::env::var_os("SCHEMATIC_VAULT_DATA_DIR") {
                Some(dir) if !dir.is_empty() => std::path::PathBuf::from(dir),
                _ => app.path().app_data_dir()?,
            };
            std::fs::create_dir_all(&data_dir)?;
            let db = db::Db::open(&data_dir.join("vault.db"))?;
            let items = Arc::new(SharedCatalog::new());
            app.manage(AppState {
                repo: db::SqliteSchematicRepository::new(db.clone()),
                categories: db::SqliteCategoryRepository::new(db.clone()),
                fields: db::SqliteFieldRepository::new(db.clone()),
                saved_filters: db::SqliteSavedFilterRepository::new(db.clone()),
                schemes: db::SqliteSchemeRepository::new(db.clone()),
                protected: db::SqliteProtectedBlockRepository::new(db),
                store: library::FileStore::new(data_dir),
                items: items.clone(),
            });
            // Reading the game jar takes a moment; the item picker works by id until it's done.
            std::thread::spawn(move || {
                let catalog = gamedata::find_client_jar(&gamedata::default_roots())
                    .and_then(|jar| ItemCatalog::from_jar(&jar).ok());
                items.finish(catalog);
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::import_paths,
            commands::query_schematics,
            commands::get_schematic,
            commands::update_schematic,
            commands::set_field_value,
            commands::set_favorite,
            commands::delete_schematic,
            commands::list_categories,
            commands::create_category,
            commands::rename_category,
            commands::reorder_categories,
            commands::delete_category,
            commands::list_fields,
            commands::list_all_fields,
            commands::create_field,
            commands::rename_field,
            commands::update_field_config,
            commands::reorder_fields,
            commands::delete_field,
            commands::add_option,
            commands::update_option,
            commands::reorder_options,
            commands::delete_option,
            commands::list_saved_filters,
            commands::save_filter,
            commands::rename_saved_filter,
            commands::delete_saved_filter,
            commands::list_version_choices,
            commands::search_items,
            commands::list_color_schemes,
            commands::create_color_scheme,
            commands::rename_color_scheme,
            commands::duplicate_color_scheme,
            commands::delete_color_scheme,
            commands::set_scheme_lines,
            commands::get_protected_blocks,
            commands::set_protected_blocks,
            commands::plan_recolor,
            commands::save_recolor,
            commands::search_blocks,
            commands::unknown_blocks,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
