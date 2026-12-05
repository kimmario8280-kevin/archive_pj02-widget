mod autostart;
mod data;
mod favorites;
mod placement;
mod reminders;
mod rule_images;
mod scheduler;
mod settings;
mod shortcuts;
mod startup_log;
mod store;
mod todo_log;
mod todos;
mod tray;

use std::sync::Mutex;
use tauri::{LogicalPosition, Manager, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    startup_log::record_start();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::bring_to_front(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let (loaded, notes) = settings::init(&data_dir);
            for n in &notes {
                startup_log::problem(&data_dir, n);
            }
            // 자동 실행은 쓰지 않는다(2026-12-03 결정) → 예전 빌드가 남긴 등록을 정리.
            if let Err(e) = autostart::unregister() {
                startup_log::problem(&data_dir, &format!("autostart cleanup failed: {e}"));
            }
            app.manage(settings::SettingsState(Mutex::new(loaded)));
            let (data_store, problem) = data::DataStore::open(&data_dir);
            if let Some(p) = problem {
                startup_log::problem(&data_dir, &p);
            }
            app.manage(data_store);
            // 로그인 직후에는 트레이 영역이 아직 준비되지 않았을 수 있다 → 실패해도 앱은 계속.
            if let Err(e) = tray::setup_tray(app.handle()) {
                startup_log::problem(&data_dir, &format!("tray setup failed: {e}"));
            }
            place_and_show(app.handle());
            // 시작하자마자 한 번 확인(꺼져 있던 동안 놓친 아침 정리) → 이후 최대 5분 간격.
            scheduler::start(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::Focused(false) = event {
                if let Some(w) = window.app_handle().get_webview_window(tray::MAIN) {
                    tray::send_to_bottom(&w);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            settings::get_settings,
            settings::save_layout,
            todos::get_todos,
            todos::add_todo,
            todos::toggle_todo,
            todos::delete_todo,
            reminders::get_reminders,
            reminders::add_reminder,
            reminders::update_reminder,
            reminders::delete_reminder,
            favorites::get_favorites,
            favorites::add_favorite,
            favorites::delete_favorite,
            favorites::open_favorite,
            shortcuts::get_shortcuts,
            shortcuts::add_shortcut,
            shortcuts::delete_shortcut,
            shortcuts::launch_shortcut,
            rule_images::get_rule_images,
            rule_images::add_rule_image,
            rule_images::replace_rule_image,
            rule_images::delete_rule_image,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}


/// 주 모니터 작업 영역 오른쪽 위에 창을 놓고 보여 준다.
fn place_and_show(app: &tauri::AppHandle) {
    let Some(window) = app.get_webview_window(tray::MAIN) else {
        return;
    };
    let (x, y) = match window.primary_monitor() {
        Ok(Some(m)) => {
            let scale = m.scale_factor();
            let wa = m.work_area();
            let rect = placement::Rect {
                x: wa.position.x as f64 / scale,
                y: wa.position.y as f64 / scale,
                width: wa.size.width as f64 / scale,
                height: wa.size.height as f64 / scale,
            };
            placement::default_position(rect, placement::DEFAULT_SIZE)
        }
        _ => (0.0, 0.0),
    };
    let _ = window.set_position(LogicalPosition::new(x, y));
    let _ = window.show();
}
