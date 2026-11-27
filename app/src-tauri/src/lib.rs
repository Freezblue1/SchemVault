pub mod commands;
pub mod db;
pub mod import;
pub mod library;
pub mod litematic;
pub mod mcversion;

use tauri::Manager;

use commands::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let db = db::Db::open(&data_dir.join("vault.db"))?;
            app.manage(AppState {
                repo: db::SqliteSchematicRepository::new(db),
                store: library::FileStore::new(data_dir),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::import_paths,
            commands::list_schematics,
            commands::get_schematic,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
