mod placement;
mod settings;
mod store;
mod tray;

use std::sync::Mutex;
use tauri::{LogicalPosition, Manager, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::bring_to_front(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let loaded = settings::init(&data_dir);
            sync_autostart(app.handle(), loaded.autostart);
            app.manage(settings::SettingsState(Mutex::new(loaded)));
            tray::setup_tray(app.handle())?;
            place_and_show(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::Focused(false) = event {
                if let Some(w) = window.app_handle().get_webview_window(tray::MAIN) {
                    tray::send_to_bottom(&w);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![settings::get_settings])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// 설정의 `autostart` 값과 Windows 자동 실행 등록 상태를 맞춘다 (NFR-D.5).
/// 실패해도 앱은 계속 실행한다.
fn sync_autostart(app: &tauri::AppHandle, wanted: bool) {
    use tauri_plugin_autostart::ManagerExt;
    let al = app.autolaunch();
    let result = match al.is_enabled() {
        Ok(true) if !wanted => al.disable(),
        Ok(false) if wanted => al.enable(),
        Ok(_) => Ok(()),
        Err(e) => Err(e),
    };
    if let Err(e) = result {
        eprintln!("자동 실행 설정을 맞추지 못했습니다: {e}");
    }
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
