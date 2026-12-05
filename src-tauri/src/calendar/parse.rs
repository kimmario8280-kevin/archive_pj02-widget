//! ICS 텍스트 → 창(기간)과 겹치는 일정 목록 (순수 함수, 입출력 없음).

use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;
use icalendar::parser::{self, Component, Property};
use serde::{Deserialize, Serialize};
use std::str::FromStr;

/// 일정 시각. `Date` = 종일(날짜만), `At` = 정확한 시각(UTC).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", tag = "kind", content = "value")]
pub enum EventTime {
    Date(NaiveDate),
    At(DateTime<Utc>),
}

/// 일정 하나. `end`는 포함하지 않는 끝(종일이면 다음 날).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CalEvent {
    pub title: String,
    pub start: EventTime,
    pub end: EventTime,
}

/// 이 기간과 겹치는 일정만 남긴다. `end`는 포함하지 않는다.
pub struct Window {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

/// 해석 결과. `skipped`는 건너뛴 일정의 이유(TZID 이름 등 — 제목·주소는 넣지 않는다).
#[derive(Debug)]
pub struct Parsed {
    pub events: Vec<CalEvent>,
    pub skipped: Vec<String>,
}

/// ICS가 아님(HTML 로그인 페이지 등).
#[derive(Debug, PartialEq)]
pub struct NotIcs;

/// ICS 텍스트를 해석해 `window`와 겹치는 일정만 돌려준다.
/// `local`은 시간대 없는 시각(floating)과 종일 일정의 창 겹침 판단에만 쓴다.
/// VCALENDAR가 없거나 문법이 깨졌으면 `NotIcs`.
pub fn parse_ics(text: &str, window: &Window, local: &impl TimeZone) -> Result<Parsed, NotIcs> {
    let unfolded = parser::unfold(text.trim_start_matches('\u{feff}'));
    let roots = parser::read_components(&unfolded).map_err(|_| NotIcs)?;
    let cal = roots.iter().find(|c| c.name == "VCALENDAR").ok_or(NotIcs)?;
    let mut out = Parsed { events: Vec::new(), skipped: Vec::new() };
    for c in cal.components.iter().filter(|c| c.name == "VEVENT") {
        match event_from(c, local) {
            Ok(Some(e)) if overlaps(&e, window, local) => out.events.push(e),
            Ok(_) => {}
            Err(reason) => out.skipped.push(reason),
        }
    }
    Ok(out)
}

/// VEVENT 하나 → 일정. 취소된 일정은 `Ok(None)`, 해석할 수 없으면 이유(제목 없이).
fn event_from(c: &Component<'_>, local: &impl TimeZone) -> Result<Option<CalEvent>, String> {
    if c.find_prop("STATUS").is_some_and(|p| p.val.as_str().eq_ignore_ascii_case("CANCELLED")) {
        return Ok(None);
    }
    let start = time_of(c.find_prop("DTSTART").ok_or("DTSTART 없음")?, local)?;
    let end = match (c.find_prop("DTEND"), c.find_prop("DURATION")) {
        (Some(p), _) => time_of(p, local)?,
        (None, Some(p)) => {
            let d = parse_duration(p.val.as_str())
                .ok_or_else(|| format!("DURATION {:?} 해석 실패", p.val.as_str()))?;
            add_duration(&start, d)
        }
        (None, None) => match &start {
            EventTime::Date(d) => EventTime::Date(*d + Duration::days(1)),
            EventTime::At(t) => EventTime::At(*t),
        },
    };
    let title = c.find_prop("SUMMARY").map(|p| p.val.as_str().to_string()).unwrap_or_default();
    Ok(Some(CalEvent { title, start, end }))
}

/// DTSTART/DTEND 값 → `EventTime`. `VALUE=DATE`(또는 8글자) = 종일, 끝 `Z` = UTC,
/// `TZID` = 그 시간대(모르는 이름이면 이유 반환), 그 외 = 로컬(floating).
fn time_of(p: &Property<'_>, local: &impl TimeZone) -> Result<EventTime, String> {
    let v = p.val.as_str().trim();
    let param = |k: &str| {
        p.params
            .iter()
            .find(|x| x.key.as_str().eq_ignore_ascii_case(k))
            .and_then(|x| x.val.as_ref())
            .map(|x| x.as_str().trim_matches('"').to_string())
    };
    let bad = || format!("{} 값 {:?} 해석 실패", p.name.as_str(), v);
    if param("VALUE").is_some_and(|x| x.eq_ignore_ascii_case("DATE")) || v.len() == 8 {
        return NaiveDate::parse_from_str(v, "%Y%m%d").map(EventTime::Date).map_err(|_| bad());
    }
    if let Some(utc) = v.strip_suffix('Z') {
        let n = NaiveDateTime::parse_from_str(utc, "%Y%m%dT%H%M%S").map_err(|_| bad())?;
        return Ok(EventTime::At(Utc.from_utc_datetime(&n)));
    }
    let n = NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S").map_err(|_| bad())?;
    match param("TZID") {
        Some(name) => {
            let tz = Tz::from_str(&name).map_err(|_| format!("알 수 없는 TZID {name:?}"))?;
            Ok(EventTime::At(resolve_local(&tz, n)))
        }
        None => Ok(EventTime::At(resolve_local(local, n))),
    }
}

/// 벽시계 시각 → UTC. 겹치는 시각(DST 끝)은 앞의 것, 없는 시각(DST 시작 틈)은 1시간 뒤.
fn resolve_local(tz: &impl TimeZone, n: NaiveDateTime) -> DateTime<Utc> {
    tz.from_local_datetime(&n)
        .earliest()
        .or_else(|| tz.from_local_datetime(&(n + Duration::hours(1))).earliest())
        .map(|t| t.with_timezone(&Utc))
        .unwrap_or_else(|| Utc.from_utc_datetime(&n))
}

/// ICS DURATION (`P1W`, `P1DT2H`, `PT1H30M`, 앞에 `+`/`-` 가능).
fn parse_duration(s: &str) -> Option<Duration> {
    let (neg, s) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let s = s.strip_prefix('P')?;
    let (mut total, mut num, mut in_time, mut any) = (Duration::zero(), String::new(), false, false);
    for ch in s.chars() {
        match ch {
            '0'..='9' => num.push(ch),
            'T' if num.is_empty() => in_time = true,
            _ => {
                let n: i64 = num.parse().ok()?;
                num.clear();
                total += match (ch, in_time) {
                    ('W', false) => Duration::weeks(n),
                    ('D', false) => Duration::days(n),
                    ('H', true) => Duration::hours(n),
                    ('M', true) => Duration::minutes(n),
                    ('S', true) => Duration::seconds(n),
                    _ => return None,
                };
                any = true;
            }
        }
    }
    (any && num.is_empty()).then_some(if neg { -total } else { total })
}

/// 종일 시작에는 날짜 단위(최소 1일, 남는 시간은 버림), 시각에는 그대로 더한다.
fn add_duration(start: &EventTime, d: Duration) -> EventTime {
    match start {
        EventTime::Date(day) => EventTime::Date(*day + Duration::days(d.num_days().max(1))),
        EventTime::At(t) => EventTime::At(*t + d),
    }
}

/// 일정 시각 → UTC (종일은 그 날 로컬 00:00).
fn to_utc(t: &EventTime, local: &impl TimeZone) -> DateTime<Utc> {
    match t {
        EventTime::At(t) => *t,
        EventTime::Date(d) => resolve_local(local, d.and_hms_opt(0, 0, 0).expect("midnight")),
    }
}

/// 창과 겹치는가. 길이 0인 일정은 시작이 창 안이면 겹친다.
fn overlaps(e: &CalEvent, w: &Window, local: &impl TimeZone) -> bool {
    let (s, en) = (to_utc(&e.start, local), to_utc(&e.end, local));
    if en <= s {
        s >= w.start && s < w.end
    } else {
        s < w.end && en > w.start
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono_tz::Asia::Seoul;

    const SINGLE: &str = include_str!("../../tests/fixtures/ics/single.ics");
    const NOT_ICS: &str = include_str!("../../tests/fixtures/ics/not_ics.html");

    fn window() -> Window {
        Window {
            start: Seoul.with_ymd_and_hms(2026, 12, 7, 0, 0, 0).unwrap().with_timezone(&Utc),
            end: Seoul.with_ymd_and_hms(2026, 12, 19, 0, 0, 0).unwrap().with_timezone(&Utc),
        }
    }
    fn parsed() -> Parsed {
        parse_ics(SINGLE, &window(), &Seoul).expect("fixture is ICS")
    }
    fn by_title(title: &str) -> CalEvent {
        parsed()
            .events
            .into_iter()
            .find(|e| e.title == title)
            .unwrap_or_else(|| panic!("no event {title:?}"))
    }
    fn date(y: i32, m: u32, d: u32) -> EventTime {
        EventTime::Date(NaiveDate::from_ymd_opt(y, m, d).unwrap())
    }
    fn at(s: &str) -> EventTime {
        EventTime::At(s.parse::<DateTime<Utc>>().unwrap())
    }

    #[test]
    fn all_day_event() {
        let e = by_title("종일");
        assert_eq!((e.start, e.end), (date(2026, 12, 8), date(2026, 12, 9)));
    }

    #[test]
    fn multi_day_all_day() {
        let e = by_title("여러 날");
        assert_eq!((e.start, e.end), (date(2026, 12, 10), date(2026, 12, 13)));
    }

    #[test]
    fn utc_z() {
        assert_eq!(by_title("UTC").start, at("2026-12-08T01:00:00Z"));
    }

    #[test]
    fn tzid_seoul() {
        let e = by_title("서울");
        assert_eq!((e.start, e.end), (at("2026-12-08T05:00:00Z"), at("2026-12-08T06:00:00Z")));
    }

    #[test]
    fn floating_is_local() {
        assert_eq!(by_title("떠 있는 시각").start, at("2026-12-09T00:00:00Z"));
    }

    #[test]
    fn no_dtend_timed_is_zero_length() {
        let e = by_title("끝 없음 시각");
        assert_eq!(e.start, at("2026-12-10T03:00:00Z"));
        assert_eq!(e.start, e.end);
    }

    #[test]
    fn no_dtend_all_day_is_one_day() {
        let e = by_title("끝 없음 종일");
        assert_eq!((e.start, e.end), (date(2026, 12, 11), date(2026, 12, 12)));
    }

    #[test]
    fn duration_used_when_no_dtend() {
        let e = by_title("길이");
        assert_eq!((e.start, e.end), (at("2026-12-11T01:00:00Z"), at("2026-12-11T02:30:00Z")));
    }

    #[test]
    fn cancelled_is_dropped() {
        assert!(parsed().events.iter().all(|e| e.title != "취소됨"));
    }

    #[test]
    fn missing_summary_is_empty_title() {
        let e = parsed().events.into_iter().find(|e| e.start == at("2026-12-14T07:00:00Z")).unwrap();
        assert_eq!(e.title, "");
    }

    #[test]
    fn outside_window_dropped() {
        assert!(parsed().events.iter().all(|e| e.title != "창 밖"));
    }

    #[test]
    fn unknown_tzid_skipped_and_reported() {
        let p = parsed();
        assert!(p.events.iter().all(|e| e.title != "화성"));
        assert!(p.skipped.iter().any(|s| s.contains("Mars/Olympus")), "{:?}", p.skipped);
        assert!(p.skipped.iter().all(|s| !s.contains("화성")), "제목은 skipped에 넣지 않는다");
    }

    #[test]
    fn folded_and_escaped_summary() {
        let e = parsed().events.into_iter().find(|e| e.start == at("2026-12-16T01:00:00Z")).unwrap();
        assert_eq!(e.title, "회의, 준비\n둘째 줄 이어지는 제목");
    }

    #[test]
    fn html_is_not_ics() {
        assert_eq!(parse_ics(NOT_ICS, &window(), &Seoul).unwrap_err(), NotIcs);
    }

    #[test]
    fn all_fixture_events_counted() {
        // 13개 중 취소·창 밖·알 수 없는 TZID 3개 제외
        assert_eq!(parsed().events.len(), 10);
    }
}
