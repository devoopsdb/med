mod commands;
mod db;
mod dictionaries;
mod export;
mod i18n;
mod models;
mod queries;
mod report;
mod settings;
mod text;

use db::AppState;
use i18n::Lang;
use std::sync::{Mutex, RwLock};
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Язык читается до открытия базы: он нужен и для ошибок старта.
            let language = settings::snapshot(app.handle()).language;
            let lang = Lang::from_code(&language).unwrap_or_default();
            let connection =
                db::init_connection(app.handle()).map_err(Box::<dyn std::error::Error>::from)?;
            app.manage(AppState {
                db: Mutex::new(connection),
                lang: RwLock::new(lang),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::search_students,
            commands::search_medications,
            commands::create_dispensing,
            commands::update_dispensing,
            commands::list_dispensings,
            commands::delete_dispensing,
            commands::list_students,
            commands::update_student,
            commands::delete_student,
            commands::search_dictionary,
            commands::list_dictionary,
            commands::rename_dictionary_entry,
            commands::delete_dictionary_entry,
            commands::list_medications,
            commands::update_medication,
            commands::delete_medication,
            commands::get_report_data,
            commands::export_to_excel,
            commands::get_settings,
            commands::set_language
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
