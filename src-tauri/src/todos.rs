//! 할일(FR-2): 순수 함수 + 저장·로그 순서 + Tauri 명령.
//! 순서는 항상 "데이터 저장 성공 → 로그 기록". 로그가 실패해도 저장은 유지하고 경고만 돌려준다.

use crate::data::{DataStore, Todo, new_id, not_found};
use crate::scheduler;
use crate::settings::{self, SettingsState};
use crate::startup_log;
use crate::todo_log::{self, LogEvent};
use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, NaiveTime};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager, State};

/// 앞뒤 공백 제거, 줄바꿈은 공백으로. 비면 거부.
pub fn clean_text(s: &str) -> Result<String, String> {
    let t = s.replace(['\r', '\n'], " ").trim().to_string();
    if t.is_empty() { Err("내용을 입력하세요".into()) } else { Ok(t) }
}

pub fn add(todos: &mut Vec<Todo>, text: String, now: DateTime<Local>) -> Todo {
    let t = Todo { id: new_id(), text, created_at: now, completed_at: None };
    todos.push(t.clone());
    t
}

/// 완료 ↔ 미완료. 변경 후 항목을 돌려준다.
pub fn toggle(todos: &mut [Todo], id: &str, now: DateTime<Local>) -> Result<Todo, String> {
    let t = todos.iter_mut().find(|t| t.id == id).ok_or_else(not_found)?;
    t.completed_at = match t.completed_at {
        Some(_) => None,
        None => Some(now),
    };
    Ok(t.clone())
}

pub fn remove(todos: &mut Vec<Todo>, id: &str) -> Result<Todo, String> {
    let i = todos.iter().position(|t| t.id == id).ok_or_else(not_found)?;
    Ok(todos.remove(i))
}

/// 아침 정리: 완료 항목을 지우고 지운 개수를 돌려준다 (FR-2.5, 2.6).
pub fn remove_completed(todos: &mut Vec<Todo>) -> usize {
    let before = todos.len();
    todos.retain(|t| t.completed_at.is_none());
    before - todos.len()
}

pub enum TodoOp {
    Add(String),
    Toggle(String),
    Delete(String),
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TodosResponse {
    pub todos: Vec<Todo>,
    pub log_error: Option<String>,
}

/// 저장 뒤 남길 로그 (잠금 밖으로 가져가려고 값으로 들고 있음).
enum Logged {
    Added(String),
    Completed(String, NaiveDate),
    Uncompleted(String),
    Deleted(String),
}

/// 변경 → 저장 → 로그. `log_dir`이 None이면(사용자 폴더를 못 찾음) 로그만 실패로 알린다.
pub fn apply_and_log(
    store: &DataStore,
    log_dir: Option<&Path>,
    now: DateTime<Local>,
    op: TodoOp,
) -> Result<TodosResponse, String> {
    let (logged, todos) = store.update(|d| {
        let logged = match op {
            TodoOp::Add(text) => Logged::Added(add(&mut d.todos, clean_text(&text)?, now).text),
            TodoOp::Toggle(id) => {
                let t = toggle(&mut d.todos, &id, now)?;
                match t.completed_at {
                    Some(_) => Logged::Completed(t.text, t.created_at.date_naive()),
                    None => Logged::Uncompleted(t.text),
                }
            }
            TodoOp::Delete(id) => Logged::Deleted(remove(&mut d.todos, &id)?.text),
        };
        Ok((logged, d.todos.clone()))
    })?;
    let ev = match &logged {
        Logged::Added(text) => LogEvent::Added { text },
        Logged::Completed(text, created) => LogEvent::Completed { text, created: *created },
        Logged::Uncompleted(text) => LogEvent::Uncompleted { text },
        Logged::Deleted(text) => LogEvent::Deleted { text },
    };
    let log_error = match log_dir {
        None => Some("로그 기록 실패: 사용자 폴더를 찾을 수 없습니다".to_string()),
        Some(dir) => todo_log::append(dir, now.naive_local(), &ev)
            .err()
            .map(|e| format!("로그 기록 실패: {} ({e})", dir.display())),
    };
    Ok(TodosResponse { todos, log_error })
}

/// 아침 정리 결과. `state_error`가 있으면 정리는 했지만 정리 날짜를 디스크에 남기지 못한 것.
#[derive(Debug, PartialEq)]
pub struct Cleaned {
    pub todos: Vec<Todo>,
    pub state_error: Option<String>,
}

/// 아침 정리 (FR-2.5, 2.6): 때가 됐으면 완료 항목을 지우고 정리 날짜를 남긴다.
/// 정리했으면 결과를, 할 때가 아니면 None을 돌려준다. 로그는 남기지 않는다(계획 결정 4).
/// `last_run`은 이 프로세스에서 마지막으로 정리한 날짜: state.json을 읽거나 쓰지 못해도
/// 같은 날 두 번 정리하지 않도록 디스크 값과 함께 본다.
pub fn cleanup_if_due(
    store: &DataStore,
    state_path: &Path,
    last_run: &mut Option<NaiveDate>,
    now: NaiveDateTime,
    at: NaiveTime,
) -> Result<Option<Cleaned>, String> {
    let last = scheduler::load_state(state_path).last_todo_cleanup.max(*last_run);
    if !scheduler::cleanup_due(last, now, at) {
        return Ok(None);
    }
    let todos = store.update(|d| {
        remove_completed(&mut d.todos);
        Ok(d.todos.clone())
    })?;
    *last_run = Some(now.date());
    // 정리 날짜만 바꾼다: 캘린더 기록(같은 파일)은 update_state가 다시 읽어 그대로 둔다.
    let ((), saved) = scheduler::update_state(state_path, |s| s.last_todo_cleanup = Some(now.date()));
    let state_error = saved
        .err()
        .map(|e| format!("정리 날짜를 저장하지 못했습니다: {e}"));
    Ok(Some(Cleaned { todos, state_error }))
}

/// 스케줄러가 부른다: 정리했으면 화면에 `todos-changed`를 보낸다. 실패는 startup.log에.
pub fn run_cleanup_if_due(app: &AppHandle, last_run: &mut Option<NaiveDate>, now: NaiveDateTime, at: NaiveTime) {
    let Ok(data_dir) = app.path().app_data_dir() else { return };
    let store = app.state::<DataStore>();
    match cleanup_if_due(&store, &scheduler::state_path(&data_dir), last_run, now, at) {
        Ok(Some(Cleaned { todos, state_error })) => {
            if let Some(e) = state_error {
                startup_log::problem(&data_dir, &e);
            }
            if let Err(e) = app.emit("todos-changed", todos) {
                startup_log::problem(&data_dir, &format!("todos-changed 알림 실패: {e}"));
            }
        }
        Ok(None) => {}
        Err(e) => startup_log::problem(&data_dir, &format!("할일 아침 정리 실패: {e}")),
    }
}

fn current_log_dir(app: &AppHandle, settings: &SettingsState) -> Option<PathBuf> {
    let s = settings.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if s.log_dir.is_some() {
        return Some(settings::log_dir(&s, Path::new("")));
    }
    // 문서 폴더(document_dir)는 OneDrive로 동기화될 수 있어 쓰지 않는다 (NFR-2, 2026-12-03 결정).
    let home = app.path().home_dir().ok()?;
    Some(settings::log_dir(&s, &home))
}

fn run(app: AppHandle, store: State<DataStore>, settings: State<SettingsState>, op: TodoOp) -> Result<TodosResponse, String> {
    let dir = current_log_dir(&app, &settings);
    let r = apply_and_log(&store, dir.as_deref(), Local::now(), op)?;
    if let (Some(msg), Ok(data_dir)) = (&r.log_error, app.path().app_data_dir()) {
        startup_log::problem(&data_dir, msg);
    }
    Ok(r)
}

#[tauri::command]
pub fn get_todos(store: State<DataStore>) -> Vec<Todo> {
    store.read(|d| d.todos.clone())
}

#[tauri::command(async)]
pub fn add_todo(app: AppHandle, store: State<DataStore>, settings: State<SettingsState>, text: String) -> Result<TodosResponse, String> {
    run(app, store, settings, TodoOp::Add(text))
}

#[tauri::command(async)]
pub fn toggle_todo(app: AppHandle, store: State<DataStore>, settings: State<SettingsState>, id: String) -> Result<TodosResponse, String> {
    run(app, store, settings, TodoOp::Toggle(id))
}

#[tauri::command(async)]
pub fn delete_todo(app: AppHandle, store: State<DataStore>, settings: State<SettingsState>, id: String) -> Result<TodosResponse, String> {
    run(app, store, settings, TodoOp::Delete(id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn now(h: u32, m: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, 3, h, m, 0).unwrap()
    }

    #[test]
    fn clean_text_rejects_blank_and_flattens_newlines() {
        assert_eq!(clean_text("  견적서\n보내기 ").unwrap(), "견적서 보내기");
        assert_eq!(clean_text(" \r\n ").unwrap_err(), "내용을 입력하세요");
    }

    #[test]
    fn add_appends_with_created_time() {
        let mut v = vec![];
        let t = add(&mut v, "a".into(), now(9, 12));
        assert_eq!(v, vec![t.clone()]);
        assert_eq!(t.created_at, now(9, 12));
        assert!(t.completed_at.is_none());
    }

    #[test]
    fn toggle_sets_then_clears_completed_at() {
        let mut v = vec![];
        let id = add(&mut v, "a".into(), now(9, 0)).id;
        assert_eq!(toggle(&mut v, &id, now(17, 40)).unwrap().completed_at, Some(now(17, 40)));
        assert_eq!(toggle(&mut v, &id, now(18, 2)).unwrap().completed_at, None);
    }

    #[test]
    fn unknown_id_is_an_error() {
        let mut v = vec![];
        assert_eq!(toggle(&mut v, "nope", now(9, 0)).unwrap_err(), "항목을 찾을 수 없습니다");
        assert_eq!(remove(&mut v, "nope").unwrap_err(), "항목을 찾을 수 없습니다");
    }

    #[test]
    fn remove_completed_keeps_only_open_items_in_order() {
        let mut v = vec![];
        let a = add(&mut v, "a".into(), now(9, 0)).id;
        add(&mut v, "b".into(), now(9, 1));
        add(&mut v, "c".into(), now(9, 2));
        toggle(&mut v, &a, now(10, 0)).unwrap();
        assert_eq!(remove_completed(&mut v), 1);
        assert_eq!(v.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["b", "c"]);
    }

    #[test]
    fn log_failure_still_saves_and_reports_warning() {
        let dir = tempfile::tempdir().unwrap();
        let (store, _) = DataStore::open(dir.path());
        let blocked = dir.path().join("파일");
        std::fs::write(&blocked, "x").unwrap();
        let logs = blocked.join("logs");
        let r = apply_and_log(&store, Some(&logs), now(9, 0), TodoOp::Add("a".into())).unwrap();
        assert_eq!(r.todos.len(), 1);
        assert!(r.log_error.unwrap().starts_with("로그 기록 실패"));
        let (reopened, _) = DataStore::open(dir.path());
        assert_eq!(reopened.read(|d| d.todos.len()), 1);
    }

    #[test]
    fn missing_log_dir_is_a_warning_not_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let (store, _) = DataStore::open(dir.path());
        let r = apply_and_log(&store, None, now(9, 0), TodoOp::Add("a".into())).unwrap();
        assert_eq!(r.todos.len(), 1);
        assert_eq!(r.log_error.unwrap(), "로그 기록 실패: 사용자 폴더를 찾을 수 없습니다");
    }

    #[test]
    fn completing_writes_log_with_created_date() {
        let dir = tempfile::tempdir().unwrap();
        let (store, _) = DataStore::open(dir.path());
        let logs = dir.path().join("logs");
        let id = apply_and_log(&store, Some(&logs), now(9, 12), TodoOp::Add("견적서".into()))
            .unwrap()
            .todos[0]
            .id
            .clone();
        let r = apply_and_log(&store, Some(&logs), now(17, 40), TodoOp::Toggle(id.clone())).unwrap();
        assert!(r.log_error.is_none());
        apply_and_log(&store, Some(&logs), now(18, 2), TodoOp::Toggle(id.clone())).unwrap();
        apply_and_log(&store, Some(&logs), now(18, 5), TodoOp::Delete(id)).unwrap();
        let text = std::fs::read_to_string(logs.join("2026-11-30_week.md")).unwrap();
        assert!(text.ends_with(
            "- 09:12 등록: 견적서\n- 17:40 완료: 견적서 (등록 2026-12-03)\n- 18:02 완료취소: 견적서\n- 18:05 삭제: 견적서\n"
        ));
    }

    #[test]
    fn cleanup_removes_completed_once_per_day_and_records_date() {
        use chrono::{NaiveDate, NaiveTime};
        let dir = tempfile::tempdir().unwrap();
        let (store, _) = DataStore::open(dir.path());
        let state = scheduler::state_path(dir.path());
        let six = NaiveTime::from_hms_opt(6, 0, 0).unwrap();
        let at = |day: u32, h: u32, m: u32| {
            NaiveDate::from_ymd_opt(2026, 12, day).unwrap().and_hms_opt(h, m, 0).unwrap()
        };
        store
            .update(|d| {
                let id = add(&mut d.todos, "끝난 일".into(), now(9, 0)).id;
                add(&mut d.todos, "남은 일".into(), now(9, 1));
                toggle(&mut d.todos, &id, now(10, 0)).map(|_| ())
            })
            .unwrap();
        scheduler::save_state(
            &state,
            &scheduler::RunState { last_todo_cleanup: NaiveDate::from_ymd_opt(2026, 12, 3), ..scheduler::RunState::default() },
        )
        .unwrap();

        assert_eq!(cleanup_if_due(&store, &state, &mut None, at(3, 18, 0), six).unwrap(), None); // 오늘은 이미 정리함
        assert_eq!(cleanup_if_due(&store, &state, &mut None, at(4, 5, 59), six).unwrap(), None); // 정리 시각 전
        let left = cleanup_if_due(&store, &state, &mut None, at(4, 6, 0), six).unwrap().unwrap();
        assert_eq!(left.state_error, None);
        assert_eq!(left.todos.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["남은 일"]);
        assert_eq!(scheduler::load_state(&state).last_todo_cleanup, NaiveDate::from_ymd_opt(2026, 12, 4));
        assert_eq!(cleanup_if_due(&store, &state, &mut None, at(4, 7, 0), six).unwrap(), None); // 하루 한 번
        let (reopened, _) = DataStore::open(dir.path());
        assert_eq!(reopened.read(|d| d.todos.len()), 1);
    }

    /// 4단계: 아침 정리가 state.json의 캘린더 기록을 지우지 않는다.
    #[test]
    fn todo_cleanup_keeps_calendar_fields() {
        use chrono::{NaiveDate, NaiveTime};
        let dir = tempfile::tempdir().unwrap();
        let (store, _) = DataStore::open(dir.path());
        let state = scheduler::state_path(dir.path());
        let success = NaiveDate::from_ymd_opt(2026, 12, 3).unwrap().and_hms_opt(12, 0, 0).unwrap();
        scheduler::save_state(
            &state,
            &scheduler::RunState {
                last_calendar_success: Some(success),
                last_calendar_error: Some("network".into()),
                ..scheduler::RunState::default()
            },
        )
        .unwrap();
        let at = NaiveDate::from_ymd_opt(2026, 12, 4).unwrap().and_hms_opt(7, 0, 0).unwrap();
        let six = NaiveTime::from_hms_opt(6, 0, 0).unwrap();
        cleanup_if_due(&store, &state, &mut None, at, six).unwrap().unwrap();
        let s = scheduler::load_state(&state);
        assert_eq!(s.last_todo_cleanup, NaiveDate::from_ymd_opt(2026, 12, 4));
        assert_eq!(s.last_calendar_success, Some(success));
        assert_eq!(s.last_calendar_error.as_deref(), Some("network"));
    }

    #[test]
    fn cleanup_does_not_touch_reminders() {
        let dir = tempfile::tempdir().unwrap();
        let (store, _) = DataStore::open(dir.path());
        store
            .update(|d| {
                d.reminders.push(crate::data::Reminder { id: "r".into(), text: "우산".into() });
                Ok(())
            })
            .unwrap();
        let at = chrono::NaiveDate::from_ymd_opt(2026, 12, 4).unwrap().and_hms_opt(7, 0, 0).unwrap();
        let six = chrono::NaiveTime::from_hms_opt(6, 0, 0).unwrap();
        cleanup_if_due(&store, &scheduler::state_path(dir.path()), &mut None, at, six).unwrap();
        assert_eq!(store.read(|d| d.reminders.len()), 1); // FR-4.3: 자동으로 비우지 않음
    }

    /// state.json을 저장할 수 없어도 같은 날 두 번 정리하지 않는다 (FR-2.5: 낮에 완료한 항목은 다음 날 아침까지 남음).
    #[test]
    fn cleanup_runs_once_even_if_state_cannot_be_saved() {
        use chrono::{NaiveDate, NaiveTime};
        let dir = tempfile::tempdir().unwrap();
        let (store, _) = DataStore::open(dir.path());
        let state = scheduler::state_path(dir.path());
        std::fs::create_dir(&state).unwrap(); // 읽기·쓰기 모두 실패하는 자리
        let six = NaiveTime::from_hms_opt(6, 0, 0).unwrap();
        let at = |h: u32, m: u32| NaiveDate::from_ymd_opt(2026, 12, 4).unwrap().and_hms_opt(h, m, 0).unwrap();
        let mut last_run = None;

        let first = cleanup_if_due(&store, &state, &mut last_run, at(6, 0), six).unwrap().unwrap();
        assert!(first.state_error.unwrap().starts_with("정리 날짜를 저장하지 못했습니다")); // 정리는 하고 저장 실패만 알림
        assert_eq!(last_run, NaiveDate::from_ymd_opt(2026, 12, 4));
        store
            .update(|d| {
                let id = add(&mut d.todos, "낮에 끝낸 일".into(), now(9, 0)).id;
                toggle(&mut d.todos, &id, now(10, 0)).map(|_| ())
            })
            .unwrap();
        assert_eq!(cleanup_if_due(&store, &state, &mut last_run, at(10, 5), six).unwrap(), None);
        assert_eq!(store.read(|d| d.todos.len()), 1); // 다음 날 아침까지 남는다
    }

    #[test]
    fn rejected_input_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (store, _) = DataStore::open(dir.path());
        let logs = dir.path().join("logs");
        assert_eq!(
            apply_and_log(&store, Some(&logs), now(9, 0), TodoOp::Add("  ".into())).unwrap_err(),
            "내용을 입력하세요"
        );
        assert!(!logs.exists());
        assert!(!dir.path().join("data.json").exists());
    }
}
