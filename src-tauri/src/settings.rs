//! 사용자 설정: 모델, 기본값, 로드, get_settings 명령.

use crate::store;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use chrono::NaiveTime;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub version: u32,
    pub todo_cleanup_time: String,
    pub calendar_refresh_times: Vec<String>,
    /// None = 런타임에 `%USERPROFILE%\DesktopWidget\logs` (문서 폴더는 OneDrive 동기화 때문에 쓰지 않음)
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

/// `"HH:MM"`(정확히 5글자, 00~23 / 00~59)만 받는다.
pub fn parse_hhmm(s: &str) -> Option<NaiveTime> {
    let b = s.as_bytes();
    if b.len() != 5 || b[2] != b':' {
        return None;
    }
    let num = |x: &[u8]| -> Option<u32> {
        x.iter().all(u8::is_ascii_digit).then(|| ((x[0] - b'0') * 10 + (x[1] - b'0')) as u32)
    };
    NaiveTime::from_hms_opt(num(&b[0..2])?, num(&b[3..5])?, 0)
}

impl Settings {
    /// 잘못된 값을 기본값(또는 허용 범위)으로 고친다. 고친 항목마다 설명 한 줄을 돌려준다.
    /// 설정을 읽을 때 쓰고, 5단계의 설정 저장 명령도 같은 함수를 쓴다.
    pub fn sanitize(mut self) -> (Settings, Vec<String>) {
        let d = Settings::default();
        let mut notes = Vec::new();
        if self.opacity.is_nan() {
            notes.push(format!("opacity가 숫자가 아니라 {}로 바꿉니다", d.opacity));
            self.opacity = d.opacity;
        } else if !(0.0..=1.0).contains(&self.opacity) {
            let fixed = self.opacity.clamp(0.0, 1.0);
            notes.push(format!("opacity {}는 0~1 밖이라 {fixed}로 바꿉니다", self.opacity));
            self.opacity = fixed;
        }
        if parse_hhmm(&self.todo_cleanup_time).is_none() {
            notes.push(format!(
                "todoCleanupTime {:?}가 HH:MM 형식이 아니라 {}로 바꿉니다",
                self.todo_cleanup_time, d.todo_cleanup_time
            ));
            self.todo_cleanup_time = d.todo_cleanup_time;
        }
        if self.calendar_refresh_times.iter().any(|t| parse_hhmm(t).is_none()) {
            notes.push(format!(
                "calendarRefreshTimes {:?}에 HH:MM이 아닌 값이 있어 {:?}로 바꿉니다",
                self.calendar_refresh_times, d.calendar_refresh_times
            ));
            self.calendar_refresh_times = d.calendar_refresh_times;
        }
        if self.log_dir.as_deref().is_some_and(|p| p.trim().is_empty()) {
            notes.push("logDir가 비어 있어 기본 로그 폴더를 씁니다".into());
            self.log_dir = None;
        }
        (self, notes)
    }
}

/// 할일 로그 폴더: 설정값, 없으면 `<사용자 폴더>\DesktopWidget\logs`.
pub fn log_dir(s: &Settings, home: &Path) -> PathBuf {
    match &s.log_dir {
        Some(p) => PathBuf::from(p),
        None => home.join("DesktopWidget").join("logs"),
    }
}

/// 설정을 읽는다. 읽기 실패(권한 등)·손상 파일은 기본값으로 계속하고 설명을 돌려준다.
pub fn load(app_data_dir: &Path) -> (Settings, Vec<String>) {
    match store::load_or_default(&settings_path(app_data_dir)) {
        Ok(l) => {
            let notes = l
                .preserved_corrupt
                .map(|p| format!("손상된 설정 파일을 보존하고 기본값을 씁니다: {}", p.display()))
                .into_iter()
                .collect();
            (l.value, notes)
        }
        Err(e) => (Settings::default(), vec![format!("설정을 읽지 못해 기본값을 씁니다: {e}")]),
    }
}

/// 앱 시작 시 호출: 읽기 → 검증 → 파일이 없거나(처음·손상 보존 직후) 값을 고쳤으면 다시 저장.
/// 돌려준 설명은 호출한 쪽이 startup.log에 기록한다.
pub fn init(app_data_dir: &Path) -> (Settings, Vec<String>) {
    let path = settings_path(app_data_dir);
    let (loaded, mut notes) = load(app_data_dir);
    let (settings, fixes) = loaded.sanitize();
    let fixed_something = !fixes.is_empty();
    notes.extend(fixes);
    if fixed_something || !path.exists() {
        if let Err(e) = store::save_atomic(&path, &settings) {
            notes.push(format!("설정을 저장하지 못했습니다: {e}"));
        }
    }
    (settings, notes)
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
    fn parse_hhmm_accepts_only_valid_times() {
        assert_eq!(parse_hhmm("06:00"), chrono::NaiveTime::from_hms_opt(6, 0, 0));
        assert_eq!(parse_hhmm("23:59"), chrono::NaiveTime::from_hms_opt(23, 59, 0));
        for bad in ["6:00", "24:00", "12:60", "", "06:00:00", "ab:cd"] {
            assert_eq!(parse_hhmm(bad), None, "{bad}");
        }
    }

    #[test]
    fn sanitize_fixes_bad_values_and_reports_them() {
        let s = Settings {
            opacity: 3.0,
            todo_cleanup_time: "25:00".into(),
            calendar_refresh_times: vec!["08:00".into(), "x".into()],
            log_dir: Some("  ".into()),
            ..Settings::default()
        };
        let (fixed, notes) = s.sanitize();
        assert_eq!(fixed.opacity, 1.0);
        assert_eq!(fixed.todo_cleanup_time, "06:00");
        assert_eq!(fixed.calendar_refresh_times, vec!["08:00", "13:00"]);
        assert_eq!(fixed.log_dir, None);
        assert_eq!(notes.len(), 4);
    }

    #[test]
    fn sanitize_turns_nan_opacity_into_default() {
        let s = Settings { opacity: f64::NAN, ..Settings::default() };
        let (fixed, notes) = s.sanitize();
        assert_eq!(fixed.opacity, 0.85);
        assert_eq!(notes.len(), 1);
    }

    #[test]
    fn sanitize_keeps_good_settings_untouched() {
        let (fixed, notes) = Settings::default().sanitize();
        assert_eq!(fixed, Settings::default());
        assert!(notes.is_empty());
    }

    #[test]
    fn init_rewrites_defaults_after_corrupt_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(settings_path(dir.path()), "{ broken").unwrap();
        let (s, notes) = init(dir.path());
        assert_eq!(s, Settings::default());
        assert!(settings_path(dir.path()).exists());
        assert!(notes.iter().any(|n| n.contains("corrupt")));
    }

    #[test]
    fn log_dir_defaults_to_home_subfolder() {
        // 2026-12-03 결정: 문서 폴더는 OneDrive로 동기화될 수 있어(NFR-2) 사용자 폴더 바로 아래를 쓴다.
        let home = std::path::Path::new(r"C:\Users\김철수");
        assert_eq!(
            log_dir(&Settings::default(), home),
            std::path::PathBuf::from(r"C:\Users\김철수\DesktopWidget\logs")
        );
        let custom = Settings { log_dir: Some(r"D:\로그".into()), ..Settings::default() };
        assert_eq!(log_dir(&custom, home), std::path::PathBuf::from(r"D:\로그"));
    }

    #[test]
    fn load_from_empty_dir_returns_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(dir.path()), (Settings::default(), vec![]));
    }
}
