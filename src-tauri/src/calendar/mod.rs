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

use crate::scheduler::{self, load_state, state_path};
use crate::secrets::{Keyring, UrlStore};
use crate::settings::{CalendarEntry, SettingsState};
use crate::startup_log;
use chrono::{Local, NaiveDateTime};
use refresh::{Outcome, Target, refresh_all};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, TryLockError};
use tauri::{AppHandle, Emitter, Manager};
use view::CalendarView;

pub const UPDATED_EVENT: &str = "calendar-updated";

/// 갱신 중 표시: 잠겨 있으면 다운로드 중. 갱신은 한 번에 하나만(↻ 연타·스케줄과 겹침).
#[derive(Default)]
pub struct CalendarState {
    refreshing: Mutex<()>,
}

/// 캘린더 하나의 갱신 기록. 주소는 없다.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CalendarItem {
    pub id: String,
    pub name: String,
    pub color: u8,
    pub last_attempt: Option<NaiveDateTime>,
    pub last_success: Option<NaiveDateTime>,
    pub last_error: Option<String>,
}

/// ⚙·오늘일정 칸이 보는 상태. `last_success`는 캘린더 중 가장 늦은 성공, `calendars`는 설정의 목록 순서.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CalendarStatus {
    pub refreshing: bool,
    pub last_success: Option<NaiveDateTime>,
    pub calendars: Vec<CalendarItem>,
}

fn status_of(cache: &cache::CalendarCache, list: &[CalendarEntry], refreshing: bool) -> CalendarStatus {
    let calendars: Vec<CalendarItem> = list
        .iter()
        .map(|c| {
            let d = cache.calendars.get(&c.id);
            CalendarItem {
                id: c.id.clone(),
                name: c.name.clone(),
                color: c.color,
                last_attempt: d.and_then(|d| d.last_attempt),
                last_success: d.and_then(|d| d.last_success),
                last_error: d.and_then(|d| d.last_error.clone()),
            }
        })
        .collect();
    CalendarStatus { refreshing, last_success: calendars.iter().filter_map(|c| c.last_success).max(), calendars }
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

fn calendar_list(app: &AppHandle) -> Vec<CalendarEntry> {
    app.state::<SettingsState>().0.lock().unwrap_or_else(|e| e.into_inner()).calendars.clone()
}

fn notify(app: &AppHandle, dir: &Path) {
    if let Err(e) = app.emit(UPDATED_EVENT, ()) {
        startup_log::problem(dir, &format!("{UPDATED_EVENT} 알림 실패: {e}"));
    }
}

/// 지금 갱신한다(스케줄러·↻·캘린더 추가가 부름). 이미 갱신 중이면 건너뛰고 None.
/// 끝나면 화면에 `calendar-updated`를 보낸다. 다운로드가 있으니 메인 스레드에서 부르지 않는다.
pub fn run_refresh(app: &AppHandle) -> Option<Outcome> {
    let dir = data_dir(app).ok()?;
    let state = app.state::<CalendarState>();
    let out = try_refresh(&state, || {
        // 목록은 잠금 안에서 읽는다 — 방금 삭제한 캘린더를 다시 받지 않게.
        let targets: Vec<Target> =
            calendar_list(app).into_iter().map(|c| (c.id.clone(), Keyring.get(&c.id))).collect();
        refresh_all(&dir, &targets, Local::now(), fetch::download, &Local)
    })?;
    notify(app, &dir);
    Some(out)
}

fn status(app: &AppHandle) -> Result<CalendarStatus, String> {
    let dir = data_dir(app)?;
    let refreshing = matches!(app.state::<CalendarState>().refreshing.try_lock(), Err(TryLockError::WouldBlock));
    Ok(status_of(&cache::load_cache(&cache::cache_path(&dir)), &calendar_list(app), refreshing))
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|_| "io".to_string())?
}

#[tauri::command]
pub async fn get_calendar_view(app: AppHandle) -> Result<CalendarView, String> {
    let dir = data_dir(&app)?;
    blocking(move || {
        let cache = cache::load_cache(&cache::cache_path(&dir));
        Ok(view::build_view(&cache, &calendar_list(&app), Local::now()))
    })
    .await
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

/// 캘린더 추가: 검사·저장 → 바로 갱신.
/// 오류는 고정 문구 또는 종류 코드뿐 — 입력한 주소를 되풀이하지 않는다.
#[tauri::command]
pub async fn add_calendar(app: AppHandle, name: String, url: String) -> Result<CalendarStatus, String> {
    blocking(move || {
        let dir = data_dir(&app)?;
        {
            // 진행 중인 갱신이 끝난 뒤 바꾼다.
            let state = app.state::<CalendarState>();
            let _g = state.refreshing.lock().unwrap_or_else(|e| e.into_inner());
            manage::add(&app.state::<SettingsState>(), &dir, &Keyring, &name, &url)?;
        }
        run_refresh(&app);
        status(&app)
    })
    .await
}

/// 이름만 바꾼다(다운로드 없음).
#[tauri::command]
pub async fn rename_calendar(app: AppHandle, id: String, name: String) -> Result<CalendarStatus, String> {
    blocking(move || {
        let dir = data_dir(&app)?;
        manage::rename(&app.state::<SettingsState>(), &dir, &id, &name)?;
        notify(&app, &dir);
        status(&app)
    })
    .await
}

/// 삭제: 주소·목록·그 캘린더의 캐시를 지운다.
#[tauri::command]
pub async fn remove_calendar(app: AppHandle, id: String) -> Result<CalendarStatus, String> {
    blocking(move || {
        let dir = data_dir(&app)?;
        {
            // 진행 중인 갱신이 지운 캘린더를 캐시에 다시 쓰지 않게 잠금 안에서 한다.
            let state = app.state::<CalendarState>();
            let _g = state.refreshing.lock().unwrap_or_else(|e| e.into_inner());
            manage::remove(&app.state::<SettingsState>(), &dir, &Keyring, &id)?;
            let path = cache::cache_path(&dir);
            let mut c = cache::load_cache(&path);
            // 캐시 저장이 실패해도 삭제는 끝났다: 목록에 없으면 보이지 않고 다음 갱신이 치운다.
            if c.calendars.remove(&id).is_some() {
                if let Err(e) = cache::save_cache(&path, &c) {
                    startup_log::problem(&dir, &format!("캘린더 캐시를 저장하지 못했습니다: {e}"));
                }
            }
        }
        notify(&app, &dir);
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

    #[test]
    fn status_takes_latest_success_and_keeps_list_order() {
        let entry = |id: &str, color| CalendarEntry { id: id.into(), name: format!("이름{id}"), color };
        let mut c = cache::CalendarCache::default();
        c.calendars.insert("a".into(), cache::CalendarData { last_success: Some(at(9, 8, 0)), ..Default::default() });
        c.calendars.insert("b".into(), cache::CalendarData {
            last_success: Some(at(9, 12, 0)),
            last_attempt: Some(at(9, 13, 0)),
            last_error: Some("network".into()),
            ..Default::default()
        });
        c.calendars.insert("gone".into(), cache::CalendarData { last_success: Some(at(9, 23, 0)), ..Default::default() });
        let s = status_of(&c, &[entry("b", 1), entry("a", 0), entry("new", 2)], true);
        assert!(s.refreshing);
        assert_eq!(s.last_success, Some(at(9, 12, 0)), "목록에 있는 것 중 가장 늦은 성공");
        assert_eq!(s.calendars.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["b", "a", "new"]);
        assert_eq!(s.calendars[0].last_error.as_deref(), Some("network"));
        let new = &s.calendars[2];
        assert_eq!((new.last_attempt, new.last_success, new.last_error.clone()), (None, None, None));
        let j = serde_json::to_string(&s).unwrap();
        for k in ["\"refreshing\"", "\"lastSuccess\"", "\"lastAttempt\"", "\"lastError\"", "\"calendars\"", "\"color\""] {
            assert!(j.contains(k), "{j}");
        }
    }
}
