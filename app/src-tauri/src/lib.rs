pub mod commands;
pub mod db;
pub mod api;
pub mod backup;
pub mod blocks;
pub mod gamedata;
pub mod import;
pub mod instances;
pub mod library;
pub mod litematic;
pub mod mcversion;
pub mod protocols;
pub mod recolor;
pub mod settings;
pub mod system;

use std::sync::Arc;

use tauri::Manager;

use commands::AppState;

use gamedata::{ItemCatalog, SharedCatalog};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let separate_library = std::env::var_os("SCHEMATIC_VAULT_DATA_DIR").is_some_and(|d| !d.is_empty());
    let mut builder = tauri::Builder::default();
    // A second copy of the app just brings the open window forward. (A copy started on another library
    // with SCHEMATIC_VAULT_DATA_DIR may run alongside: it has its own data and connection file.)
    if !separate_library {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }));
    }
    builder
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol("icon", protocols::icon)
        .register_asynchronous_uri_scheme_protocol("preview", protocols::preview)
        .setup(|app| {
            // SCHEMATIC_VAULT_DATA_DIR points the app at another library (for trying changes
            // without touching the real one). The API's connection file then goes there too.
            let (data_dir, connection_dir) = match std::env::var_os("SCHEMATIC_VAULT_DATA_DIR") {
                Some(dir) if !dir.is_empty() => (std::path::PathBuf::from(&dir), std::path::PathBuf::from(dir)),
                _ => (app.path().app_data_dir()?, app.path().app_config_dir()?),
            };
            std::fs::create_dir_all(&data_dir)?;
            backup::clean_leftovers(&data_dir);
            let db = db::Db::open(&data_dir.join("vault.db"))?;
            let items = Arc::new(SharedCatalog::new());
            let app_version = app.package_info().version.to_string();
            app.manage(AppState {
                repo: db::SqliteSchematicRepository::new(db.clone()),
                categories: db::SqliteCategoryRepository::new(db.clone()),
                fields: db::SqliteFieldRepository::new(db.clone()),
                saved_filters: db::SqliteSavedFilterRepository::new(db.clone()),
                schemes: db::SqliteSchemeRepository::new(db.clone()),
                protected: db::SqliteProtectedBlockRepository::new(db.clone()),
                store: library::FileStore::new(data_dir.clone()),
                items: items.clone(),
            });
            let app_settings = settings::load(&connection_dir);
            // The bundled companion jars; while developing, straight from the mod's build output.
            let mut mods_dirs = vec![app.path().resource_dir()?.join("mods")];
            if cfg!(debug_assertions) {
                mods_dirs.push(std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../mod/build/libs/all")));
            }
            // The local API for the companion mod. The app works without it if it can't start.
            let api_state = api::ApiState {
                repo: db::SqliteSchematicRepository::new(db.clone()),
                categories: db::SqliteCategoryRepository::new(db.clone()),
                fields: db::SqliteFieldRepository::new(db.clone()),
                saved_filters: db::SqliteSavedFilterRepository::new(db.clone()),
                schemes: db::SqliteSchemeRepository::new(db.clone()),
                protected: db::SqliteProtectedBlockRepository::new(db.clone()),
                store: library::FileStore::new(data_dir.clone()),
                app_version: app_version.clone(),
            };
            let control = api::ApiControl::new(api_state, connection_dir.clone());
            if app_settings.api_enabled
                && let Err(e) = tauri::async_runtime::block_on(control.start())
            {
                eprintln!("Schematic Vault: the local API couldn't start: {e}");
            }
            app.manage(control);
            app.manage(system::SystemState {
                db,
                data_dir,
                config_dir: connection_dir,
                mods_dirs,
                app_version,
                settings: std::sync::Mutex::new(app_settings),
                pending: std::sync::Mutex::new(Default::default()),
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
            commands::add_part,
            commands::join_schematics,
            commands::rename_part,
            commands::remove_part,
            commands::split_part,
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
            commands::save_recolor_parts,
            commands::search_blocks,
            commands::unknown_blocks,
            system::get_settings,
            system::set_instances_dir,
            system::set_api_enabled,
            system::list_instances,
            system::install_mod,
            system::export_backup,
            system::inspect_backup,
            system::restore_backup,
            system::cancel_restore,
            system::app_info,
            system::open_path,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event
                && let Some(control) = app.try_state::<api::ApiControl>()
            {
                control.shutdown_now();
            }
        });
}
