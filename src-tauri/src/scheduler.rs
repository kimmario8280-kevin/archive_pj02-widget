//! 스케줄러 (설계 7장): 다음 작업 시각까지(최대 5분) 잠들었다가 놓친 작업이 있는지 확인한다.
//! 작업: 할일 아침 정리(2단계), 캘린더 갱신(4단계: 시작 시 1회 + 설정 시각 2회, 자정에 화면만 갱신).
//! 스레드는 이것 하나. 절전 복귀·시계 변경도 5분 안에 따라잡는다.

use crate::settings::{SettingsState, parse_hhmm};
use crate::store;
use crate::todos;
use chrono::{Days, Local, NaiveDate, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager};

pub const MAX_SLEEP: Duration = Duration::from_secs(5 * 60);
const MIN_SLEEP: Duration = Duration::from_secs(1);

/// `state.json`: 마지막으로 한 작업의 날짜·시각. 빠진 필드는 None(옛 파일 호환).
/// 시각은 로컬 벽시계(갱신 시각 08:00·12:00과 같은 기준).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct RunState {
    pub version: u32,
    pub last_todo_cleanup: Option<NaiveDate>,
    /// 마지막 캘린더 갱신 시도(성공·실패 모두).
    pub last_calendar_attempt: Option<NaiveDateTime>,
    pub last_calendar_success: Option<NaiveDateTime>,
    /// 마지막 실패 종류 코드(`network`, `http:404` 등). 성공하면 None. 주소는 절대 넣지 않는다.
    pub last_calendar_error: Option<String>,
}

impl Default for RunState {
    fn default() -> Self {
        Self {
            version: 1,
            last_todo_cleanup: None,
            last_calendar_attempt: None,
            last_calendar_success: None,
            last_calendar_error: None,
        }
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

/// 상태 파일 읽기 → `f`로 변경 → 저장을 프로세스 안에서 한 번에 하나씩 한다
/// (스케줄러의 할일 정리·캘린더 갱신과 ↻ 버튼이 서로의 필드를 덮어쓰지 않게).
/// 저장에 실패해도 `f`의 결과는 돌려준다.
pub fn update_state<R>(path: &Path, f: impl FnOnce(&mut RunState) -> R) -> (R, std::io::Result<()>) {
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut state = load_state(path);
    let r = f(&mut state);
    (r, save_state(path, &state))
}

/// 캘린더 갱신 때가 됐나: 오늘의 갱신 시각 중 이미 지난 것이 있고,
/// 마지막 시도가 그 시각보다 앞이면 true.
pub fn refresh_due(last_attempt: Option<NaiveDateTime>, now: NaiveDateTime, times: &[NaiveTime]) -> bool {
    times.iter().map(|t| now.date().and_time(*t)).any(|at| at <= now && last_attempt.is_none_or(|l| l < at))
}

/// 날짜가 바뀌었나(자정을 넘었나).
pub fn date_changed(prev: NaiveDate, now: NaiveDateTime) -> bool {
    now.date() != prev
}

/// 오늘 정리 시각이 지났고, 오늘 아직 정리하지 않았으면 true.
pub fn cleanup_due(last: Option<NaiveDate>, now: NaiveDateTime, at: NaiveTime) -> bool {
    now.time() >= at && last.is_none_or(|d| d < now.date())
}

/// 작업 시각들의 다음 도래와 다음 자정 중 가장 가까운 때까지 남은 시간.
/// 5분을 넘지 않고 1초보다 짧지 않다.
pub fn next_wake_any(now: NaiveDateTime, times: &[NaiveTime]) -> Duration {
    let tomorrow = now.date() + Days::new(1);
    let next_of = |at: NaiveTime| {
        let today = now.date().and_time(at);
        if today > now { today } else { tomorrow.and_time(at) }
    };
    let next = times.iter().map(|t| next_of(*t)).chain([tomorrow.and_time(NaiveTime::MIN)]).min().expect("midnight");
    (next - now).to_std().unwrap_or(MIN_SLEEP).clamp(MIN_SLEEP, MAX_SLEEP)
}

/// (할일 정리 시각, 캘린더 갱신 시각들) — 매 바퀴 설정에서 다시 읽는다(⚙에서 바꾸면 다음 바퀴부터).
fn task_times(app: &AppHandle) -> (NaiveTime, Vec<NaiveTime>) {
    let settings = app.state::<SettingsState>();
    let s = settings.0.lock().unwrap_or_else(|e| e.into_inner());
    let cleanup = parse_hhmm(&s.todo_cleanup_time).unwrap_or(NaiveTime::from_hms_opt(6, 0, 0).expect("06:00"));
    let calendar = s.calendar_refresh_times.iter().filter_map(|t| parse_hhmm(t)).collect();
    (cleanup, calendar)
}

/// 스케줄러 스레드를 시작한다. 깨어날 때마다 놓친 작업을 처리하고 다시 잔다.
pub fn start(app: AppHandle) {
    std::thread::Builder::new()
        .name("scheduler".into())
        .spawn(move || {
            let mut last_run = None; // state.json을 못 써도 같은 날 두 번 정리하지 않게
            let mut first = true; // 첫 바퀴 = 앱 시작: 캘린더를 한 번 받는다
            let mut day = Local::now().date_naive();
            let mut calendar_last = None; // state.json을 못 써도 같은 시각에 다시 받지 않게
            loop {
                let (at, calendar_times) = task_times(&app);
                let now = Local::now().naive_local();
                crate::calendar::on_scheduler_tick(&app, first, &mut day, &mut calendar_last, now, &calendar_times);
                first = false;
                todos::run_cleanup_if_due(&app, &mut last_run, Local::now().naive_local(), at);
                let mut wake_times = calendar_times;
                wake_times.push(at);
                std::thread::sleep(next_wake_any(Local::now().naive_local(), &wake_times));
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
        assert_eq!(next_wake_any(t(3, 5, 58), &[six()]), Duration::from_secs(120));
        assert_eq!(next_wake_any(t(3, 6, 0), &[six()]), MAX_SLEEP); // 다음은 내일 06:00
        assert_eq!(next_wake_any(t(3, 23, 0), &[six()]), MAX_SLEEP);
    }

    #[test]
    fn next_wake_never_zero() {
        let almost = NaiveDate::from_ymd_opt(2026, 12, 3).unwrap().and_hms_milli_opt(5, 59, 59, 999).unwrap();
        assert_eq!(next_wake_any(almost, &[six()]), Duration::from_secs(1));
    }

    fn hm(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }
    fn cal() -> [NaiveTime; 2] {
        [hm(8, 0), hm(12, 0)]
    }

    #[test]
    fn refresh_due_started_at_7_waits_for_8() {
        assert!(!refresh_due(Some(t(9, 7, 0)), t(9, 7, 30), &cal()));
        assert!(refresh_due(Some(t(9, 7, 0)), t(9, 8, 0), &cal()));
    }

    #[test]
    fn refresh_due_start_at_9_covered_by_startup() {
        assert!(!refresh_due(Some(t(9, 9, 0)), t(9, 9, 1), &cal()));
    }

    #[test]
    fn refresh_due_missed_noon() {
        assert!(refresh_due(Some(t(9, 9, 0)), t(9, 13, 0), &cal()));
    }

    #[test]
    fn refresh_due_yesterday_attempt() {
        assert!(refresh_due(Some(t(8, 12, 30)), t(9, 8, 5), &cal()));
    }

    #[test]
    fn refresh_due_none_before_first_time() {
        assert!(!refresh_due(None, t(9, 7, 0), &cal()));
        assert!(refresh_due(None, t(9, 8, 0), &cal()));
    }

    #[test]
    fn next_wake_any_picks_nearest() {
        assert_eq!(next_wake_any(t(9, 7, 58), &cal()), Duration::from_secs(120));
        let half = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap().and_hms_opt(11, 59, 30).unwrap();
        assert_eq!(next_wake_any(half, &cal()), Duration::from_secs(30));
    }

    #[test]
    fn next_wake_any_includes_midnight() {
        assert_eq!(next_wake_any(t(9, 23, 59), &cal()), Duration::from_secs(60));
    }

    #[test]
    fn midnight_detected() {
        let after = NaiveDate::from_ymd_opt(2026, 12, 14).unwrap().and_hms_opt(0, 0, 5).unwrap();
        assert!(date_changed(date(13), after));
        assert!(!date_changed(date(14), after));
    }

    #[test]
    fn run_state_old_file_without_calendar_fields_loads() {
        let s: RunState = serde_json::from_str(r#"{"version":1,"lastTodoCleanup":"2026-12-03"}"#).unwrap();
        assert_eq!(s.last_todo_cleanup, Some(date(3)));
        assert_eq!((s.last_calendar_attempt, s.last_calendar_success, s.last_calendar_error), (None, None, None));
    }

    #[test]
    fn state_updates_are_serialized() {
        let dir = tempfile::tempdir().unwrap();
        let p = state_path(dir.path());
        std::thread::scope(|sc| {
            for i in 0..8 {
                let p = &p;
                sc.spawn(move || {
                    let (_, r) = update_state(p, |s| {
                        let prev = s.last_calendar_error.take().unwrap_or_default();
                        std::thread::sleep(Duration::from_millis(5)); // 끼어들 틈을 만든다
                        s.last_calendar_error = Some(format!("{prev}[{i}]"));
                    });
                    r.unwrap();
                });
            }
        });
        let all = load_state(&p).last_calendar_error.unwrap();
        for i in 0..8 {
            assert!(all.contains(&format!("[{i}]")), "{all}");
        }
    }

    #[test]
    fn update_state_returns_result_and_keeps_other_fields() {
        let dir = tempfile::tempdir().unwrap();
        let p = state_path(dir.path());
        save_state(&p, &RunState { last_todo_cleanup: Some(date(3)), ..RunState::default() }).unwrap();
        let (r, saved) = update_state(&p, |s| {
            s.last_calendar_success = Some(t(9, 8, 0));
            42
        });
        assert_eq!(r, 42);
        saved.unwrap();
        let s = load_state(&p);
        assert_eq!((s.last_todo_cleanup, s.last_calendar_success), (Some(date(3)), Some(t(9, 8, 0))));
    }

    #[test]
    fn run_state_roundtrip_uses_camel_case() {
        let dir = tempfile::tempdir().unwrap();
        let p = state_path(dir.path());
        assert_eq!(load_state(&p).last_todo_cleanup, None);
        save_state(&p, &RunState { last_todo_cleanup: Some(date(3)), ..RunState::default() }).unwrap();
        assert_eq!(load_state(&p).last_todo_cleanup, Some(date(3)));
        assert!(std::fs::read_to_string(&p).unwrap().contains("\"lastTodoCleanup\": \"2026-12-03\""));
    }
}
