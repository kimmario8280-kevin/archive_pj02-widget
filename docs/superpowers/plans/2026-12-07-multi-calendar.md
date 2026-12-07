# 여러 캘린더(ICS 여러 개) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 구글 비공개 ICS 주소를 최대 5개 등록해 오늘일정 칸에 합쳐 보여 주고, 이름 + 색 점으로 구분한다.

**Architecture:** 캘린더 목록(id·이름·색)은 `settings.json`, 주소는 자격 증명 관리자에 캘린더마다 항목 하나(`ics-url.<id>`), 일정·갱신 상태는 `calendar-cache.json` v2에 id별로 보관한다. 자격 증명 접근은 `UrlStore` trait 뒤에 두어 추가·삭제·이전을 가짜 저장소로 테스트한다.

**Tech Stack:** Tauri 2 / Rust(keyring 3, ureq 3, icalendar, rrule, chrono-tz), React + TS + Vitest. **새 의존성 없음.**

**Spec:** `docs/superpowers/specs/2026-12-07-multi-calendar-design.md` (바뀌지 않는 부분: `2026-12-05-phase4-calendar-design.md`)

## Global Constraints

- ICS 주소는 자격 증명 관리자에만. 파일·로그·이벤트·명령 반환값·오류 문구·테스트 이름에 넣지 않는다. 테스트는 가짜 주소(`…/private-0000/basic.ics`)만.
- 서비스 이름 그대로(`com.local.desktopwidget`, debug는 `.dev`). 사용자 이름: 예전 `ics-url`, 새 것 `ics-url.<id>`.
- 최대 5개. 이름: 앞뒤 공백 제거 후 1~10자(`chars().count()`), 같은 이름 허용. 이전한 캘린더 이름 "캘린더 1".
- 문구: "이름을 넣어 주세요" · "이름은 10자까지예요" · "캘린더는 5개까지 넣을 수 있어요" · "5개까지 넣을 수 있어요"(⚙ 입력 줄 자리) · "이미 등록한 주소예요" · "⚙ 설정에서 캘린더를 추가해 주세요". 주소 거절 문구는 기존 `fetch::URL_RULE`.
- 색: 인덱스 0~4, 안 쓰는 첫 번째. CSS 값 `#5b9dff #5fd38d #ffb454 #ff7eb6 #b794f6`.
- 새 스레드·주기 타이머 없음. 갱신은 한 번에 하나(`CalendarState.refreshing`).
- 빌드 전에 `Get-PSDrive E`로 여유 확인. 설치본 끄기·push·PR은 사용자 확인 후.
- 커밋 끝줄: `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`
- 작업 브랜치 `multi-calendar`. `docs/notes/company-pc-test-checklist.md`(미커밋)는 커밋에 넣지 않는다.

## Review Focus

1. 손으로 고친 `settings.json`의 캘린더 목록(중복 id, 6개 이상, 색 9) → 앱이 뜨고 고쳐서 쓴다. (Task 1)
2. 지운 캘린더의 일정이 캐시에 남아 있음 → 화면에 안 나오고 다음 갱신 때 캐시에서 빠진다. (Task 3)
3. 한 캘린더만 자격 증명 읽기 실패·주소 없음 → 그 캘린더만 실패, 나머지는 새로 받는다. (Task 3)
4. 이전 도중 실패(새 항목 저장·목록 저장) → 예전 주소가 남아 다음 실행에 다시 시도. (Task 2)
5. 이름 경계: 한글 10자 허용, 11자·공백뿐 거절. (Task 1)

---

## File Structure

| 파일 | 책임 |
|------|------|
| `src-tauri/src/settings.rs` | `Settings.calendars`, `CalendarEntry`, sanitize |
| `src-tauri/src/calendar/list.rs` (새) | 이름·개수·색 규칙(순수) |
| `src-tauri/src/secrets.rs` | `UrlStore` trait + `Keyring` 구현 |
| `src-tauri/src/calendar/manage.rs` (새) | 추가·이름 바꾸기·삭제·예전 주소 이전(`UrlStore` 주입) |
| `src-tauri/src/calendar/{cache,refresh,view,mod}.rs` | id별 캐시 v2, 전체 갱신, 합친 화면, 명령 |
| `src-tauri/src/scheduler.rs` | `RunState`에서 `last_calendar_success`·`error` 제거 |
| `src/api/calendar.ts` | 새 타입·명령 |
| `src/widget/sections/CalendarDot.tsx` (새), `CalendarSection.tsx`, `sections.css` | 색 점·범례 |
| `src/widget/settings/CalendarSettings.tsx`, `SettingsPanel.css` | 목록·추가·이름 바꾸기·삭제 |

---

### Task 1: 캘린더 목록 모델과 규칙

**Files:** Modify `src-tauri/src/settings.rs`; Create `src-tauri/src/calendar/list.rs`; Modify `calendar/mod.rs`(`pub mod list;`)

**Interfaces — Produces:**
- `settings::CalendarEntry { pub id: String, pub name: String, pub color: u8 }` (camelCase, `Default`, Serialize/Deserialize/Clone/Debug/PartialEq)
- `Settings.calendars: Vec<CalendarEntry>` (기본 빈 목록, 옛 파일에 없으면 빈 목록)
- `calendar::list::{MAX_CALENDARS: usize = 5, COLOR_COUNT: u8 = 5}`
- `list::clean_name(s: &str) -> Result<String, String>`
- `list::next_color(entries: &[CalendarEntry]) -> u8`
- `list::check_room(entries: &[CalendarEntry]) -> Result<(), String>`

- [ ] **Step 1: 실패하는 테스트**

```rust
// calendar/list.rs
#[test] fn name_is_trimmed_and_limited() {
    assert_eq!(clean_name("  개인 "), Ok("개인".into()));
    assert_eq!(clean_name("가나다라마바사아자차"), Ok("가나다라마바사아자차".into())); // 10자
    assert_eq!(clean_name("가나다라마바사아자차카"), Err("이름은 10자까지예요".into()));
    assert_eq!(clean_name("   "), Err("이름을 넣어 주세요".into()));
}
#[test] fn next_color_is_first_unused() {
    let e = |c| CalendarEntry { id: format!("c{c}"), name: "x".into(), color: c };
    assert_eq!(next_color(&[]), 0);
    assert_eq!(next_color(&[e(0), e(2)]), 1);
}
#[test] fn room_for_five() {
    let five: Vec<_> = (0..5).map(|i| CalendarEntry { id: format!("c{i}"), name: "x".into(), color: i }).collect();
    assert!(check_room(&five[..4]).is_ok());
    assert_eq!(check_room(&five), Err("캘린더는 5개까지 넣을 수 있어요".into()));
}
// settings.rs
#[test] fn old_file_has_no_calendars() {
    let s: Settings = serde_json::from_str(r#"{"version":2}"#).unwrap();
    assert!(s.calendars.is_empty());
}
#[test] fn sanitize_fixes_calendar_list() {
    let e = |id: &str, name: &str, color| CalendarEntry { id: id.into(), name: name.into(), color };
    let s = Settings { calendars: vec![
        e("a", "개인", 9), e("a", "중복", 1), e("", "빈id", 1), e("bad id!", "x", 1),
        e("b", "  ", 1), e("c", "c", 2), e("d", "d", 3), e("f", "f", 4), e("g", "g", 0),
    ], ..Settings::default() };
    let (f, notes) = s.sanitize();
    assert_eq!(f.calendars.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["a", "b", "c", "d", "f"]);
    assert!(f.calendars.iter().all(|c| c.color < 5 && !c.name.trim().is_empty()));
    assert!(!notes.is_empty());
}
```
- [ ] **Step 2:** `cargo test --manifest-path src-tauri/Cargo.toml --lib` → 컴파일 실패(없는 타입·함수)
- [ ] **Step 3: 구현.** sanitize: id는 비어 있지 않고 ASCII 영숫자·`-`만, 중복은 첫 번째만 → 5개로 자름 → 색 ≥5면 `next_color`, 빈 이름은 "캘린더". `Settings::default().calendars = vec![]`.
- [ ] **Step 4:** 같은 명령 → 모두 통과
- [ ] **Step 5:** commit `feat(calendar): calendar list model and name/color rules`

---

### Task 2: 주소 저장소 trait, 추가·이름·삭제·이전

**Files:** Modify `src-tauri/src/secrets.rs`; Create `src-tauri/src/calendar/manage.rs`

**Interfaces — Consumes:** Task 1 전부, `settings::{SettingsState, save_key_to}`, `fetch::{validate_ics_url, FailKind, URL_RULE}`, `data::new_id`

**Produces:**
```rust
// secrets.rs
pub trait UrlStore {
    fn get(&self, id: &str) -> Result<Option<String>, FailKind>;
    fn set(&self, id: &str, url: &str) -> Result<(), FailKind>;
    fn delete(&self, id: &str) -> Result<(), FailKind>;      // 없으면 Ok
    fn legacy_get(&self) -> Result<Option<String>, FailKind>;
    fn legacy_delete(&self) -> Result<(), FailKind>;          // 없으면 Ok
}
pub struct Keyring;            // impl UrlStore
pub fn user_for(id: &str) -> String   // "ics-url.<id>"
// calendar/manage.rs  (모두 오류는 고정 문구 또는 종류 코드 — 주소 없음)
pub fn add(state: &SettingsState, dir: &Path, store: &dyn UrlStore, name: &str, url: &str) -> Result<String /*id*/, String>
pub fn rename(state: &SettingsState, dir: &Path, id: &str, name: &str) -> Result<(), String>
pub fn remove(state: &SettingsState, dir: &Path, store: &dyn UrlStore, id: &str) -> Result<(), String>
pub fn migrate_legacy(state: &SettingsState, dir: &Path, store: &dyn UrlStore) -> Vec<String> /* startup.log 줄 */
```
- 기존 `secrets::{get,set,clear}_ics_url`은 Task 3까지 남겨 둔다(`mod.rs`가 아직 씀).
- 순서: `add` = 이름 → 주소 trim·검사 → `check_room` → 중복 비교(읽기 실패한 항목은 건너뜀) → `store.set` → 목록 저장(`save_key_to(.., "calendars", ..)`), 목록 저장 실패면 `store.delete`. `remove` = **`store.delete` 먼저**(실패면 목록 유지) → 목록 저장. 없는 id는 `data::not_found()`.
- `migrate_legacy`: 목록이 비고 예전 주소가 있으면 `set` → 목록 저장("캘린더 1", 색 0) → `legacy_delete`. 목록이 비어 있지 않으면, 예전 주소가 등록된 주소와 **같을 때만** `legacy_delete`.

- [ ] **Step 1: 실패하는 테스트** — `manage.rs`에 `Fake`(`RefCell<HashMap>` + `legacy` + `fail_set`·`fail_delete` 스위치) 와:

```rust
const A: &str = "https://calendar.google.com/calendar/ical/a%40example.com/private-0000/basic.ics";
const B: &str = "https://calendar.google.com/calendar/ical/b%40example.com/private-0000/basic.ics";
// add_stores_url_and_list: add("개인", " A ") → 목록 [개인, 색0], fake.get(id)==Some(A), settings.json에 "private-" 없음
// add_rejects: 같은 A 다시 → Err("이미 등록한 주소예요"); "https://evil.example/x.ics" → Err(URL_RULE);
//              이름 "" → Err("이름을 넣어 주세요"); 6번째 → Err("캘린더는 5개까지 넣을 수 있어요")
// add_secret_failure_keeps_list_empty: fail_set → Err("keyring"), 목록 빈 채
// add_list_save_failure_removes_secret: settings.json에 "{bad" → Err, fake에 항목 없음
// rename_changes_only_name: 색·id 그대로, 없는 id → Err(not_found())
// remove_deletes_secret_then_entry
// remove_secret_failure_keeps_entry: fail_delete → Err("keyring"), 목록 그대로
// migrate_moves_legacy: legacy=A → 목록 [("캘린더 1",0)], 새 항목==A, legacy 없음
// migrate_keeps_legacy_when_set_fails: fail_set → legacy 남음, 목록 빈 채, 돌려준 줄에 "private-" 없음
// migrate_keeps_legacy_when_list_save_fails: "{bad" → legacy 남음, 새 항목 없음
// migrate_cleans_duplicate_legacy_only: 목록에 A가 있고 legacy=A → 삭제 / legacy=B → 남김
// migrate_without_legacy_does_nothing
```
`secrets.rs`: `assert_eq!(user_for("abc-1"), "ics-url.abc-1")`.
- [ ] **Step 2:** `cargo test … --lib` → 컴파일 실패
- [ ] **Step 3: 구현**
- [ ] **Step 4:** 통과(아직 안 부르는 함수의 dead_code 경고는 Task 3에서 사라짐)
- [ ] **Step 5:** commit `feat(calendar): add/rename/remove calendars and migrate the single URL`

---

### Task 3: 캘린더별 캐시·갱신·화면·명령

**Files:** Modify `calendar/{cache,refresh,view,mod}.rs`, `scheduler.rs`, `secrets.rs`(옛 함수 제거), `lib.rs`

**Interfaces — Consumes:** Task 1·2

**Produces:**
```rust
// cache.rs  (CACHE_VERSION = 2)
pub struct CalendarCache { pub version: u32, pub calendars: BTreeMap<String, CalendarData> }
pub struct CalendarData {  // camelCase, default
    pub fetched_at: Option<DateTime<Utc>>, pub range_start: Option<NaiveDate>, pub range_end: Option<NaiveDate>,
    pub events: Vec<CalEvent>,
    pub last_attempt: Option<NaiveDateTime>, pub last_success: Option<NaiveDateTime>, pub last_error: Option<String>,
}
// refresh.rs
pub type Target = (String /*id*/, Result<Option<String>, FailKind> /*주소*/);
pub fn refresh_all(data_dir: &Path, targets: &[Target], now: DateTime<Local>,
    fetch: impl Fn(&str) -> Result<String, FailKind>, local: &impl TimeZone) -> Outcome
//  targets에 없는 id는 캐시에서 제거. 차례로 받는다. ok = 전부 성공, error = 첫 실패 코드.
//  targets가 비면 캐시를 비우고 ok. state.json last_calendar_attempt는 항상 기록.
// view.rs
pub struct ViewEvent { title, all_day, start, end, calendar_id: String }
pub struct Legend { pub id: String, pub name: String, pub color: u8 }
pub struct CalendarView { has_cache, calendars: Vec<Legend>, today, week }
pub fn build_view<Tz>(cache: &CalendarCache, list: &[CalendarEntry], now: DateTime<Tz>) -> CalendarView
//  list에 있는 캘린더만. Day.known = 그중 하나라도 범위에 그 날짜가 있음.
//  정렬: 종일 → 시작 → 제목 → list 순서
// mod.rs
pub struct CalendarItem { id, name, color, last_attempt, last_success, last_error }  // camelCase
pub struct CalendarStatus { refreshing: bool, last_success: Option<NaiveDateTime> /*최댓값*/, calendars: Vec<CalendarItem> }
fn status_of(cache: &CalendarCache, list: &[CalendarEntry], refreshing: bool) -> CalendarStatus
// 명령: get_calendar_view, get_calendar_status, refresh_calendar,
//       add_calendar(name, url), rename_calendar(id, name), remove_calendar(id)  → 모두 CalendarStatus (view 제외)
```
- 명령은 지금처럼 `async` + `blocking`. add·remove는 `refreshing` 잠금 안에서 `manage::*` 호출, remove는 같은 잠금 안에서 캐시 항목도 지운다. add 뒤에는 `run_refresh`, rename·remove 뒤에는 `calendar-updated` emit.
- `run_refresh`: 설정의 목록 → `Keyring.get(id)`로 targets.
- `lib.rs`: `scheduler::start` **전에** `manage::migrate_legacy(.., &secrets::Keyring)` 호출해 줄을 `startup_log::problem`에. 명령 등록에서 `set_ics_url`·`clear_ics_url` 제거, 새 3개 추가.
- 제거: `replace_url`·`forget_calendar`와 그 테스트 2개, `secrets::{get,set,clear}_ics_url`, `RunState.last_calendar_success`·`last_calendar_error`(관련 테스트 수정).

- [ ] **Step 1: 실패하는 테스트** (기존 refresh·view 테스트는 새 모양으로 옮기고 아래를 추가)

```rust
// cache.rs
// v1_cache_reads_as_empty: {"version":1,"fetchedAt":"2026-12-07T00:00:00Z","events":[…]} → calendars 비어 있음, 파일 그대로(.corrupt 없음)
// refresh.rs  (targets: ("a", Ok(Some(A))), ("b", Ok(Some(B))))
// both_succeed_separately: a·b 각각 events, last_success=now, Outcome ok
// one_failure_keeps_its_old_events: 성공 후 b만 Err(Timeout) → a 새 last_success, b events 그대로·last_error "timeout"·last_success 옛값, Outcome{ok:false,error:"timeout"}
// all_offline_keeps_everything
// keyring_or_missing_url_fails_only_that_one: ("a", Err(Keyring)), ("c", Ok(None)), ("b", Ok(Some(B))) → "keyring", "noUrl", b 성공; fetch는 b만 불림
// removed_calendar_is_pruned: targets에서 a를 빼면 캐시에 a 없음
// empty_targets_records_attempt_only
// errors_never_contain_url: 캐시·state.json·startup.log·Outcome에 "private-" 없음
// view.rs
// events_merge_with_calendar_id: 같은 날 a 14시·b 9시 → [9시(b), 14시(a)], calendar_id 맞음, calendars 범례는 list 순서
// same_event_in_two_calendars_shows_twice
// unlisted_calendar_is_hidden
// known_if_any_calendar_covers_the_day / unknown_when_none
// mod.rs
// status_takes_latest_success_and_keeps_list_order: 캐시에 없는 새 캘린더는 시각·오류 모두 None
```
- [ ] **Step 2:** `cargo test … --lib` → 컴파일 실패
- [ ] **Step 3: 구현**
- [ ] **Step 4:** `cargo test … --lib` 모두 통과, `cargo build --manifest-path src-tauri/Cargo.toml` 경고 0
- [ ] **Step 5:** commit `feat(calendar): per-calendar cache, refresh, merged view and commands`

---

### Task 4: 화면 — 색 점·범례, ⚙ 캘린더 목록

**Files:** Modify `src/api/calendar.ts`, `sections/CalendarSection.tsx`, `sections/sections.css`, `settings/CalendarSettings.tsx`, `settings/SettingsPanel.css`; Create `sections/CalendarDot.tsx`; Test: `CalendarSection.test.tsx`, `CalendarSettings.test.tsx`, mocks in `SettingsPanel.test.tsx`·`WidgetLayout.test.tsx`

**Interfaces — Consumes:** Task 3의 JSON 모양(camelCase)

**Produces:** `addCalendar(name, url)`, `renameCalendar(id, name)`, `removeCalendar(id)` → `Promise<CalendarStatus>`; `<CalendarDot color={number} name={string} />` (`role="img"`, `aria-label`·`title` = 이름, class `cal-dot color-N`)

- 칸: 목록이 비면 "⚙ 설정에서 캘린더를 추가해 주세요"(↻ 비활성). 탭 아래 `.cal-legend`에 점+이름. 일정 줄 = 시각 · 점 · 제목. 머리줄 = `lastSuccess`의 HH:MM, 어느 하나라도 `lastError`면 ` · 실패`(성공 기록이 없으면 "실패").
- ⚙: 줄마다 점·이름·`마지막 갱신 HH:MM · 성공|실패 (원인)`·[이름 바꾸기][지우기](접근성 이름 `"<이름> 이름 바꾸기"`, `"<이름> 지우기"`). 이름 바꾸기 → 그 줄이 입력(`aria-label="새 이름"`)+[저장][취소]. 추가 줄: `캘린더 이름`(maxLength 10), `ICS 주소`(password, autocomplete off), [추가](접근성 이름 "캘린더 추가", 둘 중 비면 비활성). 성공하면 두 칸 비움, 실패하면 이름만 남기고 문구 표시. 5개면 입력 줄 대신 "5개까지 넣을 수 있어요". 갱신 시각 부분은 그대로.

- [ ] **Step 1: 실패하는 테스트**

```text
CalendarSection.test.tsx (기존 테스트는 새 타입으로)
- legend_shows_each_calendar
- event_row_has_dot_of_its_calendar: "팀 회의" 줄의 img 이름 "업무", class color-1
- empty_list_shows_add_hint_and_disables_refresh
- header_shows_failure_if_any_calendar_failed: "08:00 · 실패"
CalendarSettings.test.tsx (주소 1개용 테스트는 교체)
- lists_calendars_with_status
- add_sends_name_and_url_then_clears: invoke("add_calendar",{name:"개인",url:FAKE_URL}), 두 칸 "", 주소 칸 type=password
- add_error_keeps_name_and_clears_nothing_secret: "이미 등록한 주소예요" 표시, 화면 텍스트에 "private-" 없음
- rename_sends_id_and_name / rename_cancel_sends_nothing
- remove_sends_id
- five_calendars_hide_add_row
```
- [ ] **Step 2:** `npm test` → 새 테스트 실패
- [ ] **Step 3: 구현**
- [ ] **Step 4:** `npm test` 모두 통과(unmocked·act 경고 없음), `npx tsc --noEmit` 오류 없음
- [ ] **Step 5:** commit `feat(calendar-ui): color dots, legend and calendar list settings`

---

### Task 5: 문서와 dev 확인

**Files:** Modify `Requirement.md`(FR-1.1·1.2 "여러 개(최대 5)", 8장 캘린더 줄), `CLAUDE.md`(현황·코드 구조 4단계 문단); Create `docs/notes/multi-calendar-checks.md`

- [ ] **Step 1:** `Get-PSDrive E` 확인 → 전체 검사: `cargo test … --lib`, `npm test`, `npx tsc --noEmit`, `cargo build`
- [ ] **Step 2:** 설치본 종료는 **사용자 확인 후** → `npm run tauri dev`. 사용자가 확인: 주소 2개를 직접 추가(채팅에 붙이지 않음) → 점·범례·합쳐진 목록, 이름 바꾸기, 하나 지우기
- [ ] **Step 3:** 주소 흔적 검사: dev 데이터 폴더의 `settings.json`·`calendar-cache.json`·`state.json`·`startup.log`에서 `Select-String 'private-','calendar.google.com/calendar'` → 일치 0
- [ ] **Step 4:** 결과·판단(Ruling)을 `multi-calendar-checks.md`에, 문서 갱신 → commit `docs: multi-calendar checks`
- [ ] **Step 5:** 남은 일을 사용자에게: push·PR, 설치 파일 빌드. **기존 주소 → "캘린더 1" 이전은 설치본 업데이트 때 처음 실제로 확인**한다(dev에는 예전 항목이 없음)
