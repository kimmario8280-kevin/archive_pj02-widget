//! 4단계 오늘일정: 구글 캘린더 비공개 ICS를 받아 해석·저장·표시한다.
//! 상태의 주인은 Rust: 화면은 명령으로 묻고 `calendar-updated` 이벤트로 다시 읽는다.
//! 주소는 자격 증명 관리자(`secrets`)에만 있고, 명령은 주소를 돌려주지 않는다.

pub mod cache;
pub mod fetch;
pub mod list;
pub mod manage;
pub mod parse;
pub mod refresh;
pub mod view;

use crate::scheduler::{self, load_state, state_path, update_state};
use crate::secrets;
use crate::startup_log;
use chrono::{Local, NaiveDateTime};
use refresh::{Outcome, refresh_core};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Mutex, TryLockError};
use tauri::{AppHandle, Emitter, Manager};
use view::CalendarView;

pub const UPDATED_EVENT: &str = "calendar-updated";

/// 갱신 중 표시: 잠겨 있으면 다운로드 중. 갱신은 한 번에 하나만(↻ 연타·스케줄과 겹침).
#[derive(Default)]
pub struct CalendarState {
    refreshing: Mutex<()>,
}

/// ⚙·오늘일정 칸이 보는 상태. 주소 자체는 없다(`has_url`만).
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CalendarStatus {
    pub has_url: bool,
    pub refreshing: bool,
    pub last_success: Option<NaiveDateTime>,
    pub last_attempt: Option<NaiveDateTime>,
    pub last_error: Option<String>,
}

/// 이미 갱신 중이면 `f`를 부르지 않고 None.
fn try_refresh(state: &CalendarState, f: impl FnOnce() -> Outcome) -> Option<Outcome> {
    let _guard = match state.refreshing.try_lock() {
        Ok(g) => g,
        Err(TryLockError::Poisoned(p)) => p.into_inner(), // 지난 갱신이 패닉해도 다음 갱신은 한다
        Err(TryLockError::WouldBlock) => return None,
    };
    Some(f())
}

fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(|_| "io".to_string())
}

/// 지금 갱신한다(스케줄러·↻·주소 저장이 부름). 이미 갱신 중이면 건너뛰고 None.
/// 끝나면 화면에 `calendar-updated`를 보낸다. 다운로드가 있으니 메인 스레드에서 부르지 않는다.
pub fn run_refresh(app: &AppHandle) -> Option<Outcome> {
    let dir = data_dir(app).ok()?;
    let state = app.state::<CalendarState>();
    let out = try_refresh(&state, || match secrets::get_ics_url() {
        Ok(url) => refresh_core(&dir, url.as_deref(), Local::now(), fetch::download, &Local),
        // 자격 증명 관리자를 읽지 못함: 같은 기록 경로로 `keyring` 실패를 남긴다(주소 없이).
        Err(k) => refresh_core(&dir, Some(""), Local::now(), move |_| Err(k), &Local),
    })?;
    if let Err(e) = app.emit(UPDATED_EVENT, ()) {
        startup_log::problem(&dir, &format!("{UPDATED_EVENT} 알림 실패: {e}"));
    }
    Some(out)
}

fn status(app: &AppHandle) -> Result<CalendarStatus, String> {
    let dir = data_dir(app)?;
    let s = load_state(&state_path(&dir));
    let url = secrets::get_ics_url();
    let refreshing = matches!(app.state::<CalendarState>().refreshing.try_lock(), Err(TryLockError::WouldBlock));
    Ok(CalendarStatus {
        has_url: matches!(url, Ok(Some(_))),
        refreshing,
        last_success: s.last_calendar_success,
        last_attempt: s.last_calendar_attempt,
        // 자격 증명 관리자를 지금 읽지 못하면 그것을 먼저 알린다.
        last_error: url.err().map(|k| k.code()).or(s.last_calendar_error),
    })
}

/// 주소를 바꾸거나 지울 때: 예전 캘린더의 캐시·기록을 지운다.
fn forget_calendar(dir: &std::path::Path) -> Result<(), String> {
    cache::delete_cache(&cache::cache_path(dir)).map_err(|_| "io".to_string())?;
    let ((), saved) = update_state(&state_path(dir), |s| {
        s.last_calendar_attempt = None;
        s.last_calendar_success = None;
        s.last_calendar_error = None;
    });
    saved.map_err(|_| "io".to_string())
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|_| "io".to_string())?
}

#[tauri::command]
pub async fn get_calendar_view(app: AppHandle) -> Result<CalendarView, String> {
    let dir = data_dir(&app)?;
    blocking(move || Ok(view::build_view(&cache::load_cache(&cache::cache_path(&dir)), Local::now()))).await
}

#[tauri::command]
pub async fn get_calendar_status(app: AppHandle) -> Result<CalendarStatus, String> {
    blocking(move || status(&app)).await
}

/// ↻: 지금 받는다(이미 받는 중이면 그 결과를 기다리지 않고 현재 상태를 돌려준다).
#[tauri::command]
pub async fn refresh_calendar(app: AppHandle) -> Result<CalendarStatus, String> {
    blocking(move || {
        run_refresh(&app);
        status(&app)
    })
    .await
}

/// 새 주소 저장(`save`) → 성공하면 옛 캐시·기록을 **항상** 지운다(설계: 새 주소가 실패해도
/// 다른 캘린더의 옛 일정이 보이지 않게). 예전 주소를 읽을 수 있었는지와 상관없다.
/// 저장이 실패하면 아무것도 지우지 않는다(옛 주소·옛 캐시가 그대로 짝을 이룸).
fn replace_url(dir: &std::path::Path, save: impl FnOnce() -> Result<(), fetch::FailKind>) -> Result<(), String> {
    save().map_err(|k| k.code())?;
    forget_calendar(dir)
}

/// 주소 저장: 검사 → 저장 → 옛 캐시·기록 삭제 → 바로 갱신.
/// 오류는 고정 문구(`fetch::URL_RULE`) 또는 종류 코드뿐 — 입력한 주소를 되풀이하지 않는다.
#[tauri::command]
pub async fn set_ics_url(app: AppHandle, url: String) -> Result<CalendarStatus, String> {
    blocking(move || {
        let url = url.trim().to_string();
        fetch::validate_ics_url(&url)?;
        let dir = data_dir(&app)?;
        {
            // 진행 중인 갱신(예전 주소)이 끝난 뒤 바꾼다 — 예전 캘린더가 새 캐시를 덮지 않게.
            let state = app.state::<CalendarState>();
            let _g = state.refreshing.lock().unwrap_or_else(|e| e.into_inner());
            replace_url(&dir, || secrets::set_ics_url(&url))?;
        }
        run_refresh(&app);
        status(&app)
    })
    .await
}

/// 주소 지우기: 자격 증명·캐시·기록 삭제 후 화면 갱신.
#[tauri::command]
pub async fn clear_ics_url(app: AppHandle) -> Result<CalendarStatus, String> {
    blocking(move || {
        let dir = data_dir(&app)?;
        {
            let state = app.state::<CalendarState>();
            let _g = state.refreshing.lock().unwrap_or_else(|e| e.into_inner());
            secrets::clear_ics_url().map_err(|k| k.code())?;
            forget_calendar(&dir)?;
        }
        if let Err(e) = app.emit(UPDATED_EVENT, ()) {
            startup_log::problem(&dir, &format!("{UPDATED_EVENT} 알림 실패: {e}"));
        }
        status(&app)
    })
    .await
}

/// 스케줄러 한 바퀴에서 캘린더가 할 일.
#[derive(Debug, PartialEq)]
enum Tick {
    /// 받는다(첫 바퀴 또는 갱신 시각이 지남)
    Refresh,
    /// 날짜만 바뀜(자정) → 다운로드 없이 화면만 다시 그리게
    Redraw,
    Nothing,
}

/// `file_last`는 state.json의 마지막 시도, `mem_last`는 이 프로세스의 마지막 시도.
/// state.json을 못 써도 같은 시각에 다시 받지 않도록 둘 중 늦은 것을 본다(할일 정리의 `last_run`과 같은 장치).
fn tick_action(
    first: bool,
    file_last: Option<NaiveDateTime>,
    mem_last: Option<NaiveDateTime>,
    day: chrono::NaiveDate,
    now: NaiveDateTime,
    times: &[chrono::NaiveTime],
) -> Tick {
    if first || scheduler::refresh_due(file_last.max(mem_last), now, times) {
        Tick::Refresh
    } else if scheduler::date_changed(day, now) {
        Tick::Redraw
    } else {
        Tick::Nothing
    }
}

/// 스케줄러 한 바퀴의 캘린더 몫. `mem_last`는 스케줄러 스레드가 들고 있는 마지막 시도 시각.
pub fn on_scheduler_tick(
    app: &AppHandle,
    first: bool,
    day: &mut chrono::NaiveDate,
    mem_last: &mut Option<NaiveDateTime>,
    now: NaiveDateTime,
    times: &[chrono::NaiveTime],
) {
    let Ok(dir) = data_dir(app) else { return };
    let file_last = load_state(&state_path(&dir)).last_calendar_attempt;
    match tick_action(first, file_last, *mem_last, *day, now, times) {
        Tick::Refresh => {
            *mem_last = Some(now);
            run_refresh(app);
        }
        Tick::Redraw => {
            if let Err(e) = app.emit(UPDATED_EVENT, ()) {
                startup_log::problem(&dir, &format!("{UPDATED_EVENT} 알림 실패: {e}"));
            }
        }
        Tick::Nothing => {}
    }
    *day = now.date();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_refresh_while_running_is_skipped() {
        let state = CalendarState::default();
        let _held = state.refreshing.lock().unwrap(); // 다른 갱신이 진행 중
        let mut called = false;
        let out = try_refresh(&state, || {
            called = true;
            Outcome { ok: true, error: None }
        });
        assert_eq!(out, None);
        assert!(!called);
    }

    #[test]
    fn refresh_runs_when_idle_and_releases_lock() {
        let state = CalendarState::default();
        let out = try_refresh(&state, || Outcome { ok: false, error: Some("network".into()) });
        assert_eq!(out, Some(Outcome { ok: false, error: Some("network".into()) }));
        assert!(state.refreshing.try_lock().is_ok(), "끝나면 잠금이 풀린다");
    }

    fn at(d: u32, h: u32, m: u32) -> NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 12, d).unwrap().and_hms_opt(h, m, 0).unwrap()
    }
    fn times() -> [chrono::NaiveTime; 2] {
        [chrono::NaiveTime::from_hms_opt(8, 0, 0).unwrap(), chrono::NaiveTime::from_hms_opt(12, 0, 0).unwrap()]
    }
    fn day(d: u32) -> chrono::NaiveDate {
        chrono::NaiveDate::from_ymd_opt(2026, 12, d).unwrap()
    }

    /// 최종 리뷰 I-1: state.json 저장이 실패해도(파일 기록 None) 메모리 기록으로 같은 시각에 다시 받지 않는다.
    #[test]
    fn state_save_failure_does_not_repeat_download() {
        assert_eq!(tick_action(false, None, Some(at(9, 8, 0)), day(9), at(9, 8, 5), &times()), Tick::Nothing);
        assert_eq!(tick_action(false, None, None, day(9), at(9, 8, 5), &times()), Tick::Refresh);
        assert_eq!(tick_action(false, None, Some(at(9, 8, 0)), day(9), at(9, 12, 0), &times()), Tick::Refresh);
    }

    #[test]
    fn tick_first_refreshes_and_midnight_only_redraws() {
        assert_eq!(tick_action(true, Some(at(9, 12, 0)), None, day(9), at(9, 13, 0), &times()), Tick::Refresh);
        assert_eq!(tick_action(false, Some(at(13, 12, 0)), None, day(13), at(14, 0, 0), &times()), Tick::Redraw);
        assert_eq!(tick_action(false, Some(at(14, 0, 0)), None, day(14), at(14, 0, 5), &times()), Tick::Nothing);
    }

    fn old_calendar(dir: &std::path::Path) {
        cache::save_cache(&cache::cache_path(dir), &cache::CalendarCache::default()).unwrap();
        let ((), r) = update_state(&state_path(dir), |s| {
            s.last_calendar_success = Some(at(9, 8, 0));
            s.last_calendar_error = Some("network".into());
        });
        r.unwrap();
    }

    /// 최종 리뷰 M-1·M-2(→Important): 예전 주소를 읽지 못했어도 옛 캐시는 지운다, 그리고 저장이 먼저.
    #[test]
    fn replace_url_forgets_old_calendar_after_saving() {
        let dir = tempfile::tempdir().unwrap();
        old_calendar(dir.path());
        replace_url(dir.path(), || Ok(())).unwrap();
        assert!(!cache::cache_path(dir.path()).exists());
        let s = load_state(&state_path(dir.path()));
        assert_eq!((s.last_calendar_success, s.last_calendar_error), (None, None));
    }

    #[test]
    fn replace_url_keeps_old_calendar_when_save_fails() {
        let dir = tempfile::tempdir().unwrap();
        old_calendar(dir.path());
        assert_eq!(replace_url(dir.path(), || Err(fetch::FailKind::Keyring)), Err("keyring".to_string()));
        assert!(cache::cache_path(dir.path()).exists(), "주소를 못 바꿨으면 옛 캐시도 그대로");
    }

    #[test]
    fn status_serializes_camel_case() {
        let s = CalendarStatus { has_url: true, refreshing: false, last_success: None, last_attempt: None, last_error: None };
        let j = serde_json::to_string(&s).unwrap();
        for k in ["\"hasUrl\"", "\"refreshing\"", "\"lastSuccess\"", "\"lastAttempt\"", "\"lastError\""] {
            assert!(j.contains(k), "{j}");
        }
    }
}
