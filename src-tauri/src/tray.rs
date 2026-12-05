//! 트레이 아이콘과 창 층(맨 앞 ↔ 바탕화면 고정) 전환.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager, WebviewWindow};

pub const MAIN: &str = "main";

/// 위젯이 지금 맨 앞인지. `bring_to_front`가 켜고 `send_to_bottom`이 끈다 (단축키 전환용).
static FRONT: AtomicBool = AtomicBool::new(false);

fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(MAIN)
}

/// 앱 창에 가려진 위젯을 잠깐 맨 앞으로 꺼낸다. 포커스를 잃으면 `send_to_bottom`.
pub fn bring_to_front(app: &AppHandle) {
    if let Some(w) = main_window(app) {
        FRONT.store(true, Ordering::SeqCst);
        let _ = w.set_always_on_bottom(false);
        let _ = w.set_always_on_top(true);
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// ⚙ 설정을 열 때 위젯을 맨 앞으로 (프론트 명령).
#[tauri::command]
pub fn bring_widget_to_front(app: AppHandle) {
    bring_to_front(&app);
}

/// 다시 다른 앱 창 아래로 깔리게 한다.
pub fn send_to_bottom(window: &WebviewWindow) {
    FRONT.store(false, Ordering::SeqCst);
    let _ = window.set_always_on_top(false);
    let _ = window.set_always_on_bottom(true);
}

/// 맨 앞이면 바닥으로, 아니면 맨 앞으로 (전역 단축키).
pub fn toggle_front(app: &AppHandle) {
    if FRONT.load(Ordering::SeqCst) {
        if let Some(w) = main_window(app) {
            send_to_bottom(&w);
        }
    } else {
        bring_to_front(app);
    }
}

fn toggle_visible(app: &AppHandle) {
    if let Some(w) = main_window(app) {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
        } else {
            let _ = w.show();
        }
    }
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let toggle = MenuItem::with_id(app, "toggle", "보이기/숨기기", true, None::<&str>)?;
    let front = MenuItem::with_id(app, "front", "맨 앞으로 보이기", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "종료", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&toggle, &front, &quit])?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .tooltip("DesktopWidget")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "toggle" => toggle_visible(app),
            "front" => bring_to_front(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                bring_to_front(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}
