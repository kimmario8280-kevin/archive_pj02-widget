//! 갱신 핵심: 캘린더별 주소·다운로드 함수를 받아 → 해석 → 캐시 저장. 테스트에서는 가짜 다운로드를 넣는다.

use super::cache::{CalendarCache, CalendarData, cache_path, load_cache, save_cache};
use super::fetch::FailKind;
use super::parse::{NotIcs, parse_ics};
use super::view::{cache_range, window_for};
use crate::scheduler::{state_path, update_state};
use crate::startup_log;
use chrono::{DateTime, Local, NaiveDate, TimeZone, Utc};
use serde::Serialize;
use std::path::Path;

/// 갱신 결과. `ok` = 전부 성공, `error` = 첫 실패의 종류 코드(`FailKind::code`)뿐 — 주소·원문 오류는 없다.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub ok: bool,
    pub error: Option<String>,
}

/// 갱신할 캘린더 하나: (ID, 주소 읽기 결과).
pub type Target = (String, Result<Option<String>, FailKind>);

/// `targets`를 차례로 받아 캐시를 다시 쓴다. `targets`에 없는 ID는 캐시에서 지운다.
/// - 성공: 그 캘린더의 일정·범위를 바꾸고 `last_success`=now, 오류 지움
/// - 실패: 그 캘린더의 일정은 그대로, `last_error`=코드 (다른 캘린더에는 영향 없음)
/// 시도 시각은 state.json에 늘 남긴다(스케줄 판단용).
/// 건너뛴 일정이 있으면 이유(TZID 등, 주소·제목 없음)를 startup.log에 남긴다.
pub fn refresh_all(
    data_dir: &Path,
    targets: &[Target],
    now: DateTime<Local>,
    fetch: impl Fn(&str) -> Result<String, FailKind>,
    local: &impl TimeZone,
) -> Outcome {
    let attempt = now.naive_local();
    let range = cache_range(now.date_naive());
    let mut old = load_cache(&cache_path(data_dir)).calendars;
    let mut cache = CalendarCache::default();
    let mut first_error = None;
    for (id, url) in targets {
        let mut data = old.remove(id).unwrap_or_default();
        data.last_attempt = Some(attempt);
        match fetch_one(data_dir, url, range, &fetch, local) {
            Ok(events) => {
                data = CalendarData {
                    fetched_at: Some(now.with_timezone(&Utc)),
                    range_start: Some(range.0),
                    range_end: Some(range.1),
                    events,
                    last_attempt: Some(attempt),
                    last_success: Some(attempt),
                    last_error: None,
                };
            }
            Err(kind) => {
                let code = kind.code();
                first_error.get_or_insert_with(|| code.clone());
                data.last_error = Some(code);
            }
        }
        cache.calendars.insert(id.clone(), data);
    }
    if let Err(e) = save_cache(&cache_path(data_dir), &cache) {
        startup_log::problem(data_dir, &format!("캘린더 캐시를 저장하지 못했습니다: {e}"));
        first_error = Some(FailKind::Io.code());
    }
    let ((), saved) = update_state(&state_path(data_dir), |s| s.last_calendar_attempt = Some(attempt));
    if let Err(e) = saved {
        startup_log::problem(data_dir, &format!("캘린더 갱신 기록을 저장하지 못했습니다: {e}"));
    }
    Outcome { ok: first_error.is_none(), error: first_error }
}

fn fetch_one(
    data_dir: &Path,
    url: &Result<Option<String>, FailKind>,
    range: (NaiveDate, NaiveDate),
    fetch: &impl Fn(&str) -> Result<String, FailKind>,
    local: &impl TimeZone,
) -> Result<Vec<super::parse::CalEvent>, FailKind> {
    let url = url.as_ref().map_err(Clone::clone)?.as_deref().ok_or(FailKind::NoUrl)?;
    let text = fetch(url)?;
    let parsed = parse_ics(&text, &window_for(range, local), local).map_err(|NotIcs| FailKind::NotIcs)?;
    if !parsed.skipped.is_empty() {
        startup_log::problem(
            data_dir,
            &format!("캘린더 일정 {}개를 건너뜀: {}", parsed.skipped.len(), parsed.skipped.join("; ")),
        );
    }
    Ok(parsed.events)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::cache::load_cache;
    use crate::scheduler::load_state;
    use chrono_tz::Asia::Seoul;
    use std::cell::RefCell;

    const A: &str = "https://calendar.google.com/calendar/ical/a%40example.com/private-0000/basic.ics";
    const B: &str = "https://calendar.google.com/calendar/ical/b%40example.com/private-0000/basic.ics";
    const SINGLE: &str = include_str!("../../tests/fixtures/ics/single.ics");
    const NOT_ICS: &str = include_str!("../../tests/fixtures/ics/not_ics.html");

    fn now(h: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, 9, h, 0, 0).unwrap()
    }
    fn ok(id: &str, url: &str) -> Target {
        (id.into(), Ok(Some(url.into())))
    }
    fn both() -> Vec<Target> {
        vec![ok("a", A), ok("b", B)]
    }
    fn run(dir: &Path, targets: &[Target], h: u32, fetch: impl Fn(&str) -> Result<String, FailKind>) -> Outcome {
        refresh_all(dir, targets, now(h), fetch, &Seoul)
    }
    fn data(dir: &Path, id: &str) -> CalendarData {
        load_cache(&cache_path(dir)).calendars.get(id).cloned().unwrap_or_else(|| panic!("no {id}"))
    }

    #[test]
    fn both_succeed_separately() {
        let dir = tempfile::tempdir().unwrap();
        let seen = RefCell::new(Vec::new());
        let out = run(dir.path(), &both(), 8, |u| {
            seen.borrow_mut().push(u.to_string());
            Ok(SINGLE.into())
        });
        assert_eq!(out, Outcome { ok: true, error: None });
        assert_eq!(*seen.borrow(), [A, B]);
        for id in ["a", "b"] {
            let d = data(dir.path(), id);
            assert_eq!(d.events.len(), 10);
            assert_eq!(d.fetched_at, Some(now(8).with_timezone(&Utc)));
            assert_eq!((d.range_start, d.range_end), (Some(cache_range(now(8).date_naive()).0), Some(cache_range(now(8).date_naive()).1)));
            assert_eq!((d.last_attempt, d.last_success, d.last_error), (Some(now(8).naive_local()), Some(now(8).naive_local()), None));
        }
        assert_eq!(load_state(&state_path(dir.path())).last_calendar_attempt, Some(now(8).naive_local()));
    }

    #[test]
    fn one_failure_keeps_its_old_events() {
        let dir = tempfile::tempdir().unwrap();
        run(dir.path(), &both(), 8, |_| Ok(SINGLE.into()));
        let before = data(dir.path(), "b");
        let out = run(dir.path(), &both(), 12, |u| if u == B { Err(FailKind::Timeout) } else { Ok(SINGLE.into()) });
        assert_eq!(out, Outcome { ok: false, error: Some("timeout".into()) });
        assert_eq!(data(dir.path(), "a").last_success, Some(now(12).naive_local()));
        let b = data(dir.path(), "b");
        assert_eq!(b.events, before.events);
        assert_eq!(b.last_success, Some(now(8).naive_local()));
        assert_eq!(b.last_attempt, Some(now(12).naive_local()));
        assert_eq!(b.last_error.as_deref(), Some("timeout"));
        // 다시 성공하면 오류가 지워진다
        run(dir.path(), &both(), 13, |_| Ok(SINGLE.into()));
        assert_eq!(data(dir.path(), "b").last_error, None);
    }

    #[test]
    fn all_offline_keeps_everything() {
        let dir = tempfile::tempdir().unwrap();
        run(dir.path(), &both(), 8, |_| Ok(SINGLE.into()));
        run(dir.path(), &both(), 12, |_| Err(FailKind::Network));
        for id in ["a", "b"] {
            assert_eq!(data(dir.path(), id).events.len(), 10);
        }
    }

    #[test]
    fn keyring_or_missing_url_fails_only_that_one() {
        let dir = tempfile::tempdir().unwrap();
        let targets = vec![("a".to_string(), Err(FailKind::Keyring)), ("c".to_string(), Ok(None)), ok("b", B)];
        let seen = RefCell::new(Vec::new());
        let out = run(dir.path(), &targets, 8, |u| {
            seen.borrow_mut().push(u.to_string());
            Ok(SINGLE.into())
        });
        assert_eq!(*seen.borrow(), [B]);
        assert_eq!(out.error.as_deref(), Some("keyring"));
        assert_eq!(data(dir.path(), "a").last_error.as_deref(), Some("keyring"));
        assert_eq!(data(dir.path(), "c").last_error.as_deref(), Some("noUrl"));
        assert_eq!(data(dir.path(), "b").last_error, None);
    }

    #[test]
    fn html_response_keeps_old_events() {
        let dir = tempfile::tempdir().unwrap();
        run(dir.path(), &both(), 8, |_| Ok(SINGLE.into()));
        let out = run(dir.path(), &both(), 12, |_| Ok(NOT_ICS.into()));
        assert_eq!(out.error.as_deref(), Some("notIcs"));
        assert_eq!(data(dir.path(), "a").events.len(), 10);
    }

    #[test]
    fn removed_calendar_is_pruned() {
        let dir = tempfile::tempdir().unwrap();
        run(dir.path(), &both(), 8, |_| Ok(SINGLE.into()));
        run(dir.path(), &[ok("b", B)], 12, |_| Ok(SINGLE.into()));
        let ids: Vec<_> = load_cache(&cache_path(dir.path())).calendars.into_keys().collect();
        assert_eq!(ids, ["b"]);
    }

    #[test]
    fn empty_targets_records_attempt_only() {
        let dir = tempfile::tempdir().unwrap();
        let out = run(dir.path(), &[], 8, |_| panic!("fetch must not run"));
        assert_eq!(out, Outcome { ok: true, error: None });
        assert!(load_cache(&cache_path(dir.path())).calendars.is_empty());
        assert_eq!(load_state(&state_path(dir.path())).last_calendar_attempt, Some(now(8).naive_local()));
    }

    #[test]
    fn errors_never_contain_url() {
        let dir = tempfile::tempdir().unwrap();
        let mut outcomes = vec![
            run(dir.path(), &[("a".to_string(), Ok(None))], 8, |_| unreachable!()),
            run(dir.path(), &both(), 8, |_| Ok(NOT_ICS.into())),
            run(dir.path(), &both(), 8, |_| Ok(SINGLE.into())), // 건너뛴 일정 → startup.log
        ];
        for k in [FailKind::Network, FailKind::Timeout, FailKind::Http(500), FailKind::TooLarge, FailKind::Keyring, FailKind::Io] {
            outcomes.push(run(dir.path(), &both(), 9, move |_| Err(k.clone())));
        }
        let state = std::fs::read_to_string(state_path(dir.path())).unwrap();
        let cache = std::fs::read_to_string(cache_path(dir.path())).unwrap();
        let log = std::fs::read_to_string(dir.path().join("startup.log")).unwrap();
        assert!(log.contains("Mars/Olympus"), "건너뛴 이유는 남는다: {log}");
        for text in [state, cache, log, format!("{outcomes:?}")] {
            assert!(!text.contains("private-") && !text.contains("%40example.com"), "{text}");
        }
    }
}
