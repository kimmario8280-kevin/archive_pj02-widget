# 2단계 — 로컬 CRUD Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> **이 프로젝트의 실행 방식:** 이 세션에서 직접(inline, executing-plans). **Task 하나가 끝날 때마다 멈추고 사용자 확인을 받은 뒤 다음 Task로 넘어간다.** 계획과 다르게 한 것은 "Ruling"으로 기록해 마지막에 목록으로 보고한다.

**Goal:** 할일(등록·완료·삭제, 주간 로그, 아침 정리), 오늘 잊지 말 것, 웹사이트 즐겨찾기, 프로그램 바로가기 4개 섹션을 로컬 데이터로 동작하게 만들고, 1단계 리뷰에서 넘어온 저장소·설정 문제 5건을 고친다.

**Architecture:** 상태의 주인은 Rust. `data.json`(4개 섹션 데이터)은 `DataStore`가 Mutex로 감싸 들고 있고, 모든 변경은 "잠금 → 변경 → 원자적 저장(실패 시 되돌림)" 한 길로만 한다. 프론트는 섹션마다 `invoke` 명령을 부르고 **변경 후 전체 목록을 돌려받아** 다시 그린다. 아침 정리는 Rust의 스케줄러 스레드 하나가 "다음 정리 시각까지(최대 5분)" 잠들었다가 처리하고 `todos-changed` 이벤트로 화면에 알린다. 프로그램·URL 실행은 프론트가 **ID만** 넘기고 Rust가 저장된 값을 검증해 연다.

**Tech Stack:** Tauri 2, Rust, React 19 / TypeScript / Vite, Vitest + Testing Library, `serde`/`serde_json`, `chrono`(신규), `tauri-plugin-opener`(Rust 쪽에서만 사용), `tauri-plugin-dialog`(신규, 바로가기 파일 선택)

**Spec:** [docs/superpowers/specs/2026-12-02-desktop-widget-design.md](../specs/2026-12-02-desktop-widget-design.md) — 4장(데이터 저장), 5.2·5.4·5.5·5.6장, 7장(스케줄러), 8장 "개발 단계 2". 인계: [docs/notes/phase2-handoff.md](../../notes/phase2-handoff.md)

## Global Constraints

- 2026-12-03 사용자 확정값 (설계의 [제안] → [결정]):
  - 할일 아침 정리 시각 기본 `"06:00"` (이미 `Settings.todo_cleanup_time` 기본값)
  - 로그 폴더 기본: **`%USERPROFILE%\DesktopWidget\logs`** (`Settings.log_dir == None`일 때, Tauri `home_dir()` 기준). *(Task 5 후 변경: 처음엔 문서 폴더였으나 이 PC의 문서 폴더가 OneDrive라 동기화 안 되는 위치로 사용자 결정)*
  - 로그 파일: **일주일에 1개, 월요일 시작**, 이름 `YYYY-MM-DD_week.md` (YYYY-MM-DD = 그 주 월요일)
  - 파일 첫 줄 `# 할일 로그 2026-11-30 ~ 2026-12-06`, 날짜마다 `## 2026-12-03 (목)` 제목 아래 한 줄씩 이어 쓰기
  - 기록 사건: `등록` / `완료` / `완료취소` / `삭제`. 줄 형식은 정확히:
    - `- 09:12 등록: 견적서 보내기`
    - `- 17:40 완료: 견적서 보내기 (등록 2026-11-30)`
    - `- 18:02 완료취소: 견적서 보내기`
    - `- 18:05 삭제: 회의실 예약`
  - 완료 항목은 아침 정리 전까지 다시 체크 해제 가능
- "오늘 잊지 말아야 할 내용"은 **로그 없음, 자동 정리 없음** (FR-4.2, 4.3). 할일의 로그·정리 코드를 공유하지 않는다.
- 즐겨찾기는 `http`/`https`만 저장·실행한다. 실행 시점에도 다시 검사한다.
- 프론트는 실행할 경로·URL을 넘기지 않는다. `launch_shortcut(id)`, `open_favorite(id)`처럼 **ID만** 넘긴다. capability에 opener 권한을 추가하지 않는다(Rust가 직접 호출).
- 저장 파일: `data.json`, `state.json` 모두 `version: 1`, `store::save_atomic`으로 저장.
- 화면 문구는 한국어. 사용자에게 보이는 오류 문자열은 Rust 명령이 `Err(String)`으로 돌려준다.
- 프론트 polling 금지. 스케줄러 대기 상한 5분.
- 의존성 추가(`chrono`, `tauri-plugin-dialog`, `@tauri-apps/plugin-dialog`)는 **다운로드 전에 사용자에게 확인**한다.
- 커밋 메시지 끝에 `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## 계획에서 정한 것 (설계와 다른 점 — 실행 전 사용자 확인 대상)

1. 데이터 모델의 `order` 필드는 두지 않는다. **배열 순서 = 화면 순서.** 이번 단계엔 순서 바꾸기 기능이 없다(요구사항에도 없음).
2. 바로가기의 `args`(실행 인자)는 넣지 않는다. 필요해지면 나중에 추가.
3. 바로가기 이름을 비우면 파일/폴더 이름(확장자 제외)을, 즐겨찾기 이름을 비우면 URL의 호스트를 쓴다.
4. 아침 정리 자체는 로그에 기록하지 않는다(정해진 4개 사건만 기록).
5. 설정 값 검증(리뷰 항목 2)은 **설정을 읽을 때** 적용한다. 설정 저장 명령은 5단계(설정 창)에서 생기며, 그때 같은 `Settings::sanitize`를 쓴다.

## Review Focus

1. **로그 폴더에 쓸 수 없음**(권한 없음, 빠진 USB 드라이브를 로그 폴더로 지정) → 할일은 정상 저장되고 할일 섹션에 `⚠ 로그 기록 실패`가 보인다. (Task 4 Rust 테스트, Task 5 UI 테스트)
2. **며칠 꺼져 있다가 켬 / 정리 시각 전에 켬 / 절전에서 깨어남** → 정리는 하루 한 번만, 정리 시각 이후에만 일어난다. (Task 6 테스트)
3. **손으로 고친 data.json에 `javascript:`·`file:` URL** → 열지 않고 오류를 보여 준다. (Task 8 테스트)
4. **할일 문구에 줄바꿈·앞뒤 공백·빈 문자열** → 빈 문자열은 거부, 줄바꿈은 공백으로 바꿔 로그 형식이 깨지지 않는다. (Task 4 테스트)
5. **바로가기 대상이 지워지거나 옮겨짐** → 항목에 ⚠, 클릭하면 실행하지 않고 안내 문구. (Task 9 테스트)

---

## File Structure

```
src-tauri/src/
  store.rs        (수정) Loaded<T> 반환, 임시 파일 이름 고유화
  startup_log.rs  (수정) problem(dir, msg) — release에서도 남는 문제 기록
  settings.rs     (수정) init 버그 수정, sanitize(), parse_hhmm(), log_dir()
  data.rs         (신규) AppData 모델(Todo/Reminder/Shortcut/Favorite) + DataStore + new_id()
  todo_log.rs     (신규) 주간 로그 파일 이름·줄 형식·이어 쓰기
  todos.rs        (신규) 할일 순수 함수 + 명령 + 정리 실행
  scheduler.rs    (신규) cleanup_due/next_wake 순수 함수, state.json, 스레드
  reminders.rs    (신규) 잊지 말 것 순수 함수 + 명령
  favorites.rs    (신규) URL 검증 + 명령 + 열기
  shortcuts.rs    (신규) 바로가기 명령 + 실행
  lib.rs          (수정) 상태 등록, 명령 등록, 스케줄러 시작
src-tauri/capabilities/default.json  (수정) dialog:allow-open 추가 (Task 9)
src/api/todos.ts | reminders.ts | favorites.ts | shortcuts.ts   (신규) invoke 래퍼 + 타입
src/widget/sections/TodoSection.tsx (+.test.tsx)
src/widget/sections/ReminderSection.tsx (+.test.tsx)
src/widget/sections/FavoriteSection.tsx (+.test.tsx)
src/widget/sections/ShortcutSection.tsx (+.test.tsx)
src/widget/sections/sections.css
src/widget/WidgetLayout.tsx (수정) 섹션 제목별 본문 컴포넌트 연결
docs/notes/phase2-checks.md (신규) 수동 점검·메모리 재측정
```

프론트 테스트 공통: `vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }))`, 이벤트를 쓰는 컴포넌트는 `vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }))`. `invoke`는 테스트마다 `vi.mocked(invoke).mockImplementation((cmd) => ...)`로 명령 이름별 응답을 준다.

---

### Task 1: 저장소·설정 보강 (1단계 리뷰 항목 1·2·4·5)

**Files:**
- Modify: `src-tauri/src/store.rs`, `src-tauri/src/startup_log.rs`, `src-tauri/src/settings.rs`, `src-tauri/src/lib.rs`

**Interfaces:**
- Produces:
  - `store::Loaded<T> { pub value: T, pub preserved_corrupt: Option<PathBuf> }`
  - `store::load_or_default<T>(path: &Path) -> io::Result<Loaded<T>>` (깨진 파일을 보존했으면 그 경로를 돌려준다. `eprintln!` 제거)
  - `store::save_atomic` 임시 파일 이름: `<파일>.<pid>-<순번>.tmp` (`AtomicU64` 순번)
  - `startup_log::problem(dir: &Path, msg: &str)` — `eprintln!` + `startup.log`에 `  problem: <msg>\n` 이어 쓰기 (lib.rs의 `log_problem`을 옮긴 것)
  - `settings::parse_hhmm(s: &str) -> Option<chrono::NaiveTime>` — `"HH:MM"` 정확히 5글자, 00~23 / 00~59
  - `Settings::sanitize(self) -> (Settings, Vec<String>)` — 고친 항목마다 설명 한 줄
  - `settings::init(app_data_dir: &Path) -> (Settings, Vec<String>)` — 문제 목록을 돌려주고 lib.rs가 `startup_log::problem`으로 기록
  - `settings::log_dir(s: &Settings, documents: &Path) -> PathBuf`

> chrono는 Task 1에서 추가한다(`parse_hhmm`). **추가 전 사용자 확인.** `chrono = { version = "0.4", features = ["serde"] }`

- [ ] **Step 1: 실패하는 테스트 작성** (`store.rs`, `settings.rs`의 `tests` 모듈)

```rust
// store.rs
#[test]
fn corrupt_file_reports_preserved_path() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("data.json");
    std::fs::write(&p, "{ broken").unwrap();
    let l: Loaded<Sample> = load_or_default(&p).unwrap();
    assert_eq!(l.value, Sample::default());
    let kept = l.preserved_corrupt.unwrap();
    assert!(kept.file_name().unwrap().to_string_lossy().starts_with("data.json.corrupt-"));
    assert!(kept.exists());
}

#[test]
fn concurrent_saves_do_not_collide() {
    let dir = tempfile::tempdir().unwrap();
    let p = std::sync::Arc::new(dir.path().join("x.json"));
    let hs: Vec<_> = (0..8).map(|i| {
        let p = p.clone();
        std::thread::spawn(move || save_atomic(&p, &Sample { a: i, b: "동시".into() }))
    }).collect();
    for h in hs { h.join().unwrap().unwrap(); }
    let left: Vec<_> = std::fs::read_dir(dir.path()).unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".tmp")).collect();
    assert!(left.is_empty());
    assert_eq!(load_or_default::<Sample>(&p).unwrap().value.b, "동시");
}

// settings.rs
#[test]
fn parse_hhmm_accepts_only_valid_times() {
    assert_eq!(parse_hhmm("06:00"), chrono::NaiveTime::from_hms_opt(6, 0, 0));
    assert_eq!(parse_hhmm("23:59"), chrono::NaiveTime::from_hms_opt(23, 59, 0));
    for bad in ["6:00", "24:00", "12:60", "", "06:00:00", "ab:cd"] {
        assert_eq!(parse_hhmm(bad), None, "{bad}");
    }
}

#[test]
fn sanitize_fixes_bad_values_and_reports_them() {
    let s = Settings {
        opacity: 3.0,
        todo_cleanup_time: "25:00".into(),
        calendar_refresh_times: vec!["08:00".into(), "x".into()],
        log_dir: Some("  ".into()),
        ..Settings::default()
    };
    let (fixed, notes) = s.sanitize();
    assert_eq!(fixed.opacity, 1.0);
    assert_eq!(fixed.todo_cleanup_time, "06:00");
    assert_eq!(fixed.calendar_refresh_times, vec!["08:00", "13:00"]);
    assert_eq!(fixed.log_dir, None);
    assert_eq!(notes.len(), 4);
}

#[test]
fn sanitize_keeps_good_settings_untouched() {
    let (fixed, notes) = Settings::default().sanitize();
    assert_eq!(fixed, Settings::default());
    assert!(notes.is_empty());
}

#[test]
fn init_rewrites_defaults_after_corrupt_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(settings_path(dir.path()), "{ broken").unwrap();
    let (s, notes) = init(dir.path());
    assert_eq!(s, Settings::default());
    assert!(settings_path(dir.path()).exists());   // 리뷰 항목 5
    assert!(notes.iter().any(|n| n.contains("corrupt")));
}

#[test]
fn log_dir_defaults_to_documents_subfolder() {
    let docs = std::path::Path::new(r"C:\Users\김철수\Documents");
    assert_eq!(log_dir(&Settings::default(), docs), docs.join("DesktopWidget").join("logs"));
    let custom = Settings { log_dir: Some(r"D:\로그".into()), ..Settings::default() };
    assert_eq!(log_dir(&custom, docs), std::path::PathBuf::from(r"D:\로그"));
}
```

규칙: `opacity`는 NaN이면 기본값 0.85, 아니면 `0.0..=1.0`으로 자름. 시각이 틀리면 그 필드 전체를 기본값으로. 캘린더 시각 목록은 하나라도 틀리면 목록 전체를 기본값으로. `log_dir`이 공백뿐이면 `None`.

- [ ] **Step 2: 실패 확인**
Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib store:: settings::`
Expected: 컴파일 오류(`Loaded`, `parse_hhmm`, `sanitize`, `log_dir` 없음)

- [ ] **Step 3: 구현** — 위 Interfaces대로. `settings::init`은 load → sanitize → **load 뒤에 파일이 없거나 sanitize가 무언가를 고쳤으면** 저장. 기존 `store`·`settings` 테스트는 `.value`를 붙이는 정도로만 고친다. `lib.rs`의 `log_problem`은 `startup_log::problem` 호출로 바꾸고, `settings::init`의 notes를 하나씩 기록한다.

- [ ] **Step 4: 통과 확인**
Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib`
Expected: 전부 PASS (기존 16개 + 신규 7개)

- [ ] **Step 5: 커밋**
```bash
git add src-tauri/
git commit -m "fix(store,settings): report corrupt files, unique tmp names, validate settings on load"
```

---

### Task 2: 데이터 모델과 DataStore

**Files:**
- Create: `src-tauri/src/data.rs`
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: `store::{load_or_default, save_atomic, Loaded}`, `startup_log::problem`
- Produces (모두 `#[serde(rename_all = "camelCase")]`, `Clone, Debug, PartialEq, Serialize, Deserialize`):
  - `Todo { id: String, text: String, created_at: DateTime<Local>, completed_at: Option<DateTime<Local>> }`
  - `Reminder { id: String, text: String }`
  - `Shortcut { id: String, name: String, path: String }`
  - `Favorite { id: String, name: String, url: String }`
  - `AppData { version: u32, todos: Vec<Todo>, reminders: Vec<Reminder>, shortcuts: Vec<Shortcut>, favorites: Vec<Favorite> }` — `#[serde(default)]`, 기본 `version: 1`
  - `data::new_id() -> String` — `<unix 나노초 16진수>-<프로세스 내 순번>` (새 크레이트 없이)
  - `DataStore { path: PathBuf, data: Mutex<AppData> }`
    - `DataStore::open(app_data_dir: &Path) -> (DataStore, Option<String>)` — 경로 `<dir>/data.json`. 두 번째 값은 기록할 문제(손상 보존·읽기 실패)
    - `DataStore::read<R>(&self, f: impl FnOnce(&AppData) -> R) -> R`
    - `DataStore::update<R>(&self, f: impl FnOnce(&mut AppData) -> Result<R, String>) -> Result<R, String>` — 잠금을 쥔 채 `f` 실행 → `Ok`면 저장. **저장 실패 시 메모리를 변경 전으로 되돌리고** `Err("저장하지 못했습니다: <io 오류>")`. `f`가 `Err`면 저장하지 않고 되돌린다.
  - `data::not_found() -> String` = `"항목을 찾을 수 없습니다"` (모든 섹션 공용)
- lib.rs: setup에서 `DataStore::open` → 문제는 `startup_log::problem` → `app.manage(store)`

- [ ] **Step 1: 실패하는 테스트** (`data.rs`)

```rust
#[test]
fn new_ids_are_unique() {
    let ids: std::collections::HashSet<_> = (0..1000).map(|_| new_id()).collect();
    assert_eq!(ids.len(), 1000);
}

#[test]
fn update_saves_and_reopen_sees_it() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = DataStore::open(dir.path());
    s.update(|d| { d.reminders.push(Reminder { id: "r1".into(), text: "우산".into() }); Ok(()) }).unwrap();
    let (again, problem) = DataStore::open(dir.path());
    assert!(problem.is_none());
    assert_eq!(again.read(|d| d.reminders[0].text.clone()), "우산");
}

#[test]
fn failed_closure_rolls_back() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = DataStore::open(dir.path());
    let r: Result<(), String> = s.update(|d| { d.reminders.push(Reminder { id: "x".into(), text: "t".into() }); Err("no".into()) });
    assert!(r.is_err());
    assert!(s.read(|d| d.reminders.is_empty()));
    assert!(!dir.path().join("data.json").exists());
}

#[test]
fn failed_save_rolls_back() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = DataStore::open(dir.path());
    std::fs::create_dir(dir.path().join("data.json")).unwrap(); // 파일 자리에 폴더 → rename 실패
    let r = s.update(|d| { d.reminders.push(Reminder { id: "x".into(), text: "t".into() }); Ok(()) });
    assert!(r.unwrap_err().starts_with("저장하지 못했습니다"));
    assert!(s.read(|d| d.reminders.is_empty()));
}

#[test]
fn corrupt_data_file_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("data.json"), "{ broken").unwrap();
    let (s, problem) = DataStore::open(dir.path());
    assert!(problem.unwrap().contains("corrupt"));
    assert_eq!(s.read(|d| d.version), 1);
}

#[test]
fn todo_json_is_camel_case_with_offset() {
    let t = Todo { id: "a".into(), text: "x".into(),
        created_at: chrono::Local.with_ymd_and_hms(2026, 11, 30, 9, 12, 0).unwrap(), completed_at: None };
    let j = serde_json::to_value(&t).unwrap();
    assert!(j["createdAt"].as_str().unwrap().starts_with("2026-11-30T09:12:00"));
    assert!(j["completedAt"].is_null());
}
```

- [ ] **Step 2: 실패 확인** — Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib data::` / Expected: 컴파일 오류(`data` 모듈 없음)
- [ ] **Step 3: 구현** — Interfaces대로. 읽기 IO 오류(권한 등)는 기본값으로 계속하고 문제 문자열로 돌려준다.
- [ ] **Step 4: 통과 확인** — Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib` / Expected: 전부 PASS
- [ ] **Step 5: 커밋** — `git add src-tauri/src && git commit -m "feat(data): app data model and locked atomic DataStore"`

---

### Task 3: 할일 주간 로그 파일

**Files:**
- Create: `src-tauri/src/todo_log.rs`
- Modify: `docs/superpowers/specs/2026-12-02-desktop-widget-design.md` 5.2장 (로그 [제안] → [결정 2026-12-03] 주간 파일 형식으로 고쳐 쓰기, 정리 시각·폴더·사건도 [결정] 표기)

**Interfaces:**
- Produces:
  - `enum LogEvent<'a> { Added { text: &'a str }, Completed { text: &'a str, created: NaiveDate }, Uncompleted { text: &'a str }, Deleted { text: &'a str } }`
  - `todo_log::week_file_name(date: NaiveDate) -> String` → `"2026-11-30_week.md"`
  - `todo_log::line(at: NaiveDateTime, ev: &LogEvent) -> String` → `"- 17:40 완료: 견적서 보내기 (등록 2026-11-30)\n"` (문구 안의 `\r`·`\n`은 공백으로)
  - `todo_log::append(dir: &Path, at: NaiveDateTime, ev: &LogEvent) -> io::Result<()>` — 폴더 생성, 새 파일이면 `# 할일 로그 <월> ~ <일>\n` 먼저, 그날 `## YYYY-MM-DD (요일)` 제목이 파일에 없으면 `\n## 2026-12-03 (목)\n\n` 먼저, 그 다음 줄. 모듈 전역 `static LOG_LOCK: Mutex<()>`로 동시 쓰기 직렬화.
  - 요일 표기: `월 화 수 목 금 토 일`

- [ ] **Step 1: 실패하는 테스트**

```rust
fn d(y: i32, m: u32, day: u32) -> NaiveDate { NaiveDate::from_ymd_opt(y, m, day).unwrap() }
fn at(y: i32, m: u32, day: u32, h: u32, mi: u32) -> NaiveDateTime { d(y, m, day).and_hms_opt(h, mi, 0).unwrap() }

#[test]
fn week_file_is_named_by_monday() {
    assert_eq!(week_file_name(d(2026, 12, 3)), "2026-11-30_week.md");  // 목
    assert_eq!(week_file_name(d(2026, 11, 30)), "2026-11-30_week.md"); // 월
    assert_eq!(week_file_name(d(2026, 12, 6)), "2026-11-30_week.md");  // 일
    assert_eq!(week_file_name(d(2026, 12, 7)), "2026-12-07_week.md");  // 다음 월
    assert_eq!(week_file_name(d(2027, 1, 1)), "2026-12-28_week.md");   // 연도 경계
}

#[test]
fn lines_match_spec_format() {
    let t = at(2026, 12, 3, 9, 12);
    assert_eq!(line(t, &LogEvent::Added { text: "견적서 보내기" }), "- 09:12 등록: 견적서 보내기\n");
    assert_eq!(line(t, &LogEvent::Completed { text: "견적서 보내기", created: d(2026, 11, 30) }),
               "- 09:12 완료: 견적서 보내기 (등록 2026-11-30)\n");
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
    assert_eq!(text,
        "# 할일 로그 2026-11-30 ~ 2026-12-06\n\n## 2026-12-03 (목)\n\n- 09:12 등록: 가\n- 09:30 등록: 나\n\n## 2026-12-04 (목)\n\n- 08:00 삭제: 가\n");
}

#[test]
fn append_fails_when_dir_cannot_be_created() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("파일");
    std::fs::write(&file, "x").unwrap();
    assert!(append(&file.join("logs"), at(2026, 12, 3, 9, 0), &LogEvent::Added { text: "a" }).is_err());
}
```

- [ ] **Step 2: 실패 확인** — Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib todo_log::` / Expected: 컴파일 오류
- [ ] **Step 3: 구현** — Interfaces대로. 설계 문서 5.2장 로그 부분을 위 형식으로 고쳐 쓴다.
- [ ] **Step 4: 통과 확인** — 같은 명령 / Expected: 4 PASS
- [ ] **Step 5: 커밋** — `git add src-tauri/src docs/superpowers/specs && git commit -m "feat(todo-log): weekly markdown log file (Monday-based)"`

---

### Task 4: 할일 명령 (Rust)

**Files:**
- Create: `src-tauri/src/todos.rs`
- Modify: `src-tauri/src/lib.rs` (명령 등록)

**Interfaces:**
- Consumes: `data::{DataStore, Todo, new_id, not_found}`, `todo_log::{append, LogEvent}`, `settings::{SettingsState, log_dir}`
- Produces:
  - 순수 함수 (`now: DateTime<Local>` 주입):
    - `clean_text(s: &str) -> Result<String, String>` — `\r`/`\n` → 공백, trim, 비면 `Err("내용을 입력하세요")`
    - `add(todos: &mut Vec<Todo>, text: String, now) -> Todo` (맨 뒤에 추가, 추가된 항목 복사본 반환)
    - `toggle(todos: &mut [Todo], id: &str, now) -> Result<Todo, String>` (변경 후 항목)
    - `remove(todos: &mut Vec<Todo>, id: &str) -> Result<Todo, String>` (지운 항목)
    - `remove_completed(todos: &mut Vec<Todo>) -> usize`
  - `TodosResponse { todos: Vec<Todo>, log_error: Option<String> }` (camelCase)
  - 명령: `get_todos() -> Vec<Todo>`, `add_todo(text: String) -> Result<TodosResponse, String>`, `toggle_todo(id: String) -> Result<TodosResponse, String>`, `delete_todo(id: String) -> Result<TodosResponse, String>` (모두 `AppHandle`, `State<DataStore>`, `State<SettingsState>` 사용)
  - 내부 `write_log(app, at, ev) -> Option<String>` — 실패 시 `Some("로그 기록 실패: <오류>")`를 돌려주고 `startup_log::problem`에도 기록. **데이터 저장 성공 후에만** 로그를 쓴다.

- [ ] **Step 1: 실패하는 테스트**

```rust
fn now(h: u32, m: u32) -> DateTime<Local> { Local.with_ymd_and_hms(2026, 12, 3, h, m, 0).unwrap() }

#[test]
fn clean_text_rejects_blank_and_flattens_newlines() {
    assert_eq!(clean_text("  견적서\n보내기 ").unwrap(), "견적서 보내기");
    assert_eq!(clean_text(" \r\n ").unwrap_err(), "내용을 입력하세요");
}

#[test]
fn add_appends_with_created_time() {
    let mut v = vec![];
    let t = add(&mut v, "a".into(), now(9, 12));
    assert_eq!(v, vec![t.clone()]);
    assert_eq!(t.created_at, now(9, 12));
    assert!(t.completed_at.is_none());
}

#[test]
fn toggle_sets_then_clears_completed_at() {
    let mut v = vec![];
    let id = add(&mut v, "a".into(), now(9, 0)).id;
    assert_eq!(toggle(&mut v, &id, now(17, 40)).unwrap().completed_at, Some(now(17, 40)));
    assert_eq!(toggle(&mut v, &id, now(18, 2)).unwrap().completed_at, None);
}

#[test]
fn unknown_id_is_an_error() {
    let mut v = vec![];
    assert_eq!(toggle(&mut v, "nope", now(9, 0)).unwrap_err(), "항목을 찾을 수 없습니다");
    assert_eq!(remove(&mut v, "nope").unwrap_err(), "항목을 찾을 수 없습니다");
}

#[test]
fn remove_completed_keeps_only_open_items_in_order() {
    let mut v = vec![];
    let a = add(&mut v, "a".into(), now(9, 0)).id;
    add(&mut v, "b".into(), now(9, 1));
    add(&mut v, "c".into(), now(9, 2));
    toggle(&mut v, &a, now(10, 0)).unwrap();
    assert_eq!(remove_completed(&mut v), 1);
    assert_eq!(v.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["b", "c"]);
}
```

로그 실패 시 저장은 유지된다는 것(Review Focus 1)은 명령 대신 이 순서를 그대로 쓰는 헬퍼로 테스트한다:
- `apply_and_log(store: &DataStore, log_dir: &Path, now, op: TodoOp) -> Result<TodosResponse, String>` — `TodoOp::{Add(String), Toggle(String), Delete(String)}`. 명령 3개는 이 함수를 부르는 얇은 래퍼다.

```rust
#[test]
fn log_failure_still_saves_and_reports_warning() {
    let dir = tempfile::tempdir().unwrap();
    let (store, _) = DataStore::open(dir.path());
    let blocked = dir.path().join("파일");
    std::fs::write(&blocked, "x").unwrap();
    let r = apply_and_log(&store, &blocked.join("logs"), now(9, 0), TodoOp::Add("a".into())).unwrap();
    assert_eq!(r.todos.len(), 1);
    assert!(r.log_error.unwrap().starts_with("로그 기록 실패"));
    let (reopened, _) = DataStore::open(dir.path());
    assert_eq!(reopened.read(|d| d.todos.len()), 1);
}

#[test]
fn completing_writes_log_with_created_date() {
    let dir = tempfile::tempdir().unwrap();
    let (store, _) = DataStore::open(dir.path());
    let logs = dir.path().join("logs");
    let id = apply_and_log(&store, &logs, now(9, 12), TodoOp::Add("견적서".into())).unwrap().todos[0].id.clone();
    let r = apply_and_log(&store, &logs, now(17, 40), TodoOp::Toggle(id)).unwrap();
    assert!(r.log_error.is_none());
    let text = std::fs::read_to_string(logs.join("2026-11-30_week.md")).unwrap();
    assert!(text.contains("- 09:12 등록: 견적서\n- 17:40 완료: 견적서 (등록 2026-12-03)\n"));
}
```

- [ ] **Step 2: 실패 확인** — Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib todos::` / Expected: 컴파일 오류
- [ ] **Step 3: 구현** — Interfaces대로. 로그 폴더는 `settings::log_dir(&settings, &app.path().home_dir()?)` *(Task 5 후 document_dir → home_dir로 변경)*. 실패 시 로그만 실패로 처리(`log_error`).
- [ ] **Step 4: 통과 확인** — Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib` / Expected: 전부 PASS
- [ ] **Step 5: 커밋** — `git add src-tauri/src && git commit -m "feat(todos): add/toggle/delete commands with weekly log (FR-2.1~2.4, 2.7)"`

---

### Task 5: 할일 화면

**Files:**
- Create: `src/api/todos.ts`, `src/widget/sections/TodoSection.tsx`, `src/widget/sections/TodoSection.test.tsx`, `src/widget/sections/sections.css`
- Modify: `src/widget/WidgetLayout.tsx`, `src/widget/WidgetLayout.css`, `src/widget/WidgetLayout.test.tsx`

**Interfaces:**
- Consumes: Task 4 명령 (`get_todos`, `add_todo {text}`, `toggle_todo {id}`, `delete_todo {id}`), 이벤트 `todos-changed` (payload `Todo[]`, Task 6에서 보냄)
- Produces:
  - `src/api/todos.ts`: `interface Todo { id: string; text: string; createdAt: string; completedAt: string | null }`, `interface TodosResponse { todos: Todo[]; logError: string | null }`, `getTodos()`, `addTodo(text)`, `toggleTodo(id)`, `deleteTodo(id)`, `onTodosChanged(cb: (t: Todo[]) => void): Promise<() => void>`
  - `formatMD(iso: string): string` — ISO 문자열 앞부분을 잘라 `"11/30"` (시간대 변환 없이: Rust가 로컬 오프셋으로 저장하므로)
  - `WidgetLayout.tsx`: `const BODIES: Partial<Record<string, ComponentType>>` — 제목 → 본문 컴포넌트. 이번 Task에서 `"할일": TodoSection`. 이후 Task가 한 줄씩 추가.
  - 섹션 본문은 넘치면 섹션 안에서 스크롤(`.widget-section { overflow-y: auto }`)

화면 규칙: 맨 위 입력창(placeholder `할일 추가`) + Enter로 등록, 성공하면 입력창 비움. 항목 = 체크박스 + 문구 + 날짜(`11/30` 또는 `11/30 → 12/02`) + hover 시 보이는 `✕` 버튼(aria-label `삭제`). 완료 항목은 `li.done`(회색 + 취소선). `logError`가 있으면 섹션 안에 `⚠ 로그 기록 실패`(title 속성에 전체 오류), 다음 성공 응답에서 사라짐. 명령이 `Err`면 그 문자열을 섹션 안에 빨간 글씨로.

- [ ] **Step 1: 실패하는 테스트** (`TodoSection.test.tsx`)

```tsx
const open = { id: "a", text: "견적서 보내기", createdAt: "2026-11-30T09:12:00+09:00", completedAt: null };
const done = { id: "b", text: "회의실 예약", createdAt: "2026-11-30T10:00:00+09:00", completedAt: "2026-12-02T17:40:00+09:00" };

test("목록을 불러와 등록일과 완료일을 보여 준다", async () => {
  mockInvoke({ get_todos: [open, done] });
  render(<TodoSection />);
  expect(await screen.findByText("견적서 보내기")).toBeInTheDocument();
  expect(screen.getByText("11/30")).toBeInTheDocument();
  expect(screen.getByText("11/30 → 12/02")).toBeInTheDocument();
  expect(screen.getByText("회의실 예약").closest("li")).toHaveClass("done");
});

test("Enter로 등록하면 add_todo를 부르고 받은 목록을 그린다", async () => {
  mockInvoke({ get_todos: [], add_todo: { todos: [open], logError: null } });
  render(<TodoSection />);
  const input = screen.getByPlaceholderText("할일 추가");
  await userEvent.type(input, "견적서 보내기{Enter}");
  expect(invoke).toHaveBeenCalledWith("add_todo", { text: "견적서 보내기" });
  expect(await screen.findByText("견적서 보내기")).toBeInTheDocument();
  expect(input).toHaveValue("");
});

test("체크박스와 ✕가 toggle_todo / delete_todo를 부른다", async () => {
  mockInvoke({ get_todos: [open], toggle_todo: { todos: [open], logError: null }, delete_todo: { todos: [], logError: null } });
  render(<TodoSection />);
  await userEvent.click(await screen.findByRole("checkbox"));
  expect(invoke).toHaveBeenCalledWith("toggle_todo", { id: "a" });
  await userEvent.click(screen.getByRole("button", { name: "삭제" }));
  expect(invoke).toHaveBeenCalledWith("delete_todo", { id: "a" });
});

test("로그 실패 경고를 보여 준다", async () => {
  mockInvoke({ get_todos: [], add_todo: { todos: [open], logError: "로그 기록 실패: 접근 거부" } });
  render(<TodoSection />);
  await userEvent.type(screen.getByPlaceholderText("할일 추가"), "x{Enter}");
  expect(await screen.findByText("⚠ 로그 기록 실패")).toHaveAttribute("title", "로그 기록 실패: 접근 거부");
});
```

`mockInvoke(map)`는 `src/test/mockInvoke.ts`에 둔다: 명령 이름 → 값. 값이 `Error`면 Tauri처럼 `Promise.reject(err.message)`(문자열), **map에 없는 명령은 `Promise.reject("unmocked: <cmd>")`**. `userEvent`는 `@testing-library/user-event` — **없으면 설치 전 사용자 확인**, 거절 시 `fireEvent`로 대체.
`WidgetLayout.test.tsx`에는 `vi.mock("@tauri-apps/api/core")`, `vi.mock("@tauri-apps/api/event")` + `mockInvoke({ get_todos: [] })`를 추가하고 기존 두 테스트는 그대로 통과해야 한다. **Task 7·8·9가 섹션을 붙일 때마다 이 map에 `get_reminders: []`, `get_favorites: []`, `get_shortcuts: []`를 추가**하고, Task 9에서는 `vi.mock("@tauri-apps/plugin-dialog")`도 추가한다.

- [ ] **Step 2: 실패 확인** — Run: `npx vitest run src/widget` / Expected: FAIL (`TodoSection` 없음)
- [ ] **Step 3: 구현** — Interfaces와 화면 규칙대로.
- [ ] **Step 4: 통과 확인** — Run: `npm test` 와 `npx tsc --noEmit` / Expected: 전부 PASS, 타입 오류 0
- [ ] **Step 5: 수동 확인** — `npm run tauri dev`(설치본 먼저 종료) → 등록·완료·해제·삭제 후 문서\DesktopWidget\logs\`<월요일>_week.md` 내용 확인. 끝나면 `desktop-widget.exe`·Vite `node.exe` 남지 않았는지 확인.
- [ ] **Step 6: 커밋** — `git add src && git commit -m "feat(todos-ui): todo section with dates, strike-through and log warning"`

---

### Task 6: 아침 정리 스케줄러 (FR-2.5, 2.6)

**Files:**
- Create: `src-tauri/src/scheduler.rs`
- Modify: `src-tauri/src/todos.rs` (`run_cleanup_if_due`), `src-tauri/src/lib.rs` (setup 끝에 `scheduler::start`)

**Interfaces:**
- Consumes: `settings::parse_hhmm`, `todos::remove_completed`, `DataStore::update`, `store`
- Produces:
  - `RunState { version: u32, last_todo_cleanup: Option<NaiveDate> }` (camelCase, `<app_data_dir>/state.json`)
  - `scheduler::cleanup_due(last: Option<NaiveDate>, now: NaiveDateTime, at: NaiveTime) -> bool` = `now.time() >= at && last < Some(now.date())`
  - `scheduler::next_wake(now: NaiveDateTime, at: NaiveTime) -> std::time::Duration` = 다음 `at`(오늘 `at`이 `now`보다 뒤면 오늘, 아니면 내일)까지 남은 시간, **상한 5분, 하한 1초**
  - `scheduler::MAX_SLEEP: Duration = 5분`
  - `todos::run_cleanup_if_due(app: &AppHandle, now: DateTime<Local>)` — 조건이 맞으면 완료 항목 제거 → `state.json`의 날짜 갱신 → `app.emit("todos-changed", todos)`. 실패는 `startup_log::problem`.
  - `scheduler::start(app: AppHandle)` — `std::thread::spawn`: `loop { run_cleanup_if_due(now); sleep(next_wake(now, at)) }`. `at`은 매 회 `SettingsState`에서 읽고 파싱 실패 시 06:00.
- 프론트: `TodoSection`이 마운트 시 `onTodosChanged`로 구독, 언마운트 시 해제.

- [ ] **Step 1: 실패하는 테스트**

```rust
fn t(day: u32, h: u32, m: u32) -> NaiveDateTime { NaiveDate::from_ymd_opt(2026, 12, day).unwrap().and_hms_opt(h, m, 0).unwrap() }
fn six() -> NaiveTime { NaiveTime::from_hms_opt(6, 0, 0).unwrap() }
fn date(day: u32) -> NaiveDate { NaiveDate::from_ymd_opt(2026, 12, day).unwrap() }

#[test]
fn not_due_before_cleanup_time() { assert!(!cleanup_due(Some(date(2)), t(3, 5, 59), six())); }
#[test]
fn due_at_cleanup_time() { assert!(cleanup_due(Some(date(2)), t(3, 6, 0), six())); }
#[test]
fn only_once_per_day() { assert!(!cleanup_due(Some(date(3)), t(3, 18, 0), six())); }
#[test]
fn after_days_off_runs_once_on_start() {
    assert!(cleanup_due(Some(date(1)), t(4, 9, 0), six()));   // 3일 꺼져 있다 09:00에 켬
    assert!(!cleanup_due(Some(date(1)), t(4, 5, 0), six()));  // 05:00에 켜면 06:00까지 기다림
}
#[test]
fn first_run_without_state_is_due_after_time() { assert!(cleanup_due(None, t(3, 7, 0), six())); }

#[test]
fn next_wake_is_capped_at_five_minutes() {
    assert_eq!(next_wake(t(3, 5, 58), six()), Duration::from_secs(120));
    assert_eq!(next_wake(t(3, 6, 0), six()), MAX_SLEEP);   // 다음은 내일 06:00
    assert_eq!(next_wake(t(3, 23, 0), six()), MAX_SLEEP);
}

#[test]
fn next_wake_never_zero() {
    let almost = NaiveDate::from_ymd_opt(2026, 12, 3).unwrap().and_hms_milli_opt(5, 59, 59, 999).unwrap();
    assert_eq!(next_wake(almost, six()), Duration::from_secs(1));
}
```

프론트 (`TodoSection.test.tsx`에 추가):
```tsx
test("todos-changed 이벤트를 받으면 목록을 바꾼다", async () => {
  let handler: (e: { payload: unknown }) => void = () => {};
  vi.mocked(listen).mockImplementation(async (_n, cb) => { handler = cb as typeof handler; return () => {}; });
  mockInvoke({ get_todos: [open, done] });
  render(<TodoSection />);
  await screen.findByText("회의실 예약");
  act(() => handler({ payload: [open] }));
  expect(screen.queryByText("회의실 예약")).not.toBeInTheDocument();
});
```

- [ ] **Step 2: 실패 확인** — Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib scheduler::` 와 `npx vitest run src/widget/sections/TodoSection.test.tsx` / Expected: 컴파일 오류 / 새 테스트 FAIL
- [ ] **Step 3: 구현** — Interfaces대로.
- [ ] **Step 4: 통과 확인** — Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib` 와 `npm test` / Expected: 전부 PASS
- [ ] **Step 5: 수동 확인** — `state.json`의 `lastTodoCleanup`을 어제 날짜로 고치고 완료 항목 1개를 둔 채 앱 실행 → 완료 항목이 사라지고 `lastTodoCleanup`이 오늘이 되는지. 작업 관리자에서 유휴 CPU 0% 근처인지.
- [ ] **Step 6: 커밋** — `git add src-tauri/src src && git commit -m "feat(scheduler): morning todo cleanup with 5-minute capped sleep (FR-2.5, 2.6)"`

---

### Task 7: 오늘 잊지 말아야 할 내용 (FR-4.1~4.3)

**Files:**
- Create: `src-tauri/src/reminders.rs`, `src/api/reminders.ts`, `src/widget/sections/ReminderSection.tsx`, `src/widget/sections/ReminderSection.test.tsx`
- Modify: `src-tauri/src/lib.rs`, `src/widget/WidgetLayout.tsx` (`"오늘 잊지 말아야 할 내용": ReminderSection`)

**Interfaces:**
- Consumes: `DataStore`, `data::{Reminder, new_id, not_found}`, `todos::clean_text` (문구 정리 규칙만 재사용, 로그·정리는 쓰지 않음)
- Produces:
  - 순수: `add(v: &mut Vec<Reminder>, text: String) -> Reminder`, `edit(v: &mut [Reminder], id: &str, text: String) -> Result<(), String>`, `remove(v: &mut Vec<Reminder>, id: &str) -> Result<(), String>`
  - 명령 (모두 변경 후 전체 목록 반환): `get_reminders() -> Vec<Reminder>`, `add_reminder(text) -> Result<Vec<Reminder>, String>`, `update_reminder(id, text) -> Result<Vec<Reminder>, String>`, `delete_reminder(id) -> Result<Vec<Reminder>, String>`
  - TS: `interface Reminder { id: string; text: string }` + 같은 이름의 래퍼 4개

화면 규칙: 입력창(placeholder `잊지 말 것 추가`) + Enter. 항목 더블클릭 → 그 자리 입력창(현재 문구), Enter·blur = 저장, Esc = 취소, 빈 문구로 저장하면 취소로 처리(명령 안 부름). hover 시 `✕`(aria-label `삭제`).

- [ ] **Step 1: 실패하는 테스트**

Rust:
```rust
#[test]
fn add_edit_remove_roundtrip() {
    let mut v = vec![];
    let id = add(&mut v, "우산".into()).id;
    edit(&mut v, &id, "우산 챙기기".into()).unwrap();
    assert_eq!(v[0].text, "우산 챙기기");
    remove(&mut v, &id).unwrap();
    assert!(v.is_empty());
}
#[test]
fn edit_unknown_id_fails() { assert_eq!(edit(&mut vec![], "x", "a".into()).unwrap_err(), "항목을 찾을 수 없습니다"); }
```
그리고 정리·로그와 무관함을 고정하는 테스트(Task 6의 `run_cleanup_if_due` 경로가 reminders를 건드리지 않음): `todos.rs`에 `remove_completed`가 `AppData.reminders`를 받지 않는 시그니처라 구조적으로 보장 — 별도 테스트 없음.

프론트:
```tsx
test("더블클릭으로 수정하고 Enter로 저장한다", async () => {
  mockInvoke({ get_reminders: [{ id: "r", text: "우산" }], update_reminder: [{ id: "r", text: "우산 챙기기" }] });
  render(<ReminderSection />);
  await userEvent.dblClick(await screen.findByText("우산"));
  const box = screen.getByDisplayValue("우산");
  await userEvent.clear(box);
  await userEvent.type(box, "우산 챙기기{Enter}");
  expect(invoke).toHaveBeenCalledWith("update_reminder", { id: "r", text: "우산 챙기기" });
  expect(await screen.findByText("우산 챙기기")).toBeInTheDocument();
});

test("Esc는 수정을 취소한다", async () => {
  mockInvoke({ get_reminders: [{ id: "r", text: "우산" }] });
  render(<ReminderSection />);
  await userEvent.dblClick(await screen.findByText("우산"));
  await userEvent.type(screen.getByDisplayValue("우산"), "xx{Escape}");
  expect(invoke).not.toHaveBeenCalledWith("update_reminder", expect.anything());
  expect(screen.getByText("우산")).toBeInTheDocument();
});

test("Enter로 추가, ✕로 삭제", async () => {
  mockInvoke({ get_reminders: [], add_reminder: [{ id: "r", text: "우산" }], delete_reminder: [] });
  render(<ReminderSection />);
  await userEvent.type(screen.getByPlaceholderText("잊지 말 것 추가"), "우산{Enter}");
  await userEvent.click(await screen.findByRole("button", { name: "삭제" }));
  expect(invoke).toHaveBeenCalledWith("delete_reminder", { id: "r" });
});
```

- [ ] **Step 2: 실패 확인** — Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib reminders::` 와 `npx vitest run src/widget/sections/ReminderSection.test.tsx` / Expected: 컴파일 오류 / FAIL
- [ ] **Step 3: 구현**
- [ ] **Step 4: 통과 확인** — Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib`, `npm test`, `npx tsc --noEmit` / Expected: 전부 PASS
- [ ] **Step 5: 커밋** — `git add src-tauri/src src && git commit -m "feat(reminders): add/edit/delete without log or auto-clear (FR-4.1~4.3)"`

---

### Task 8: 웹사이트 즐겨찾기 (FR-6.1, 6.2)

**Files:**
- Create: `src-tauri/src/favorites.rs`, `src/api/favorites.ts`, `src/widget/sections/FavoriteSection.tsx`, `src/widget/sections/FavoriteSection.test.tsx`
- Modify: `src-tauri/src/lib.rs`, `src/widget/WidgetLayout.tsx` (`"웹사이트 즐겨찾기": FavoriteSection`)

**Interfaces:**
- Consumes: `DataStore`, `data::{Favorite, new_id, not_found}`, `tauri_plugin_opener::OpenerExt`
- Produces:
  - `favorites::validate_url(s: &str) -> Result<tauri::Url, String>` — trim → `Url::parse`; scheme이 `http`/`https`가 아니거나 host가 없으면 `Err("http:// 또는 https:// 주소만 등록할 수 있습니다")`; 파싱 실패도 같은 문구
  - `favorites::display_name(name: &str, url: &tauri::Url) -> String` — 이름이 공백뿐이면 host
  - 명령: `get_favorites() -> Vec<Favorite>`, `add_favorite(name, url) -> Result<Vec<Favorite>, String>`(저장 값은 `Url::to_string()`), `delete_favorite(id) -> Result<Vec<Favorite>, String>`, `open_favorite(id) -> Result<(), String>` — 저장된 url을 **다시 `validate_url`** 한 뒤 `app.opener().open_url(url, None::<&str>)`
  - TS: `interface Favorite { id: string; name: string; url: string }` + 래퍼 4개

화면 규칙: 이름 입력(placeholder `이름(선택)`) + URL 입력(placeholder `https://…`) + `추가` 버튼(URL 칸 Enter도 추가). 오류는 섹션 안에 표시. 항목 = 이름 버튼(title에 URL, 클릭 → `open_favorite`) + hover `✕`.

- [ ] **Step 1: 실패하는 테스트**

Rust:
```rust
#[test]
fn accepts_http_and_https_only() {
    assert_eq!(validate_url(" https://example.com/a?b=1 ").unwrap().as_str(), "https://example.com/a?b=1");
    assert!(validate_url("http://localhost:8080").is_ok());
    for bad in ["javascript:alert(1)", "file:///C:/Windows/notepad.exe", "ms-settings:", "ftp://x.com", "example.com", "", "https://"] {
        assert_eq!(validate_url(bad).unwrap_err(), "http:// 또는 https:// 주소만 등록할 수 있습니다", "{bad}");
    }
}
#[test]
fn blank_name_falls_back_to_host() {
    let u = validate_url("https://www.naver.com/").unwrap();
    assert_eq!(display_name("  ", &u), "www.naver.com");
    assert_eq!(display_name("네이버", &u), "네이버");
}
#[test]
fn hand_edited_bad_url_is_refused_at_open_time() {
    // open_favorite이 쓰는 검사 함수: 저장소에서 꺼낸 값으로 검증
    let f = Favorite { id: "f".into(), name: "x".into(), url: "file:///C:/Windows/System32/cmd.exe".into() };
    assert!(url_to_open(&[f], "f").is_err());
}
```
(`favorites::url_to_open(list: &[Favorite], id: &str) -> Result<tauri::Url, String>` — 찾기 + 재검증. `open_favorite`은 이것만 부른 뒤 연다.)

프론트:
```tsx
test("URL과 이름으로 추가하고 클릭하면 open_favorite(id)를 부른다", async () => {
  mockInvoke({ get_favorites: [], add_favorite: [{ id: "f", name: "네이버", url: "https://www.naver.com/" }], open_favorite: null });
  render(<FavoriteSection />);
  await userEvent.type(screen.getByPlaceholderText("이름(선택)"), "네이버");
  await userEvent.type(screen.getByPlaceholderText("https://…"), "https://www.naver.com{Enter}");
  expect(invoke).toHaveBeenCalledWith("add_favorite", { name: "네이버", url: "https://www.naver.com" });
  await userEvent.click(await screen.findByRole("button", { name: "네이버" }));
  expect(invoke).toHaveBeenCalledWith("open_favorite", { id: "f" });
});

test("거부된 URL의 오류 문구를 보여 준다", async () => {
  mockInvoke({ get_favorites: [], add_favorite: new Error("http:// 또는 https:// 주소만 등록할 수 있습니다") });
  render(<FavoriteSection />);
  await userEvent.type(screen.getByPlaceholderText("https://…"), "javascript:alert(1){Enter}");
  expect(await screen.findByText("http:// 또는 https:// 주소만 등록할 수 있습니다")).toBeInTheDocument();
});
```
(`mockInvoke`가 `Error`를 받으면 Tauri처럼 **문자열**로 reject한다: `Promise.reject(err.message)`.)

- [ ] **Step 2: 실패 확인** — Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib favorites::` 와 `npx vitest run src/widget/sections/FavoriteSection.test.tsx` / Expected: 컴파일 오류 / FAIL
- [ ] **Step 3: 구현**
- [ ] **Step 4: 통과 확인** — Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib`, `npm test`, `npx tsc --noEmit` / Expected: 전부 PASS
- [ ] **Step 5: 수동 확인** — dev 실행 → 즐겨찾기 클릭 시 기본 브라우저로 열림.
- [ ] **Step 6: 커밋** — `git add src-tauri/src src && git commit -m "feat(favorites): http(s)-only bookmarks opened by id (FR-6.1, 6.2)"`

---

### Task 9: 프로그램 바로가기 (FR-5.1, 5.2)

**Files:**
- Create: `src-tauri/src/shortcuts.rs`, `src/api/shortcuts.ts`, `src/widget/sections/ShortcutSection.tsx`, `src/widget/sections/ShortcutSection.test.tsx`
- Modify: `src-tauri/Cargo.toml`, `package.json`, `src-tauri/src/lib.rs`(`.plugin(tauri_plugin_dialog::init())` + 명령), `src-tauri/capabilities/default.json`(`"dialog:allow-open"` 하나만 추가), `src/widget/WidgetLayout.tsx` (`"자주 쓰는 프로그램": ShortcutSection`)

> **의존성 추가 전 사용자 확인:** `tauri-plugin-dialog = "2"` (cargo), `@tauri-apps/plugin-dialog` (npm)

**Interfaces:**
- Consumes: `DataStore`, `data::{Shortcut, new_id, not_found}`, `OpenerExt`
- Produces:
  - `ShortcutView { id: String, name: String, path: String, missing: bool }` (camelCase)
  - `shortcuts::to_views(list: &[Shortcut], exists: impl Fn(&Path) -> bool) -> Vec<ShortcutView>`
  - `shortcuts::default_name(path: &Path) -> String` — 파일은 확장자 뺀 이름(`notepad.exe`→`notepad`, `메모장.lnk`→`메모장`), 폴더는 폴더 이름, 드라이브 루트(`D:\`)는 경로 그대로
  - `shortcuts::path_to_launch(list: &[Shortcut], id: &str, exists: impl Fn(&Path) -> bool) -> Result<PathBuf, String>` — 없는 ID → `not_found()`, 없는 파일 → `Err("파일을 찾을 수 없습니다: <path>\n옮겨졌거나 지워졌습니다. 삭제 후 다시 추가하세요.")`
  - 명령: `get_shortcuts() -> Vec<ShortcutView>`, `add_shortcut(name: String, path: String) -> Result<Vec<ShortcutView>, String>`(경로가 존재해야 함, 없으면 `"파일을 찾을 수 없습니다: <path>"`), `delete_shortcut(id) -> Result<Vec<ShortcutView>, String>`, `launch_shortcut(id) -> Result<(), String>` — `path_to_launch` 후 `app.opener().open_path(path, None::<&str>)`
  - TS: `interface ShortcutView { id; name; path; missing: boolean }` + 래퍼 4개, 파일 선택은 `open({ directory })` from `@tauri-apps/plugin-dialog`

화면 규칙: 이름 입력(placeholder `이름(선택)`) + `파일 추가` / `폴더 추가` 버튼 → 선택 창(파일 필터 없음; `.exe`·`.lnk`·일반 파일 모두) → 취소(null)면 아무것도 안 함. 항목 = 이름 버튼(title에 경로) + hover `✕`. `missing`이면 이름 앞에 `⚠ `, 클릭 시 `launch_shortcut`이 돌려준 안내 문구를 섹션에 표시.

- [ ] **Step 1: 실패하는 테스트**

Rust:
```rust
#[test]
fn default_name_strips_extension() {
    assert_eq!(default_name(Path::new(r"C:\Windows\notepad.exe")), "notepad");
    assert_eq!(default_name(Path::new(r"C:\Users\김철수\Desktop\메모장.lnk")), "메모장");
    assert_eq!(default_name(Path::new(r"D:\작업\보고서")), "보고서");
    assert_eq!(default_name(Path::new(r"D:\")), r"D:\");
}
#[test]
fn missing_target_is_flagged_and_not_launched() {
    let list = [Shortcut { id: "s".into(), name: "옛 프로그램".into(), path: r"C:\없음\old.exe".into() }];
    let views = to_views(&list, |_| false);
    assert!(views[0].missing);
    let err = path_to_launch(&list, "s", |_| false).unwrap_err();
    assert!(err.starts_with(r"파일을 찾을 수 없습니다: C:\없음\old.exe"));
}
#[test]
fn existing_target_returns_stored_path() {
    let list = [Shortcut { id: "s".into(), name: "n".into(), path: r"C:\Windows\notepad.exe".into() }];
    assert_eq!(path_to_launch(&list, "s", |_| true).unwrap(), PathBuf::from(r"C:\Windows\notepad.exe"));
    assert_eq!(path_to_launch(&list, "x", |_| true).unwrap_err(), "항목을 찾을 수 없습니다");
}
```

프론트 (`vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }))`):
```tsx
test("파일을 고르면 add_shortcut에 이름과 경로를 넘긴다", async () => {
  vi.mocked(open).mockResolvedValue("C:\\Windows\\notepad.exe");
  mockInvoke({ get_shortcuts: [], add_shortcut: [{ id: "s", name: "notepad", path: "C:\\Windows\\notepad.exe", missing: false }] });
  render(<ShortcutSection />);
  await userEvent.click(screen.getByRole("button", { name: "파일 추가" }));
  expect(open).toHaveBeenCalledWith(expect.objectContaining({ directory: false }));
  expect(invoke).toHaveBeenCalledWith("add_shortcut", { name: "", path: "C:\\Windows\\notepad.exe" });
  expect(await screen.findByRole("button", { name: "notepad" })).toBeInTheDocument();
});

test("선택 창을 취소하면 아무것도 추가하지 않는다", async () => {
  vi.mocked(open).mockResolvedValue(null);
  mockInvoke({ get_shortcuts: [] });
  render(<ShortcutSection />);
  await userEvent.click(screen.getByRole("button", { name: "폴더 추가" }));
  expect(invoke).not.toHaveBeenCalledWith("add_shortcut", expect.anything());
});

test("없는 파일은 ⚠로 표시하고 클릭하면 안내를 보여 준다", async () => {
  mockInvoke({
    get_shortcuts: [{ id: "s", name: "옛 프로그램", path: "C:\\없음\\old.exe", missing: true }],
    launch_shortcut: new Error("파일을 찾을 수 없습니다: C:\\없음\\old.exe\n옮겨졌거나 지워졌습니다. 삭제 후 다시 추가하세요."),
  });
  render(<ShortcutSection />);
  await userEvent.click(await screen.findByRole("button", { name: "⚠ 옛 프로그램" }));
  expect(invoke).toHaveBeenCalledWith("launch_shortcut", { id: "s" });
  expect(await screen.findByText(/옮겨졌거나 지워졌습니다/)).toBeInTheDocument();
});
```

- [ ] **Step 2: 실패 확인** — Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib shortcuts::` 와 `npx vitest run src/widget/sections/ShortcutSection.test.tsx` / Expected: 컴파일 오류 / FAIL
- [ ] **Step 3: 의존성 추가** (사용자 확인 후) — `cargo add tauri-plugin-dialog@2 --manifest-path src-tauri/Cargo.toml`, `npm install @tauri-apps/plugin-dialog@^2`
- [ ] **Step 4: 구현**
- [ ] **Step 5: 통과 확인** — Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib`, `npm test`, `npx tsc --noEmit` / Expected: 전부 PASS
- [ ] **Step 6: 수동 확인** — dev 실행 → `.exe`(메모장), `.lnk`(바탕화면 바로가기), 폴더 각각 추가·실행. 등록한 바로가기 대상 이름을 바꾼 뒤 위젯 새로고침(앱 재시작) → ⚠ 표시와 안내.
- [ ] **Step 7: 커밋** — `git add src-tauri src package.json package-lock.json && git commit -m "feat(shortcuts): launch programs/folders by id with missing-file warning (FR-5.1, 5.2)"`

---

### Task 10: 2단계 점검과 문서

**Files:**
- Create: `docs/notes/phase2-checks.md`
- Modify: `CLAUDE.md` (프로젝트 현황·코드 구조·미정 항목에서 할일 정리 시각/로그 폴더·형식 제거), `docs/notes/phase2-handoff.md` (맨 위에 "2단계 완료, 결과는 phase2-checks.md" 한 줄)

- [ ] **Step 1: 전체 테스트** — Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib`, `npm test`, `npx tsc --noEmit` / Expected: 전부 PASS (개수를 기록)
- [ ] **Step 2: release 빌드 + 설치** — 설치본 종료 → `npm run tauri build` → `DesktopWidget_0.1.0_x64-setup.exe /S`. (설치는 이 PC에서 1단계와 같은 방식이지만 **실행 전 사용자 확인**)
- [ ] **Step 3: 수동 점검표 실행** — 결과를 `phase2-checks.md`에 표로:
  1. 할일 등록·완료(회색+취소선)·해제·삭제, 날짜 표시
  2. 주간 로그 파일 위치·이름·내용 (월요일 이름, 날짜 제목, 4개 사건)
  3. 아침 정리: `state.json` 어제로 → 재시작 → 완료 항목 사라짐
  4. 로그 폴더를 쓸 수 없는 경로로 설정(`settings.json`의 `logDir`) → 저장은 되고 ⚠ 경고
  5. 잊지 말 것 추가·더블클릭 수정·삭제, 재시작 후 유지, 로그 폴더에 아무것도 안 생김
  6. 즐겨찾기 열기, `javascript:` 거부
  7. 바로가기 exe/lnk/폴더 실행, 없는 파일 ⚠
  8. `startup.log`에 손상 파일·설정 수정 기록이 남는지 (data.json을 일부러 깨뜨려 확인)
- [ ] **Step 4: 메모리·CPU 재측정** — 앱 실행 상태에서 `powershell -ExecutionPolicy Bypass -File scripts/measure-memory.ps1` → Private 합계 **200MB 이하**인지, 유휴 CPU ≈ 0%인지 기록 (1단계 155MB와 비교)
- [ ] **Step 5: 문서 갱신** — CLAUDE.md 코드 구조에 새 모듈 한 줄씩, 데이터 파일(`data.json`, `state.json`, 로그 폴더) 추가. Ruling 목록을 `phase2-checks.md` 끝에.
- [ ] **Step 6: 커밋** — `git add docs CLAUDE.md && git commit -m "docs: phase 2 checks, measurements and code map"`. push·PR은 사용자 확인 후.
