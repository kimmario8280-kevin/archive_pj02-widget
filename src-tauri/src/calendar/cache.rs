//! 캘린더 캐시 파일(`calendar-cache.json`): 마지막으로 받은 일정과 그 범위.
//! ICS 주소는 넣지 않는다(NFR-3) — 주소는 자격 증명 관리자에만.

use super::parse::CalEvent;
use crate::store;
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

pub const CACHE_VERSION: u32 = 1;

/// 받은 일정 묶음. `range_end`는 포함하지 않는 끝. `fetched_at == None` = 아직 받은 적 없음.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct CalendarCache {
    pub version: u32,
    pub fetched_at: Option<DateTime<Utc>>,
    pub range_start: Option<NaiveDate>,
    pub range_end: Option<NaiveDate>,
    pub events: Vec<CalEvent>,
}

impl Default for CalendarCache {
    fn default() -> Self {
        Self { version: CACHE_VERSION, fetched_at: None, range_start: None, range_end: None, events: Vec::new() }
    }
}

pub fn cache_path(dir: &Path) -> PathBuf {
    dir.join("calendar-cache.json")
}

/// 읽기 실패·손상 파일은 빈 캐시(손상 파일은 store가 `.corrupt-<초>`로 보존).
pub fn load_cache(path: &Path) -> CalendarCache {
    store::load_or_default(path).map(|l| l.value).unwrap_or_default()
}

pub fn save_cache(path: &Path, c: &CalendarCache) -> io::Result<()> {
    store::save_atomic(path, c)
}

/// 캐시 파일 삭제. 없으면 성공.
pub fn delete_cache(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        r => r,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::parse::EventTime;

    fn sample() -> CalendarCache {
        CalendarCache {
            version: CACHE_VERSION,
            fetched_at: Some("2026-12-09T00:00:00Z".parse().unwrap()),
            range_start: NaiveDate::from_ymd_opt(2026, 12, 7),
            range_end: NaiveDate::from_ymd_opt(2026, 12, 19),
            events: vec![CalEvent {
                title: "회의".into(),
                start: EventTime::At("2026-12-08T05:00:00Z".parse().unwrap()),
                end: EventTime::At("2026-12-08T06:00:00Z".parse().unwrap()),
            }],
        }
    }

    #[test]
    fn cache_roundtrip_and_missing_file_is_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = cache_path(dir.path());
        assert_eq!(load_cache(&path), CalendarCache::default());
        save_cache(&path, &sample()).unwrap();
        assert_eq!(load_cache(&path), sample());
        delete_cache(&path).unwrap();
        assert!(!path.exists());
        delete_cache(&path).unwrap(); // 없어도 성공
    }

    #[test]
    fn corrupt_cache_is_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = cache_path(dir.path());
        std::fs::write(&path, "{ broken").unwrap();
        assert_eq!(load_cache(&path), CalendarCache::default());
    }

    #[test]
    fn cache_json_has_no_url_field() {
        let j = serde_json::to_string(&sample()).unwrap();
        assert!(!j.contains("\"url\"") && !j.contains("http"), "{j}");
    }
}
