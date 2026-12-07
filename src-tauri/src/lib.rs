mod autostart;
mod calendar;
mod data;
mod favorites;
mod hotkey;
mod hotkey_rules;
mod placement;
mod reminders;
mod rule_images;
mod scheduler;
mod secrets;
mod settings;
mod shortcuts;
mod startup_log;
mod store;
mod todo_log;
mod todos;
mod tray;
mod window_place;

use std::sync::Mutex;
use tauri::{Manager, PhysicalPosition, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    startup_log::record_start();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::bring_to_front(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(hotkey::plugin())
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
            place_and_show(app.handle(), &data_dir);
            app.manage(hotkey::HotkeyState(Mutex::new(hotkey::HotkeyStatus::default())));
            hotkey::init(app.handle(), &data_dir);
            // 스케줄러가 캘린더 갱신 잠금을 쓰므로 그 전에 둔다.
            app.manage(calendar::CalendarState::default());
            // 주소가 하나뿐이던 때의 항목을 목록으로 옮긴다(첫 갱신 전에).
            for n in calendar::manage::migrate_legacy(&app.state::<settings::SettingsState>(), &data_dir, &secrets::Keyring) {
                startup_log::problem(&data_dir, &n);
            }
            // 시작하자마자 한 번 확인(꺼져 있던 동안 놓친 아침 정리·캘린더) → 이후 최대 5분 간격.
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
            settings::set_calendar_refresh_times,
            settings::set_opacity,
            window_place::list_monitors,
            window_place::apply_window,
            hotkey::get_hotkey_status,
            hotkey::set_hotkey,
            hotkey::set_hotkey_recording,
            tray::bring_widget_to_front,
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
            calendar::get_calendar_view,
            calendar::get_calendar_status,
            calendar::refresh_calendar,
            calendar::add_calendar,
            calendar::rename_calendar,
            calendar::remove_calendar,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}


/// 설정대로(모니터·자리·크기) 창을 놓고 보여 준다. 저장된 모니터가 없으면 startup.log에 남긴다.
fn place_and_show(app: &tauri::AppHandle, data_dir: &std::path::Path) {
    let Some(window) = app.get_webview_window(tray::MAIN) else {
        return;
    };
    let wanted = app.state::<settings::SettingsState>().0.lock().expect("settings lock poisoned").window.clone();
    match window_place::place(app, &wanted) {
        Some(plan) => {
            if plan.monitor_missing {
                let infos = window_place::monitor_infos(&window).1;
                let names: Vec<&str> = infos.iter().filter_map(|m| m.name.as_deref()).collect();
                startup_log::problem(
                    data_dir,
                    &format!(
                        "모니터 {}를 찾지 못해 주 모니터에 띄웁니다 (연결된 모니터: {})",
                        wanted.monitor.as_deref().unwrap_or(""),
                        names.join(", ")
                    ),
                );
            }
        }
        None => {
            let _ = window.set_position(PhysicalPosition::new(0, 0));
        }
    }
    let _ = window.show();
}
