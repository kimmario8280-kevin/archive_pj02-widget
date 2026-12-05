//! 스케줄러 (설계 7장): 다음 작업 시각까지(최대 5분) 잠들었다가 놓친 작업이 있는지 확인한다.
//! 2단계 작업은 할일 아침 정리 하나뿐이다. 절전 복귀·시계 변경도 5분 안에 따라잡는다.

use crate::settings::{SettingsState, parse_hhmm};
use crate::store;
use crate::todos;
use chrono::{Days, Local, NaiveDate, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Manager};

pub const MAX_SLEEP: Duration = Duration::from_secs(5 * 60);
const MIN_SLEEP: Duration = Duration::from_secs(1);

/// `state.json`: 마지막으로 한 작업의 날짜.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct RunState {
    pub version: u32,
    pub last_todo_cleanup: Option<NaiveDate>,
}

impl Default for RunState {
    fn default() -> Self {
        Self { version: 1, last_todo_cleanup: None }
    }
}

pub fn state_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("state.json")
}

/// 읽기 실패·손상은 "아직 정리 기록 없음"으로 본다 (최악이면 그날 한 번 더 정리될 뿐).
pub fn load_state(path: &Path) -> RunState {
    store::load_or_default(path).map(|l| l.value).unwrap_or_default()
}

pub fn save_state(path: &Path, state: &RunState) -> std::io::Result<()> {
    store::save_atomic(path, state)
}

/// 오늘 정리 시각이 지났고, 오늘 아직 정리하지 않았으면 true.
pub fn cleanup_due(last: Option<NaiveDate>, now: NaiveDateTime, at: NaiveTime) -> bool {
    now.time() >= at && last.is_none_or(|d| d < now.date())
}

/// 다음 정리 시각까지 남은 시간. 5분을 넘지 않고 1초보다 짧지 않다.
pub fn next_wake(now: NaiveDateTime, at: NaiveTime) -> Duration {
    let today = now.date().and_time(at);
    let next = if today > now { today } else { (now.date() + Days::new(1)).and_time(at) };
    (next - now).to_std().unwrap_or(MIN_SLEEP).clamp(MIN_SLEEP, MAX_SLEEP)
}

fn cleanup_time(app: &AppHandle) -> NaiveTime {
    let settings = app.state::<SettingsState>();
    let s = settings.0.lock().unwrap_or_else(|e| e.into_inner());
    parse_hhmm(&s.todo_cleanup_time).unwrap_or(NaiveTime::from_hms_opt(6, 0, 0).expect("06:00"))
}

/// 스케줄러 스레드를 시작한다. 깨어날 때마다 놓친 작업을 처리하고 다시 잔다.
pub fn start(app: AppHandle) {
    std::thread::Builder::new()
        .name("scheduler".into())
        .spawn(move || {
            let mut last_run = None; // state.json을 못 써도 같은 날 두 번 정리하지 않게
            loop {
                let at = cleanup_time(&app);
                todos::run_cleanup_if_due(&app, &mut last_run, Local::now().naive_local(), at);
                std::thread::sleep(next_wake(Local::now().naive_local(), at));
            }
        })
        .expect("scheduler thread");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(day: u32, h: u32, m: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap().and_hms_opt(h, m, 0).unwrap()
    }
    fn six() -> NaiveTime {
        NaiveTime::from_hms_opt(6, 0, 0).unwrap()
    }
    fn date(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }

    #[test]
    fn not_due_before_cleanup_time() {
        assert!(!cleanup_due(Some(date(2)), t(3, 5, 59), six()));
    }

    #[test]
    fn due_at_cleanup_time() {
        assert!(cleanup_due(Some(date(2)), t(3, 6, 0), six()));
    }

    #[test]
    fn only_once_per_day() {
        assert!(!cleanup_due(Some(date(3)), t(3, 18, 0), six()));
    }

    #[test]
    fn after_days_off_runs_once_on_start() {
        assert!(cleanup_due(Some(date(1)), t(4, 9, 0), six())); // 3일 꺼져 있다 09:00에 켬
        assert!(!cleanup_due(Some(date(1)), t(4, 5, 0), six())); // 05:00에 켜면 06:00까지 기다림
    }

    #[test]
    fn first_run_without_state_is_due_after_time() {
        assert!(cleanup_due(None, t(3, 7, 0), six()));
        assert!(!cleanup_due(None, t(3, 5, 0), six()));
    }

    #[test]
    fn next_wake_is_capped_at_five_minutes() {
        assert_eq!(next_wake(t(3, 5, 58), six()), Duration::from_secs(120));
        assert_eq!(next_wake(t(3, 6, 0), six()), MAX_SLEEP); // 다음은 내일 06:00
        assert_eq!(next_wake(t(3, 23, 0), six()), MAX_SLEEP);
    }

    #[test]
    fn next_wake_never_zero() {
        let almost = NaiveDate::from_ymd_opt(2026, 12, 3).unwrap().and_hms_milli_opt(5, 59, 59, 999).unwrap();
        assert_eq!(next_wake(almost, six()), Duration::from_secs(1));
    }

    #[test]
    fn run_state_roundtrip_uses_camel_case() {
        let dir = tempfile::tempdir().unwrap();
        let p = state_path(dir.path());
        assert_eq!(load_state(&p).last_todo_cleanup, None);
        save_state(&p, &RunState { version: 1, last_todo_cleanup: Some(date(3)) }).unwrap();
        assert_eq!(load_state(&p).last_todo_cleanup, Some(date(3)));
        assert!(std::fs::read_to_string(&p).unwrap().contains("\"lastTodoCleanup\": \"2026-12-03\""));
    }
}
