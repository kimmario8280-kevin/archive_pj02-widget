//! 사용자 설정: 모델, 기본값, 로드, get_settings 명령.

use crate::store;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub version: u32,
    pub todo_cleanup_time: String,
    pub calendar_refresh_times: Vec<String>,
    /// None = 런타임에 `%USERPROFILE%\Documents\DesktopWidget\logs`
    pub log_dir: Option<String>,
    pub opacity: f64,
    pub locked: bool,
    pub click_through: bool,
    // 자동 실행(autostart)은 2026-12-03 사용자 결정으로 제거 — 옛 파일의 값은 무시된다.
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            todo_cleanup_time: "06:00".into(),
            calendar_refresh_times: vec!["08:00".into(), "13:00".into()],
            log_dir: None,
            opacity: 0.85,
            locked: true,
            click_through: false,
        }
    }
}

pub struct SettingsState(pub Mutex<Settings>);

pub fn settings_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("settings.json")
}

/// 설정을 읽는다. 읽기 실패(권한 등)는 기록만 하고 기본값으로 계속 실행한다.
pub fn load(app_data_dir: &Path) -> Settings {
    store::load_or_default(&settings_path(app_data_dir)).unwrap_or_else(|e| {
        eprintln!("설정을 읽지 못해 기본값을 사용합니다: {e}");
        Settings::default()
    })
}

/// 앱 시작 시 호출: 설정을 읽고, 파일이 없었으면 기본값을 한 번 기록한다.
pub fn init(app_data_dir: &Path) -> Settings {
    let path = settings_path(app_data_dir);
    let existed = path.exists();
    let settings = load(app_data_dir);
    if !existed {
        if let Err(e) = store::save_atomic(&path, &settings) {
            eprintln!("기본 설정을 저장하지 못했습니다: {e}");
        }
    }
    settings
}

#[tauri::command]
pub fn get_settings(state: tauri::State<SettingsState>) -> Settings {
    state.0.lock().expect("settings lock poisoned").clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_spec() {
        let s = Settings::default();
        assert_eq!(s.version, 1);
        assert_eq!(s.todo_cleanup_time, "06:00");
        assert_eq!(s.calendar_refresh_times, vec!["08:00", "13:00"]);
        assert_eq!(s.log_dir, None);
        assert_eq!(s.opacity, 0.85);
        assert!(s.locked && !s.click_through);
    }

    #[test]
    fn old_file_with_autostart_still_loads_and_drops_it() {
        // 2026-12-03 자동 실행 기능 제거 전의 settings.json
        let s: Settings =
            serde_json::from_str(r#"{"version":1,"opacity":0.7,"autostart":true}"#).unwrap();
        assert_eq!(s.opacity, 0.7);
        let j = serde_json::to_value(&s).unwrap();
        assert!(j.get("autostart").is_none());
    }

    #[test]
    fn json_uses_camel_case() {
        let j = serde_json::to_value(Settings::default()).unwrap();
        assert!(j.get("todoCleanupTime").is_some());
        assert!(j.get("calendarRefreshTimes").is_some());
    }

    #[test]
    fn missing_fields_are_filled_with_defaults() {
        let s: Settings = serde_json::from_str(r#"{"version":1,"opacity":0.5}"#).unwrap();
        assert_eq!(s.opacity, 0.5);
        assert_eq!(s.todo_cleanup_time, "06:00");
    }

    #[test]
    fn load_from_empty_dir_returns_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(dir.path()), Settings::default());
    }
}
