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
    /// 위젯 창: 띄울 모니터·크기(논리 픽셀). 작업 영역 가운데에 놓는다.
    pub window: WindowSettings,
    /// 열·섹션 칸 비율 (경계를 끌면 `save_layout`으로 저장).
    pub layout: Layout,
    /// 규칙 이미지 가로·세로 최대 픽셀. 넘으면 등록 거절.
    pub rule_image_max_px: u32,
    /// 규칙 이미지 최대 장수 (메모리 NFR-1 — 2장에 약 191MB). 넘으면 등록 거절.
    pub rule_image_max_count: u32,
    /// 맨 앞 ↔ 바닥 전환 전역 단축키(`Ctrl+Alt+Shift+<키>` 형식). JSON `null` = 끔.
    pub hotkey: Option<String>,
    /// 등록한 캘린더(이름·색). ICS 주소는 여기 없고 자격 증명 관리자에만 있다(NFR-3).
    pub calendars: Vec<CalendarEntry>,
}

/// 캘린더 하나. `id`는 자격 증명 항목 이름(`ics-url.<id>`)과 캐시의 키.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CalendarEntry {
    pub id: String,
    pub name: String,
    /// 색 번호 0~4 (화면 CSS `color-N`).
    pub color: u8,
}

pub const DEFAULT_HOTKEY: &str = "Ctrl+Alt+W";

/// 설정 파일 형식 버전. 2 = 캘린더 갱신 기본값 13:00 → 12:00 (2026-12-05).
pub const SETTINGS_VERSION: u32 = 2;

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            todo_cleanup_time: "06:00".into(),
            calendar_refresh_times: vec!["08:00".into(), "12:00".into()],
            log_dir: None,
            opacity: 0.85,
            locked: true,
            click_through: false,
            window: WindowSettings::default(),
            layout: Layout::default(),
            rule_image_max_px: 4000,
            rule_image_max_count: 3,
            hotkey: Some(DEFAULT_HOTKEY.into()),
            calendars: Vec::new(),
        }
    }
}

/// 창 최소 크기(논리 픽셀). 이보다 작으면 기본 크기로 고친다.
pub const MIN_WINDOW: (f64, f64) = (400.0, 300.0);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct WindowSettings {
    /// 모니터 이름(예: `\\.\DISPLAY2`). None이거나 못 찾으면 주 모니터.
    pub monitor: Option<String>,
    /// 작업 영역 안의 자리(가운데·4모서리).
    pub anchor: Anchor,
    pub width: f64,
    pub height: f64,
}

impl Default for WindowSettings {
    fn default() -> Self {
        Self { monitor: None, anchor: Anchor::Center, width: 1536.0, height: 1000.0 }
    }
}

/// 위젯 자리. 모르는 문자열은 `Unknown`으로 읽어(파일 전체를 손상으로 보지 않게) sanitize가 `Center`로 고친다.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum Anchor {
    #[default]
    Center,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    #[serde(other)]
    Unknown,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Layout {
    /// 3열의 폭 비율.
    pub columns: Vec<f64>,
    /// 열마다 위·아래 섹션 높이 비율 (3열 × 2개).
    pub rows: Vec<Vec<f64>>,
}

impl Default for Layout {
    fn default() -> Self {
        Self { columns: vec![1.0, 1.2, 1.2], rows: vec![vec![1.0, 1.0]; 3] }
    }
}

impl Layout {
    /// columns 3개, rows 3개×각 2개, 모두 유한한 양수.
    pub fn is_valid(&self) -> bool {
        let ok = |v: &f64| v.is_finite() && *v > 0.0;
        self.columns.len() == 3
            && self.columns.iter().all(ok)
            && self.rows.len() == 3
            && self.rows.iter().all(|r| r.len() == 2 && r.iter().all(ok))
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

/// 캘린더 갱신 시각: 정확히 2개, 각각 HH:MM, 서로 달라야 한다.
pub fn validate_refresh_times(times: &[String]) -> Result<(), String> {
    if times.len() != 2 {
        return Err("갱신 시각은 2개여야 합니다".into());
    }
    if times.iter().any(|t| parse_hhmm(t).is_none()) {
        return Err("갱신 시각은 HH:MM 형식이어야 합니다".into());
    }
    if times[0] == times[1] {
        return Err("갱신 시각 2개가 서로 달라야 합니다".into());
    }
    Ok(())
}

/// 옛 형식 설정을 1회 전환한다. v1의 옛 기본값 `["08:00","13:00"]`만 `["08:00","12:00"]`로 바꾸고
/// (사용자가 직접 고른 값은 두고) 버전을 올린다. 갱신 시각을 바꿨으면 설명을 돌려준다.
pub fn migrate(mut s: Settings) -> (Settings, Option<String>) {
    let mut note = None;
    if s.version < 2 {
        if s.calendar_refresh_times == ["08:00", "13:00"] {
            s.calendar_refresh_times = vec!["08:00".into(), "12:00".into()];
            note = Some("calendarRefreshTimes 옛 기본값 08:00·13:00을 08:00·12:00으로 바꿉니다".into());
        }
        s.version = SETTINGS_VERSION;
    }
    (s, note)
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
        if let Err(e) = validate_refresh_times(&self.calendar_refresh_times) {
            notes.push(format!(
                "calendarRefreshTimes {:?}: {e} — {:?}로 바꿉니다",
                self.calendar_refresh_times, d.calendar_refresh_times
            ));
            self.calendar_refresh_times = d.calendar_refresh_times;
        }
        if self.log_dir.as_deref().is_some_and(|p| p.trim().is_empty()) {
            notes.push("logDir가 비어 있어 기본 로그 폴더를 씁니다".into());
            self.log_dir = None;
        }
        let (w, h) = (self.window.width, self.window.height);
        if !(w.is_finite() && h.is_finite() && w >= MIN_WINDOW.0 && h >= MIN_WINDOW.1) {
            notes.push(format!(
                "window 크기 {w}×{h}가 {}×{}보다 작거나 숫자가 아니라 {}×{}로 바꿉니다",
                MIN_WINDOW.0, MIN_WINDOW.1, d.window.width, d.window.height
            ));
            self.window.width = d.window.width;
            self.window.height = d.window.height;
        }
        if !self.layout.is_valid() {
            notes.push("layout 칸 비율이 올바르지 않아 기본값으로 바꿉니다".into());
            self.layout = d.layout;
        }
        if self.rule_image_max_px == 0 {
            notes.push(format!("ruleImageMaxPx가 0이라 {}로 바꿉니다", d.rule_image_max_px));
            self.rule_image_max_px = d.rule_image_max_px;
        }
        if self.rule_image_max_count == 0 {
            notes.push(format!("ruleImageMaxCount가 0이라 {}로 바꿉니다", d.rule_image_max_count));
            self.rule_image_max_count = d.rule_image_max_count;
        }
        if self.window.anchor == Anchor::Unknown {
            notes.push("window.anchor가 알 수 없는 값이라 center로 바꿉니다".into());
            self.window.anchor = Anchor::Center;
        }
        if let Some(h) = &self.hotkey {
            match crate::hotkey_rules::normalize(h) {
                Ok(n) => self.hotkey = Some(n),
                Err(e) => {
                    notes.push(format!("hotkey {h:?}를 쓸 수 없어({e}) {DEFAULT_HOTKEY}로 바꿉니다"));
                    self.hotkey = d.hotkey;
                }
            }
        }
        let (calendars, fixed) = crate::calendar::list::sanitize(std::mem::take(&mut self.calendars));
        self.calendars = calendars;
        if fixed {
            notes.push("calendars 목록에서 잘못된 항목(중복·5개 초과·색·이름)을 고칩니다".into());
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
    let old_version = loaded.version;
    let (settings, fixes) = loaded.sanitize();
    let (settings, migrated) = migrate(settings);
    let fixed_something = !fixes.is_empty() || settings.version != old_version;
    notes.extend(fixes);
    notes.extend(migrated);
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

/// 칸 비율만 바꿔 저장한다. 파일을 다시 읽어 `layout` 칸만 바꾸므로,
/// 앱이 켜진 동안 손으로 고친 다른 값(창 모니터·로그 폴더 등)을 덮어쓰지 않는다.
/// 파일을 읽지 못하거나(잠금·권한) 깨져 있으면 덮어쓰지 않고 거절한다. 파일이 없으면 메모리 설정 전체를 쓴다.
/// 메모리 값은 저장에 성공했을 때만 바꾼다.
pub fn save_layout_to(state: &SettingsState, app_data_dir: &Path, layout: Layout) -> Result<(), String> {
    if !layout.is_valid() {
        return Err("칸 비율 값이 올바르지 않습니다".into());
    }
    save_key_to(state, app_data_dir, "layout", &layout, "칸 크기", |s, v| s.layout = v)
}

/// 설정의 최상위 키 하나만 바꿔 저장한다. 파일을 다시 읽어 `key` 칸만 바꾸므로,
/// 앱이 켜진 동안 손으로 고친 다른 값을 덮어쓰지 않는다.
/// 파일을 읽지 못하거나(잠금·권한) 깨져 있으면 덮어쓰지 않고 거절한다. 파일이 없으면 메모리 설정 전체를 쓴다.
/// 메모리 값은 저장에 성공했을 때만 `set`으로 바꾼다. `what`은 오류 문구용("칸 크기", "위치", "단축키").
pub fn save_key_to<T: Serialize + Clone>(
    state: &SettingsState,
    app_data_dir: &Path,
    key: &str,
    value: &T,
    what: &str,
    set: impl FnOnce(&mut Settings, T),
) -> Result<(), String> {
    let path = settings_path(app_data_dir);
    let mut s = state.0.lock().expect("settings lock poisoned");
    let refuse = |e: String| format!("설정 파일을 읽지 못해 {what}를 저장하지 않았습니다: {e}");
    let mut doc = match std::fs::read_to_string(&path) {
        Ok(text) => match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(v) if v.is_object() => v,
            Ok(_) => return Err(refuse("JSON 객체가 아닙니다".into())),
            Err(e) => return Err(refuse(e.to_string())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            serde_json::to_value(&*s).map_err(|e| format!("설정을 저장하지 못했습니다: {e}"))?
        }
        Err(e) => return Err(refuse(e.to_string())),
    };
    doc[key] = serde_json::to_value(value).map_err(|e| format!("설정을 저장하지 못했습니다: {e}"))?;
    store::save_atomic(&path, &doc).map_err(|e| format!("설정을 저장하지 못했습니다: {e}"))?;
    set(&mut s, value.clone());
    Ok(())
}

/// ⚙ 캘린더 갱신 시각 저장. 검사 → `calendarRefreshTimes` 키만 저장.
pub fn set_refresh_times_to(state: &SettingsState, app_data_dir: &Path, times: Vec<String>) -> Result<(), String> {
    validate_refresh_times(&times)?;
    save_key_to(state, app_data_dir, "calendarRefreshTimes", &times, "갱신 시각", |s, v| {
        s.calendar_refresh_times = v
    })
}

#[tauri::command(async)]
pub fn set_calendar_refresh_times(
    app: tauri::AppHandle,
    state: tauri::State<SettingsState>,
    times: Vec<String>,
) -> Result<(), String> {
    use tauri::Manager;
    let dir = app.path().app_data_dir().map_err(|e| format!("설정을 저장하지 못했습니다: {e}"))?;
    set_refresh_times_to(&state, &dir, times)
}

/// ⚙ 투명도(배경 진하기) 저장. 0~1만 → `opacity` 키만 저장.
pub fn set_opacity_to(state: &SettingsState, app_data_dir: &Path, opacity: f64) -> Result<(), String> {
    if !(opacity.is_finite() && (0.0..=1.0).contains(&opacity)) {
        return Err("투명도는 0~1 사이여야 해요".into());
    }
    save_key_to(state, app_data_dir, "opacity", &opacity, "투명도", |s, v| s.opacity = v)
}

/// 슬라이더를 끄는 동안 여러 번 불린다 — 동기 명령(메인 스레드에서 차례대로)이라 마지막 값이 남는다.
#[tauri::command]
pub fn set_opacity(app: tauri::AppHandle, state: tauri::State<SettingsState>, opacity: f64) -> Result<(), String> {
    use tauri::Manager;
    let dir = app.path().app_data_dir().map_err(|e| format!("설정을 저장하지 못했습니다: {e}"))?;
    set_opacity_to(&state, &dir, opacity)
}

#[tauri::command(async)]
pub fn save_layout(
    app: tauri::AppHandle,
    state: tauri::State<SettingsState>,
    layout: Layout,
) -> Result<(), String> {
    use tauri::Manager;
    let dir = app.path().app_data_dir().map_err(|e| format!("설정을 저장하지 못했습니다: {e}"))?;
    save_layout_to(&state, &dir, layout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_spec() {
        let s = Settings::default();
        assert_eq!(s.version, 2);
        assert_eq!(s.todo_cleanup_time, "06:00");
        assert_eq!(s.calendar_refresh_times, vec!["08:00", "12:00"]);
        assert_eq!(s.log_dir, None);
        assert_eq!(s.opacity, 0.85);
        assert!(s.locked && !s.click_through);
        assert_eq!(s.window, WindowSettings { monitor: None, anchor: Anchor::Center, width: 1536.0, height: 1000.0 });
        assert_eq!(s.layout.columns, vec![1.0, 1.2, 1.2]);
        assert_eq!(s.layout.rows, vec![vec![1.0, 1.0]; 3]);
        assert_eq!(s.rule_image_max_px, 4000);
        assert_eq!(s.rule_image_max_count, 3);
    }

    #[test]
    fn old_file_without_phase3_fields_gets_defaults() {
        let s: Settings = serde_json::from_str(r#"{"version":1,"opacity":0.7}"#).unwrap();
        let d = Settings::default();
        assert_eq!(s.window, d.window);
        assert_eq!(s.layout, d.layout);
        assert_eq!(s.rule_image_max_px, 4000);
    }

    #[test]
    fn sanitize_fixes_bad_window_layout_and_max_px() {
        let s = Settings {
            window: WindowSettings { monitor: Some(r"\\.\DISPLAY2".into()), anchor: Anchor::Center, width: 0.0, height: 1000.0 },
            layout: Layout { columns: vec![1.0, -1.0, 1.0], rows: vec![vec![1.0, 1.0]] },
            rule_image_max_px: 0,
            ..Settings::default()
        };
        let (fixed, notes) = s.sanitize();
        let d = Settings::default();
        assert_eq!(fixed.window.monitor.as_deref(), Some(r"\\.\DISPLAY2"));
        assert_eq!((fixed.window.width, fixed.window.height), (d.window.width, d.window.height));
        assert_eq!(fixed.layout, d.layout);
        assert_eq!(fixed.rule_image_max_px, 4000);
        assert_eq!(notes.len(), 3, "{notes:?}");
    }

    #[test]
    fn sanitize_rejects_small_or_non_finite_window() {
        for (w, h) in [(399.0, 600.0), (800.0, 299.0), (f64::NAN, 600.0), (f64::INFINITY, 600.0)] {
            let s = Settings { window: WindowSettings { monitor: None, anchor: Anchor::Center, width: w, height: h }, ..Settings::default() };
            let (fixed, notes) = s.sanitize();
            assert_eq!(fixed.window, WindowSettings::default(), "{w}x{h}");
            assert_eq!(notes.len(), 1);
        }
    }

    #[test]
    fn layout_validity() {
        assert!(Layout::default().is_valid());
        let bad = [
            Layout { columns: vec![1.0, 1.0], ..Layout::default() },
            Layout { columns: vec![1.0, 0.0, 1.0], ..Layout::default() },
            Layout { columns: vec![1.0, f64::NAN, 1.0], ..Layout::default() },
            Layout { rows: vec![vec![1.0, 1.0], vec![1.0, 1.0], vec![1.0]], ..Layout::default() },
            Layout { rows: vec![vec![1.0, 1.0]; 2], ..Layout::default() },
        ];
        for l in bad {
            assert!(!l.is_valid(), "{l:?}");
        }
    }

    #[test]
    fn save_layout_to_rejects_invalid_and_persists_valid() {
        let dir = tempfile::tempdir().unwrap();
        let state = SettingsState(Mutex::new(Settings::default()));
        let bad = Layout { columns: vec![1.0, -1.0, 1.0], ..Layout::default() };
        assert_eq!(
            save_layout_to(&state, dir.path(), bad),
            Err("칸 비율 값이 올바르지 않습니다".to_string())
        );
        assert!(!settings_path(dir.path()).exists());

        let good = Layout { columns: vec![1.5, 1.0, 0.7], rows: vec![vec![2.0, 1.0], vec![1.0, 1.0], vec![0.5, 1.5]] };
        save_layout_to(&state, dir.path(), good.clone()).unwrap();
        assert_eq!(state.0.lock().unwrap().layout, good);
        assert_eq!(load(dir.path()).0.layout, good);
    }

    /// 리뷰 I-1: 읽지 못하는 settings.json(잠금·권한 등)을 기본값으로 덮어쓰면 안 된다.
    #[test]
    fn save_layout_to_refuses_when_file_unreadable_and_keeps_memory() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(settings_path(dir.path())).unwrap(); // 파일 자리에 폴더 → 읽기 실패
        let state = SettingsState(Mutex::new(Settings::default()));
        let good = Layout { columns: vec![1.5, 1.0, 0.7], ..Layout::default() };
        let err = save_layout_to(&state, dir.path(), good).unwrap_err();
        assert!(err.starts_with("설정 파일을 읽지 못해 칸 크기를 저장하지 않았습니다"), "{err}");
        assert_eq!(state.0.lock().unwrap().layout, Layout::default());
        assert!(settings_path(dir.path()).is_dir());
    }

    /// 리뷰 I-1: 앱이 켜진 동안 손으로 고친 다른 값은 칸 크기 저장 뒤에도 남아야 한다.
    #[test]
    fn save_layout_to_keeps_other_fields_edited_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let state = SettingsState(Mutex::new(Settings::default()));
        let on_disk = r#"{"version":1,"logDir":"D:\\로그","window":{"monitor":"\\\\.\\DISPLAY2","width":1536,"height":1000},"futureKey":7}"#;
        std::fs::write(settings_path(dir.path()), on_disk).unwrap();
        let good = Layout { columns: vec![1.5, 1.0, 0.7], ..Layout::default() };
        save_layout_to(&state, dir.path(), good.clone()).unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(settings_path(dir.path())).unwrap()).unwrap();
        assert_eq!(v["logDir"], r"D:\로그");
        assert_eq!(v["window"]["monitor"], r"\\.\DISPLAY2");
        assert_eq!(v["futureKey"], 7);
        assert_eq!(serde_json::from_value::<Layout>(v["layout"].clone()).unwrap(), good);
        assert_eq!(state.0.lock().unwrap().layout, good);
    }

    #[test]
    fn save_layout_to_refuses_corrupt_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(settings_path(dir.path()), "{ broken").unwrap();
        let state = SettingsState(Mutex::new(Settings::default()));
        let good = Layout { columns: vec![1.5, 1.0, 0.7], ..Layout::default() };
        assert!(save_layout_to(&state, dir.path(), good).is_err());
        assert_eq!(std::fs::read_to_string(settings_path(dir.path())).unwrap(), "{ broken");
        assert_eq!(state.0.lock().unwrap().layout, Layout::default());
    }

    #[test]
    fn sanitize_fixes_zero_rule_image_max_count() {
        let s = Settings { rule_image_max_count: 0, ..Settings::default() };
        let (fixed, notes) = s.sanitize();
        assert_eq!(fixed.rule_image_max_count, 3);
        assert_eq!(notes.len(), 1);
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
        assert!(j.get("ruleImageMaxPx").is_some());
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
        assert_eq!(fixed.calendar_refresh_times, vec!["08:00", "12:00"]);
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
    fn defaults_include_center_anchor_and_hotkey() {
        let s = Settings::default();
        assert_eq!(s.window.anchor, Anchor::Center);
        assert_eq!(s.hotkey.as_deref(), Some("Ctrl+Alt+W"));
    }

    #[test]
    fn old_file_without_anchor_or_hotkey_gets_defaults_and_null_means_off() {
        let s: Settings = serde_json::from_str(r#"{"window":{"monitor":null,"width":1536,"height":1000}}"#).unwrap();
        assert_eq!(s.window.anchor, Anchor::Center);
        assert_eq!(s.hotkey.as_deref(), Some("Ctrl+Alt+W"));
        let off: Settings = serde_json::from_str(r#"{"hotkey":null}"#).unwrap();
        assert_eq!(off.hotkey, None);
    }

    #[test]
    fn unknown_anchor_and_bad_hotkey_fall_back() {
        let s: Settings = serde_json::from_str(r#"{"window":{"anchor":"middle"},"hotkey":"Shift+A"}"#).unwrap();
        let (fixed, notes) = s.sanitize();
        assert_eq!(fixed.window.anchor, Anchor::Center);
        assert_eq!(fixed.hotkey.as_deref(), Some("Ctrl+Alt+W"));
        assert_eq!(notes.len(), 2, "{notes:?}");
    }

    #[test]
    fn sanitize_normalizes_valid_hotkey() {
        let s = Settings { hotkey: Some("alt+ctrl+k".into()), ..Settings::default() };
        assert_eq!(s.sanitize().0.hotkey.as_deref(), Some("Ctrl+Alt+K"));
    }

    #[test]
    fn anchor_json_is_camel_case() {
        assert_eq!(serde_json::to_value(Anchor::TopRight).unwrap(), "topRight");
        assert_eq!(serde_json::from_str::<Anchor>(r#""bottomLeft""#).unwrap(), Anchor::BottomLeft);
    }

    #[test]
    fn save_key_to_keeps_other_fields_edited_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let state = SettingsState(Mutex::new(Settings::default()));
        let on_disk = r#"{"version":1,"logDir":"D:\\로그","window":{"monitor":null,"width":1536,"height":1000},"futureKey":7}"#;
        std::fs::write(settings_path(dir.path()), on_disk).unwrap();
        let w = WindowSettings { monitor: Some(r"\\.\DISPLAY2".into()), anchor: Anchor::TopLeft, width: 800.0, height: 600.0 };
        save_key_to(&state, dir.path(), "window", &w, "위치", |s, v| s.window = v).unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(settings_path(dir.path())).unwrap()).unwrap();
        assert_eq!(v["logDir"], r"D:\로그");
        assert_eq!(v["futureKey"], 7);
        assert_eq!(serde_json::from_value::<WindowSettings>(v["window"].clone()).unwrap(), w);
        assert_eq!(state.0.lock().unwrap().window, w);
    }

    #[test]
    fn save_key_to_refuses_corrupt_file_and_keeps_memory() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(settings_path(dir.path()), "{bad").unwrap();
        let state = SettingsState(Mutex::new(Settings::default()));
        let err = save_key_to(&state, dir.path(), "hotkey", &Some("Ctrl+Alt+K".to_string()), "단축키", |s, v| s.hotkey = v)
            .unwrap_err();
        assert!(err.contains("단축키"), "{err}");
        assert_eq!(std::fs::read_to_string(settings_path(dir.path())).unwrap(), "{bad");
        assert_eq!(state.0.lock().unwrap().hotkey.as_deref(), Some("Ctrl+Alt+W"));
    }

    #[test]
    fn load_from_empty_dir_returns_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(dir.path()), (Settings::default(), vec![]));
    }

    #[test]
    fn default_refresh_times_are_8_and_12() {
        let s = Settings::default();
        assert_eq!(s.calendar_refresh_times, vec!["08:00", "12:00"]);
        assert_eq!(s.version, 2);
    }

    #[test]
    fn migrate_v1_old_default_becomes_12() {
        let s = Settings { version: 1, calendar_refresh_times: vec!["08:00".into(), "13:00".into()], ..Settings::default() };
        let (m, note) = migrate(s);
        assert_eq!(m.calendar_refresh_times, vec!["08:00", "12:00"]);
        assert_eq!(m.version, 2);
        assert!(note.is_some());
    }

    #[test]
    fn migrate_v1_keeps_user_value() {
        let s = Settings { version: 1, calendar_refresh_times: vec!["07:30".into(), "18:00".into()], ..Settings::default() };
        let (m, note) = migrate(s);
        assert_eq!(m.calendar_refresh_times, vec!["07:30", "18:00"]);
        assert_eq!(m.version, 2);
        assert!(note.is_none());
    }

    #[test]
    fn migrate_v2_never_touches_13() {
        let s = Settings { version: 2, calendar_refresh_times: vec!["08:00".into(), "13:00".into()], ..Settings::default() };
        assert_eq!(migrate(s).0.calendar_refresh_times, vec!["08:00", "13:00"]);
    }

    #[test]
    fn refresh_times_must_be_two_distinct_hhmm() {
        assert!(validate_refresh_times(&["08:00".into(), "12:00".into()]).is_ok());
        assert!(validate_refresh_times(&["08:00".into()]).is_err());
        assert!(validate_refresh_times(&["08:00".into(), "08:00".into()]).is_err());
        assert!(validate_refresh_times(&["8:00".into(), "12:00".into()]).is_err());
    }

    #[test]
    fn sanitize_fixes_wrong_count() {
        let s = Settings { calendar_refresh_times: vec!["08:00".into()], ..Settings::default() };
        let (f, notes) = s.sanitize();
        assert_eq!(f.calendar_refresh_times, vec!["08:00", "12:00"]);
        assert!(!notes.is_empty());
    }

    #[test]
    fn init_migrates_once_and_saves_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = settings_path(dir.path());
        std::fs::write(&path, r#"{"version":1,"calendarRefreshTimes":["08:00","13:00"]}"#).unwrap();
        let (s, notes) = init(dir.path());
        assert_eq!(s.calendar_refresh_times, vec!["08:00", "12:00"]);
        assert!(!notes.is_empty());
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(v["version"], 2);
        assert_eq!(v["calendarRefreshTimes"], serde_json::json!(["08:00", "12:00"]));

        // 사용자가 v2에서 13:00을 고른 경우: 다시 init해도 그대로
        std::fs::write(&path, r#"{"version":2,"calendarRefreshTimes":["08:00","13:00"]}"#).unwrap();
        let (s, _) = init(dir.path());
        assert_eq!(s.calendar_refresh_times, vec!["08:00", "13:00"]);
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(v["calendarRefreshTimes"], serde_json::json!(["08:00", "13:00"]));
    }

    #[test]
    fn set_opacity_saves_only_that_key() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(settings_path(dir.path()), r#"{"version":2,"opacity":0.85,"logDir":"D:\\로그"}"#).unwrap();
        let state = SettingsState(Mutex::new(Settings::default()));
        set_opacity_to(&state, dir.path(), 0.6).unwrap();
        assert_eq!(state.0.lock().unwrap().opacity, 0.6);
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(settings_path(dir.path())).unwrap()).unwrap();
        assert_eq!(v["opacity"], serde_json::json!(0.6));
        assert_eq!(v["logDir"], r"D:\로그");
    }

    #[test]
    fn set_opacity_rejects_out_of_range() {
        let dir = tempfile::tempdir().unwrap();
        let state = SettingsState(Mutex::new(Settings::default()));
        for bad in [f64::NAN, f64::INFINITY, -0.1, 1.01] {
            assert!(set_opacity_to(&state, dir.path(), bad).is_err(), "{bad}");
        }
        assert_eq!(state.0.lock().unwrap().opacity, 0.85);
        assert!(!settings_path(dir.path()).exists(), "거절하면 저장하지 않는다");
    }

    #[test]
    fn old_file_has_no_calendars() {
        let s: Settings = serde_json::from_str(r#"{"version":2}"#).unwrap();
        assert!(s.calendars.is_empty());
    }

    #[test]
    fn sanitize_fixes_calendar_list() {
        let e = |id: &str, name: &str, color| CalendarEntry { id: id.into(), name: name.into(), color };
        let s = Settings {
            calendars: vec![
                e("a", "개인", 9), e("a", "중복", 1), e("", "빈id", 1), e("bad id!", "x", 1),
                e("b", "  ", 1), e("c", "c", 2), e("d", "d", 3), e("f", "f", 4), e("g", "g", 0),
            ],
            ..Settings::default()
        };
        let (f, notes) = s.sanitize();
        assert_eq!(f.calendars.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["a", "b", "c", "d", "f"]);
        assert!(f.calendars.iter().all(|c| c.color < 5 && !c.name.trim().is_empty()));
        assert!(!notes.is_empty());
    }
}
