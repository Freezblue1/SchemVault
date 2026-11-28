pub mod commands;
pub mod db;
pub mod gamedata;
pub mod import;
pub mod library;
pub mod litematic;
pub mod mcversion;
pub mod protocols;

use std::sync::{Arc, RwLock};

use tauri::Manager;

use commands::AppState;
use gamedata::ItemCatalog;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol("icon", protocols::icon)
        .register_asynchronous_uri_scheme_protocol("preview", protocols::preview)
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let db = db::Db::open(&data_dir.join("vault.db"))?;
            let items = Arc::new(RwLock::new(ItemCatalog::empty()));
            app.manage(AppState {
                repo: db::SqliteSchematicRepository::new(db.clone()),
                categories: db::SqliteCategoryRepository::new(db.clone()),
                fields: db::SqliteFieldRepository::new(db.clone()),
                saved_filters: db::SqliteSavedFilterRepository::new(db),
                store: library::FileStore::new(data_dir),
                items: items.clone(),
            });
            // Reading the game jar takes a moment; the item picker works by id until it's done.
            std::thread::spawn(move || {
                if let Some(jar) = gamedata::find_client_jar(&gamedata::default_roots())
                    && let Ok(catalog) = ItemCatalog::from_jar(&jar)
                {
                    *items.write().unwrap_or_else(|e| e.into_inner()) = catalog;
                }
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
