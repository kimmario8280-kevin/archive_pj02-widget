//! ICS 텍스트 → 창(기간)과 겹치는 일정 목록 (순수 함수, 입출력 없음).

use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;
use icalendar::parser::{self, Component, Property};
use rrule::{RRule, Unvalidated};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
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

/// 반복 일정 하나를 창 안에서 전개할 때 최대 회차 수 (폭주 규칙 방어).
pub const MAX_OCCURRENCES: u16 = 500;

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
    let vevents: Vec<&Component<'_>> = cal.components.iter().filter(|c| c.name == "VEVENT").collect();
    // 수정된 회차(RECURRENCE-ID): UID별 원래 시작 시각. 원본을 전개할 때 그 회차를 뺀다
    // (수정본은 아래에서 단일 일정으로 따로 나오고, 취소된 수정본은 그냥 사라진다).
    let mut overridden: HashMap<&str, Vec<EventTime>> = HashMap::new();
    for c in &vevents {
        if let (Some(uid), Some(rid)) = (c.find_prop("UID"), c.find_prop("RECURRENCE-ID")) {
            if let Ok(t) = time_of(rid, local) {
                overridden.entry(uid.val.as_str()).or_default().push(t);
            }
        }
    }
    let mut out = Parsed { events: Vec::new(), skipped: Vec::new() };
    for c in vevents {
        let is_master = c.find_prop("RRULE").is_some() && c.find_prop("RECURRENCE-ID").is_none();
        let result = if is_master {
            let uid = c.find_prop("UID").map(|p| p.val.as_str()).unwrap_or("");
            let skip = overridden.get(uid).map(Vec::as_slice).unwrap_or(&[]);
            expand(c, window, local, skip)
        } else {
            event_from(c, local).map(|e| e.into_iter().collect())
        };
        match result {
            Ok(list) => out.events.extend(list.into_iter().filter(|e| overlaps(e, window, local))),
            Err(reason) => out.skipped.push(reason),
        }
    }
    Ok(out)
}

/// 반복 원본(RRULE)을 창 근처에서 전개한다. 회차는 원본 시간대의 벽시계 시각으로 계산한 뒤
/// (RFC 5545 의미 — 서머타임이 바뀌어도 "매일 09:00") 회차마다 그 시간대로 UTC를 정한다.
/// 이를 위해 rrule에는 벽시계 시각을 UTC인 척 넘기고, UNTIL도 같은 벽시계 기준으로 바꿔 넘긴다.
/// `skip`(수정된 회차)과 EXDATE는 원래 시작 시각이 같은 회차를 뺀다. 최대 `MAX_OCCURRENCES`개.
fn expand(
    c: &Component<'_>,
    window: &Window,
    local: &impl TimeZone,
    skip: &[EventTime],
) -> Result<Vec<CalEvent>, String> {
    let Some(first) = event_from(c, local)? else {
        return Ok(Vec::new()); // 원본 전체가 취소됨
    };
    let (wall0, zone) = raw_time(c.find_prop("DTSTART").ok_or("DTSTART 없음")?)?;
    let rule_text = rewrite_until(c.find_prop("RRULE").map(|p| p.val.as_str()).unwrap_or(""), &zone, local);
    let bad_rule = |_| "RRULE 해석 실패".to_string();
    let rule: RRule<Unvalidated> = rule_text.parse().map_err(bad_rule)?;
    let pseudo = |n: NaiveDateTime| rrule::Tz::UTC.from_utc_datetime(&n);
    let set = rule.build(pseudo(wall0)).map_err(bad_rule)?;

    let mut excluded = skip.to_vec();
    for p in c.properties.iter().filter(|p| p.name == "EXDATE") {
        for v in p.val.as_str().split(',') {
            let (n, z) = raw_value(p, v.trim())?;
            excluded.push(resolve(n, &z, local));
        }
    }

    // 창 앞뒤로 2일 여유(시간대 차이 흡수) + 일정 길이만큼 앞으로. 정확한 겹침은 호출한 쪽이 다시 본다.
    let span = (to_utc(&first.end, local) - to_utc(&first.start, local)).max(Duration::zero());
    let margin = Duration::days(2);
    let dates = set
        .after(pseudo(window.start.naive_utc() - span - margin))
        .before(pseudo(window.end.naive_utc() + margin))
        .all(MAX_OCCURRENCES)
        .dates;
    Ok(dates
        .into_iter()
        .map(|d| resolve(d.naive_utc(), &zone, local))
        .filter(|s| !excluded.contains(s))
        .map(|start| CalEvent { title: first.title.clone(), end: moved_end(&first, &start, local), start })
        .collect())
}

/// 회차 시작이 `start`일 때의 끝: 원본과 같은 길이(종일은 같은 날 수).
fn moved_end(first: &CalEvent, start: &EventTime, local: &impl TimeZone) -> EventTime {
    match (&first.start, &first.end, start) {
        (EventTime::Date(s0), EventTime::Date(e0), EventTime::Date(s)) => EventTime::Date(*s + (*e0 - *s0)),
        _ => {
            let span = to_utc(&first.end, local) - to_utc(&first.start, local);
            EventTime::At(to_utc(start, local) + span)
        }
    }
}

/// RRULE의 `UNTIL`을 원본 시간대의 벽시계 시각(가짜 UTC, 끝 `Z`)으로 바꾼다.
/// 날짜만 있으면 그 날 끝(23:59:59)까지 포함. 해석하지 못하면 그대로 둔다(rrule이 거절).
fn rewrite_until(rule: &str, zone: &Zone, local: &impl TimeZone) -> String {
    rule.split(';')
        .map(|part| {
            let Some((k, v)) = part.split_once('=') else { return part.to_string() };
            if !k.eq_ignore_ascii_case("UNTIL") {
                return part.to_string();
            }
            let wall = if v.len() == 8 {
                NaiveDate::parse_from_str(v, "%Y%m%d").ok().and_then(|d| d.and_hms_opt(23, 59, 59))
            } else if let Some(u) = v.strip_suffix('Z') {
                NaiveDateTime::parse_from_str(u, "%Y%m%dT%H%M%S").ok().map(|n| match zone {
                    Zone::Utc => n,
                    Zone::Named(tz) => tz.from_utc_datetime(&n).naive_local(),
                    Zone::Floating | Zone::Date => local.from_utc_datetime(&n).naive_local(),
                })
            } else {
                NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S").ok()
            };
            match wall {
                Some(w) => format!("{k}={}", w.format("%Y%m%dT%H%M%SZ")),
                None => part.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join(";")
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

/// 시각 값이 어떤 시간대 기준인지.
enum Zone {
    Utc,
    Named(Tz),
    Floating,
    Date,
}

/// 벽시계 시각 + 시간대 → `EventTime`.
fn resolve(n: NaiveDateTime, zone: &Zone, local: &impl TimeZone) -> EventTime {
    match zone {
        Zone::Date => EventTime::Date(n.date()),
        Zone::Utc => EventTime::At(Utc.from_utc_datetime(&n)),
        Zone::Named(tz) => EventTime::At(resolve_local(tz, n)),
        Zone::Floating => EventTime::At(resolve_local(local, n)),
    }
}

/// DTSTART/DTEND/RECURRENCE-ID 값 → `EventTime`.
fn time_of(p: &Property<'_>, local: &impl TimeZone) -> Result<EventTime, String> {
    let (n, z) = raw_time(p)?;
    Ok(resolve(n, &z, local))
}

fn raw_time(p: &Property<'_>) -> Result<(NaiveDateTime, Zone), String> {
    raw_value(p, p.val.as_str().trim())
}

/// 속성 `p`의 값 하나(EXDATE처럼 쉼표로 여럿일 수 있어 따로 받음) → 벽시계 시각 + 시간대.
/// `VALUE=DATE`(또는 8글자) = 종일, 끝 `Z` = UTC, `TZID` = 그 시간대(모르는 이름이면 이유 반환),
/// 그 외 = 로컬(floating).
fn raw_value(p: &Property<'_>, v: &str) -> Result<(NaiveDateTime, Zone), String> {
    let param = |k: &str| {
        p.params
            .iter()
            .find(|x| x.key.as_str().eq_ignore_ascii_case(k))
            .and_then(|x| x.val.as_ref())
            .map(|x| x.as_str().trim_matches('"').to_string())
    };
    let bad = || format!("{} 값 {:?} 해석 실패", p.name.as_str(), v);
    if param("VALUE").is_some_and(|x| x.eq_ignore_ascii_case("DATE")) || v.len() == 8 {
        let d = NaiveDate::parse_from_str(v, "%Y%m%d").map_err(|_| bad())?;
        return Ok((d.and_hms_opt(0, 0, 0).expect("midnight"), Zone::Date));
    }
    if let Some(utc) = v.strip_suffix('Z') {
        let n = NaiveDateTime::parse_from_str(utc, "%Y%m%dT%H%M%S").map_err(|_| bad())?;
        return Ok((n, Zone::Utc));
    }
    let n = NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S").map_err(|_| bad())?;
    match param("TZID") {
        Some(name) => {
            let tz = Tz::from_str(&name).map_err(|_| format!("알 수 없는 TZID {name:?}"))?;
            Ok((n, Zone::Named(tz)))
        }
        None => Ok((n, Zone::Floating)),
    }
}

/// 벽시계 시각 → UTC. 겹치는 시각(DST 끝)은 앞의 것, 없는 시각(DST 시작 틈)은 1시간 뒤.
pub(crate) fn resolve_local(tz: &impl TimeZone, n: NaiveDateTime) -> DateTime<Utc> {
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
pub(crate) fn to_utc(t: &EventTime, local: &impl TimeZone) -> DateTime<Utc> {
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

    // ---- Task 3: 반복 일정 ----

    const RECURRING: &str = include_str!("../../tests/fixtures/ics/recurring.ics");

    fn recurring(title: &str) -> Vec<CalEvent> {
        let mut v: Vec<CalEvent> = parse_ics(RECURRING, &window(), &Seoul)
            .expect("fixture is ICS")
            .events
            .into_iter()
            .filter(|e| e.title == title)
            .collect();
        v.sort_by_key(|e| to_utc(&e.start, &Seoul));
        v
    }
    fn starts(v: &[CalEvent]) -> Vec<EventTime> {
        v.iter().map(|e| e.start.clone()).collect()
    }
    fn kst(d: u32, h: u32) -> EventTime {
        EventTime::At(Seoul.with_ymd_and_hms(2026, 12, d, h, 0, 0).unwrap().with_timezone(&Utc))
    }
    /// 테스트용 ICS 한 통: VEVENT 본문 줄들을 VCALENDAR로 감싼다.
    fn cal(body: &str) -> String {
        format!("BEGIN:VCALENDAR\nVERSION:2.0\nPRODID:-//fake//t//KO\n{body}\nEND:VCALENDAR\n")
    }

    #[test]
    fn weekly_byday() {
        let v = recurring("주간");
        assert_eq!(starts(&v), vec![kst(7, 9), kst(9, 9), kst(14, 9), kst(16, 9)]);
        assert_eq!(v[0].end, kst(7, 10), "각 회차 길이 = 원본 길이");
    }

    #[test]
    fn daily_count() {
        assert_eq!(recurring("매일3").len(), 3);
    }

    #[test]
    fn until_stops() {
        assert_eq!(
            starts(&recurring("까지")),
            vec![at("2026-12-08T01:00:00Z"), at("2026-12-09T01:00:00Z")]
        );
    }

    #[test]
    fn until_utc_compared_in_real_time_for_tzid() {
        // 서울 08:00 = 전날 23:00Z → 12/10 08:00 KST(12/9 23:00Z)는 UNTIL 12/10 00:00Z 이전이라 포함
        assert_eq!(starts(&recurring("까지서울")), vec![kst(8, 8), kst(9, 8), kst(10, 8)]);
    }

    #[test]
    fn exdate_removes_one() {
        assert_eq!(starts(&recurring("제외")), vec![kst(7, 9), kst(14, 9), kst(16, 9)]);
    }

    #[test]
    fn recurrence_id_moves_one() {
        assert!(!starts(&recurring("반복원본")).contains(&kst(14, 9)));
        assert_eq!(starts(&recurring("옮김")), vec![kst(14, 15)]);
    }

    #[test]
    fn recurrence_id_cancelled_removes() {
        assert_eq!(starts(&recurring("반복원본")), vec![kst(7, 9), kst(9, 9)]);
    }

    #[test]
    fn all_day_weekly() {
        assert_eq!(starts(&recurring("종일주간")), vec![date(2026, 12, 8), date(2026, 12, 15)]);
        assert_eq!(recurring("종일주간")[0].end, date(2026, 12, 9));
    }

    #[test]
    fn dst_new_york() {
        let ics = cal(
            "BEGIN:VEVENT\nUID:ny@fake\nDTSTART;TZID=America/New_York:20260302T090000\n\
             DTEND;TZID=America/New_York:20260302T100000\nRRULE:FREQ=DAILY\nSUMMARY:뉴욕\nEND:VEVENT",
        );
        let w = Window {
            start: Seoul.with_ymd_and_hms(2026, 3, 2, 0, 0, 0).unwrap().with_timezone(&Utc),
            end: Seoul.with_ymd_and_hms(2026, 3, 14, 0, 0, 0).unwrap().with_timezone(&Utc),
        };
        let s = starts(&parse_ics(&ics, &w, &Seoul).unwrap().events);
        assert!(s.contains(&at("2026-03-07T14:00:00Z")), "{s:?}");
        assert!(s.contains(&at("2026-03-09T13:00:00Z")), "{s:?}");
    }

    #[test]
    fn runaway_rule_capped() {
        let ics = cal("BEGIN:VEVENT\nUID:run@fake\nDTSTART:20261208T000000Z\nRRULE:FREQ=SECONDLY\nSUMMARY:폭주\nEND:VEVENT");
        let p = parse_ics(&ics, &window(), &Seoul).unwrap();
        // 창 안 초 단위 회차는 수십만 개 → 상한에서 정확히 멈춰야 한다
        assert_eq!(p.events.len(), MAX_OCCURRENCES as usize);
    }

    #[test]
    fn bad_rrule_skipped() {
        let ics = cal(
            "BEGIN:VEVENT\nUID:bad@fake\nDTSTART:20261208T000000Z\nRRULE:FREQ=NOPE\nSUMMARY:비밀 제목\nEND:VEVENT\n\
             BEGIN:VEVENT\nUID:ok@fake\nDTSTART:20261209T000000Z\nSUMMARY:정상\nEND:VEVENT",
        );
        let p = parse_ics(&ics, &window(), &Seoul).unwrap();
        assert_eq!(p.events.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), vec!["정상"]);
        assert_eq!(p.skipped.len(), 1);
        assert!(!p.skipped[0].contains("비밀 제목"));
    }

    #[test]
    fn all_fixture_events_counted() {
        // 13개 중 취소·창 밖·알 수 없는 TZID 3개 제외
        assert_eq!(parsed().events.len(), 10);
    }
}
