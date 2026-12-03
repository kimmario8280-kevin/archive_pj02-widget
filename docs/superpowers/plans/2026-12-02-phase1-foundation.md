# 1단계 — 기반(Foundation) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 바탕화면에 붙어 있는(앱 창 아래로 깔리는) 투명 3열 빈 위젯을 Tauri 2로 띄우고, 트레이·중복실행 방지·자동 실행·설정 파일 기반을 갖춘 뒤, 메모리와 Win+D 동작을 실측해 기록한다.

**Architecture:** Tauri 2 앱(루트에 React/TS/Vite 프론트, `src-tauri/`에 Rust 백엔드). 상태의 주인은 Rust: 설정은 `%APPDATA%\com.local.desktopwidget\settings.json`에 원자적으로 저장되고, 프론트는 `invoke("get_settings")`로 읽어 화면에 반영한다. 섹션 내용(할일 등)은 2단계 이후 — 이번엔 제목만 있는 빈 칸.

**Tech Stack:** Tauri 2, Rust(stable, MSVC), React 18+ / TypeScript / Vite, Vitest + Testing Library, `serde`/`serde_json`, `tempfile`(dev), `tauri-plugin-single-instance`, `tauri-plugin-autostart`

**Spec:** [docs/superpowers/specs/2026-12-02-desktop-widget-design.md](../specs/2026-12-02-desktop-widget-design.md) — 이 계획은 설계 8장 "개발 단계 1"을 구현한다. 2~6단계는 별도 계획.

## Global Constraints

- Windows 전용. 셸은 **Tauri 2**, 프론트는 **React + TypeScript + Vite**.
- 앱 식별자 `com.local.desktopwidget`, 제품명 `DesktopWidget`, Cargo 패키지명 `desktop-widget` (실행 파일 `desktop-widget.exe`).
- 창: `decorations: false`, `transparent: true`, `alwaysOnBottom: true`, `skipTaskbar: true`, 기본 크기 **1200×520**, 기본 위치 **주 모니터 작업 영역 오른쪽 위(여백 16 논리 px)**.
- 배경 투명도 기본 **0.85** (CSS `rgba` 알파값). 창 자체 불투명도가 아님.
- 설정 기본값: 할일 정리 `"06:00"`, 캘린더 갱신 `["08:00", "13:00"]`, 잠금 `true`, 클릭 통과 `false`, 자동 실행 `true`, 로그 폴더 `null`(= 런타임에 `%USERPROFILE%\Documents\DesktopWidget\logs`).
- 모든 JSON 저장 파일에 `version` 필드(현재 `1`), 저장은 **임시 파일 쓰기 → rename** 원자적 교체.
- 성능: 유휴 CPU ≈ 0%, 메모리 **WebView2 프로세스 포함 150MB 이하** (2026-12-03 실측 후 **Private 합계 200MB**로 조정). 프론트엔드 polling 금지.
- 화면 문구는 한국어. 섹션 제목은 정확히: `오늘일정`, `할일`, `개인 Rule`, `오늘 잊지 말아야 할 내용`, `자주 쓰는 프로그램`, `웹사이트 즐겨찾기`.
- ICS 주소는 어떤 파일·로그에도 쓰지 않는다 (이번 단계는 해당 코드 없음 — 설정 구조체에 필드를 만들지 말 것).
- 커밋 메시지 끝에 `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` 줄을 붙인다.

## Review Focus

1. **깨진 settings.json**(정전, 손으로 잘못 고침) → 앱이 죽지 않고 기본값으로 뜨며, 깨진 파일은 `settings.json.corrupt-<unix초>`로 보존된다. (Task 2 테스트)
2. **필드가 빠진 옛 설정 파일** → 빠진 필드만 기본값으로 채워지고 나머지 값은 유지된다. (Task 3 테스트)
3. **한글이 들어간 저장 경로**(예: 사용자 이름 `김철수`) → 저장·읽기 정상. (Task 2 테스트)
4. **두 번 실행**(자동 실행 + 사용자가 또 실행) → 두 번째 프로세스는 바로 종료되고 기존 위젯이 보인다. (Task 5 수동 점검)
5. **Win+D(바탕화면 보기)** → 위젯이 사라지는지 여부를 기록. 사라지면 설계 6장 2차 방안을 5단계 계획에 넣는다. (Task 7 수동 점검)

---

## File Structure

```
.gitignore                       # node_modules, dist, src-tauri/target
package.json / vite.config.ts / tsconfig*.json / index.html   # 스캐폴드
src/
  main.tsx                       # 스캐폴드 → App 렌더
  App.tsx                        # get_settings 호출 → WidgetLayout
  api/settings.ts                # Settings 타입 + getSettings()
  widget/WidgetLayout.tsx        # 3열 6섹션 빈 레이아웃
  widget/WidgetLayout.css
  widget/WidgetLayout.test.tsx
  test/setup.ts                  # jest-dom 등록
src-tauri/
  Cargo.toml / build.rs / tauri.conf.json / capabilities/default.json
  src/main.rs                    # desktop_widget_lib::run()
  src/lib.rs                     # 빌더: 플러그인, 상태, 명령, setup
  src/store.rs                   # 범용 JSON 원자적 저장/읽기
  src/settings.rs                # Settings 모델 + 기본값 + get_settings 명령
  src/placement.rs               # 기본 창 위치 계산(순수 함수)
  src/tray.rs                    # 트레이 메뉴 + 맨 앞/맨 뒤 전환
scripts/measure-memory.ps1       # 앱+WebView2 메모리 합계
docs/notes/phase1-checks.md      # 실측·수동 점검 결과
```

---

### Task 1: 준비물 설치 + git + Tauri 스캐폴드

**Files:**
- Create: 스캐폴드 전체(위 구조의 스캐폴드 표시 파일들), `.gitignore`
- Modify: 없음 (기존 `Requirement.md`, `CLAUDE.md`, `docs/`, `.claude/settings.json`는 그대로 커밋)

**Interfaces:**
- Produces: `npm run tauri dev`로 기본 창이 뜨는 프로젝트. Cargo lib 이름 `desktop_widget_lib`.

- [ ] **Step 1: 툴체인 확인**

Run (PowerShell): `rustc --version; cargo --version; & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`
Expected: 2026-12-02 기준 이 PC에는 **셋 다 없음**. 이미 있으면 Step 2 건너뜀.

- [ ] **Step 2: 설치 (⚠️ 다운로드 — 사용자에게 먼저 확인받고 진행)**

```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```
```powershell
winget install --id Rustlang.Rustup
```
설치 후 **새 터미널**에서 `rustup default stable-msvc` 실행.
Expected: `rustc --version` → `rustc 1.x.x`, vswhere가 설치 경로 출력.

- [ ] **Step 3: git 저장소 만들기**

Run: `git init -b main`
Expected: `Initialized empty Git repository`. (영향: 현재 폴더에 `.git/` 생성, 기존 파일은 변경 없음)

- [ ] **Step 4: 스캐폴드 생성 (임시 폴더에 만든 뒤 루트로 이동)**

Run: `npm create tauri-app@latest _scaffold -- --template react-ts --manager npm --identifier com.local.desktopwidget -y`
→ `_scaffold/`의 모든 파일(숨김 포함)을 루트로 옮기고 `_scaffold/` 삭제.
플래그가 버전에 따라 다르면 대화형으로 실행하고 같은 값(React, TypeScript, npm, 식별자)을 고른다.
그 다음 `src-tauri/Cargo.toml`의 `[package] name = "desktop-widget"`, `[lib] name = "desktop_widget_lib"`, `tauri.conf.json`의 `productName = "DesktopWidget"`으로 맞추고 `src-tauri/src/main.rs`가 `desktop_widget_lib::run()`을 호출하게 한다.

- [ ] **Step 5: 설치 및 실행 확인**

Run: `npm install` → `npm run tauri dev`
Expected: 첫 Rust 빌드(수 분) 후 기본 Tauri 창이 뜸. 창 닫아 종료.

- [ ] **Step 6: `.gitignore` 확인 후 커밋**

`.gitignore`에 `node_modules/`, `dist/`, `src-tauri/target/`가 있는지 확인(없으면 추가).
```powershell
git add -A
git commit -m "chore: scaffold Tauri 2 + React/TS project with design docs"
```

---

### Task 2: 범용 JSON 원자적 저장소 (`store.rs`)

**Files:**
- Create: `src-tauri/src/store.rs` (테스트는 같은 파일 `#[cfg(test)] mod tests`)
- Modify: `src-tauri/src/lib.rs` (`mod store;`), `src-tauri/Cargo.toml` (`serde = { version = "1", features = ["derive"] }`, `serde_json = "1"`, `[dev-dependencies] tempfile = "3"`)

**Interfaces:**
- Produces:
  - `pub fn load_or_default<T: serde::de::DeserializeOwned + Default>(path: &std::path::Path) -> std::io::Result<T>`
    - 파일 없음 → `Ok(T::default())`
    - JSON 파싱 실패 → 파일을 `<파일명>.corrupt-<unix초>`로 이름 변경 후 `Ok(T::default())`
    - 그 외 IO 오류 → `Err`
  - `pub fn save_atomic<T: serde::Serialize>(path: &std::path::Path, value: &T) -> std::io::Result<()>`
    - 부모 폴더 없으면 생성 → `<path>.tmp`에 pretty JSON 쓰기 → `sync_all` → `std::fs::rename`으로 교체

- [ ] **Step 1: 실패하는 테스트 작성** (테스트용 `#[derive(Serialize, Deserialize, Default, PartialEq, Debug)] struct Sample { a: u32, b: String }`)

```rust
#[test] fn missing_file_returns_default() {
    let dir = tempfile::tempdir().unwrap();
    let v: Sample = load_or_default(&dir.path().join("x.json")).unwrap();
    assert_eq!(v, Sample::default());
}
#[test] fn save_then_load_roundtrip_in_korean_path() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("김철수").join("설정.json");
    let s = Sample { a: 7, b: "할일".into() };
    save_atomic(&p, &s).unwrap();
    assert_eq!(load_or_default::<Sample>(&p).unwrap(), s);
    assert!(!p.with_extension("json.tmp").exists());
}
#[test] fn save_overwrites_existing_file() {
    // 두 번 저장 → 두 번째 값이 읽힘
}
#[test] fn corrupt_file_is_preserved_and_default_returned() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("settings.json");
    std::fs::write(&p, "{ not json").unwrap();
    let v: Sample = load_or_default(&p).unwrap();
    assert_eq!(v, Sample::default());
    assert!(!p.exists());
    let kept: Vec<_> = std::fs::read_dir(dir.path()).unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.starts_with("settings.json.corrupt-")).collect();
    assert_eq!(kept.len(), 1);
}
```

- [ ] **Step 2: 실패 확인**

Run: `cargo test --manifest-path src-tauri/Cargo.toml store::`
Expected: 컴파일 실패 (`load_or_default`, `save_atomic` 없음)

- [ ] **Step 3: 두 함수 구현** (위 Interfaces 그대로)

- [ ] **Step 4: 통과 확인**

Run: `cargo test --manifest-path src-tauri/Cargo.toml store::`
Expected: 4 passed

- [ ] **Step 5: 커밋**

```powershell
git add src-tauri/src/store.rs src-tauri/src/lib.rs src-tauri/Cargo.toml src-tauri/Cargo.lock
git commit -m "feat(store): atomic JSON save and corrupt-tolerant load"
```

---

### Task 3: 설정 모델 + `get_settings` 명령 (`settings.rs`)

**Files:**
- Create: `src-tauri/src/settings.rs` (테스트 포함)
- Modify: `src-tauri/src/lib.rs` (`mod settings;`, setup에서 로드 → `app.manage(SettingsState)`, `invoke_handler![settings::get_settings]`)

**Interfaces:**
- Consumes: `store::load_or_default`, `store::save_atomic`
- Produces:
  ```rust
  #[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
  #[serde(rename_all = "camelCase", default)]
  pub struct Settings {
      pub version: u32,                       // 1
      pub todo_cleanup_time: String,          // "06:00"
      pub calendar_refresh_times: Vec<String>,// ["08:00","13:00"]
      pub log_dir: Option<String>,            // None
      pub opacity: f64,                       // 0.85
      pub locked: bool,                       // true
      pub click_through: bool,                // false
      pub autostart: bool,                    // true
  }
  impl Default for Settings { /* 위 값 */ }
  pub struct SettingsState(pub std::sync::Mutex<Settings>);
  pub fn settings_path(app_data_dir: &Path) -> PathBuf   // app_data_dir.join("settings.json")
  pub fn load(app_data_dir: &Path) -> Settings           // load_or_default, IO 오류면 eprintln 후 Default
  #[tauri::command] pub fn get_settings(state: tauri::State<SettingsState>) -> Settings
  ```
  - setup에서 파일이 없었으면 기본값을 `save_atomic`으로 한 번 기록한다(사용자가 위치를 찾을 수 있게).
  - 창 위치(`placement`)는 5단계에서 추가 — 지금 필드를 만들지 않는다.

- [ ] **Step 1: 실패하는 테스트 작성**

```rust
#[test] fn defaults_match_spec() {
    let s = Settings::default();
    assert_eq!(s.version, 1);
    assert_eq!(s.todo_cleanup_time, "06:00");
    assert_eq!(s.calendar_refresh_times, vec!["08:00", "13:00"]);
    assert_eq!(s.log_dir, None);
    assert_eq!(s.opacity, 0.85);
    assert!(s.locked && !s.click_through && s.autostart);
}
#[test] fn json_uses_camel_case() {
    let j = serde_json::to_value(Settings::default()).unwrap();
    assert!(j.get("todoCleanupTime").is_some());
    assert!(j.get("calendarRefreshTimes").is_some());
}
#[test] fn missing_fields_are_filled_with_defaults() {
    let s: Settings = serde_json::from_str(r#"{"version":1,"opacity":0.5}"#).unwrap();
    assert_eq!(s.opacity, 0.5);
    assert_eq!(s.todo_cleanup_time, "06:00");
}
#[test] fn load_from_empty_dir_returns_defaults() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(load(dir.path()), Settings::default());
}
```

- [ ] **Step 2: 실패 확인** — Run: `cargo test --manifest-path src-tauri/Cargo.toml settings::` / Expected: 컴파일 실패

- [ ] **Step 3: 구현** (Interfaces 그대로. setup에서 `app.path().app_data_dir()?` 사용)

- [ ] **Step 4: 통과 확인** — Run: `cargo test --manifest-path src-tauri/Cargo.toml` / Expected: store 4 + settings 4 passed

- [ ] **Step 5: 커밋**

```powershell
git add src-tauri/src/settings.rs src-tauri/src/lib.rs
git commit -m "feat(settings): settings model with spec defaults and get_settings command"
```

---

### Task 4: 3열 위젯 레이아웃 (프론트)

**Files:**
- Create: `src/api/settings.ts`, `src/widget/WidgetLayout.tsx`, `src/widget/WidgetLayout.css`, `src/widget/WidgetLayout.test.tsx`, `src/test/setup.ts`
- Modify: `src/App.tsx`(스캐폴드 데모 내용 제거), `vite.config.ts`(`test: { environment: "jsdom", setupFiles: ["src/test/setup.ts"] }`), `package.json`(`"test": "vitest run"`), 스캐폴드의 기본 CSS(배경 투명: `html, body, #root { background: transparent; margin: 0; }`)

**Interfaces:**
- Consumes: Rust `get_settings` (camelCase JSON)
- Produces:
  ```ts
  // src/api/settings.ts
  export interface Settings { version: number; todoCleanupTime: string; calendarRefreshTimes: string[];
    logDir: string | null; opacity: number; locked: boolean; clickThrough: boolean; autostart: boolean; }
  export function getSettings(): Promise<Settings>   // invoke("get_settings")
  // src/widget/WidgetLayout.tsx
  export function WidgetLayout(props: { opacity: number }): JSX.Element
  ```
  - 루트 요소 `data-testid="widget"`, 인라인 스타일로 CSS 변수 `--widget-bg-alpha` = `String(opacity)`. 배경은 `rgba(20, 20, 24, var(--widget-bg-alpha))` [제안 색].
  - 열 3개 각각 `data-testid="col-1"`~`"col-3"`, 각 열은 섹션 2개(`<section>` + `<h2>` 제목), 열 사이 세로 구분선·섹션 사이 가로 구분선(Requirement 3장).
  - `App`: 로딩 중에는 아무것도 그리지 않음 → `getSettings()` 성공 시 `<WidgetLayout opacity={s.opacity} />`, 실패 시 opacity `0.85`로 그림.

- [ ] **Step 1: 테스트 도구 설치**

Run: `npm i -D vitest jsdom @testing-library/react @testing-library/jest-dom`
`src/test/setup.ts`: `import "@testing-library/jest-dom/vitest";`

- [ ] **Step 2: 실패하는 테스트 작성**

```tsx
import { render, screen, within } from "@testing-library/react";
import { WidgetLayout } from "./WidgetLayout";

const headings = (id: string) =>
  within(screen.getByTestId(id)).getAllByRole("heading").map((h) => h.textContent);

test("3열에 6개 섹션이 정해진 순서로 놓인다", () => {
  render(<WidgetLayout opacity={0.85} />);
  expect(headings("col-1")).toEqual(["오늘일정", "할일"]);
  expect(headings("col-2")).toEqual(["개인 Rule", "오늘 잊지 말아야 할 내용"]);
  expect(headings("col-3")).toEqual(["자주 쓰는 프로그램", "웹사이트 즐겨찾기"]);
});

test("투명도가 CSS 변수로 전달된다", () => {
  render(<WidgetLayout opacity={0.6} />);
  expect(screen.getByTestId("widget").style.getPropertyValue("--widget-bg-alpha")).toBe("0.6");
});
```

- [ ] **Step 3: 실패 확인** — Run: `npm test` / Expected: FAIL (`WidgetLayout` 모듈 없음)

- [ ] **Step 4: `WidgetLayout`, CSS, `api/settings.ts`, `App.tsx` 구현**

- [ ] **Step 5: 통과 확인** — Run: `npm test` / Expected: 2 passed

- [ ] **Step 6: 실행 확인** — Run: `npm run tauri dev` / Expected: (아직 기본 창 틀이지만) 안에 3열 6개 제목이 보임

- [ ] **Step 7: 커밋**

```powershell
git add src vite.config.ts package.json package-lock.json
git commit -m "feat(ui): empty 3-column widget layout driven by settings opacity"
```

---

### Task 5: 위젯 창 + 기본 위치 + 트레이 + 중복 실행 방지

**Files:**
- Create: `src-tauri/src/placement.rs` (테스트 포함), `src-tauri/src/tray.rs`
- Modify: `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`(`tauri` features에 `"tray-icon"`), `src-tauri/src/lib.rs`

**Interfaces:**
- Produces:
  ```rust
  // placement.rs  — 모두 논리(logical) 좌표
  #[derive(Debug, Clone, Copy, PartialEq)] pub struct Rect { pub x: f64, pub y: f64, pub width: f64, pub height: f64 }
  pub const DEFAULT_SIZE: (f64, f64) = (1200.0, 520.0);
  pub const MARGIN: f64 = 16.0;
  pub fn default_position(work_area: Rect, size: (f64, f64)) -> (f64, f64)
  // tray.rs
  pub fn setup_tray(app: &tauri::AppHandle) -> tauri::Result<()>
  ```
- `tauri.conf.json` `app.windows[0]`: `"label": "main"`, `"title": "DesktopWidget"`, `"width": 1200`, `"height": 520`, `"decorations": false`, `"transparent": true`, `"alwaysOnBottom": true`, `"skipTaskbar": true`, `"resizable": false`, `"visible": false` (위치 잡은 뒤 setup에서 `show()`), `"shadow": false`.
- setup 순서: 주 모니터 `work_area()`(물리 px)를 `scale_factor()`로 나눠 논리 `Rect` → `default_position` → `set_position(LogicalPosition)` → `show()`. 주 모니터를 못 얻으면 (0,0).
- 트레이 메뉴(한국어): `보이기/숨기기`, `맨 앞으로 보이기`, `종료`. 트레이 아이콘 **왼쪽 클릭 = 맨 앞으로 보이기**.
  - 맨 앞으로 보이기: `set_always_on_bottom(false)` → `set_always_on_top(true)` → `show()` → `set_focus()`.
  - 창 이벤트 `WindowEvent::Focused(false)` 수신 시: `set_always_on_top(false)` → `set_always_on_bottom(true)` (다시 아래로 깔림).
- 중복 실행 방지: `npm run tauri add single-instance` 후 **빌더의 첫 플러그인**으로 등록, 콜백에서 `main` 창에 "맨 앞으로 보이기"와 같은 동작 수행.

- [ ] **Step 1: 실패하는 테스트 작성** (`placement.rs`)

```rust
#[test] fn top_right_of_primary_with_margin() {
    let wa = Rect { x: 0.0, y: 0.0, width: 1920.0, height: 1040.0 };
    assert_eq!(default_position(wa, DEFAULT_SIZE), (1920.0 - 1200.0 - 16.0, 16.0));
}
#[test] fn respects_work_area_offset() {          // 작업표시줄이 위에 있거나 주 모니터가 원점이 아닐 때
    let wa = Rect { x: -1920.0, y: 40.0, width: 1920.0, height: 1040.0 };
    assert_eq!(default_position(wa, DEFAULT_SIZE), (-1920.0 + 1920.0 - 1200.0 - 16.0, 56.0));
}
#[test] fn never_left_of_work_area_on_small_screen() {
    let wa = Rect { x: 0.0, y: 0.0, width: 1024.0, height: 728.0 };
    assert_eq!(default_position(wa, DEFAULT_SIZE).0, 0.0);
}
```

- [ ] **Step 2: 실패 확인** — Run: `cargo test --manifest-path src-tauri/Cargo.toml placement::` / Expected: 컴파일 실패

- [ ] **Step 3: `default_position` 구현** — x는 `work_area.x + width - size.0 - MARGIN`을 `work_area.x` 이상으로 clamp, y는 `work_area.y + MARGIN`.

- [ ] **Step 4: 통과 확인** — Run: `cargo test --manifest-path src-tauri/Cargo.toml` / Expected: 전부 passed

- [ ] **Step 5: 창 설정·setup·트레이·single-instance 구현** (위 Interfaces 그대로)

- [ ] **Step 6: 수동 점검** — Run: `npm run tauri dev`
  - [ ] 테두리 없이, 반투명 배경 너머로 바탕화면이 보인다
  - [ ] 주 모니터 오른쪽 위에 뜬다, 작업표시줄에 아이콘이 없다
  - [ ] 다른 앱 창(메모장 등)을 위젯 위로 옮기면 **앱 창이 위젯을 가린다**
  - [ ] 트레이 아이콘 왼쪽 클릭 → 위젯이 맨 앞에 보임 → 바탕화면 클릭 → 다시 앱 창 아래로 깔림
  - [ ] 트레이 `보이기/숨기기`, `종료` 동작
  - [ ] 실행 중에 `src-tauri\target\debug\desktop-widget.exe`를 한 번 더 실행 → 새 창이 생기지 않고 기존 위젯이 맨 앞으로 옴

- [ ] **Step 7: 커밋**

```powershell
git add src-tauri
git commit -m "feat(window): desktop-pinned transparent widget with tray and single instance"
```

---

### Task 6: Windows 시작 시 자동 실행 — ⚠️ 2026-12-03 변경: 자동 실행 제거

> **실행 결과 (2026-12-03):** 아래 원래 단계대로 플러그인을 넣었으나 재부팅 후 실행되지 않음.
> 직접 등록(따옴표 경로)·승인 값(`StartupApproved\Run` 02) 제거까지 시도했으나 3번 모두 Explorer가 이 항목만 건너뜀. **원인 미확인.**
> 사용자가 **자동 실행 대신 수동 실행**을 결정. 최종 구현: 플러그인·`autostart` 설정 제거,
> 앱 시작 시 `autostart::unregister()`로 예전 등록 정리, `startup_log`로 시작 기록. 아래 단계는 기록용으로 남김.


**Files:**
- Modify: `src-tauri/src/lib.rs`, `src-tauri/Cargo.toml`, `src-tauri/capabilities/default.json` (`tauri add`가 수정), `package.json`

**Interfaces:**
- Consumes: `SettingsState` (`autostart: bool`)
- Produces: setup 시점에 `settings.autostart`와 OS 등록 상태를 맞추는 동작. 설정 UI 토글은 5단계.

- [ ] **Step 1: 플러그인 추가** — Run: `npm run tauri add autostart`

- [ ] **Step 2: setup에서 동기화 구현** — `use tauri_plugin_autostart::ManagerExt;` → `let al = app.autolaunch();` → `autostart`가 `true`이고 `!al.is_enabled()?`이면 `al.enable()?`, `false`이고 켜져 있으면 `al.disable()?`. 실패는 `eprintln!` 후 계속 실행(앱이 죽지 않음).

- [ ] **Step 3: 빌드 확인** — Run: `cargo test --manifest-path src-tauri/Cargo.toml` / Expected: 기존 테스트 전부 passed

- [ ] **Step 4: 설치본으로 수동 점검** (dev 빌드는 자동 실행 경로가 debug exe라 판단이 헷갈림)
  - Run: `npm run tauri build` → `src-tauri\target\release\bundle\nsis\` 의 설치 파일 실행
  - [ ] 설치 후 한 번 실행 → `Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run` 에 `DesktopWidget` 항목이 있다
  - [ ] 로그아웃 → 로그인 후 위젯이 자동으로 뜬다

- [ ] **Step 5: 커밋**

```powershell
git add src-tauri package.json package-lock.json
git commit -m "feat(autostart): sync Windows autostart with settings"
```

---

### Task 7: 1단계 실측 (메모리·CPU·Win+D) + 문서 반영

**Files:**
- Create: `scripts/measure-memory.ps1`, `docs/notes/phase1-checks.md`
- Modify: `CLAUDE.md` (명령어 섹션 추가)

**Interfaces:**
- Produces: `scripts/measure-memory.ps1` — `desktop-widget` 프로세스와 그 **모든 하위 프로세스**(WebView2 `msedgewebview2.exe` 포함, `Win32_Process.ParentProcessId`로 재귀 탐색)의 `WorkingSet64` 합계를 MB로 출력. 프로세스 목록(이름, PID, MB)도 함께 출력. 앱이 실행 중이 아니면 `"desktop-widget이 실행 중이 아닙니다"` 출력 후 종료 코드 1.

- [ ] **Step 1: 스크립트 작성**

- [ ] **Step 2: 측정** — 설치본(release) 실행 → 1분 대기 → Run: `powershell -ExecutionPolicy Bypass -File scripts\measure-memory.ps1`
  Expected: 합계 MB 출력. **150MB 이하면 통과.** 초과하면 결과를 기록하고 사용자에게 보고(목표 재조정은 사용자 결정).

- [ ] **Step 3: 유휴 CPU 확인** — 작업 관리자 세부 정보 탭에서 `desktop-widget.exe`, `msedgewebview2.exe` CPU가 1분간 0% 근처인지 확인.

- [ ] **Step 4: Win+D 점검** — 위젯이 보이는 상태에서 Win+D → 위젯이 남아 있는지 / 사라지는지 기록. Win+D 한 번 더 → 복귀 여부 기록.
  - 사라지면: `phase1-checks.md`에 "5단계에서 WorkerW 부착(설계 6장 2차 방안) 필요"라고 적는다. **이번 단계에서 구현하지 않는다.**

- [ ] **Step 5: `docs/notes/phase1-checks.md` 작성** — 측정 날짜, 메모리 합계와 프로세스별 값, CPU 관찰, Win+D 결과, Task 5·6 수동 점검 결과(체크리스트 복사).

- [ ] **Step 6: `CLAUDE.md`에 명령어 섹션 추가** — 아래 내용으로 "프로젝트 현황"의 "빌드/린트/테스트 명령은 … 추가한다" 줄을 대체.
  ```
  ## 명령어
  - 개발 실행: npm run tauri dev
  - 설치 파일 빌드: npm run tauri build   (결과: src-tauri/target/release/bundle/nsis/)
  - 프론트 테스트: npm test   / 단일 파일: npx vitest run src/widget/WidgetLayout.test.tsx
  - Rust 테스트: cargo test --manifest-path src-tauri/Cargo.toml   / 모듈 하나: ... store::
  - 메모리 실측: powershell -ExecutionPolicy Bypass -File scripts/measure-memory.ps1
  ```

- [ ] **Step 7: 커밋**

```powershell
git add scripts docs/notes CLAUDE.md
git commit -m "docs: phase 1 measurements and dev commands"
```

---

## 1단계 완료 기준
- `npm test`, `cargo test --manifest-path src-tauri/Cargo.toml` 모두 통과
- Task 5·6 수동 점검 항목 전부 체크
- `docs/notes/phase1-checks.md`에 메모리·CPU·Win+D 결과 기록
- 다음: 기록 결과를 반영해 **2단계(로컬 CRUD) 계획** 작성
