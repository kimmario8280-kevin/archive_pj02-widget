//! 캘린더 캐시 파일(`calendar-cache.json`): 캘린더마다 마지막으로 받은 일정·범위·갱신 기록.
//! ICS 주소는 넣지 않는다(NFR-3) — 주소는 자격 증명 관리자에만.

use super::parse::CalEvent;
use crate::store;
use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

pub const CACHE_VERSION: u32 = 2;

/// 키는 캘린더 ID(`settings.calendars[].id`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct CalendarCache {
    pub version: u32,
    pub calendars: BTreeMap<String, CalendarData>,
}

impl Default for CalendarCache {
    fn default() -> Self {
        Self { version: CACHE_VERSION, calendars: BTreeMap::new() }
    }
}

/// 캘린더 하나. `range_end`는 포함하지 않는 끝. `fetched_at == None` = 아직 받은 적 없음.
/// 실패하면 일정·범위·`last_success`는 그대로 두고 `last_attempt`·`last_error`만 바뀐다.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CalendarData {
    pub fetched_at: Option<DateTime<Utc>>,
    pub range_start: Option<NaiveDate>,
    pub range_end: Option<NaiveDate>,
    pub events: Vec<CalEvent>,
    pub last_attempt: Option<NaiveDateTime>,
    pub last_success: Option<NaiveDateTime>,
    /// 실패 종류 코드(`network`, `http:404` 등). 성공하면 None.
    pub last_error: Option<String>,
}

pub fn cache_path(dir: &Path) -> PathBuf {
    dir.join("calendar-cache.json")
}

/// 읽기 실패·손상 파일은 빈 캐시(손상 파일은 store가 `.corrupt-<초>`로 보존).
/// 예전 버전(주소 하나)의 캐시도 빈 캐시 — 다음 갱신이 새로 채운다.
pub fn load_cache(path: &Path) -> CalendarCache {
    let c: CalendarCache = store::load_or_default(path).map(|l| l.value).unwrap_or_default();
    if c.version == CACHE_VERSION { c } else { CalendarCache::default() }
}

pub fn save_cache(path: &Path, c: &CalendarCache) -> io::Result<()> {
    store::save_atomic(path, c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::parse::EventTime;

    fn sample() -> CalendarCache {
        let data = CalendarData {
            fetched_at: Some("2026-12-09T00:00:00Z".parse().unwrap()),
            range_start: NaiveDate::from_ymd_opt(2026, 12, 7),
            range_end: NaiveDate::from_ymd_opt(2026, 12, 19),
            events: vec![CalEvent {
                title: "회의".into(),
                start: EventTime::At("2026-12-08T05:00:00Z".parse().unwrap()),
                end: EventTime::At("2026-12-08T06:00:00Z".parse().unwrap()),
            }],
            last_error: Some("timeout".into()),
            ..CalendarData::default()
        };
        let mut c = CalendarCache::default();
        c.calendars.insert("a".into(), data);
        c
    }

    #[test]
    fn cache_roundtrip_and_missing_file_is_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = cache_path(dir.path());
        assert_eq!(load_cache(&path), CalendarCache::default());
        save_cache(&path, &sample()).unwrap();
        assert_eq!(load_cache(&path), sample());
    }

    #[test]
    fn corrupt_cache_is_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = cache_path(dir.path());
        std::fs::write(&path, "{ broken").unwrap();
        assert_eq!(load_cache(&path), CalendarCache::default());
    }

    #[test]
    fn v1_cache_reads_as_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = cache_path(dir.path());
        let old = r#"{"version":1,"fetchedAt":"2026-12-07T00:00:00Z","rangeStart":"2026-12-07","events":[{"title":"옛","start":{"kind":"date","value":"2026-12-07"},"end":{"kind":"date","value":"2026-12-08"}}]}"#;
        std::fs::write(&path, old).unwrap();
        assert_eq!(load_cache(&path), CalendarCache::default());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), old, "손상 파일로 보지 않는다");
    }

    #[test]
    fn cache_json_has_no_url_field() {
        let j = serde_json::to_string(&sample()).unwrap();
        assert!(!j.contains("\"url\"") && !j.contains("http"), "{j}");
    }
}
