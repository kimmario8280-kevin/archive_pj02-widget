# 3단계 — 개인 Rule 이미지 + 큰 창 + 칸 크기 조절 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> **이 프로젝트의 실행 방식:** 이 세션에서 직접(inline, executing-plans). **Task 하나가 끝날 때마다 멈추고 사용자 확인을 받은 뒤 다음 Task로 넘어간다.** 계획과 다르게 한 것은 "Ruling"으로 기록해 마지막에 목록으로 보고한다. 진행 기록: `.superpowers/sdd/2026-12-05-phase3-rule-images/progress.md` (git 무시).

**Goal:** 개인 Rule 칸에 규칙 이미지 여러 장을 등록·교체·삭제·크게 보기 할 수 있게 하고, 위젯 창을 지정 모니터 가운데 1536×1000으로 띄우며, 열·섹션 경계를 끌어 크기를 바꾸고 저장한다.

**Architecture:** 상태의 주인은 Rust. 이미지 복사본은 `<app_data_dir>\images\`, 목록은 `data.json`의 `ruleImages`이고, 등록·교체·삭제는 Rust 명령이 ID로 처리한다(2단계 바로가기 패턴). 표시는 Tauri asset 프로토콜(`convertFileSrc`)로 하고 scope는 `images\`만 연다. 창 크기·모니터·칸 비율은 `settings.json`에 두고, 시작 시 Rust가 창을 배치하며, 프론트는 경계를 놓을 때 `save_layout`을 한 번 부른다.

**Tech Stack:** Tauri 2(`protocol-asset` 기능 신규), Rust, `imagesize`(신규), React 19 / TypeScript / Vite, Vitest + Testing Library

**Spec:** [docs/superpowers/specs/2026-12-05-phase3-rule-images-design.md](../specs/2026-12-05-phase3-rule-images-design.md) (상위: [2026-12-02-desktop-widget-design.md](../specs/2026-12-02-desktop-widget-design.md)) · 인계: [docs/notes/phase3-handoff.md](../../notes/phase3-handoff.md)

## Global Constraints

- 지원 형식: `png` / `jpg` / `jpeg` / `webp` / `gif` (확장자 대소문자 무시). 복사본 이름 `<new_id()>.<소문자 확장자>`, **등록·교체 때마다 새 이름**.
- 이미지 크기 제한: `max(가로, 세로) > settings.ruleImageMaxPx`(기본 **4000**)면 거절.
- 창 기본값: `window = { monitor: null, width: 1536, height: 1000 }`, 모니터 작업 영역 **가운데**, 작업 영역보다 크면 줄인다. 저장된 모니터가 없으면 주 모니터. 창 최소 400×300 (작으면 기본값으로).
- 칸 비율 기본값: `layout = { columns: [1, 1.2, 1.2], rows: [[1,1],[1,1],[1,1]] }`. 칸 최소 크기 폭 **160px**, 높이 **80px**.
- 등록·교체·삭제·저장 명령은 파일 IO가 있으므로 `#[tauri::command(async)]`.
- 프론트는 경로를 받아 **표시만** 한다. 복사·삭제는 ID(와 사용자가 고른 원본 경로)로 Rust가 한다. capability는 그대로(`core:default`, `dialog:allow-open`).
- asset scope는 `images\` 폴더 아래만. CSP는 바꾸지 않는다(이미 `asset: http://asset.localhost` 허용).
- 의존성(`imagesize`, tauri `protocol-asset`)은 **다운로드 전에 사용자 확인**.
- 실제 데이터를 건드리는 확인은 `%APPDATA%\com.local.desktopwidget\`(data.json, settings.json, state.json, startup.log, **images\**) **백업 → 확인 → 복원**. 파일 선택 창은 자동으로 조작하지 않는다(추가 테스트는 명령 직접 호출).
- 화면 문구는 한국어. 사용자에게 보이는 오류는 Rust `Err(String)`.
- 커밋 메시지 끝에 `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **복사본(`images\<file>`)이 지워짐** → 그 항목에 ⚠ "이미지 파일이 없습니다", 교체·삭제는 그대로 동작. (Task 3 Rust, Task 4 UI 테스트)
2. **이름만 `.png`인 텍스트 파일 / 대문자 `.PNG`** → 앞은 "이미지 파일이 아니거나 읽을 수 없습니다", 뒤는 정상 등록. (Task 3 테스트)
3. **교체 중 data.json 저장 실패** → 새 복사본은 지워지고 옛 이미지·목록 그대로. (Task 3 테스트)
4. **손으로 고친 settings.json에 이상한 `layout`(음수·0·개수 틀림)이나 `window` 0×0** → 기본값으로 고치고 설명 한 줄, 앱은 정상 시작. (Task 2 테스트)
5. **작업 영역보다 큰 창 / 칸 최소 크기 너머로 끌기** → 창은 화면 안으로 줄고, 칸은 최소 크기에서 멈추며 두 칸 비율 합은 유지. (Task 5, Task 6 테스트)

---

## File Structure

```
src-tauri/
  Cargo.toml              (수정) tauri features += "protocol-asset", imagesize
  tauri.conf.json         (수정) app.security.assetProtocol
  src/settings.rs         (수정) WindowSettings, Layout, rule_image_max_px, sanitize, save_layout
  src/data.rs             (수정) RuleImage, AppData.rule_images
  src/rule_images.rs      (신규) 검사·등록·교체·삭제·View·명령
  src/placement.rs        (수정) MonitorInfo, pick_monitor, centered (default_position·DEFAULT_SIZE 삭제)
  src/lib.rs              (수정) mod rule_images, 명령 등록, place_and_show 교체
src/
  api/settings.ts         (수정) Settings 타입 확장, saveLayout
  api/ruleImages.ts       (신규) invoke 래퍼, pickImage
  widget/split.ts         (신규) 경계 끌기 계산(순수 함수)
  widget/split.test.ts    (신규)
  widget/WidgetLayout.tsx (수정) layout 비율·경계 손잡이·저장
  widget/WidgetLayout.css (수정) 손잡이 스타일
  widget/WidgetLayout.test.tsx (수정)
  widget/sections/RuleImageSection.tsx (신규) 목록·교체·삭제·크게 보기
  widget/sections/RuleImageSection.test.tsx (신규)
  widget/sections/sections.css (수정) 이미지·오버레이 스타일
  App.tsx                 (수정) layout 전달
docs/notes/phase3-checks.md (신규, Task 7)
```

---

### Task 1: asset 프로토콜·의존성 준비와 scope 확인

설계 4.8의 불확실 항목(`$APPDATA`가 가리키는 폴더)을 실제로 확인하는 Task. 코드 기능은 없다.

**Files:**
- Modify: `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`

**Interfaces:**
- Produces: 확인된 scope 문자열(이후 Task가 그대로 사용), `imagesize` 사용 가능

- [ ] **Step 1: 사용자 확인** — `imagesize`(최신 0.x)와 tauri `protocol-asset` 기능 추가를 알리고 승인받는다. 승인 전에는 다운로드하지 않는다.
- [ ] **Step 2: 추가** — `tauri = { version = "2", features = ["tray-icon", "protocol-asset"] }`, `imagesize = "<승인한 버전>"`. `tauri.conf.json`의 `app.security`에 `"assetProtocol": { "enable": true, "scope": ["$APPDATA/images/**"] }`.
- [ ] **Step 3: 빌드** — `cargo test --manifest-path src-tauri/Cargo.toml --lib` → 기존 69개 통과, 경고 0.
- [ ] **Step 4: scope 실측** (설치본 끄고, `images\` 백업 대상 없음 — 아직 폴더 없음)
  - `%APPDATA%\com.local.desktopwidget\images\probe.png`와 `%APPDATA%\com.local.desktopwidget\probe.png`에 작은 png를 둔다.
  - `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9223`로 `npm run tauri dev` → `node scripts/cdp-eval.mjs`로 두 경로를 `window.__TAURI_INTERNALS__.convertFileSrc(path)` 후 `fetch(...).then(r=>r.status)`.
  - 기대: `images\probe.png` → 200, 바깥 `probe.png` → 403(또는 실패).
  - 기대와 다르면 scope를 `$APPDATA/com.local.desktopwidget/images/**`로 바꿔 다시 확인하고 Ruling으로 기록.
  - 끝나면 probe 파일 2개 삭제, dev 프로세스(`desktop-widget.exe`, 이 프로젝트 vite `node.exe`) 정리.
- [ ] **Step 5: Commit** — `build: enable asset protocol scoped to rule images, add imagesize`

---

### Task 2: 설정 — 창·칸 비율·이미지 상한, `save_layout`

**Files:**
- Modify: `src-tauri/src/settings.rs`, `src-tauri/src/lib.rs`(명령 등록), `src/api/settings.ts`

**Interfaces:**
- Produces (Rust, 모두 `#[serde(rename_all = "camelCase", default)]`, `Clone, Debug, PartialEq, Serialize, Deserialize`):
  - `pub struct WindowSettings { pub monitor: Option<String>, pub width: f64, pub height: f64 }` — 기본 `None, 1536.0, 1000.0`
  - `pub struct Layout { pub columns: Vec<f64>, pub rows: Vec<Vec<f64>> }` — 기본 `[1.0,1.2,1.2]`, `[[1.0,1.0];3]`
  - `impl Layout { pub fn is_valid(&self) -> bool }` — columns 3개, rows 3개×각 2개, 모두 유한한 양수
  - `Settings` 필드 추가: `pub window: WindowSettings`, `pub layout: Layout`, `pub rule_image_max_px: u32`(기본 4000)
  - `pub fn save_layout_to(state: &SettingsState, app_data_dir: &Path, layout: Layout) -> Result<(), String>` — 잘못된 값이면 `Err("칸 비율 값이 올바르지 않습니다")`, 아니면 잠금 안에서 값을 바꾸고 `store::save_atomic`, 저장 실패 시 메모리 되돌리고 `Err("설정을 저장하지 못했습니다: {e}")`
  - `#[tauri::command(async)] pub fn save_layout(app: AppHandle, state: State<SettingsState>, layout: Layout) -> Result<(), String>`
- Produces (TS, `src/api/settings.ts`): `Settings`에 `window: { monitor: string | null; width: number; height: number }`, `layout: Layout`, `ruleImageMaxPx: number`; `export interface Layout { columns: number[]; rows: number[][] }`; `export const DEFAULT_LAYOUT: Layout`; `export const saveLayout = (layout: Layout) => invoke<null>("save_layout", { layout })`

- [ ] **Step 1: 실패하는 테스트 작성** (`settings.rs` tests)
  - `defaults_match_spec`에 추가: `s.window == WindowSettings{monitor: None, width: 1536.0, height: 1000.0}`, `s.layout.columns == vec![1.0,1.2,1.2]`, `s.layout.rows == vec![vec![1.0,1.0];3]`, `s.rule_image_max_px == 4000`
  - `old_file_without_phase3_fields_gets_defaults`: `{"version":1,"opacity":0.7}` → window·layout·ruleImageMaxPx 기본값
  - `json_uses_camel_case`에 `ruleImageMaxPx` 키 확인
  - `sanitize_fixes_bad_window_layout_and_max_px`: `window.width 0.0`, `layout.columns [1.0,-1.0,1.0]`, `rows [[1.0,1.0]]`, `rule_image_max_px 0` → 셋 다 기본값, `notes.len() == 3` (window·layout·maxPx 각 한 줄; window는 width 또는 height가 400×300 미만이거나 유한하지 않으면 width·height만 기본값, monitor는 유지)
  - `save_layout_to_rejects_invalid_and_persists_valid` (tempdir): 잘못된 값 → `Err("칸 비율 값이 올바르지 않습니다")`, 파일 없음; 올바른 값 → `load(dir)`로 다시 읽은 layout이 같다
- [ ] **Step 2: 실패 확인** — `cargo test --manifest-path src-tauri/Cargo.toml --lib settings::` → 컴파일 오류(타입 없음)
- [ ] **Step 3: 구현** — 위 Interfaces대로. `sanitize`에 세 검사 추가. `save_layout`은 `app.path().app_data_dir()`로 `save_layout_to` 호출. `lib.rs` `generate_handler!`에 `settings::save_layout`.
- [ ] **Step 4: 통과 확인** — `cargo test --manifest-path src-tauri/Cargo.toml --lib` 전부 통과. TS 타입 추가 후 `npx tsc --noEmit` 통과, `npm test` 통과.
- [ ] **Step 5: Commit** — `feat(settings): window placement, section layout and rule image size limit`

---

### Task 3: Rust — 규칙 이미지 등록·교체·삭제 (FR-3.2, 3.3)

**Files:**
- Modify: `src-tauri/src/data.rs`, `src-tauri/src/lib.rs`
- Create: `src-tauri/src/rule_images.rs`

**Interfaces:**
- Consumes: `DataStore::{read, update}`, `new_id()`, `not_found()`, `SettingsState`(rule_image_max_px)
- Produces:
  - `data.rs`: `pub struct RuleImage { pub id: String, pub file_name: String }`(camelCase), `AppData.rule_images: Vec<RuleImage>` (기본 빈 배열)
  - `rule_images.rs`:
    - `#[derive(Serialize)] #[serde(rename_all="camelCase")] pub struct RuleImageView { pub id: String, pub path: String, pub missing: bool }` — path는 복사본 절대 경로
    - `pub fn images_dir(app_data_dir: &Path) -> PathBuf` → `app_data_dir.join("images")`
    - `pub fn check_image(src: &Path, max_px: u32) -> Result<String, String>` — 소문자 확장자 반환
    - `pub fn to_views(list: &[RuleImage], dir: &Path) -> Vec<RuleImageView>`
    - 내부: `add_to(store, dir, src, max_px)`, `replace_in(store, dir, id, src, max_px)`, `delete_from(store, dir, id)` → 모두 `Result<Vec<RuleImageView>, String>`
    - 명령(`async`): `get_rule_images(app, store)`, `add_rule_image(app, store, settings, source_path: String)`, `replace_rule_image(app, store, settings, id: String, source_path: String)`, `delete_rule_image(app, store, id: String)` — 프론트 인자 이름은 `sourcePath`, `id`

**오류 문구 (정확히):**
- 확장자: `지원하지 않는 형식입니다. png, jpg, webp, gif만 등록할 수 있습니다.`
- 없음: `파일을 찾을 수 없습니다: {src}`
- 해석 실패: `이미지 파일이 아니거나 읽을 수 없습니다: {src}`
- 너무 큼: `이미지가 너무 큽니다 ({w}×{h}). 가로·세로 {max}px 이하로 줄여서 다시 등록하세요.`
- 복사 실패: `이미지를 복사하지 못했습니다: {e}`

**순서 규칙:** 등록 = 검사 → `create_dir_all` → 새 이름으로 복사 → `update`(push) → 실패 시 복사본 삭제. 교체 = 검사 → 복사 → `update`(같은 위치의 file_name 교체, 옛 이름 기억; ID 없으면 `not_found`) → 실패 시 새 복사본 삭제, 성공 시 옛 파일 삭제(오류 무시). 삭제 = `update`(remove) → 파일 삭제(오류 무시).

- [ ] **Step 1: 실패하는 테스트 작성** (테스트 이미지는 헬퍼 `fn png(w: u32, h: u32) -> Vec<u8>`: PNG 시그니처 + IHDR 길이 13 + `IHDR` + 가로·세로 big-endian + `[8,6,0,0,0]` + CRC 4바이트 0. `imagesize`가 CRC를 검사하면 올바른 CRC로 바꾸고 Ruling 기록)
  - `missing_rule_images_section_loads_as_empty` (data.rs): `{"version":1,"todos":[]}` → `rule_images.is_empty()`
  - `check_accepts_uppercase_extension_and_returns_lowercase`: `A.PNG`(png(10,10)) → `Ok("png")`
  - `check_rejects_unsupported_missing_fake_and_too_large`: `a.bmp` → 확장자 문구, 없는 `b.png` → 없음 문구, 텍스트를 담은 `c.png` → 해석 실패 문구, `png(5000,3000)` + max 4000 → `"이미지가 너무 큽니다 (5000×3000). 가로·세로 4000px 이하로 줄여서 다시 등록하세요."`, `png(4000,4000)` → Ok
  - `add_copies_and_survives_source_deletion`: 등록 → 결과 1개, `path`가 `images\`안, 확장자 `.png`, `missing == false`; 원본 삭제 후 `to_views` 여전히 `missing == false`
  - `replace_keeps_position_uses_new_file_and_removes_old`: 2개 등록 → 첫째 교체 → 순서·ID 그대로, 첫째 path가 바뀜, 옛 파일 없음
  - `replace_save_failure_keeps_old_and_removes_new_copy`: 등록 후 `data.json` 자리를 폴더로 바꿔 저장 실패 유도 → `Err` 시작이 `저장하지 못했습니다`, `images\` 파일 수 1(옛 것만), 목록의 file_name 그대로
  - `delete_removes_entry_and_file`, `unknown_id_is_not_found`(교체·삭제 → `"항목을 찾을 수 없습니다"`)
  - `missing_copy_is_flagged`: 등록 후 복사본 삭제 → `to_views` `missing == true`
- [ ] **Step 2: 실패 확인** — `cargo test --manifest-path src-tauri/Cargo.toml --lib rule_images::` → 컴파일 오류
- [ ] **Step 3: 구현** — 위 Interfaces·순서 규칙대로. `imagesize::size(path)`로 크기. 명령은 `app.path().app_data_dir()`에서 `images_dir`. `lib.rs`에 `mod rule_images;`와 명령 4개 등록.
- [ ] **Step 4: 통과 확인** — `cargo test --manifest-path src-tauri/Cargo.toml --lib` 전부 통과, 경고 0
- [ ] **Step 5: Commit** — `feat(rule-images): register, replace and delete copied rule images (FR-3.2, 3.3)`

---

### Task 4: 프론트 — Rule 섹션과 크게 보기 (FR-3.1)

**Files:**
- Create: `src/api/ruleImages.ts`, `src/widget/sections/RuleImageSection.tsx`, `src/widget/sections/RuleImageSection.test.tsx`
- Modify: `src/widget/sections/sections.css`, `src/widget/WidgetLayout.tsx`(`BODIES`에 `"개인 Rule": RuleImageSection`), `src/widget/WidgetLayout.test.tsx`(`get_rule_images: []`, core mock에 `convertFileSrc`)

**Interfaces:**
- Consumes: Task 3 명령 이름·인자, `RuleImageView`
- Produces (`src/api/ruleImages.ts`): `interface RuleImageView { id: string; path: string; missing: boolean }`, `getRuleImages()`, `addRuleImage(sourcePath)`, `replaceRuleImage(id, sourcePath)`, `deleteRuleImage(id)` (모두 `Promise<RuleImageView[]>`), `pickImage(): Promise<string | null>` (dialog `open`, 필터 `{ name: "이미지", extensions: ["png","jpg","jpeg","webp","gif"] }`), `imageSrc(path) = convertFileSrc(path)`

**화면 규칙:** 추가 버튼 이름 `+ 이미지`. 비었을 때 문구 `규칙 이미지를 추가하세요`. 이미지 `alt="규칙 이미지 {n}"`(1부터), 칸 폭에 맞춤·비율 유지(`width:100%; height:auto`). 항목마다 버튼 `교체`, `aria-label="삭제"`인 ✕(hover 때 보임 — 다른 섹션과 같은 클래스 사용). `missing`이거나 `<img onError>`면 이미지 대신 `⚠ 이미지 파일이 없습니다`. 오류는 섹션 안 표시(ShortcutSection의 `run` 패턴). 이미지 클릭 → `role="dialog" aria-label="크게 보기"`인 `position: fixed; inset: 0` 오버레이, 이미지는 `max-width/max-height: 100%; object-fit: contain`(원본보다 키우지 않음), 오버레이 클릭 또는 Esc로 닫힘.

- [ ] **Step 1: 실패하는 테스트 작성** (`vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(), convertFileSrc: (p: string) => "asset://" + p }))`, dialog mock)
  - `빈 목록이면 안내 문구`
  - `이미지가 순서대로 asset 주소로 보인다` (alt 1·2, src `asset://...`)
  - `missing 항목은 ⚠ 문구를 보이고 교체·삭제 버튼은 있다`
  - `추가: 고른 파일로 add_rule_image를 부르고 목록을 다시 그린다` / `선택 취소면 아무것도 부르지 않는다`
  - `교체는 그 항목 id와 고른 경로로 replace_rule_image`
  - `삭제는 delete_rule_image(id)`
  - `명령 오류는 섹션 안에 보인다` (예: add가 `Error("이미지가 너무 큽니다 ...")`)
  - `이미지 클릭 → 크게 보기, Esc로 닫힘, 오버레이 클릭으로 닫힘`
- [ ] **Step 2: 실패 확인** — `npx vitest run src/widget/sections/RuleImageSection.test.tsx` → 모듈 없음
- [ ] **Step 3: 구현** — 위 Interfaces·화면 규칙대로.
- [ ] **Step 4: 통과 확인** — `npm test` 전부 통과, `npx tsc --noEmit` 통과
- [ ] **Step 5: Commit** — `feat(rule-images): rule image section with replace, delete and enlarged view (FR-3.1)`

---

### Task 5: 창 배치 — 지정 모니터 가운데, 크기 적용

**Files:**
- Modify: `src-tauri/src/placement.rs`, `src-tauri/src/lib.rs`(`place_and_show`)

**Interfaces:**
- Consumes: `Settings.window`
- Produces:
  - `pub struct MonitorInfo { pub name: Option<String>, pub work_area: Rect, pub primary: bool }` (work_area는 논리 좌표)
  - `pub fn pick_monitor(list: &[MonitorInfo], wanted: Option<&str>) -> Option<usize>` — 이름이 같은 것 → 없으면 `primary` → 없으면 0 → 빈 목록이면 None
  - `pub fn centered(work_area: Rect, size: (f64, f64)) -> Rect` — 크기를 작업 영역으로 줄인 뒤 가운데
  - `default_position`, `DEFAULT_SIZE`, `MARGIN`와 그 테스트는 삭제

- [ ] **Step 1: 실패하는 테스트 작성**
  - `picks_named_monitor`: `[primary DISPLAY1, DISPLAY2]`, wanted `"\\\\.\\DISPLAY2"` → 1
  - `falls_back_to_primary_when_name_missing_or_none`: wanted `"\\\\.\\DISPLAY9"` → primary 인덱스, `None` → primary
  - `empty_list_is_none`
  - `centers_in_work_area_with_offset`: 작업 영역 `x -1920, y 0, 1920×1032`, 크기 1536×1000 → `Rect{x: -1920+192, y: 16, w: 1536, h: 1000}`
  - `shrinks_to_work_area_when_too_big`: 1024×728에 1536×1000 → `Rect{x:0,y:0,w:1024,h:728}`
- [ ] **Step 2: 실패 확인** — `cargo test --manifest-path src-tauri/Cargo.toml --lib placement::`
- [ ] **Step 3: 구현** — 순수 함수 2개. `place_and_show`: `available_monitors()` + `primary_monitor()`(이름 비교로 primary 표시)를 `MonitorInfo`로 바꿔(물리 → `scale_factor`로 논리) `pick_monitor` → `centered` → `set_size(LogicalSize)` → `set_position(LogicalPosition)` → `show`. 원하는 모니터를 못 찾았으면 `startup_log::problem`에 `모니터 {wanted}를 찾지 못해 주 모니터에 띄웁니다 (연결된 모니터: {names})` 기록. 모니터가 하나도 없으면 지금처럼 (0,0).
- [ ] **Step 4: 통과 확인** — `cargo test ... --lib` 통과. `npm run tauri dev`(설치본 끈 상태, settings.json 백업)로 주 모니터 가운데 1536×1000 확인 → settings.json에 `"window": {"monitor": "\\\\.\\DISPLAY2", ...}`(Python `json.dump`로) 적고 다시 실행 → DISPLAY2 가운데 확인 → 백업 복원, dev 프로세스 정리.
- [ ] **Step 5: Commit** — `feat(window): place widget centered on the configured monitor with configured size`

---

### Task 6: 칸 경계 끌기와 저장

**Files:**
- Create: `src/widget/split.ts`, `src/widget/split.test.ts`
- Modify: `src/widget/WidgetLayout.tsx`, `src/widget/WidgetLayout.css`, `src/widget/WidgetLayout.test.tsx`, `src/App.tsx`

**Interfaces:**
- Consumes: `Layout`, `DEFAULT_LAYOUT`, `saveLayout` (Task 2)
- Produces:
  - `split.ts`: `export function resizePair(pair: [number, number], deltaPx: number, pairPx: number, minPx: number): [number, number]` — 두 칸(비율 a,b, 둘이 합쳐 pairPx 픽셀)의 경계를 deltaPx만큼 옮긴 새 비율. 합 a+b 유지, 어느 칸도 minPx보다 작아지지 않음(pairPx < 2·minPx면 원래 값 그대로)
  - `WidgetLayout` props: `{ opacity: number; layout: Layout }`. `App`은 `getSettings()`의 `layout`을 넘기고, 실패 시 `DEFAULT_LAYOUT`.

**화면 규칙:** `grid-template-columns`를 `${c}fr` 3개로, 열마다 `grid-template-rows`를 `${r}fr` 2개로. 손잡이 5개: 열 경계 `data-testid="split-col-1"`, `"split-col-2"`(widget 기준 절대 위치, 폭 6px, `cursor: col-resize`), 열 안 위·아래 경계 `"split-row-1"`~`"split-row-3"`(`cursor: row-resize`), 모두 `role="separator"`. pointerdown에서 `setPointerCapture`, pointermove마다 `resizePair`로 로컬 상태만 갱신, **pointerup에서 `saveLayout` 1회**(실패는 `console.error`, 화면 값 유지). 최소 폭 160, 최소 높이 80.

- [ ] **Step 1: 실패하는 테스트 작성**
  - `split.test.ts`: `resizePair([1,1], 100, 1000, 160)` → `[1.2, 0.8]`; 큰 delta `900` → 오른쪽이 정확히 160px(`[1.68, 0.32]`); 음수 방향도 대칭; 합 보존; `pairPx 300, min 160` → 원래 값
  - `WidgetLayout.test.tsx`: 기존 테스트에 `layout={DEFAULT_LAYOUT}` 추가; `layout 비율이 grid 값에 반영된다`(`grid-template-columns`가 `1fr 1.2fr 1.2fr`); `경계를 끌고 놓으면 save_layout이 한 번 불린다`(widget 폭을 `getBoundingClientRect` mock으로 1536 지정 → `split-col-1`에 pointerDown/Move/Up → `invoke`가 `"save_layout"`으로 1회, 인자 columns[0] > 1)
- [ ] **Step 2: 실패 확인** — `npx vitest run src/widget`
- [ ] **Step 3: 구현** — 위 Interfaces·화면 규칙대로.
- [ ] **Step 4: 통과 확인** — `npm test`, `npx tsc --noEmit` 통과
- [ ] **Step 5: Commit** — `feat(layout): drag section borders to resize and save the layout`

---

### Task 7: 실제 앱 점검·실측·문서

**Files:**
- Create: `docs/notes/phase3-checks.md`
- Modify: `CLAUDE.md`(현황·코드 구조 3단계 기준), `docs/notes/phase3-handoff.md`(상태만)

- [ ] **Step 1: 전체 테스트** — `cargo test --manifest-path src-tauri/Cargo.toml --lib`, `npm test`, `npx tsc --noEmit` 모두 통과, 빌드 경고 0
- [ ] **Step 2: 사용자 확인 후** `npm run tauri build` → 설치(`/S`). 설치 전 실데이터 백업(`images\` 포함).
- [ ] **Step 3: 사용자 PC 설정** — settings.json에 `window.monitor = "\\.\DISPLAY2"`(Python `json.dump`) → 실행
- [ ] **Step 4: 수동 점검표** (`phase3-checks.md`에 결과 표로) — DISPLAY2 가운데 1536×1000 / 사용자 인포그래픽 등록(명령 직접 호출로 경로 전달) → 칸에 표시·스크롤 / 크게 보기에서 글씨 읽힘(사용자 눈으로 확인) / 교체·삭제 / 원본 삭제 후 표시 유지 / 복사본 삭제 후 ⚠ / 4000px 초과 거절 / 경계 끌기 후 재시작해도 유지 / `images\` 밖 파일 asset 요청 거절 / 모니터 이름 재부팅 후 유지 여부(사용자 협조, 못 하면 "미확인"으로 기록)
- [ ] **Step 5: 실측** — 인포그래픽 2장 + 크게 보기 연 상태와 닫은 상태에서 `scripts/measure-memory.ps1` → Private 합계 ≤ 200MB, 유휴 CPU ≈ 0%
- [ ] **Step 6: 정리** — 점검용 데이터 복원 여부 사용자에게 확인(실제로 쓸 이미지는 남길 수 있음), Ruling 목록·미룬 항목을 `phase3-checks.md`에, CLAUDE.md 갱신
- [ ] **Step 7: Commit** — `docs: phase 3 checks, measurements and code map`

이후(계획 밖, 인계 문서 6장): 가장 강한 모델 서브에이전트로 전체 브랜치 리뷰 → Important 수정(테스트 먼저) → push·PR(사용자 확인).
