//! 갱신 핵심: 주소·다운로드 함수를 받아 → 해석 → 캐시·상태 저장. 테스트에서는 가짜 다운로드를 넣는다.

use super::cache::{CalendarCache, cache_path, save_cache};
use super::fetch::FailKind;
use super::parse::{NotIcs, parse_ics};
use super::view::{cache_range, window_for};
use crate::scheduler::{state_path, update_state};
use crate::startup_log;
use chrono::{DateTime, Local, TimeZone, Utc};
use serde::Serialize;
use std::path::Path;

/// 갱신 결과. `error`는 실패 종류 코드(`FailKind::code`)뿐 — 주소·원문 오류는 없다.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub ok: bool,
    pub error: Option<String>,
}

/// 1) 주소 없음 → `noUrl`  2) 이번 주 월 ~ 다음 주 토(끝 제외) 범위로 받아 해석
/// 3) 성공: 캐시 저장, 상태 attempt=success=now, error=None
/// 4) 실패: 캐시는 그대로(마지막 성공 유지), 상태 attempt=now, error=코드
/// 건너뛴 일정이 있으면 이유(TZID 등, 주소·제목 없음)를 startup.log에 남긴다.
pub fn refresh_core(
    data_dir: &Path,
    url: Option<&str>,
    now: DateTime<Local>,
    fetch: impl FnOnce(&str) -> Result<String, FailKind>,
    local: &impl TimeZone,
) -> Outcome {
    let attempt = now.naive_local();
    let fail = |kind: FailKind| {
        let code = kind.code();
        let ((), saved) = update_state(&state_path(data_dir), |s| {
            s.last_calendar_attempt = Some(attempt);
            s.last_calendar_error = Some(code.clone());
        });
        if let Err(e) = saved {
            startup_log::problem(data_dir, &format!("캘린더 갱신 기록을 저장하지 못했습니다: {e}"));
        }
        Outcome { ok: false, error: Some(code) }
    };
    let Some(url) = url else { return fail(FailKind::NoUrl) };
    let range = cache_range(now.date_naive());
    let text = match fetch(url) {
        Ok(t) => t,
        Err(k) => return fail(k),
    };
    let parsed = match parse_ics(&text, &window_for(range, local), local) {
        Ok(p) => p,
        Err(NotIcs) => return fail(FailKind::NotIcs),
    };
    if !parsed.skipped.is_empty() {
        startup_log::problem(
            data_dir,
            &format!("캘린더 일정 {}개를 건너뜀: {}", parsed.skipped.len(), parsed.skipped.join("; ")),
        );
    }
    let cache = CalendarCache {
        fetched_at: Some(now.with_timezone(&Utc)),
        range_start: Some(range.0),
        range_end: Some(range.1),
        events: parsed.events,
        ..CalendarCache::default()
    };
    if let Err(e) = save_cache(&cache_path(data_dir), &cache) {
        startup_log::problem(data_dir, &format!("캘린더 캐시를 저장하지 못했습니다: {e}"));
        return fail(FailKind::Io);
    }
    let ((), saved) = update_state(&state_path(data_dir), |s| {
        s.last_calendar_attempt = Some(attempt);
        s.last_calendar_success = Some(attempt);
        s.last_calendar_error = None;
    });
    if let Err(e) = saved {
        startup_log::problem(data_dir, &format!("캘린더 갱신 기록을 저장하지 못했습니다: {e}"));
    }
    Outcome { ok: true, error: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::cache::load_cache;
    use crate::scheduler::load_state;
    use chrono_tz::Asia::Seoul;

    const FAKE: &str = "https://calendar.google.com/calendar/ical/fake%40example.com/private-0000/basic.ics";
    const SINGLE: &str = include_str!("../../tests/fixtures/ics/single.ics");
    const NOT_ICS: &str = include_str!("../../tests/fixtures/ics/not_ics.html");

    fn now(h: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, 9, h, 0, 0).unwrap()
    }

    #[test]
    fn success_writes_cache_and_state() {
        let dir = tempfile::tempdir().unwrap();
        let out = refresh_core(dir.path(), Some(FAKE), now(8), |_| Ok(SINGLE.to_string()), &Seoul);
        assert_eq!(out, Outcome { ok: true, error: None });
        let c = load_cache(&cache_path(dir.path()));
        assert_eq!(c.fetched_at, Some(now(8).with_timezone(&Utc)));
        assert_eq!((c.range_start, c.range_end), (Some(cache_range(now(8).date_naive()).0), Some(cache_range(now(8).date_naive()).1)));
        assert_eq!(c.events.len(), 10);
        let s = load_state(&state_path(dir.path()));
        assert_eq!(s.last_calendar_success, Some(now(8).naive_local()));
        assert_eq!(s.last_calendar_attempt, Some(now(8).naive_local()));
        assert_eq!(s.last_calendar_error, None);
    }

    #[test]
    fn fetch_gets_the_given_url() {
        let dir = tempfile::tempdir().unwrap();
        let mut seen = String::new();
        refresh_core(dir.path(), Some(FAKE), now(8), |u| { seen = u.to_string(); Ok(SINGLE.into()) }, &Seoul);
        assert_eq!(seen, FAKE);
    }

    #[test]
    fn no_url_is_no_url() {
        let dir = tempfile::tempdir().unwrap();
        let out = refresh_core(dir.path(), None, now(8), |_| panic!("fetch must not run"), &Seoul);
        assert_eq!(out.error.as_deref(), Some("noUrl"));
        assert!(!out.ok);
        assert_eq!(load_state(&state_path(dir.path())).last_calendar_error.as_deref(), Some("noUrl"));
    }

    #[test]
    fn html_response_keeps_old_cache() {
        let dir = tempfile::tempdir().unwrap();
        refresh_core(dir.path(), Some(FAKE), now(8), |_| Ok(SINGLE.into()), &Seoul);
        let before = load_cache(&cache_path(dir.path()));
        let out = refresh_core(dir.path(), Some(FAKE), now(12), |_| Ok(NOT_ICS.into()), &Seoul);
        assert_eq!(out.error.as_deref(), Some("notIcs"));
        assert_eq!(load_cache(&cache_path(dir.path())), before);
        let s = load_state(&state_path(dir.path()));
        assert_eq!(s.last_calendar_success, Some(now(8).naive_local()));
        assert_eq!(s.last_calendar_attempt, Some(now(12).naive_local()));
        assert_eq!(s.last_calendar_error.as_deref(), Some("notIcs"));
    }

    #[test]
    fn http_error_code() {
        let dir = tempfile::tempdir().unwrap();
        let out = refresh_core(dir.path(), Some(FAKE), now(8), |_| Err(FailKind::Http(404)), &Seoul);
        assert_eq!(out, Outcome { ok: false, error: Some("http:404".into()) });
        assert!(!cache_path(dir.path()).exists(), "실패하면 캐시를 만들지 않는다");
    }

    #[test]
    fn success_after_failure_clears_error() {
        let dir = tempfile::tempdir().unwrap();
        refresh_core(dir.path(), Some(FAKE), now(8), |_| Err(FailKind::Network), &Seoul);
        refresh_core(dir.path(), Some(FAKE), now(12), |_| Ok(SINGLE.into()), &Seoul);
        assert_eq!(load_state(&state_path(dir.path())).last_calendar_error, None);
    }

    #[test]
    fn errors_never_contain_url() {
        let dir = tempfile::tempdir().unwrap();
        let mut outcomes = vec![
            refresh_core(dir.path(), None, now(8), |_| unreachable!(), &Seoul),
            refresh_core(dir.path(), Some(FAKE), now(8), |_| Ok(NOT_ICS.into()), &Seoul),
            refresh_core(dir.path(), Some(FAKE), now(8), |_| Ok(SINGLE.into()), &Seoul), // 건너뛴 일정 → startup.log
        ];
        for k in [
            FailKind::Network,
            FailKind::Timeout,
            FailKind::Http(500),
            FailKind::TooLarge,
            FailKind::NotIcs,
            FailKind::Keyring,
            FailKind::Io,
        ] {
            outcomes.push(refresh_core(dir.path(), Some(FAKE), now(9), move |_| Err(k), &Seoul));
        }
        let state = std::fs::read_to_string(state_path(dir.path())).unwrap();
        let log = std::fs::read_to_string(dir.path().join("startup.log")).unwrap();
        assert!(log.contains("Mars/Olympus"), "건너뛴 이유는 남는다: {log}");
        for text in [state, log, format!("{outcomes:?}")] {
            assert!(!text.contains("private-") && !text.contains("fake%40example.com"), "{text}");
        }
    }
}
