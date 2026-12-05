# 4단계 오늘일정 · 이번 주 일정 (구글 캘린더 ICS) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> **이 프로젝트 규칙:** Task 하나 끝날 때마다 멈추고 사용자 확인. 새 의존성 다운로드·설치본 끄기·빌드 캐시 삭제·push·PR은 하기 전에 물어본다. 빌드 전 `Get-PSDrive E`.

**Goal:** 1열 "오늘일정" 칸에 구글 캘린더 ICS의 오늘/이번 주(월~금) 일정을 탭으로 보여 주고, ⚙ 설정 패널에서 ICS 주소·갱신 시각을 관리한다.

**Architecture:** Rust가 ICS를 받아(`ureq`) 해석·반복 전개(`icalendar` 파서 + `rrule`)해 `calendar-cache.json`(이번 주 월 ~ 다음 주 금)에 저장하고 `calendar-updated`를 보낸다. 화면 데이터는 캐시 + 지금 시각으로 순수 함수가 만든다. 갱신은 기존 스케줄러 스레드 하나에 더한다. ICS 주소는 `keyring`(자격 증명 관리자)에만.

**Tech Stack:** Tauri 2, Rust(edition 2024, chrono), 새 크레이트 `ureq`(rustls) · `icalendar`(parser) · `rrule` · `chrono-tz` · `keyring`(windows-native), React/TS + Vitest.

**Spec:** [docs/superpowers/specs/2026-12-05-phase4-calendar-design.md](../specs/2026-12-05-phase4-calendar-design.md)

## Global Constraints

- ICS 주소는 **자격 증명 관리자에만**. 파일·로그·오류 문구·이벤트·`invoke` 반환값·커밋·테스트에 넣지 않는다. 오류는 종류 코드로만 밖에 낸다.
- 테스트 ICS는 손으로 만든 가짜. URL 예시는 `https://calendar.google.com/calendar/ical/fake%40example.com/private-0000/basic.ics` 같은 명백한 가짜만.
- 외부 전송 금지: ICS GET 하나뿐 (NFR-2).
- 새 스레드·주기 타이머·polling 금지. 갱신·자정은 `scheduler.rs` 기존 스레드, 대기 최대 5분(`MAX_SLEEP`).
- 모든 새 Tauri 명령은 `#[tauri::command(async)]` 또는 `async fn` (sync 명령 = 메인 스레드 교착 위험).
- 다운로드: 시간 제한 20초, 응답 최대 10MB, `https`만.
- 캐시 범위: 받을 때 기준 이번 주 월요일 00:00 ~ 다음 주 토요일 00:00(로컬, 끝 제외).
- 갱신 시각 기본값 `["08:00", "12:00"]`, 정확히 2개, HH:MM, 서로 다름.
- 자격 증명 이름: 릴리스 서비스 `com.local.desktopwidget`, 디버그(`cfg(debug_assertions)`) `com.local.desktopwidget.dev`, 사용자 칸 `ics-url`.
- 실패 종류 코드(문자열, camelCase): `noUrl` · `network` · `timeout` · `http:<숫자>` · `tooLarge` · `notIcs` · `keyring` · `io`.
- 프론트 문구: 주소 없음 "⚙ 설정에서 ICS 주소를 넣어 주세요" / 일정 없음 "오늘 일정 없음"·날마다 "일정 없음" / 불러오지 못함 "일정을 불러오지 못했어요" / 제목 없음 "(제목 없음)".
- 메모리 Private 합계 200MB 이하(실측), 유휴 CPU ≈ 0.

## Review Focus

1. **갱신 중 ↻를 또 누르거나, 스케줄 갱신과 ↻가 겹침** → 다운로드는 한 번만, 둘 다 같은 결과로 끝나고 `state.json`이 깨지지 않아야 한다. (Task 6 `second_refresh_while_running_is_skipped`, Task 5 `state_updates_are_serialized`)
2. **주소가 틀려 구글이 HTML 로그인 페이지나 404를 돌려줌** → 캐시를 덮어쓰지 않고 `notIcs`/`http:404`, 마지막 캐시 유지. (Task 6 `html_response_keeps_old_cache`)
3. **PC를 며칠 꺼 뒀다 켬 → 캐시 범위 밖 날짜** → 빈 칸("일정 없음")이 아니라 "불러오지 못함" 상태. (Task 4 `day_outside_cache_is_unknown`)
4. **일요일 밤 23:59 → 월요일 00:00** 넘어갈 때 다운로드 없이 이번 주 탭이 새 주로 바뀜. (Task 4 `sunday_to_monday_uses_cache`, Task 5 `midnight_detected`)
5. **오류 경로에 주소가 섞임** (ureq 오류 Display에 URL 포함) → 어떤 실패에서도 반환·로그 문자열에 주소 조각이 없음. (Task 6 `errors_never_contain_url`)

---

## File Structure

| 파일 | 책임 |
|---|---|
| `src-tauri/src/settings.rs` (수정) | 기본값 08:00·12:00, 2개·중복 검사, v1→v2 1회 전환, `set_calendar_refresh_times` 명령 |
| `src-tauri/src/scheduler.rs` (수정) | `RunState` 캘린더 필드, `update_state` 직렬화, 다중 작업 `next_wake`, `refresh_due`, 자정 감지, 루프에 캘린더 연결 |
| `src-tauri/src/todos.rs` (수정) | 정리 날짜 저장을 `scheduler::update_state`로 |
| `src-tauri/src/calendar/mod.rs` (새) | `pub mod`들, `CalendarState`, 명령 6개, `run_refresh`(스케줄러용) |
| `src-tauri/src/calendar/parse.rs` (새) | ICS 텍스트 → `Vec<CalEvent>` (순수) |
| `src-tauri/src/calendar/view.rs` (새) | 캐시 범위 계산, 캐시 + now → `CalendarView` (순수) |
| `src-tauri/src/calendar/cache.rs` (새) | `CalendarCache` 모델·읽기·저장·삭제 |
| `src-tauri/src/calendar/fetch.rs` (새) | URL 검사, `ureq` 다운로드 → `Result<String, FailKind>` |
| `src-tauri/src/calendar/refresh.rs` (새) | `refresh_core`: 주소·fetch 주입 → 캐시·상태 갱신 (테스트 가능) |
| `src-tauri/src/secrets.rs` (새) | keyring 읽기·쓰기·삭제 |
| `src-tauri/src/lib.rs` (수정) | `mod`, `CalendarState` manage, 명령 등록 |
| `src-tauri/tests/fixtures/ics/*.ics` (새) | 가짜 ICS 픽스처 |
| `src/api/calendar.ts` (새) | invoke 래퍼·타입·`onCalendarUpdated` |
| `src/widget/sections/calendarTime.ts` (새) | 시각 표기·흐림 판정·다음 변화 시각 (순수) |
| `src/widget/sections/CalendarSection.tsx` (새) | 탭·목록·↻·빈 상태 |
| `src/widget/settings/CalendarSettings.tsx` (새) | ⚙ "캘린더" 묶음 |
| `src/widget/settings/SettingsPanel.tsx` (수정) | 묶음 끼우기 |
| `src/widget/WidgetLayout.tsx` (수정) | `BODIES`에 `오늘일정: CalendarSection` |
| `docs/notes/phase4-checks.md` (새) | 실측·점검 기록 |

---

### Task 1: 설정 — 갱신 시각 기본값·검사·1회 전환·저장 명령

**Files:**
- Modify: `src-tauri/src/settings.rs` (기본값 :40, `sanitize` :153-159, `init` :227-239, 새 명령)
- Modify: `src-tauri/src/lib.rs` (명령 등록)
- Modify: `src/api/settings.ts` (`setCalendarRefreshTimes`)

**Interfaces:**
- Produces: `Settings::default().version == 2`, `calendar_refresh_times == ["08:00","12:00"]`
- Produces: `pub fn migrate(s: Settings) -> (Settings, Option<String>)` — `version < 2`이면 `calendarRefreshTimes == ["08:00","13:00"]`일 때만 `["08:00","12:00"]`로, 그리고 `version = 2`. 바꿨으면 설명 문자열.
- Produces: `pub fn validate_refresh_times(times: &[String]) -> Result<(), String>`
- Produces: `#[tauri::command(async)] pub fn set_calendar_refresh_times(app: AppHandle, state: State<SettingsState>, times: Vec<String>) -> Result<(), String>` (`save_key_to(..., "calendarRefreshTimes", ...)`)
- Produces(TS): `setCalendarRefreshTimes(times: string[]): Promise<void>`

- [ ] **Step 1: 실패하는 테스트 (settings.rs tests)**

```rust
#[test] fn default_refresh_times_are_8_and_12() {
    let s = Settings::default();
    assert_eq!(s.calendar_refresh_times, vec!["08:00", "12:00"]);
    assert_eq!(s.version, 2);
}
#[test] fn migrate_v1_old_default_becomes_12() {
    let s = Settings { version: 1, calendar_refresh_times: vec!["08:00".into(), "13:00".into()], ..Settings::default() };
    let (m, note) = migrate(s);
    assert_eq!(m.calendar_refresh_times, vec!["08:00", "12:00"]);
    assert_eq!(m.version, 2);
    assert!(note.is_some());
}
#[test] fn migrate_v1_keeps_user_value() {
    let s = Settings { version: 1, calendar_refresh_times: vec!["07:30".into(), "18:00".into()], ..Settings::default() };
    let (m, note) = migrate(s);
    assert_eq!(m.calendar_refresh_times, vec!["07:30", "18:00"]);
    assert_eq!(m.version, 2);
    assert!(note.is_none());
}
#[test] fn migrate_v2_never_touches_13() {
    let s = Settings { version: 2, calendar_refresh_times: vec!["08:00".into(), "13:00".into()], ..Settings::default() };
    assert_eq!(migrate(s).0.calendar_refresh_times, vec!["08:00", "13:00"]);
}
#[test] fn refresh_times_must_be_two_distinct_hhmm() {
    assert!(validate_refresh_times(&["08:00".into(), "12:00".into()]).is_ok());
    assert!(validate_refresh_times(&["08:00".into()]).is_err());
    assert!(validate_refresh_times(&["08:00".into(), "08:00".into()]).is_err());
    assert!(validate_refresh_times(&["8:00".into(), "12:00".into()]).is_err());
}
#[test] fn sanitize_fixes_wrong_count() {
    let s = Settings { calendar_refresh_times: vec!["08:00".into()], ..Settings::default() };
    let (f, notes) = s.sanitize();
    assert_eq!(f.calendar_refresh_times, vec!["08:00", "12:00"]);
    assert!(!notes.is_empty());
}
#[test] fn init_migrates_once_and_saves_file() {
    // tempdir에 {"version":1,"calendarRefreshTimes":["08:00","13:00"]} 저장 → init → 파일에 "12:00", "version": 2
    // → 파일을 {"version":2,"calendarRefreshTimes":["08:00","13:00"]}로 바꿔 다시 init → "13:00" 유지
}
```
기존 테스트 `settings.rs:309`(`["08:00","13:00"]`), `:484`의 기대값을 `12:00`으로 고친다.

- [ ] **Step 2:** `cargo test --manifest-path src-tauri/Cargo.toml --lib settings::` → 새 테스트 FAIL
- [ ] **Step 3: 구현.** `init`에서 `sanitize` 다음 `migrate`를 부르고, 전환했으면 `fixed_something`처럼 저장(전체 저장 — `init`은 원래 전체 저장). `sanitize`의 캘린더 검사는 `validate_refresh_times`를 쓴다. 명령은 `validate_refresh_times` → `save_key_to(&state, &dir, "calendarRefreshTimes", &times, "갱신 시각", |s, v| s.calendar_refresh_times = v)`. `lib.rs`에 등록. `src/api/settings.ts`에 래퍼 추가, 프론트 테스트 픽스처의 `calendarRefreshTimes`는 그대로 둬도 됨.
- [ ] **Step 4:** `cargo test ... --lib` 전체 PASS, `npx tsc --noEmit` PASS
- [ ] **Step 5: 커밋** `feat(settings): calendar refresh times default 08:00/12:00, one-time migration, save command`

---

### Task 2: 의존성 추가 + ICS 단일 일정 해석

> **시작 전 사용자 승인:** 추가할 크레이트 목록·버전을 보여 주고 다운로드 허락을 받는다. `Get-PSDrive E`로 여유 확인(5GB 미만이면 멈추고 정리 여부를 묻는다).

**Files:**
- Modify: `src-tauri/Cargo.toml` — `ureq`(기본 rustls, 필요 기능만), `icalendar`(`parser` 기능), `rrule`, `chrono-tz`, `keyring`(`windows-native`). 정확한 버전은 docs.rs 확인 후.
- Create: `src-tauri/src/calendar/mod.rs` (`pub mod parse;`만 우선), `src-tauri/src/calendar/parse.rs`
- Create: `src-tauri/tests/fixtures/ics/single.ics` (아래 사례를 VEVENT 여러 개로 한 파일에), `not_ics.html`
- Modify: `src-tauri/src/lib.rs` (`mod calendar;`)

**Interfaces:**
- Produces:
```rust
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", tag = "kind", content = "value")]
pub enum EventTime { Date(NaiveDate), At(DateTime<Utc>) }   // Date = 종일

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CalEvent { pub title: String, pub start: EventTime, pub end: EventTime }  // end 제외(exclusive), 종일은 다음 날

pub struct Window { pub start: DateTime<Utc>, pub end: DateTime<Utc> }   // 겹치는 일정만

pub struct Parsed { pub events: Vec<CalEvent>, pub skipped: Vec<String> } // skipped = 건너뛴 이유(TZID 이름 등, 제목·주소 없음)

pub fn parse_ics(text: &str, window: &Window, local: &impl chrono::TimeZone) -> Result<Parsed, NotIcs>;
pub struct NotIcs;
```
  `local`은 floating 시각과 종일 일정의 창 겹침 판단에만 쓴다(운영 `chrono::Local`, 테스트 `chrono_tz::Asia::Seoul`).

- [ ] **Step 1: 실패하는 테스트 (parse.rs tests, 픽스처는 `include_str!("../../tests/fixtures/ics/single.ics")`)** — 창: 2026-12-07 00:00 ~ 2026-12-19 00:00 Asia/Seoul.
  - `all_day_event`: `DTSTART;VALUE=DATE:20261208` → `start == Date(2026-12-08)`, `end == Date(2026-12-09)`
  - `multi_day_all_day`: `20261210`~`DTEND;VALUE=DATE:20261213` → end `Date(2026-12-13)`
  - `utc_z`: `DTSTART:20261208T010000Z` → `At(2026-12-08T01:00:00Z)`
  - `tzid_seoul`: `DTSTART;TZID=Asia/Seoul:20261208T140000` → `At(2026-12-08T05:00:00Z)`
  - `floating_is_local`: `DTSTART:20261209T090000` (Z·TZID 없음) → `At(2026-12-09T00:00:00Z)`
  - `no_dtend_timed_is_zero_length`: start == end
  - `no_dtend_all_day_is_one_day`
  - `duration_used_when_no_dtend`: `DURATION:PT1H30M` → end = start + 90분
  - `cancelled_is_dropped`: `STATUS:CANCELLED` 제목 "취소됨" 없음
  - `missing_summary_is_empty_title`: `title == ""` (표시 문구는 프론트)
  - `outside_window_dropped`: 2026-12-25 일정 없음
  - `unknown_tzid_skipped_and_reported`: `TZID=Mars/Olympus` → 그 일정 없음, `skipped`에 `"Mars/Olympus"` 포함
  - `folded_and_escaped_summary`: 접힌 줄 + `\,` `\n` → 이어 붙고 이스케이프 풀림
  - `html_is_not_ics`: `parse_ics(include_str!(…not_ics.html), …)` → `Err(NotIcs)`
- [ ] **Step 2:** `cargo test ... --lib calendar::parse` → FAIL (컴파일 실패 포함)
- [ ] **Step 3: 구현.** `icalendar` 파서로 `VCALENDAR`/`VEVENT` 읽기(없으면 `NotIcs`). 값 해석은 직접: `VALUE=DATE` / 끝 `Z` / `TZID` 파라미터 → `chrono_tz::Tz::from_str`(실패 → skipped) / 그 외 floating. DST 틈 시각은 `.earliest()` 우선, 없으면 `+1h`로 [빌더]. 이 Task에서는 `RRULE`·`RECURRENCE-ID`가 있는 VEVENT를 단일 일정으로 취급해도 되고 Task 3에서 바꾼다.
- [ ] **Step 4:** 같은 명령 PASS + 전체 `--lib` PASS
- [ ] **Step 5:** 디스크 기록: `Get-PSDrive E` 여유, `target/debug` 크기를 Task 보고에 적는다.
- [ ] **Step 6: 커밋** `feat(calendar): ICS single-event parsing (all-day, UTC, TZID, floating)`

---

### Task 3: 반복 일정 · 예외 · 수정된 회차

**Files:**
- Modify: `src-tauri/src/calendar/parse.rs`
- Create: `src-tauri/tests/fixtures/ics/recurring.ics`

**Interfaces:**
- Consumes/Produces: Task 2의 `parse_ics` 시그니처 그대로. 반복 회차도 `CalEvent` 하나씩.
- `pub const MAX_OCCURRENCES: u16 = 500;` (일정 하나당 창 안 전개 상한)

- [ ] **Step 1: 실패하는 테스트** (창은 Task 2와 같음)
  - `weekly_byday`: `DTSTART;TZID=Asia/Seoul:20261130T090000`, `RRULE:FREQ=WEEKLY;BYDAY=MO,WE` → 창 안 회차 = 12/7·9·14·16 09:00 KST (4개)
  - `daily_count`: `FREQ=DAILY;COUNT=3` 12/8 시작 → 3개
  - `until_stops`: `FREQ=DAILY;UNTIL=20261210T000000Z` 12/8 시작 → 12/8·12/9 (2개)
  - `exdate_removes_one`: weekly MO,WE + `EXDATE;TZID=Asia/Seoul:20261209T090000` → 12/9 없음, 3개
  - `recurrence_id_moves_one`: 같은 UID의 VEVENT `RECURRENCE-ID;TZID=Asia/Seoul:20261214T090000`, `DTSTART …20261214T150000`, `SUMMARY:옮김` → 12/14 09:00 없음, 15:00 "옮김" 있음
  - `recurrence_id_cancelled_removes`: `RECURRENCE-ID …20261216T090000` + `STATUS:CANCELLED` → 12/16 없음
  - `all_day_weekly`: `DTSTART;VALUE=DATE:20261201`, `RRULE:FREQ=WEEKLY` → 12/8·12/15 `Date`
  - `dst_new_york`: 창 2026-03-02~03-14(Asia/Seoul 기준 별도 창), `DTSTART;TZID=America/New_York:20260302T090000`, `FREQ=DAILY` → 03-07 회차 `14:00Z`, 03-09 회차 `13:00Z` (3/8 DST 시작)
  - `runaway_rule_capped`: `FREQ=SECONDLY`(또는 MINUTELY) → `events.len() <= MAX_OCCURRENCES as usize`, 패닉·멈춤 없음
  - `bad_rrule_skipped`: `RRULE:FREQ=NOPE` → 그 일정만 skipped, 다른 일정은 남음
- [ ] **Step 2:** FAIL 확인
- [ ] **Step 3: 구현.** VEVENT를 UID로 묶어 마스터(RRULE 있음)와 수정본(RECURRENCE-ID)을 나눈다. 마스터는 `DTSTART`(원문 줄)+`RRULE`+`EXDATE` 줄로 `rrule::RRuleSet` 문자열을 만들어 창 `after/before`로 `all(MAX_OCCURRENCES)`. 각 회차 길이 = 마스터 end - start. 회차의 원래 시작이 수정본 `RECURRENCE-ID`와 같으면 수정본으로 교체(취소면 제거). 수정본만 있고 마스터가 창 밖이어도 수정본 자체가 창 안이면 표시.
- [ ] **Step 4:** PASS + 전체 `--lib` PASS
- [ ] **Step 5: 커밋** `feat(calendar): expand RRULE with EXDATE and RECURRENCE-ID overrides`

---

### Task 4: 캐시 모델 + 화면 데이터(순수 함수)

**Files:**
- Create: `src-tauri/src/calendar/cache.rs`, `src-tauri/src/calendar/view.rs`

**Interfaces:**
- Produces (cache.rs):
```rust
#[serde(rename_all = "camelCase", default)]
pub struct CalendarCache { pub version: u32, pub fetched_at: Option<DateTime<Utc>>,
  pub range_start: Option<NaiveDate>, pub range_end: Option<NaiveDate>, pub events: Vec<CalEvent> } // range_end 제외
pub fn cache_path(dir: &Path) -> PathBuf;               // dir.join("calendar-cache.json")
pub fn load_cache(path: &Path) -> CalendarCache;        // 실패·손상 → Default (store::load_or_default)
pub fn save_cache(path: &Path, c: &CalendarCache) -> io::Result<()>;   // store::save_atomic
pub fn delete_cache(path: &Path) -> io::Result<()>;     // 없으면 Ok
```
- Produces (view.rs):
```rust
pub fn cache_range(today: NaiveDate) -> (NaiveDate, NaiveDate);   // (이번 주 월, 다음 주 토) — 끝 제외
pub fn week_dates(today: NaiveDate) -> (bool, [NaiveDate; 5]);   // (is_next, 월~금). 토·일 → 다음 주
pub fn window_for(range: (NaiveDate, NaiveDate), local: &impl TimeZone) -> parse::Window;

#[serde(rename_all = "camelCase")] pub struct ViewEvent { pub title: String, pub all_day: bool,
  pub start: String, pub end: String }  // 종일 "YYYY-MM-DD"(end 제외), 시각 RFC3339 로컬 오프셋 "2026-12-08T14:00:00+09:00"
#[serde(rename_all = "camelCase")] pub struct Day { pub date: NaiveDate, pub is_today: bool, pub is_past: bool,
  pub known: bool, pub events: Vec<ViewEvent> }   // known=false = 캐시 범위 밖
#[serde(rename_all = "camelCase")] pub struct WeekView { pub is_next: bool, pub days: Vec<Day> }
#[serde(rename_all = "camelCase")] pub struct CalendarView { pub has_cache: bool, pub today: Day, pub week: WeekView }
pub fn build_view(cache: &CalendarCache, now: DateTime<impl TimeZone>) -> CalendarView;
```
  정렬: 종일 먼저 → 시작 시각 → 제목. 날 겹침: `start < 그날 끝 && end > 그날 시작`(길이 0이면 `start`가 그날 안). `has_cache = fetched_at.is_some()`.

- [ ] **Step 1: 실패하는 테스트** (Asia/Seoul, 2026-12-07 = 월)
  - `cache_range_from_wednesday`: 12/9 → (12/7, 12/19)
  - `cache_range_from_sunday`: 12/13 → (12/7, 12/19)
  - `week_dates_weekday`: 12/9 → (false, 12/7..12/11)
  - `week_dates_saturday_is_next`: 12/12 → (true, 12/14..12/18)
  - `today_sorted_all_day_first`: 종일 + 14:00 + 09:00 → ["종일", "09:00", "14:00"] 순서
  - `crossing_midnight_shows_both_days`: 12/8 23:00~12/9 01:00 → 12/8과 12/9 둘 다, `start` 원래 시각 유지
  - `zero_length_event_on_its_day`
  - `day_outside_cache_is_unknown`: range 12/7~12/19, now 12/21 → `today.known == false`
  - `sunday_to_monday_uses_cache`: 같은 캐시, now 12/13 23:59 → week.is_next true, days 12/14.. / now 12/14 00:00 → is_next false, days 12/14.. , 모두 known
  - `past_days_flagged`: now 12/9 → 월·화 `is_past`, 수 아님, 수 `is_today`
  - `cache_roundtrip_and_missing_file_is_default` (tempdir)
  - `cache_json_has_no_url_field`: 직렬화 문자열에 `"url"`·`"http"` 없음
- [ ] **Step 2:** FAIL → **Step 3:** 구현 → **Step 4:** PASS + 전체 PASS
- [ ] **Step 5: 커밋** `feat(calendar): cache model and today/week view builder`

---

### Task 5: 상태 파일 · 스케줄 계산 (순수 + 직렬화)

**Files:**
- Modify: `src-tauri/src/scheduler.rs`, `src-tauri/src/todos.rs:123-136`

**Interfaces:**
- Produces:
```rust
pub struct RunState { pub version: u32, pub last_todo_cleanup: Option<NaiveDate>,
  pub last_calendar_attempt: Option<NaiveDateTime>, pub last_calendar_success: Option<NaiveDateTime>,
  pub last_calendar_error: Option<String> }          // camelCase, 빠진 필드 None
pub fn update_state<R>(path: &Path, f: impl FnOnce(&mut RunState) -> R) -> (R, io::Result<()>);
   // 프로세스 전역 static Mutex로 읽기→변경→저장을 직렬화
pub fn refresh_due(last_attempt: Option<NaiveDateTime>, now: NaiveDateTime, times: &[NaiveTime]) -> bool;
   // 오늘의 t ≤ now 중 last_attempt < 오늘 t 인 것이 있으면 true
pub fn next_wake_any(now: NaiveDateTime, times: &[NaiveTime]) -> Duration;
   // 각 시각의 다음 도래 + 다음 자정 중 가장 가까운 것, [1초, 5분]
pub fn date_changed(prev: NaiveDate, now: NaiveDateTime) -> bool;
```
  기존 `next_wake(now, at)`은 `next_wake_any(now, &[at])`로 대체하고 기존 테스트는 새 함수로 옮긴다(자정이 끼어 23:00 → 5분은 그대로 성립). `todos::cleanup_if_due`는 `update_state`로 `last_todo_cleanup`만 바꾼다(캘린더 필드를 덮어쓰지 않게).

- [ ] **Step 1: 실패하는 테스트**
  - `refresh_due_started_at_7_waits_for_8`: last 07:00(오늘), now 07:30, [08:00,12:00] → false; now 08:00 → true
  - `refresh_due_start_at_9_covered_by_startup`: last 09:00 오늘, now 09:01 → false
  - `refresh_due_missed_noon`: last 09:00, now 13:00 → true
  - `refresh_due_yesterday_attempt`: last 어제 12:30, now 08:05 → true
  - `refresh_due_none_before_first_time`: last None, now 07:00 → false
  - `next_wake_any_picks_nearest`: now 07:58 → 120초; now 11:59:30 → 30초
  - `next_wake_any_includes_midnight`: now 23:59 → 60초
  - `midnight_detected`: prev 12/13, now 12/14 00:00:05 → true
  - `run_state_old_file_without_calendar_fields_loads`: `{"version":1,"lastTodoCleanup":"2026-12-03"}` → 캘린더 필드 None
  - `state_updates_are_serialized`: 스레드 8개가 `update_state`로 각각 다른 필드/카운트 변경 → 최종 파일에 모든 변경 반영(잃어버린 갱신 없음)
  - `todo_cleanup_keeps_calendar_fields`: 상태에 `lastCalendarSuccess` 넣고 `cleanup_if_due` → 그대로 남음
- [ ] **Step 2:** FAIL → **Step 3:** 구현 → **Step 4:** 전체 `--lib` PASS
- [ ] **Step 5: 커밋** `feat(scheduler): calendar run-state, multi-task wake, refresh-due and midnight checks`

---

### Task 6: 다운로드 · URL 검사 · 갱신 핵심 (fetch 주입)

**Files:**
- Create: `src-tauri/src/calendar/fetch.rs`, `src-tauri/src/calendar/refresh.rs`

**Interfaces:**
- Produces (fetch.rs):
```rust
#[derive(Debug, Clone, PartialEq)]
pub enum FailKind { NoUrl, Network, Timeout, Http(u16), TooLarge, NotIcs, Keyring, Io }
impl FailKind { pub fn code(&self) -> String }   // "noUrl" "network" "timeout" "http:404" "tooLarge" "notIcs" "keyring" "io"
pub fn validate_ics_url(url: &str) -> Result<(), String>;
   // https + host == "calendar.google.com" + path가 ".ics"로 끝남 + 공백 없음. 오류 문구 고정:
   // "구글 캘린더 iCal 비공개 주소(https://calendar.google.com/….ics)만 넣을 수 있어요"
pub fn download(url: &str) -> Result<String, FailKind>;
   // ureq: 전체 20초, 본문 10MB 제한, 리다이렉트 최대 3회. ureq 오류는 FailKind로만 바꾸고 원문은 버린다.
```
- Produces (refresh.rs):
```rust
pub struct Outcome { pub ok: bool, pub error: Option<String> /* code */ }
pub fn refresh_core(data_dir: &Path, url: Option<&str>, now: DateTime<Local>,
                    fetch: impl FnOnce(&str) -> Result<String, FailKind>,
                    local: &impl TimeZone) -> Outcome;
   // 1) url 없음 → NoUrl  2) range = cache_range(now 날짜), fetch → parse_ics(window_for(range))
   // 3) 성공이면 save_cache(fetched_at=now, range, events) → state: attempt=now, success=now, error=None
   // 4) 실패면 캐시 그대로, state: attempt=now, error=code   (state는 update_state로)
   // skipped가 있으면 startup_log::problem(data_dir, "캘린더 일정 N개를 건너뜀: <이유들>") — 이유에 주소·제목 없음
```

- [ ] **Step 1: 실패하는 테스트** (tempdir, 가짜 fetch 클로저, `include_str!` 픽스처)
  - `validate_accepts_google_ics` (가짜 주소) / `validate_rejects_http` / `validate_rejects_other_host` (`https://evil.example/basic.ics`) / `validate_rejects_non_ics_path` / `validate_error_never_echoes_input`: 거절 문구에 입력 문자열 없음
  - `success_writes_cache_and_state`: fetch → `single.ics` → 캐시 파일 존재, `lastCalendarSuccess == now`, `lastCalendarError None`
  - `no_url_is_no_url`: url None → `error == Some("noUrl")`, fetch 호출 안 됨
  - `html_response_keeps_old_cache`: 먼저 성공 → 다음 fetch가 `not_ics.html` → 캐시 events 그대로, `error == Some("notIcs")`, success 시각은 처음 값
  - `http_error_code`: fetch `Err(Http(404))` → `"http:404"`
  - `errors_never_contain_url`: 가짜 주소로 모든 FailKind 경로 실행 → `state.json`·`startup.log` 내용과 `Outcome` 디버그 문자열에 주소의 `private-` 조각 없음
  - `failkind_codes`: 각 변형의 `code()` 값 고정
- [ ] **Step 2:** FAIL → **Step 3:** 구현 → **Step 4:** 전체 PASS
- [ ] **Step 5: 커밋** `feat(calendar): URL validation, bounded download, refresh core`

---

### Task 7: 비밀값 · 명령 · 스케줄러 연결 · 등록

**Files:**
- Create: `src-tauri/src/secrets.rs`
- Modify: `src-tauri/src/calendar/mod.rs`, `src-tauri/src/scheduler.rs` (`start` 루프), `src-tauri/src/lib.rs`

**Interfaces:**
- Produces (secrets.rs): `pub const SERVICE: &str` (debug/release 분기), `pub const USER: &str = "ics-url";` `pub fn get_ics_url() -> Result<Option<String>, FailKind>` (항목 없음 → `Ok(None)`), `pub fn set_ics_url(url: &str) -> Result<(), FailKind>`, `pub fn clear_ics_url() -> Result<(), FailKind>` (없음 → Ok).
- Produces (calendar/mod.rs):
```rust
pub struct CalendarState { refreshing: Mutex<()> }      // lib.rs에서 manage
#[serde(rename_all = "camelCase")] pub struct CalendarStatus { pub has_url: bool, pub refreshing: bool,
  pub last_success: Option<NaiveDateTime>, pub last_attempt: Option<NaiveDateTime>, pub last_error: Option<String> }
pub fn run_refresh(app: &AppHandle) -> Option<Outcome>;
   // refreshing.try_lock 실패 → None(건너뜀). 성공 → secrets::get_ics_url → refresh_core(.., fetch::download, &Local) → emit "calendar-updated"
// 명령 (모두 async, 다운로드는 tauri::async_runtime::spawn_blocking):
get_calendar_view() -> Result<CalendarView, String>
get_calendar_status() -> Result<CalendarStatus, String>
refresh_calendar() -> Result<CalendarStatus, String>     // run_refresh 후 status
set_ics_url(url: String) -> Result<CalendarStatus, String>
   // validate → (기존 주소 있었으면) delete_cache + update_state(캘린더 필드 None) → secrets::set → run_refresh → status
clear_ics_url() -> Result<CalendarStatus, String>      // secrets::clear → delete_cache → 캘린더 필드 None → emit
```
  `String` 오류는 고정 문구 또는 `FailKind::code()`만. `CalendarStatus.refreshing`은 `try_lock` 실패 여부.
- 스케줄러 루프(`scheduler::start`): 첫 바퀴에 `run_refresh`(주소 있을 때 — `NoUrl`이면 state만 갱신) → 이후 매 바퀴 `refresh_due(state.last_calendar_attempt, now, times)`면 `run_refresh`, `date_changed(prev, now)`면 `emit("calendar-updated", ())`, 할일 정리, `sleep(next_wake_any(now, &[cleanup_at, t1, t2]))`. 시각들은 매 바퀴 `SettingsState`에서 다시 읽는다.

- [ ] **Step 1: 실패하는 테스트** (keyring은 단위 테스트에서 실제로 부르지 않는다)
  - `service_name_differs_in_debug`: `cfg!(debug_assertions)`면 `SERVICE == "com.local.desktopwidget.dev"`
  - `second_refresh_while_running_is_skipped`: `CalendarState`의 잠금을 테스트에서 잡은 상태로, `run_refresh`가 쓰는 내부 함수 `try_refresh(state: &CalendarState, f: impl FnOnce() -> Outcome) -> Option<Outcome>` 호출 → `None`, `f` 호출 안 됨 (그래서 `run_refresh`는 `try_refresh`를 쓴다)
  - `status_serializes_camel_case`: `"hasUrl"`, `"lastSuccess"` 키
- [ ] **Step 2:** FAIL → **Step 3:** 구현 + `lib.rs`: `mod secrets;`, `app.manage(calendar::CalendarState::default())`(scheduler 시작 **전**), 6개 명령 등록.
- [ ] **Step 4:** `cargo test ... --lib` PASS. **빌드 전 `Get-PSDrive E`**, `cargo build --manifest-path src-tauri/Cargo.toml` 성공.
- [ ] **Step 5: 커밋** `feat(calendar): keyring secret, commands, scheduler wiring`

---

### Task 8: 프론트 — API · 오늘일정 칸

**Files:**
- Create: `src/api/calendar.ts`, `src/widget/sections/calendarTime.ts` (+`.test.ts`), `src/widget/sections/CalendarSection.tsx` (+`.test.tsx`)
- Modify: `src/widget/WidgetLayout.tsx` (`BODIES`에 `오늘일정: CalendarSection`), `src/widget/sections/sections.css`, `src/widget/WidgetLayout.test.tsx`(새 명령 mock)

**Interfaces:**
- Consumes: Task 4·7의 `CalendarView`·`CalendarStatus` (camelCase)
- Produces (TS): `getCalendarView()`, `getCalendarStatus()`, `refreshCalendar()`, `setIcsUrl(url)`, `clearIcsUrl()`, `onCalendarUpdated(cb: () => void)` (`listen("calendar-updated")`); 타입 `ViewEvent`, `Day`, `CalendarView`, `CalendarStatus`.
- Produces (calendarTime.ts):
  - `timeLabel(e: ViewEvent): string` — 종일 `"종일"`, 길이 0 `"09:00"`, 그 외 `"14:00–15:30"` (RFC3339에서 `slice(11,16)`)
  - `isEventPast(e: ViewEvent, now: Date): boolean` — 종일은 `end` 날짜 00:00(로컬) ≤ now
  - `nextChangeMs(days: Day[], now: Date): number | null` — 아직 안 끝난 일정의 가장 가까운 끝까지 ms
  - `dayTitle(d: Day): string` — `"월 12/7"`
- 동작: 마운트 시 view + status 부르기, `onCalendarUpdated` 때 둘 다 다시, `nextChangeMs`로 `setTimeout` **1개**(다시 그릴 때마다 교체, 언마운트 시 해제). 탭 기본 [오늘]. ↻ 클릭 → `refreshCalendar()`, 진행 중 `disabled`. 머리줄 오른쪽: `lastSuccess`의 `HH:MM` + 실패면 `" · 실패"`(성공 기록 없으면 `"실패"`만).

- [ ] **Step 1: 실패하는 테스트**
  - calendarTime: `timeLabel` 3종, `isEventPast`(종일은 다음 날 0시에 true, 진행 중 false), `nextChangeMs`(가장 가까운 끝, 모두 끝났으면 null), `dayTitle`
  - CalendarSection (`mockInvoke`, `vi.useFakeTimers` + `setSystemTime`):
    - `shows_no_url_hint`: status `hasUrl:false` → "⚙ 설정에서 ICS 주소를 넣어 주세요"
    - `shows_today_sorted`: 종일·09:00·14:00 순서로 보임
    - `empty_today_text`: "오늘 일정 없음"
    - `unknown_day_text`: `known:false` → "일정을 불러오지 못했어요"
    - `week_tab_shows_five_days_and_next_label`: 탭 클릭 → 요일 제목 5개, `isNext` → "다음 주" 표시
    - `past_event_dimmed`: now 이후로 끝난 일정에 `is-past` 클래스
    - `failure_label`: `lastError:"network"`, `lastSuccess:"2026-12-08T12:00:00"` → "12:00 · 실패"
    - `refresh_button_calls_and_disables`
    - `empty_title_shows_placeholder`: "(제목 없음)"
- [ ] **Step 2:** `npx vitest run src/widget/sections/` FAIL → **Step 3:** 구현 → **Step 4:** `npm test`, `npx tsc --noEmit` PASS
- [ ] **Step 5: 커밋** `feat(calendar-ui): today/week tabs section`

---

### Task 9: 프론트 — ⚙ "캘린더" 묶음

**Files:**
- Create: `src/widget/settings/CalendarSettings.tsx` (+`.test.tsx`)
- Modify: `src/widget/settings/SettingsPanel.tsx` (맨 앞 단축키 묶음 아래 `<CalendarSettings />`), `SettingsPanel.test.tsx`(새 명령 mock), `SettingsPanel.css` 필요 시

**Interfaces:**
- Consumes: Task 1 `setCalendarRefreshTimes`, `getSettings`; Task 8 `getCalendarStatus`·`setIcsUrl`·`clearIcsUrl`
- 동작: 열릴 때 status·settings 다시 부름. 주소 입력 `type="password"`, `autoComplete="off"`, [저장] → `setIcsUrl` → 성공 시 입력칸 비움·status 반영, 실패 시 칸 아래 오류 문구(서버 문구 그대로 — 주소 없음이 보장됨). `● 저장됨`/`저장 안 됨`. [지우기]는 `hasUrl`일 때만. 갱신 시각 두 칸 + [적용](`validate`는 서버, 오류 문구 표시). 마지막 줄: `마지막 갱신 HH:MM · 성공` / `· 실패 (원인)` — 코드 → 한국어: `noUrl` 주소 없음 · `network` 인터넷 연결 실패 · `timeout` 시간 초과 · `http:N` 서버 응답 오류(N) · `tooLarge` 파일이 너무 큼 · `notIcs` 파일 형식 오류 · `keyring` 자격 증명 오류 · `io` 저장 실패.

- [ ] **Step 1: 실패하는 테스트**
  - `input_is_password_and_cleared_after_save`: 입력 → [저장] → `setIcsUrl` 호출 인자 확인, 입력칸 값 `""`
  - `shows_saved_state`: `hasUrl:true` → "● 저장됨", [지우기] 보임
  - `clear_calls_clear`: [지우기] → `clearIcsUrl`
  - `save_error_shown`: `setIcsUrl` reject → 문구 표시
  - `apply_times`: 두 칸 수정 → [적용] → `setCalendarRefreshTimes(["07:30","12:00"])`
  - `last_result_line`: `lastError:"http:404"` → "서버 응답 오류(404)"
  - `saved_url_never_rendered`: 저장 후 DOM 텍스트·input value 어디에도 입력했던 가짜 주소 없음
- [ ] **Step 2:** FAIL → **Step 3:** 구현 → **Step 4:** `npm test`, `npx tsc --noEmit` PASS
- [ ] **Step 5: 커밋** `feat(calendar-ui): calendar group in settings panel`

---

### Task 10: 실제 실행 점검 · 실측 · 문서

> 사용자 확인이 필요한 단계가 많다: 설치본 끄기, dev 실행, **사용자가 직접 주소 입력**.

**Files:**
- Create: `docs/notes/phase4-checks.md`
- Modify: `CLAUDE.md` (현황·코드 구조에 캘린더 모듈), 인계 문서 상태

- [ ] **Step 1:** `Get-PSDrive E` 확인 → 설치본 실행 여부 확인 → 켜져 있으면 끄기 **허락 받기**
- [ ] **Step 2:** `npm run tauri dev` → 칸에 "⚙ 설정에서 ICS 주소를 넣어 주세요" 확인
- [ ] **Step 3: 사용자가** ⚙ → 캘린더 → 주소 붙여 넣기 → [저장]. Claude는 화면·`get_calendar_status`만 확인(오늘/이번 주 탭, 종일·반복 일정이 구글 화면과 맞는지 **사용자에게** 대조 부탁)
- [ ] **Step 4:** 자격 증명 확인: `cmdkey /list | Select-String desktopwidget` (이름만) — dev 항목이 `.dev` 이름으로 보이는지, 가상화 여부 기록
- [ ] **Step 5:** 실패 경로: 네트워크 끊고(사용자) ↻ → "· 실패", 캐시 유지 확인
- [ ] **Step 6:** `startup.log`·`state.json`·`calendar-cache.json`에 주소 없음: `Select-String -Pattern 'private-|calendar/ical' <파일들>` → 결과 없음
- [ ] **Step 7:** 메모리 실측 `powershell -ExecutionPolicy Bypass -File scripts/measure-memory.ps1` (dev 또는 release — release 빌드는 디스크 확인 후) → 200MB 대비 기록, 유휴 CPU 확인
- [ ] **Step 8:** dev 종료·남은 프로세스·Vite 잠금 정리. 시험용 `.dev` 자격 증명 삭제 방법(`cmdkey /delete:<대상 이름>`) 기록 — **삭제 실행은 사용자 확인 후**
- [ ] **Step 9:** `phase4-checks.md`(실측·Ruling·미룬 항목), `CLAUDE.md` 갱신 → 커밋 `docs: phase 4 calendar checks`
- [ ] **Step 10:** 최종 브랜치 리뷰(Opus 서브에이전트, 범위 `git merge-base origin/main HEAD`) → 지적 처리 → push·PR은 사용자에게 묻기
