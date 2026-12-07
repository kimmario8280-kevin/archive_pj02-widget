//! 캐시 + 지금 시각 → 화면 데이터([오늘]·[이번 주] 탭). 순수 함수.

use super::cache::{CalendarCache, CalendarData};
use super::parse::{self, EventTime, Window};
use crate::settings::CalendarEntry;
use chrono::{DateTime, Datelike, Duration, NaiveDate, TimeZone, Weekday};
use serde::Serialize;
use std::fmt::Display;

/// 캐시 범위: (이번 주 월요일, 다음 주 토요일) — 끝 제외.
pub fn cache_range(today: NaiveDate) -> (NaiveDate, NaiveDate) {
    let monday = monday_of(today);
    (monday, monday + Duration::days(12))
}

fn monday_of(day: NaiveDate) -> NaiveDate {
    day - Duration::days(day.weekday().num_days_from_monday() as i64)
}

/// [이번 주] 탭 날짜: (다음 주인지, 월~금). 토·일이면 다음 주 월~금.
pub fn week_dates(today: NaiveDate) -> (bool, [NaiveDate; 5]) {
    let is_next = matches!(today.weekday(), Weekday::Sat | Weekday::Sun);
    let monday = monday_of(today) + Duration::days(if is_next { 7 } else { 0 });
    (is_next, std::array::from_fn(|i| monday + Duration::days(i as i64)))
}

/// 날짜 범위(끝 제외) → 로컬 00:00 기준 UTC 창.
pub fn window_for(range: (NaiveDate, NaiveDate), local: &impl TimeZone) -> Window {
    Window { start: day_start(range.0, local), end: day_start(range.1, local) }
}

fn day_start(day: NaiveDate, local: &impl TimeZone) -> chrono::DateTime<chrono::Utc> {
    parse::resolve_local(local, day.and_hms_opt(0, 0, 0).expect("midnight"))
}

/// 화면 일정 하나. 종일이면 `start`/`end`가 "YYYY-MM-DD"(end 제외),
/// 시각이면 로컬 오프셋 RFC3339("2026-12-08T14:00:00+09:00").
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ViewEvent {
    pub calendar_id: String,
    pub title: String,
    pub all_day: bool,
    pub start: String,
    pub end: String,
}

/// 하루. `known == false` = 어느 캘린더 캐시에도 없는 날(불러오지 못함 — "일정 없음"과 구별).
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    pub date: NaiveDate,
    pub is_today: bool,
    pub is_past: bool,
    pub known: bool,
    pub events: Vec<ViewEvent>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WeekView {
    pub is_next: bool,
    pub days: Vec<Day>,
}

/// 색 점·범례용 캘린더 정보(설정의 목록 순서).
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Legend {
    pub id: String,
    pub name: String,
    pub color: u8,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CalendarView {
    pub has_cache: bool,
    pub calendars: Vec<Legend>,
    pub today: Day,
    pub week: WeekView,
}

/// 캐시 + 캘린더 목록 + 지금 시각(로컬 시간대 포함) → 화면 데이터. 목록에 없는 캘린더는 보이지 않는다.
/// 정렬: 종일 먼저 → 시작 시각 → 제목 → 목록 순서. 여러 날에 걸친 일정은 걸친 날마다 나온다.
pub fn build_view<Tz: TimeZone>(cache: &CalendarCache, list: &[CalendarEntry], now: DateTime<Tz>) -> CalendarView
where
    Tz::Offset: Display,
{
    let tz = now.timezone();
    let today = now.date_naive();
    let sources: Vec<(&str, &CalendarData)> =
        list.iter().filter_map(|c| cache.calendars.get(&c.id).map(|d| (c.id.as_str(), d))).collect();
    let make_day = |date: NaiveDate| day_of(&sources, date, today, &tz);
    let (is_next, week) = week_dates(today);
    CalendarView {
        has_cache: sources.iter().any(|(_, d)| d.fetched_at.is_some()),
        calendars: list.iter().map(|c| Legend { id: c.id.clone(), name: c.name.clone(), color: c.color }).collect(),
        today: make_day(today),
        week: WeekView { is_next, days: week.into_iter().map(make_day).collect() },
    }
}

/// `sources`는 목록 순서의 (ID, 캐시).
fn day_of<Tz: TimeZone>(sources: &[(&str, &CalendarData)], date: NaiveDate, today: NaiveDate, tz: &Tz) -> Day
where
    Tz::Offset: Display,
{
    let covers = |d: &CalendarData| matches!((d.range_start, d.range_end), (Some(s), Some(e)) if s <= date && date < e);
    let (ds, de) = (day_start(date, tz), day_start(date + Duration::days(1), tz));
    let mut hits: Vec<(&str, &parse::CalEvent)> = sources
        .iter()
        .filter(|(_, d)| covers(d))
        .flat_map(|(id, d)| d.events.iter().map(move |e| (*id, e)))
        .filter(|(_, e)| {
            let (s, en) = (parse::to_utc(&e.start, tz), parse::to_utc(&e.end, tz));
            if en <= s { ds <= s && s < de } else { s < de && en > ds }
        })
        .collect();
    // 안정 정렬이라 같으면 목록 순서가 남는다. false(종일)가 먼저 온다.
    hits.sort_by(|(_, a), (_, b)| {
        let timed = |e: &parse::CalEvent| !matches!(e.start, EventTime::Date(_));
        (timed(a), parse::to_utc(&a.start, tz), &a.title).cmp(&(timed(b), parse::to_utc(&b.start, tz), &b.title))
    });
    Day {
        date,
        is_today: date == today,
        is_past: date < today,
        known: sources.iter().any(|(_, d)| covers(d)),
        events: hits.into_iter().map(|(id, e)| view_event(id, e, tz)).collect(),
    }
}

fn view_event<Tz: TimeZone>(calendar_id: &str, e: &parse::CalEvent, tz: &Tz) -> ViewEvent
where
    Tz::Offset: Display,
{
    let text = |t: &EventTime| match t {
        EventTime::Date(d) => d.format("%Y-%m-%d").to_string(),
        EventTime::At(t) => t.with_timezone(tz).to_rfc3339(),
    };
    ViewEvent {
        calendar_id: calendar_id.to_string(),
        title: e.title.clone(),
        all_day: matches!(e.start, EventTime::Date(_)),
        start: text(&e.start),
        end: text(&e.end),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::cache::CalendarData;
    use crate::calendar::parse::CalEvent;
    use crate::settings::CalendarEntry;
    use chrono::Utc;
    use chrono_tz::Asia::Seoul;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }
    fn kst(day: u32, h: u32, m: u32) -> DateTime<chrono_tz::Tz> {
        Seoul.with_ymd_and_hms(2026, 12, day, h, m, 0).unwrap()
    }
    fn timed(title: &str, s: DateTime<chrono_tz::Tz>, e: DateTime<chrono_tz::Tz>) -> CalEvent {
        CalEvent {
            title: title.into(),
            start: EventTime::At(s.with_timezone(&Utc)),
            end: EventTime::At(e.with_timezone(&Utc)),
        }
    }
    fn all_day(title: &str, s: NaiveDate, e: NaiveDate) -> CalEvent {
        CalEvent { title: title.into(), start: EventTime::Date(s), end: EventTime::Date(e) }
    }
    fn data(events: Vec<CalEvent>) -> CalendarData {
        CalendarData {
            fetched_at: Some("2026-12-07T00:00:00Z".parse().unwrap()),
            range_start: Some(d(7)),
            range_end: Some(d(19)),
            events,
            ..CalendarData::default()
        }
    }
    fn caches(items: Vec<(&str, CalendarData)>) -> CalendarCache {
        let mut c = CalendarCache::default();
        for (id, d) in items {
            c.calendars.insert(id.into(), d);
        }
        c
    }
    /// 캘린더 "a" 하나뿐인 캐시.
    fn cache(events: Vec<CalEvent>) -> CalendarCache {
        caches(vec![("a", data(events))])
    }
    fn list(ids: &[&str]) -> Vec<CalendarEntry> {
        ids.iter().enumerate().map(|(i, id)| CalendarEntry { id: (*id).into(), name: format!("이름{id}"), color: i as u8 }).collect()
    }
    fn view_a(c: &CalendarCache, now: DateTime<chrono_tz::Tz>) -> CalendarView {
        build_view(c, &list(&["a"]), now)
    }
    fn titles(day: &Day) -> Vec<&str> {
        day.events.iter().map(|e| e.title.as_str()).collect()
    }
    fn dates(w: &WeekView) -> Vec<NaiveDate> {
        w.days.iter().map(|x| x.date).collect()
    }

    #[test]
    fn cache_range_from_wednesday() {
        assert_eq!(cache_range(d(9)), (d(7), d(19)));
    }

    #[test]
    fn cache_range_from_sunday() {
        assert_eq!(cache_range(d(13)), (d(7), d(19)));
    }

    #[test]
    fn week_dates_weekday() {
        assert_eq!(week_dates(d(9)), (false, [d(7), d(8), d(9), d(10), d(11)]));
    }

    #[test]
    fn week_dates_saturday_is_next() {
        assert_eq!(week_dates(d(12)), (true, [d(14), d(15), d(16), d(17), d(18)]));
    }

    #[test]
    fn window_for_uses_local_midnight() {
        let w = window_for((d(7), d(19)), &Seoul);
        assert_eq!(w.start, kst(7, 0, 0).with_timezone(&Utc));
        assert_eq!(w.end, kst(19, 0, 0).with_timezone(&Utc));
    }

    #[test]
    fn today_sorted_all_day_first() {
        let c = cache(vec![
            timed("14시", kst(9, 14, 0), kst(9, 15, 0)),
            timed("9시", kst(9, 9, 0), kst(9, 10, 0)),
            all_day("종일", d(9), d(10)),
        ]);
        let v = view_a(&c, kst(9, 8, 0));
        assert_eq!(titles(&v.today), vec!["종일", "9시", "14시"]);
        assert!(v.today.events[0].all_day);
        assert_eq!(v.today.events[0].start, "2026-12-09");
        assert_eq!(v.today.events[0].end, "2026-12-10");
        assert_eq!(v.today.events[1].start, "2026-12-09T09:00:00+09:00");
    }

    #[test]
    fn crossing_midnight_shows_both_days() {
        let c = cache(vec![timed("밤샘", kst(8, 23, 0), kst(9, 1, 0))]);
        let v = view_a(&c, kst(8, 12, 0));
        let mon_tue_wed: Vec<Vec<&str>> = v.week.days[..3].iter().map(titles).collect();
        assert_eq!(mon_tue_wed, vec![vec![], vec!["밤샘"], vec!["밤샘"]]);
        assert_eq!(v.week.days[2].events[0].start, "2026-12-08T23:00:00+09:00", "원래 시작 유지");
    }

    #[test]
    fn zero_length_event_on_its_day() {
        let c = cache(vec![timed("알림", kst(10, 0, 0), kst(10, 0, 0))]);
        let v = view_a(&c, kst(10, 9, 0));
        assert_eq!(titles(&v.today), vec!["알림"]);
        assert!(v.week.days[1].events.is_empty(), "전날(화) 끝에는 안 나온다");
    }

    #[test]
    fn multi_day_all_day_ends_exclusive() {
        let c = cache(vec![all_day("출장", d(9), d(11))]);
        let v = view_a(&c, kst(9, 9, 0));
        let per_day: Vec<usize> = v.week.days.iter().map(|x| x.events.len()).collect();
        assert_eq!(per_day, vec![0, 0, 1, 1, 0]);
    }

    #[test]
    fn day_outside_cache_is_unknown() {
        let v = view_a(&cache(vec![]), kst(21, 9, 0));
        assert!(!v.today.known);
        assert!(v.has_cache);
    }

    #[test]
    fn no_cache_is_unknown_and_flagged() {
        let v = view_a(&CalendarCache::default(), kst(9, 9, 0));
        assert!(!v.has_cache);
        assert!(!v.today.known);
    }

    #[test]
    fn sunday_to_monday_uses_cache() {
        let c = cache(vec![]);
        let sun = view_a(&c, kst(13, 23, 59));
        assert!(sun.week.is_next);
        assert_eq!(dates(&sun.week), vec![d(14), d(15), d(16), d(17), d(18)]);
        assert!(sun.week.days.iter().all(|x| x.known));
        let mon = view_a(&c, kst(14, 0, 0));
        assert!(!mon.week.is_next);
        assert_eq!(dates(&mon.week), vec![d(14), d(15), d(16), d(17), d(18)]);
        assert!(mon.week.days.iter().all(|x| x.known));
        assert!(mon.today.known && mon.today.is_today);
    }

    #[test]
    fn past_days_flagged() {
        let v = view_a(&cache(vec![]), kst(9, 9, 0));
        let flags: Vec<(bool, bool)> = v.week.days.iter().map(|x| (x.is_past, x.is_today)).collect();
        assert_eq!(flags, vec![(true, false), (true, false), (false, true), (false, false), (false, false)]);
        assert_eq!(v.today.date, d(9));
    }

    #[test]
    fn events_merge_with_calendar_id() {
        let c = caches(vec![
            ("a", data(vec![timed("오후", kst(9, 14, 0), kst(9, 15, 0))])),
            ("b", data(vec![timed("아침", kst(9, 9, 0), kst(9, 10, 0))])),
        ]);
        let v = build_view(&c, &list(&["a", "b"]), kst(9, 8, 0));
        let got: Vec<(&str, &str)> = v.today.events.iter().map(|e| (e.title.as_str(), e.calendar_id.as_str())).collect();
        assert_eq!(got, [("아침", "b"), ("오후", "a")]);
        let legend: Vec<(&str, &str, u8)> = v.calendars.iter().map(|l| (l.id.as_str(), l.name.as_str(), l.color)).collect();
        assert_eq!(legend, [("a", "이름a", 0), ("b", "이름b", 1)]);
    }

    #[test]
    fn same_event_in_two_calendars_shows_twice() {
        let e = timed("공유", kst(9, 9, 0), kst(9, 10, 0));
        let c = caches(vec![("a", data(vec![e.clone()])), ("b", data(vec![e]))]);
        let v = build_view(&c, &list(&["b", "a"]), kst(9, 8, 0));
        let ids: Vec<&str> = v.today.events.iter().map(|e| e.calendar_id.as_str()).collect();
        assert_eq!(ids, ["b", "a"], "같으면 목록 순서");
    }

    #[test]
    fn unlisted_calendar_is_hidden() {
        let c = caches(vec![("gone", data(vec![timed("지운 것", kst(9, 9, 0), kst(9, 10, 0))]))]);
        let v = build_view(&c, &list(&["a"]), kst(9, 8, 0));
        assert!(v.today.events.is_empty());
        assert!(!v.has_cache && !v.today.known);
    }

    #[test]
    fn known_if_any_calendar_covers_the_day() {
        let stale = CalendarData { range_start: Some(d(1)), range_end: Some(d(5)), ..data(vec![]) };
        let c = caches(vec![("a", stale), ("b", data(vec![]))]);
        let v = build_view(&c, &list(&["a", "b"]), kst(9, 8, 0));
        assert!(v.today.known);
    }

    #[test]
    fn unknown_when_none_covers_the_day() {
        let stale = CalendarData { range_start: Some(d(1)), range_end: Some(d(5)), ..data(vec![]) };
        let c = caches(vec![("a", stale.clone()), ("b", stale)]);
        let v = build_view(&c, &list(&["a", "b"]), kst(9, 8, 0));
        assert!(!v.today.known && v.has_cache);
    }
}
