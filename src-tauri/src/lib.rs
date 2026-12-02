mod settings;
mod store;

use std::sync::Mutex;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let loaded = settings::init(&data_dir);
            app.manage(settings::SettingsState(Mutex::new(loaded)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![settings::get_settings])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
