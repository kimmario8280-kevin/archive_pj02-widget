//! 할일 로그: 주 1개 마크다운 파일(월요일 시작)에 등록/완료/완료취소/삭제를 이어 쓴다.
//! 형식은 2026-12-03 사용자 결정 (설계 5.2장).

use chrono::{Datelike, Days, NaiveDate, NaiveDateTime};
use std::io::{self, Write};
use std::path::Path;
use std::sync::Mutex;

pub enum LogEvent<'a> {
    Added { text: &'a str },
    Completed { text: &'a str, created: NaiveDate },
    Uncompleted { text: &'a str },
    Deleted { text: &'a str },
}

const WEEKDAYS: [&str; 7] = ["월", "화", "수", "목", "금", "토", "일"];

/// 동시 기록이 날짜 제목을 두 번 쓰지 않게 한 번에 하나씩.
static LOG_LOCK: Mutex<()> = Mutex::new(());

fn monday_of(date: NaiveDate) -> NaiveDate {
    date - Days::new(date.weekday().num_days_from_monday() as u64)
}

/// 그 주 월요일 날짜로 된 파일 이름: `2026-11-30_week.md`
pub fn week_file_name(date: NaiveDate) -> String {
    format!("{}_week.md", monday_of(date).format("%Y-%m-%d"))
}

/// `- 17:40 완료: 견적서 보내기 (등록 2026-11-30)\n` — 문구 안 줄바꿈은 공백으로.
pub fn line(at: NaiveDateTime, ev: &LogEvent) -> String {
    let flat = |t: &str| t.replace(['\r', '\n'], " ");
    let body = match ev {
        LogEvent::Added { text } => format!("등록: {}", flat(text)),
        LogEvent::Completed { text, created } => {
            format!("완료: {} (등록 {})", flat(text), created.format("%Y-%m-%d"))
        }
        LogEvent::Uncompleted { text } => format!("완료취소: {}", flat(text)),
        LogEvent::Deleted { text } => format!("삭제: {}", flat(text)),
    };
    format!("- {} {body}\n", at.format("%H:%M"))
}

/// 로그 폴더에 이어 쓴다. 새 파일이면 주 제목, 그날 첫 기록이면 날짜 제목을 먼저 쓴다.
pub fn append(dir: &Path, at: NaiveDateTime, ev: &LogEvent) -> io::Result<()> {
    let _guard = LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::fs::create_dir_all(dir)?;
    let date = at.date();
    let path = dir.join(week_file_name(date));
    let existing = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let mut chunk = String::new();
    if existing.is_empty() {
        let monday = monday_of(date);
        let sunday = monday + Days::new(6);
        chunk.push_str(&format!(
            "# 할일 로그 {} ~ {}\n",
            monday.format("%Y-%m-%d"),
            sunday.format("%Y-%m-%d")
        ));
    }
    let day = date.format("%Y-%m-%d").to_string();
    if !existing.contains(&format!("## {day} (")) {
        let wd = WEEKDAYS[date.weekday().num_days_from_monday() as usize];
        chunk.push_str(&format!("\n## {day} ({wd})\n\n"));
    }
    chunk.push_str(&line(at, ev));
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&path)?;
    f.write_all(chunk.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }
    fn at(y: i32, m: u32, day: u32, h: u32, mi: u32) -> NaiveDateTime {
        d(y, m, day).and_hms_opt(h, mi, 0).unwrap()
    }

    #[test]
    fn week_file_is_named_by_monday() {
        assert_eq!(week_file_name(d(2026, 12, 3)), "2026-11-30_week.md"); // 목
        assert_eq!(week_file_name(d(2026, 11, 30)), "2026-11-30_week.md"); // 월
        assert_eq!(week_file_name(d(2026, 12, 6)), "2026-11-30_week.md"); // 일
        assert_eq!(week_file_name(d(2026, 12, 7)), "2026-12-07_week.md"); // 다음 월
        assert_eq!(week_file_name(d(2027, 1, 1)), "2026-12-28_week.md"); // 연도 경계
    }

    #[test]
    fn lines_match_spec_format() {
        let t = at(2026, 12, 3, 9, 12);
        assert_eq!(line(t, &LogEvent::Added { text: "견적서 보내기" }), "- 09:12 등록: 견적서 보내기\n");
        assert_eq!(
            line(t, &LogEvent::Completed { text: "견적서 보내기", created: d(2026, 11, 30) }),
            "- 09:12 완료: 견적서 보내기 (등록 2026-11-30)\n"
        );
        assert_eq!(line(t, &LogEvent::Uncompleted { text: "a" }), "- 09:12 완료취소: a\n");
        assert_eq!(line(t, &LogEvent::Deleted { text: "회의실 예약" }), "- 09:12 삭제: 회의실 예약\n");
        assert_eq!(line(t, &LogEvent::Added { text: "두\r\n줄" }), "- 09:12 등록: 두  줄\n");
    }

    #[test]
    fn append_writes_title_day_headings_and_lines() {
        let dir = tempfile::tempdir().unwrap();
        let logs = dir.path().join("로그");
        append(&logs, at(2026, 12, 3, 9, 12), &LogEvent::Added { text: "가" }).unwrap();
        append(&logs, at(2026, 12, 3, 9, 30), &LogEvent::Added { text: "나" }).unwrap();
        append(&logs, at(2026, 12, 4, 8, 0), &LogEvent::Deleted { text: "가" }).unwrap();
        let text = std::fs::read_to_string(logs.join("2026-11-30_week.md")).unwrap();
        assert_eq!(
            text,
            "# 할일 로그 2026-11-30 ~ 2026-12-06\n\n## 2026-12-03 (목)\n\n- 09:12 등록: 가\n- 09:30 등록: 나\n\n## 2026-12-04 (금)\n\n- 08:00 삭제: 가\n"
        );
    }

    #[test]
    fn append_fails_when_dir_cannot_be_created() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("파일");
        std::fs::write(&file, "x").unwrap();
        assert!(append(&file.join("logs"), at(2026, 12, 3, 9, 0), &LogEvent::Added { text: "a" }).is_err());
    }
}
