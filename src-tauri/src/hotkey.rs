//! 전역 단축키: 맨 앞 ↔ 바닥 전환. `tauri-plugin-global-shortcut`을 Rust에서만 등록한다.
//! 등록된 단축키는 항상 하나뿐이라, 눌렸을 때 어떤 키인지 비교하지 않는다.

use crate::settings::{self, SettingsState};
use crate::{hotkey_rules, startup_log, tray};
use serde::Serialize;
use std::path::Path;
use std::sync::Mutex;
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// 등록 실패(다른 프로그램이 이미 쓰는 조합 등) 때 화면에 보일 문구.
pub const CONFLICT: &str = "이미 다른 프로그램이 쓰는 조합이에요";

/// 프론트로 그대로 보내는 단축키 상태.
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyStatus {
    /// 설정된 키 (None = 끔).
    pub hotkey: Option<String>,
    /// OS에 등록됐는지.
    pub registered: bool,
    /// 등록 실패 이유.
    pub error: Option<String>,
}

pub struct HotkeyState(pub Mutex<HotkeyStatus>);

/// 설정 형식(`Ctrl+Alt+W`, `hotkey_rules::normalize` 결과)을 플러그인 단축키로.
fn to_shortcut(s: &str) -> Result<Shortcut, String> {
    s.parse::<Shortcut>().map_err(|e| e.to_string())
}

fn register(app: &AppHandle, s: &str) -> Result<(), String> {
    app.global_shortcut().register(to_shortcut(s)?).map_err(|e| e.to_string())
}

fn unregister(app: &AppHandle, s: &str) {
    if let Ok(sc) = to_shortcut(s) {
        let _ = app.global_shortcut().unregister(sc);
    }
}

fn is_registered(app: &AppHandle, s: &str) -> bool {
    to_shortcut(s).is_ok_and(|sc| app.global_shortcut().is_registered(sc))
}

/// 등록돼 있지 않으면 등록한다 (이미 등록돼 있으면 그대로).
fn ensure_registered(app: &AppHandle, s: &str) -> Result<(), String> {
    if is_registered(app, s) {
        Ok(())
    } else {
        register(app, s)
    }
}

pub fn plugin() -> TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                tray::toggle_front(app);
            }
        })
        .build()
}

/// 앱 시작 시: 설정의 키를 등록한다. 실패하면 startup.log에 남기고 상태에 이유를 기억한다(앱은 계속).
pub fn init(app: &AppHandle, data_dir: &Path) {
    let hotkey = app.state::<SettingsState>().0.lock().expect("settings lock poisoned").hotkey.clone();
    let mut status = HotkeyStatus { hotkey: hotkey.clone(), registered: false, error: None };
    if let Some(k) = &hotkey {
        match register(app, k) {
            Ok(()) => status.registered = true,
            Err(e) => {
                startup_log::problem(data_dir, &format!("단축키 {k}를 등록하지 못했습니다: {e}"));
                status.error = Some(CONFLICT.into());
            }
        }
    }
    *app.state::<HotkeyState>().0.lock().expect("hotkey lock poisoned") = status;
}

/// async 필수: sync 명령은 메인 스레드에서 돈다. `set_hotkey` 등은 이 잠금을 쥔 채
/// 플러그인 `register`/`unregister`(내부에서 메인 스레드 작업을 기다림)를 부르므로,
/// 메인 스레드가 이 잠금을 기다리면 서로 기다려 앱이 멈춘다. 이 잠금을 잡는 명령은 모두 async로.
#[tauri::command(async)]
pub fn get_hotkey_status(state: tauri::State<HotkeyState>) -> HotkeyStatus {
    state.0.lock().expect("hotkey lock poisoned").clone()
}

/// 단축키를 바꾸거나(`Some`) 끈다(`None`). 새 키가 등록돼야 옛 키를 풀고 저장한다.
/// 실패하면 옛 키를 다시 등록해 두고 Err(화면 문구).
#[tauri::command(async)]
pub fn set_hotkey(
    app: AppHandle,
    state: tauri::State<HotkeyState>,
    settings_state: tauri::State<SettingsState>,
    hotkey: Option<String>,
) -> Result<HotkeyStatus, String> {
    let dir = app.path().app_data_dir().map_err(|e| format!("설정을 저장하지 못했습니다: {e}"))?;
    let mut st = state.0.lock().expect("hotkey lock poisoned");
    let old = st.hotkey.clone();
    let restore_old = |st: &mut HotkeyStatus| {
        if let Some(o) = &old {
            if st.registered && ensure_registered(&app, o).is_err() {
                st.registered = false;
                st.error = Some(CONFLICT.into());
            }
        }
    };
    let Some(raw) = hotkey else {
        settings::save_key_to(&settings_state, &dir, "hotkey", &None::<String>, "단축키", |s, v| s.hotkey = v)?;
        if let Some(o) = &old {
            unregister(&app, o);
        }
        *st = HotkeyStatus::default();
        return Ok(st.clone());
    };
    let new = hotkey_rules::normalize(&raw)?;
    if old.as_deref() == Some(new.as_str()) {
        // 같은 키: 녹음 중 잠시 풀었을 수 있으니 다시 등록만 한다.
        return match ensure_registered(&app, &new) {
            Ok(()) => {
                *st = HotkeyStatus { hotkey: Some(new), registered: true, error: None };
                Ok(st.clone())
            }
            Err(_) => Err(CONFLICT.into()),
        };
    }
    if register(&app, &new).is_err() {
        restore_old(&mut st);
        return Err(CONFLICT.into());
    }
    let new_value = Some(new.clone());
    if let Err(e) = settings::save_key_to(&settings_state, &dir, "hotkey", &new_value, "단축키", |s, v| s.hotkey = v) {
        unregister(&app, &new);
        restore_old(&mut st);
        return Err(e);
    }
    if let Some(o) = &old {
        unregister(&app, o);
    }
    *st = HotkeyStatus { hotkey: Some(new), registered: true, error: None };
    Ok(st.clone())
}

/// 키를 녹음하는 동안 지금 단축키를 잠시 푼다(`true`) / 다시 등록한다(`false`). 상태는 바꾸지 않는다.
#[tauri::command(async)]
pub fn set_hotkey_recording(app: AppHandle, state: tauri::State<HotkeyState>, on: bool) {
    let st = state.0.lock().expect("hotkey lock poisoned");
    let Some(k) = st.hotkey.as_deref() else { return };
    if on {
        unregister(&app, k);
    } else if st.registered {
        let _ = ensure_registered(&app, k);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_allowed_combo_parses_as_plugin_shortcut() {
        for s in ["Ctrl+Alt+W", "Ctrl+Shift+F5", "Alt+1", "Ctrl+Alt+Shift+Z", "Ctrl+F12"] {
            let n = crate::hotkey_rules::normalize(s).unwrap();
            assert!(n.parse::<tauri_plugin_global_shortcut::Shortcut>().is_ok(), "{n}");
        }
    }

    #[test]
    fn status_json_is_camel_case() {
        let s = super::HotkeyStatus { hotkey: Some("Ctrl+Alt+W".into()), registered: true, error: None };
        let j = serde_json::to_value(s).unwrap();
        assert_eq!(j["hotkey"], "Ctrl+Alt+W");
        assert_eq!(j["registered"], true);
        assert!(j.get("error").is_some());
    }
}
