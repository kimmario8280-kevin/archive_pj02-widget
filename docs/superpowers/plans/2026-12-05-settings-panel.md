# 설정 패널 (⚙ · 위치 · 크기 · 맨 앞 단축키) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> **이 프로젝트 규칙:** executing-plans(inline)로 진행, **Task 하나 끝날 때마다 멈추고 사용자 확인.** 새 의존성 다운로드·push·PR은 실행 전에 확인.

**Goal:** 위젯 오른쪽 위 ⚙로 여는 패널에서 모니터·자리·크기를 골라 즉시 적용·저장하고, 전역 단축키(기본 `Ctrl+Alt+W`)로 위젯을 맨 앞 ↔ 바닥 전환한다.

**Architecture:** 상태의 주인은 Rust. 배치 계산은 `placement.rs` 순수 함수(`plan_window`), 창 조작은 새 `window_place.rs`가 시작 시·`apply_window` 명령에서 함께 쓴다. 단축키는 `tauri-plugin-global-shortcut`을 Rust에서만 등록(`hotkey.rs`), 누르면 `tray::toggle_front`. 설정 저장은 `save_layout_to`를 일반화한 "최상위 키 하나만 교체" 함수. 프론트는 위젯 안 오버레이 패널.

**Tech Stack:** Tauri 2, Rust, `tauri-plugin-global-shortcut` 2 (새로), React 19 + TS + Vitest.

**Spec:** [docs/superpowers/specs/2026-12-05-settings-panel-design.md](../specs/2026-12-05-settings-panel-design.md)

## Global Constraints

- 브랜치 `settings-panel` (upstream 없음). push·PR은 사용자 확인 후.
- 새 의존성은 `tauri-plugin-global-shortcut = "2"` 하나뿐, **Task 3에서 다운로드 전 사용자 확인**. npm 패키지는 추가하지 않는다(단축키는 Rust에서만).
- capability(`src-tauri/capabilities/*.json`)는 바꾸지 않는다.
- 설정 저장은 항상 "파일을 다시 읽어 바꾼 최상위 키만 교체, 읽기·파싱 실패면 거절, 메모리 값은 저장 성공 시에만 변경".
- 창 최소 크기 400×300(기존 `MIN_WINDOW`), 모서리 여백 16 논리 px(상수 `EDGE_MARGIN`).
- 단축키 기본 `"Ctrl+Alt+W"`, `null`이면 끔. 형식: `Ctrl+Alt+Shift+<키>` 순서 고정, 키는 `A`–`Z`, `0`–`9`, `F1`–`F12`.
- 단축키 규칙: Ctrl 또는 Alt 필수, Win 키 금지, 거절 목록 `Ctrl+C/V/X/Z/A/S`(수식키가 정확히 Ctrl 하나일 때).
- 화면 문구는 한국어, 친근한 존댓말(“…해요”). 예: "이미 다른 프로그램이 쓰는 조합이에요".
- 메모리 NFR-1: Private 합계 200MB 이하 목표 (Task 6에서 패널 열기 전·후 실측).
- dev 실행·Claude 셸 실행은 AppData 가상 폴더를 쓴다 → 실제 PC 동작은 사용자가 설치 파일을 직접 실행해 확인.

## Review Focus

1. `settings.json`을 손으로 고쳐 `anchor`·`hotkey`에 엉터리 값이 들어가도 앱이 뜨고(파일 전체를 손상으로 보지 않음) 기본값 + `startup.log` 설명 → Task 1 테스트 `unknown_anchor_and_bad_hotkey_fall_back`.
2. 위젯 크기가 모니터보다 크거나, 작업 영역이 여백을 둘 만큼 크지 않아도 창이 작업 영역 밖으로 안 나감 → Task 2 테스트 `anchored_never_leaves_work_area`.
3. 설정 패널에서 저장해도 손으로 고친 다른 칸(`logDir` 등)이 남음 → Task 1 테스트 `save_key_to_keeps_other_fields_edited_on_disk`.
4. 키를 녹음하는 동안 지금 단축키를 누르면 위젯이 바닥으로 내려가 버림 → 녹음 동안 전역 단축키 일시 해제(Task 3 `set_hotkey_recording`), Task 5 테스트 `recording_suspends_and_resumes_hotkey`.
5. 한글 입력 상태에서 키를 누르면 `e.key`가 `ㅈ` → `e.code` 기준 변환, Task 4 테스트 `uses_code_not_key_for_korean_ime`.

---

## File Structure

| 파일 | 책임 |
|---|---|
| `src-tauri/src/settings.rs` (수정) | `Anchor`, `WindowSettings.anchor`, `Settings.hotkey`, sanitize, `save_key_to` 일반화 |
| `src-tauri/src/hotkey_rules.rs` (새) | 단축키 문자열 정규화·검사 (순수, 플러그인 무관) |
| `src-tauri/src/placement.rs` (수정) | `anchored`, `plan_window` 순수 함수 (`centered` 대체) |
| `src-tauri/src/window_place.rs` (새) | 모니터 정보 수집, 창 이동, `list_monitors`·`apply_window` 명령 |
| `src-tauri/src/hotkey.rs` (새) | 플러그인 등록·교체·일시 해제, 상태, 명령 3개 |
| `src-tauri/src/tray.rs` (수정) | 맨 앞 상태 기억, `toggle_front` |
| `src-tauri/src/lib.rs` (수정) | `place_and_show` → `window_place`, 플러그인·명령 등록 |
| `src/api/settings.ts` (수정) | 새 타입·명령 래퍼 |
| `src/widget/settings/hotkey.ts` (+test, 새) | 키 이벤트 → 조합 문자열, 규칙 검사 |
| `src/widget/settings/SettingsPanel.tsx` / `.css` / `.test.tsx` (새) | 패널 UI |
| `src/widget/WidgetLayout.tsx` / `.css` / `.test.tsx` (수정) | ⚙ 버튼, 패널 열기 |

---

### Task 1: 설정 모델 (anchor·hotkey) + 키 하나 저장 일반화

**Files:**
- Create: `src-tauri/src/hotkey_rules.rs`
- Modify: `src-tauri/src/settings.rs`, `src-tauri/src/lib.rs` (`mod hotkey_rules;`만)
- Test: 각 파일의 `#[cfg(test)] mod tests`

**Interfaces:**
- Produces:
  - `settings::Anchor` — `enum { Center, TopLeft, TopRight, BottomLeft, BottomRight, Unknown }`, serde camelCase(`"center"`, `"topLeft"` …), `Unknown`은 `#[serde(other)]`(모르는 문자열이 파일 전체를 깨지 않게), `Default = Center`.
  - `WindowSettings { monitor: Option<String>, anchor: Anchor, width: f64, height: f64 }`
  - `Settings.hotkey: Option<String>` — 기본 `Some("Ctrl+Alt+W")`, JSON `null` = 끔.
  - `hotkey_rules::normalize(s: &str) -> Result<String, String>` — 대소문자·공백 무시하고 `Ctrl+Alt+Shift+<키>` 순서로 정규화. 오류 문자열은 화면에 그대로 보일 한국어.
  - `settings::save_key_to<T: Serialize + Clone>(state: &SettingsState, app_data_dir: &Path, key: &str, value: &T, what: &str, set: impl FnOnce(&mut Settings, T)) -> Result<(), String>` — `what`은 오류 문구용("칸 크기", "위치", "단축키").
  - `save_layout_to`는 검사 후 `save_key_to(.., "layout", ..)`를 부르는 얇은 함수로 남긴다(기존 테스트 그대로 통과).

- [ ] **Step 1: 실패하는 테스트 작성**

`hotkey_rules.rs`:
```rust
#[test]
fn normalizes_order_and_case() {
    assert_eq!(normalize("alt+ctrl+w").unwrap(), "Ctrl+Alt+W");
    assert_eq!(normalize(" Shift + Ctrl + f5 ").unwrap(), "Ctrl+Shift+F5");
    assert_eq!(normalize("Ctrl+Alt+1").unwrap(), "Ctrl+Alt+1");
}
#[test]
fn rejects_disallowed_combos() {
    for bad in ["W", "Shift+A", "Win+Ctrl+W", "Ctrl+C", "ctrl+v", "Ctrl+X", "Ctrl+Z", "Ctrl+A", "Ctrl+S",
                "Ctrl+Alt", "Ctrl+Alt+W+Q", "Ctrl+Alt+Space", "Ctrl+Alt+F13", ""] {
        assert!(normalize(bad).is_err(), "{bad} should be rejected");
    }
    // 거절 목록은 Ctrl 하나일 때만
    assert_eq!(normalize("Ctrl+Alt+C").unwrap(), "Ctrl+Alt+C");
}
```
`settings.rs`:
```rust
#[test]
fn defaults_include_center_anchor_and_hotkey() {
    let s = Settings::default();
    assert_eq!(s.window.anchor, Anchor::Center);
    assert_eq!(s.hotkey.as_deref(), Some("Ctrl+Alt+W"));
}
#[test]
fn old_file_without_anchor_or_hotkey_gets_defaults_and_null_means_off() {
    let s: Settings = serde_json::from_str(r#"{"window":{"monitor":null,"width":1536,"height":1000}}"#).unwrap();
    assert_eq!(s.window.anchor, Anchor::Center);
    assert_eq!(s.hotkey.as_deref(), Some("Ctrl+Alt+W"));
    let off: Settings = serde_json::from_str(r#"{"hotkey":null}"#).unwrap();
    assert_eq!(off.hotkey, None);
}
#[test]
fn unknown_anchor_and_bad_hotkey_fall_back() {
    let s: Settings = serde_json::from_str(r#"{"window":{"anchor":"middle"},"hotkey":"Shift+A"}"#).unwrap();
    let (fixed, notes) = s.sanitize();
    assert_eq!(fixed.window.anchor, Anchor::Center);
    assert_eq!(fixed.hotkey.as_deref(), Some("Ctrl+Alt+W"));
    assert_eq!(notes.len(), 2);
}
#[test]
fn sanitize_normalizes_valid_hotkey() {
    let s = Settings { hotkey: Some("alt+ctrl+k".into()), ..Settings::default() };
    assert_eq!(s.sanitize().0.hotkey.as_deref(), Some("Ctrl+Alt+K"));
}
#[test]
fn save_key_to_keeps_other_fields_edited_on_disk() {
    // 파일의 logDir를 손으로 바꾼 뒤 window만 저장 → logDir 유지, window 바뀜, 메모리도 바뀜
    // (save_layout_to_keeps_other_fields_edited_on_disk와 같은 준비 방식)
}
#[test]
fn save_key_to_refuses_corrupt_file_and_keeps_memory() {
    // 파일 내용 "{bad" → Err, 메모리 hotkey 그대로
}
```
(마지막 두 테스트 본문은 기존 `save_layout_to_*` 테스트의 준비 코드를 따라 쓴다. 단언: 위 주석 그대로.)

- [ ] **Step 2: 실패 확인**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib settings:: hotkey_rules::`
Expected: 컴파일 오류(`Anchor`, `hotkey`, `normalize`, `save_key_to` 없음)

- [ ] **Step 3: 구현**

`normalize`: `+`로 나눠 trim·대문자화, 수식키 `CTRL|CONTROL`, `ALT`, `SHIFT`, `WIN|META|SUPER`(→ 거절 "Win 키 조합은 쓸 수 없어요") 모으고, 일반 키는 정확히 1개. 오류 문구 예: "Ctrl이나 Alt를 함께 눌러 주세요", "자주 쓰는 편집 단축키라 쓸 수 없어요", "쓸 수 없는 키예요 (A–Z, 0–9, F1–F12)". `sanitize`: `Anchor::Unknown` → Center + 설명, `hotkey` Some이면 `normalize` 결과로 교체·실패면 기본값 + 설명. `save_key_to`는 기존 `save_layout_to`의 읽기·거절·원자적 저장 본문을 옮긴 것.

- [ ] **Step 4: 통과 확인**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --lib`
Expected: 전체 PASS (기존 `save_layout_to_*` 포함)

- [ ] **Step 5: 프론트 타입 맞추기**

`src/api/settings.ts`: `export type Anchor = "center" | "topLeft" | "topRight" | "bottomLeft" | "bottomRight";`, `WindowSettings.anchor: Anchor`, `Settings.hotkey: string | null`. Run: `npx tsc --noEmit` → 오류 없음, `npm test` → PASS.

- [ ] **Step 6: 커밋**

```bash
git add src-tauri/src/settings.rs src-tauri/src/hotkey_rules.rs src-tauri/src/lib.rs src/api/settings.ts
git commit -m "feat(settings): window anchor, hotkey setting and single-key save"
```
**→ 멈추고 사용자 확인**

---

### Task 2: 자리 계산 + 창 이동 명령 (`list_monitors`, `apply_window`)

**Files:**
- Modify: `src-tauri/src/placement.rs`, `src-tauri/src/lib.rs`
- Create: `src-tauri/src/window_place.rs`

**Interfaces:**
- Consumes: `settings::{Anchor, WindowSettings, save_key_to, SettingsState}`, `startup_log::problem`.
- Produces:
  - `placement::EDGE_MARGIN: f64 = 16.0`
  - `placement::anchored(work_area: Rect, size: (f64, f64), anchor: Anchor, margin: f64) -> Rect` — 크기를 작업 영역 안으로 줄이고, 여백은 `min(margin, 남는 공간/2)`로 줄여 항상 작업 영역 안. `Unknown`은 `Center`처럼.
  - `placement::Plan { index: usize, rect: Rect, shrunk: bool, monitor_missing: bool }`
  - `placement::plan_window(list: &[MonitorInfo], w: &WindowSettings) -> Option<Plan>` — `pick_monitor` + `anchored(.., EDGE_MARGIN)`. `monitor_missing` = 이름이 있는데 목록에 없음. `shrunk` = 요청 크기보다 작아짐.
  - `centered` 삭제(호출처 `lib.rs`뿐).
  - `window_place::place(app: &AppHandle, w: &WindowSettings) -> Option<Plan>` — 모니터 수집(기존 `place_and_show` 코드), 대상 모니터 배율로 물리 좌표 이동·크기 변경. 실패/모니터 없음은 None.
  - 명령 `list_monitors() -> Vec<MonitorView>`; `MonitorView { name: Option<String>, primary: bool, width: f64, height: f64 }` (camelCase, 작업 영역 논리 px).
  - 명령 `apply_window(window: WindowSettings) -> Result<ApplyResult, String>`; `ApplyResult { width: f64, height: f64, shrunk: bool, monitorMissing: bool, saveError: Option<String> }`. 크기가 숫자 아님·400×300 미만이면 `Err("크기는 400×300 이상이어야 해요")` (창 안 움직임). 이동 후 `save_key_to(.., "window", ..)` — **저장하는 값은 사용자가 고른 값 그대로**(monitor 이름 유지, 크기는 줄인 실제 값), 저장 실패는 `saveError`에 담아 Ok.
  - `lib.rs` `place_and_show`는 `window_place::place` + 모니터 없을 때 `startup.log`(기존 문구) + `show()`.

- [ ] **Step 1: 실패하는 테스트 작성** (`placement.rs`)

```rust
const WA: Rect = Rect { x: -1920.0, y: 0.0, width: 1920.0, height: 1032.0 };
#[test]
fn anchors_with_margin() {
    let s = (1536.0, 1000.0);
    assert_eq!(anchored(WA, s, Anchor::Center, 16.0), Rect { x: -1920.0 + 192.0, y: 16.0, width: 1536.0, height: 1000.0 });
    assert_eq!(anchored(WA, (800.0, 600.0), Anchor::TopLeft, 16.0), Rect { x: -1904.0, y: 16.0, width: 800.0, height: 600.0 });
    assert_eq!(anchored(WA, (800.0, 600.0), Anchor::BottomRight, 16.0), Rect { x: -16.0 - 800.0, y: 1032.0 - 16.0 - 600.0, width: 800.0, height: 600.0 });
}
#[test]
fn anchored_never_leaves_work_area() {
    for a in [Anchor::Center, Anchor::TopLeft, Anchor::TopRight, Anchor::BottomLeft, Anchor::BottomRight, Anchor::Unknown] {
        for size in [(1536.0, 1000.0), (1910.0, 1030.0), (5000.0, 3000.0)] {
            let r = anchored(WA, size, a, 16.0);
            assert!(r.x >= WA.x && r.y >= WA.y && r.x + r.width <= WA.x + WA.width && r.y + r.height <= WA.y + WA.height, "{a:?} {size:?}");
        }
    }
}
#[test]
fn plan_reports_shrunk_and_missing_monitor() {
    let list = [mon(r"\\.\DISPLAY1", 0.0, true)];
    let w = WindowSettings { monitor: Some(r"\\.\DISPLAY2".into()), anchor: Anchor::TopRight, width: 3000.0, height: 800.0 };
    let p = plan_window(&list, &w).unwrap();
    assert_eq!((p.index, p.shrunk, p.monitor_missing), (0, true, true));
    assert_eq!(p.rect.width, 1920.0);
}
```
기존 `centers_in_work_area_with_offset`는 `anchored(.., Anchor::Center, 16.0)`으로 바꾼다(값 그대로).

- [ ] **Step 2: 실패 확인** — `cargo test --manifest-path src-tauri/Cargo.toml --lib placement::` → 컴파일 오류.
- [ ] **Step 3: `anchored`·`plan_window` 구현** → 같은 명령 PASS.
- [ ] **Step 4: `window_place.rs` 작성, `lib.rs` 연결** — `mod window_place;`, `generate_handler!`에 `window_place::list_monitors, window_place::apply_window`. `place_and_show`가 `window_place::place` 사용.
- [ ] **Step 5: 전체 확인** — `cargo test --manifest-path src-tauri/Cargo.toml --lib` PASS, `cargo build --manifest-path src-tauri/Cargo.toml` 경고 없음.
- [ ] **Step 6: 프론트 래퍼** — `src/api/settings.ts`에 `MonitorView`, `ApplyResult` 타입, `listMonitors()`, `applyWindow(window: WindowSettings)`(`invoke("apply_window", { window })`). `npx tsc --noEmit` 통과.
- [ ] **Step 7: dev 수동 확인** — `npm run tauri dev`, 개발자 도구 콘솔 대신 다음 Task의 패널이 없으므로 **시작 위치가 이전과 같은지(주 모니터 가운데)만** 본다. 끝나면 `desktop-widget.exe`·Vite `node.exe` 남지 않았는지 확인.
- [ ] **Step 8: 커밋**
```bash
git add src-tauri/src/placement.rs src-tauri/src/window_place.rs src-tauri/src/lib.rs src/api/settings.ts
git commit -m "feat(window): anchor placement and apply_window/list_monitors commands"
```
**→ 멈추고 사용자 확인**

---

### Task 3: 전역 단축키 (플러그인) + 맨 앞 전환

**Files:**
- Modify: `src-tauri/Cargo.toml`, `src-tauri/src/tray.rs`, `src-tauri/src/lib.rs`
- Create: `src-tauri/src/hotkey.rs`

**Interfaces:**
- Consumes: `hotkey_rules::normalize`, `settings::{save_key_to, SettingsState}`, `startup_log::problem`.
- Produces:
  - `tray::toggle_front(app: &AppHandle)` — 맨 앞이면 `send_to_bottom`, 아니면 `bring_to_front`. 상태는 `static FRONT: AtomicBool`을 `bring_to_front`가 true, `send_to_bottom`이 false로.
  - `hotkey::HotkeyState(Mutex<HotkeyStatus>)`; `HotkeyStatus { hotkey: Option<String>, registered: bool, error: Option<String> }` (camelCase, 프론트로 그대로).
  - `hotkey::plugin() -> TauriPlugin<Wry>` — `tauri_plugin_global_shortcut::Builder::new().with_handler(|app, _sc, ev| if ev.state() == ShortcutState::Pressed { tray::toggle_front(app) })`. 등록된 단축키는 항상 하나뿐이라 어떤 키인지 비교하지 않는다.
  - `hotkey::init(app: &AppHandle, data_dir: &Path)` — setup에서 설정의 키 등록, 실패면 `startup.log` + 상태 `error`.
  - 명령 `get_hotkey_status() -> HotkeyStatus`
  - 명령 `set_hotkey(hotkey: Option<String>) -> Result<HotkeyStatus, String>` — `None`: 해제 + `null` 저장. `Some`: `normalize` 실패면 그 문구로 Err. 새 키 등록 시도 → 실패면 옛 키 다시 등록 후 `Err("이미 다른 프로그램이 쓰는 조합이에요")` → 성공이면 옛 키 해제(다르면) + `save_key_to(.., "hotkey", ..)`; 저장 실패면 새 키 해제·옛 키 복구 후 Err.
  - 명령 `set_hotkey_recording(on: bool)` — `true`: 지금 키 일시 해제, `false`: 지금 설정 키 다시 등록(이미 등록돼 있으면 그대로). 상태는 바꾸지 않는다.
  - 문자열 → 플러그인: `normalize` 결과를 `str::parse::<tauri_plugin_global_shortcut::Shortcut>()`로.

- [ ] **Step 1: 의존성 확인 받기** — 사용자에게 "`tauri-plugin-global-shortcut = "2"` 다운로드" 확인. 승인 뒤 `Cargo.toml`의 `[target.'cfg(not(any(target_os = "android", target_os = "ios")))'.dependencies]`에 추가.
- [ ] **Step 2: 실패하는 테스트 작성** (`hotkey.rs`)
```rust
#[test]
fn every_allowed_combo_parses_as_plugin_shortcut() {
    for s in ["Ctrl+Alt+W", "Ctrl+Shift+F5", "Alt+1", "Ctrl+Alt+Shift+Z", "Ctrl+F12"] {
        let n = crate::hotkey_rules::normalize(s).unwrap();
        assert!(n.parse::<tauri_plugin_global_shortcut::Shortcut>().is_ok(), "{n}");
    }
}
```
- [ ] **Step 3: 실패 확인** — `cargo test --manifest-path src-tauri/Cargo.toml --lib hotkey::` → 컴파일 오류(모듈 없음). 파싱이 실패하는 형식이 있으면 `normalize` 출력 형식이 아니라 **변환 함수**를 `hotkey.rs`에 두어 맞춘다(설정 파일 형식은 Global Constraints 그대로).
- [ ] **Step 4: 구현** — `tray.rs`, `hotkey.rs`, `lib.rs`(`.plugin(hotkey::plugin())`, setup에서 `app.manage(HotkeyState(..))` 후 `hotkey::init`, `generate_handler!`에 3개 명령).
- [ ] **Step 5: 테스트·빌드** — `cargo test --manifest-path src-tauri/Cargo.toml --lib` PASS, `cargo build` 경고 없음.
- [ ] **Step 6: dev 수동 확인** — 다른 앱 창을 위젯 위에 띄우고 `Ctrl+Alt+W` → 위젯 맨 앞, 다시 → 바닥, 맨 앞에서 다른 곳 클릭 → 바닥 후 `Ctrl+Alt+W` 한 번에 다시 맨 앞(상태 꼬임 없음), 트레이 "보이기/숨기기"로 숨긴 뒤 누르면 보임. 끝나면 프로세스 정리.
- [ ] **Step 7: 프론트 래퍼** — `HotkeyStatus` 타입, `getHotkeyStatus()`, `setHotkey(hotkey: string | null)`, `setHotkeyRecording(on: boolean)`. `npx tsc --noEmit` 통과.
- [ ] **Step 8: 커밋**
```bash
git add src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/src/hotkey.rs src-tauri/src/tray.rs src-tauri/src/lib.rs src/api/settings.ts
git commit -m "feat(hotkey): global shortcut toggles widget front/bottom"
```
**→ 멈추고 사용자 확인**

---

### Task 4: 키 녹음 규칙 (프론트 순수 함수)

**Files:**
- Create: `src/widget/settings/hotkey.ts`, `src/widget/settings/hotkey.test.ts`

**Interfaces:**
- Produces:
  - `comboFromEvent(e: Pick<KeyboardEvent, "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">): { combo: string } | { error: string } | null` — 수식키만 눌린 상태(`code`가 Control/Alt/Shift/Meta 계열)는 `null`(아직 기다림). `code` 기준: `KeyA`→`A`, `Digit1`→`1`, `F1`~`F12` 그대로. 규칙·문구는 Rust `hotkey_rules`와 같게(Global Constraints).
  - `formatCombo(combo: string): string` — 화면 표시용 `"Ctrl + Alt + W"`.

- [ ] **Step 1: 실패하는 테스트**
```ts
const ev = (code: string, m: Partial<Record<"ctrlKey" | "altKey" | "shiftKey" | "metaKey", boolean>> = {}) =>
  ({ code, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...m });
test("builds ordered combo", () => {
  expect(comboFromEvent(ev("KeyW", { altKey: true, ctrlKey: true }))).toEqual({ combo: "Ctrl+Alt+W" });
  expect(comboFromEvent(ev("F5", { shiftKey: true, ctrlKey: true }))).toEqual({ combo: "Ctrl+Shift+F5" });
  expect(comboFromEvent(ev("Digit1", { altKey: true }))).toEqual({ combo: "Alt+1" });
});
test("uses_code_not_key_for_korean_ime", () => {
  expect(comboFromEvent({ ...ev("KeyW", { ctrlKey: true, altKey: true }), key: "ㅈ" } as never)).toEqual({ combo: "Ctrl+Alt+W" });
});
test("waits while only modifiers are down", () => {
  expect(comboFromEvent(ev("ControlLeft", { ctrlKey: true }))).toBeNull();
});
test("rejects disallowed combos", () => {
  for (const e of [ev("KeyA", { shiftKey: true }), ev("KeyW"), ev("KeyW", { metaKey: true, ctrlKey: true }),
                   ev("KeyC", { ctrlKey: true }), ev("Space", { ctrlKey: true, altKey: true }), ev("F13", { ctrlKey: true })])
    expect(comboFromEvent(e)).toHaveProperty("error");
  expect(comboFromEvent(ev("KeyC", { ctrlKey: true, altKey: true }))).toEqual({ combo: "Ctrl+Alt+C" });
});
test("formats for display", () => expect(formatCombo("Ctrl+Alt+W")).toBe("Ctrl + Alt + W"));
```
- [ ] **Step 2: 실패 확인** — `npx vitest run src/widget/settings/hotkey.test.ts` → 모듈 없음.
- [ ] **Step 3: 구현** → **Step 4:** 같은 명령 PASS, `npx tsc --noEmit` 통과.
- [ ] **Step 5: 커밋**
```bash
git add src/widget/settings/hotkey.ts src/widget/settings/hotkey.test.ts
git commit -m "feat(settings-ui): hotkey recording rules"
```
**→ 멈추고 사용자 확인**

---

### Task 5: 설정 패널 UI + ⚙ 버튼

**Files:**
- Create: `src/widget/settings/SettingsPanel.tsx`, `SettingsPanel.css`, `SettingsPanel.test.tsx`
- Modify: `src/widget/WidgetLayout.tsx`, `WidgetLayout.css`, `WidgetLayout.test.tsx`

**Interfaces:**
- Consumes: `getSettings`, `listMonitors`, `applyWindow`, `getHotkeyStatus`, `setHotkey`, `setHotkeyRecording` (Task 1–3), `comboFromEvent`, `formatCombo` (Task 4).
- Produces: `SettingsPanel({ onClose }: { onClose: () => void })`. `WidgetLayout`에 `<button className="widget-gear" aria-label="설정">⚙</button>`(z-index 20), 열리면 `<SettingsPanel>`(오버레이 `.settings-overlay` z-index 90 — 크게 보기 100보다 아래).

화면 규칙(스펙 3장): 열릴 때마다 세 명령을 다시 부른다. 모니터 `<select aria-label="모니터">` 첫 항목 `주 모니터 (자동) — 지금 DISPLAY1`(value `""` → `monitor: null`), 그다음 `DISPLAY1 (1920×1032)`(값은 원래 이름 `\\.\DISPLAY1`), 저장된 이름이 목록에 없으면 `DISPLAY2 (연결 안 됨 — 주 모니터에 표시 중)` 항목을 추가·선택. 자리 라디오 5개(`aria-label`: 가운데·왼쪽 위·오른쪽 위·왼쪽 아래·오른쪽 아래). 가로·세로 숫자 입력, [적용]. 결과 줄 문구:
- 성공: "적용했어요" / `shrunk`: "모니터에 맞게 줄였어요 (W×H)" + 입력칸을 실제 값으로 / `monitorMissing`: "DISPLAY2가 연결되면 그쪽으로 옮겨요" / `saveError`: "옮겼지만 저장하지 못했어요: …" / Err: 그 문구.
- 400×300 미만은 프론트에서 바로 "크기는 400×300 이상이어야 해요" (명령 안 부름).
단축키 영역: "지금: Ctrl + Alt + W" + `registered`면 "● 등록됨", 아니면 빨간 "● 등록 안 됨: <error>", `null`이면 "꺼짐". [바꾸기] → `setHotkeyRecording(true)` + "새 키를 누르세요 (Esc 취소)" → keydown: Esc면 취소(`setHotkeyRecording(false)`), `comboFromEvent` 오류면 문구 표시하고 계속 녹음, combo면 `setHotkey(combo)` → 결과 상태 표시, 실패면 문구 + `setHotkeyRecording(false)`. [끄기] → `setHotkey(null)`. 녹음 중 패널이 닫히면(언마운트) `setHotkeyRecording(false)`. 녹음 중이 아닐 때 Esc·[×]·배경 클릭 → `onClose`.

- [ ] **Step 1: 실패하는 테스트** (`SettingsPanel.test.tsx`, `mockInvoke` 사용; 기본 응답: `get_settings` = 기본 설정, `list_monitors` = `[{ name: "\\\\.\\DISPLAY1", primary: true, width: 1920, height: 1032 }, { name: "\\\\.\\DISPLAY2", primary: false, width: 1920, height: 1032 }]`, `get_hotkey_status` = `{ hotkey: "Ctrl+Alt+W", registered: true, error: null }`)
  - `shows_auto_primary_first_and_selected_when_monitor_null` — 첫 옵션 텍스트 "주 모니터 (자동) — 지금 DISPLAY1", 선택값 `""`.
  - `shows_missing_saved_monitor` — 설정 `monitor: "\\\\.\\DISPLAY3"` → "DISPLAY3 (연결 안 됨 — 주 모니터에 표시 중)" 선택됨.
  - `apply_sends_chosen_values` — DISPLAY2·오른쪽 위·1200×800 고르고 [적용] → `invoke("apply_window", { window: { monitor: "\\\\.\\DISPLAY2", anchor: "topRight", width: 1200, height: 800 } })`, "적용했어요" 보임.
  - `auto_primary_sends_null_monitor` — 기본 상태 [적용] → `monitor: null`.
  - `shows_shrunk_result_and_updates_inputs` — 응답 `{ width: 1920, height: 1032, shrunk: true, monitorMissing: false, saveError: null }` → "모니터에 맞게 줄였어요 (1920×1032)", 가로 입력값 1920.
  - `too_small_size_is_refused_without_calling` — 300×200 → 문구, `apply_window` 호출 0회.
  - `recording_suspends_and_resumes_hotkey` — [바꾸기] → `set_hotkey_recording {on:true}`; Esc → `{on:false}`, `set_hotkey` 0회.
  - `records_and_saves_new_hotkey` — [바꾸기] → keydown `code: "KeyK", ctrlKey, altKey` → `set_hotkey { hotkey: "Ctrl+Alt+K" }`, 응답 상태의 "Ctrl + Alt + K" 표시.
  - `shows_conflict_error_and_resumes` — `set_hotkey`가 `Error("이미 다른 프로그램이 쓰는 조합이에요")` → 문구 표시 + `set_hotkey_recording {on:false}`.
  - `shows_unregistered_status` — `{ registered: false, error: "…" }` → "등록 안 됨" 표시.
  - `turn_off_sends_null` — [끄기] → `set_hotkey { hotkey: null }`.
  - `unmount_while_recording_resumes_hotkey`.
  - `escape_closes_when_not_recording` — `onClose` 1회.
  `WidgetLayout.test.tsx`: `gear_opens_and_closes_panel` — ⚙ 클릭 → 패널(제목 "설정") 보임, [×] → 사라짐. 기존 `beforeEach` 목에 `get_settings`, `list_monitors`, `get_hotkey_status` 추가.
- [ ] **Step 2: 실패 확인** — `npx vitest run src/widget/settings src/widget/WidgetLayout.test.tsx` → FAIL.
- [ ] **Step 3: 구현** (스타일은 `sections.css` 톤: 어두운 반투명, 흰 글자, 버튼 모양 재사용).
- [ ] **Step 4: 통과 확인** — `npm test` 전체 PASS, `npx tsc --noEmit` 통과.
- [ ] **Step 5: 커밋**
```bash
git add src/widget/settings src/widget/WidgetLayout.tsx src/widget/WidgetLayout.css src/widget/WidgetLayout.test.tsx
git commit -m "feat(settings-ui): settings panel with position, size and hotkey"
```
**→ 멈추고 사용자 확인**

---

### Task 6: 실제 실행 점검 · 메모리 · 문서

**Files:**
- Create: `docs/notes/settings-panel-checks.md`
- Modify: `CLAUDE.md` (프로젝트 현황·코드 구조·명령), 메모리 파일은 세션이 따로 갱신

- [ ] **Step 1: 전체 테스트** — `cargo test --manifest-path src-tauri/Cargo.toml --lib`, `npm test`, `npx tsc --noEmit` 모두 PASS.
- [ ] **Step 2: dev 점검** (`npm run tauri dev`, 가상 데이터 폴더): ⚙ 열기·닫기(Esc/×/배경), 모니터 2대 사이 이동, 자리 5곳, 크기 줄이기 문구, 400×300 미만 거절, 다시 실행해도 위치 유지, `settings.json`의 `logDir`를 손으로 바꾼 뒤 [적용] → 유지, 단축키 전환·바꾸기·녹음 중 지금 키 눌러도 위젯 안 내려감·충돌(다른 앱이 쓰는 조합 — 예: 이미 쓰이는 조합을 찾아서)·끄기·재실행 후 유지, `settings.json`에 `"anchor":"middle"`·`"hotkey":"Shift+A"` → 시작됨 + `startup.log` 2줄.
- [ ] **Step 3: 메모리 실측** — 패널 열기 전·후 `powershell -ExecutionPolicy Bypass -File scripts/measure-memory.ps1`. 200MB 기준과 비교해 기록.
- [ ] **Step 4: 배율 다른 모니터** — 가능하면 한 모니터 배율을 바꿔 이동·크기 확인, 불가하면 "미검증"으로 기록.
- [ ] **Step 5: 설치 파일 빌드** — `npm run tauri build`. **사용자가 탐색기에서 직접 설치·실행**해 실제 폴더 기준 동작 확인(UNC `//localhost/c$/Users/ktgma/AppData/Roaming/com.local.desktopwidget/settings.json`로 저장 내용 확인).
- [ ] **Step 6: 문서 기록·커밋** — 점검 결과·미룬 항목을 `settings-panel-checks.md`에, `CLAUDE.md` 현황·코드 구조 갱신.
```bash
git add docs/notes/settings-panel-checks.md CLAUDE.md
git commit -m "docs: settings panel checks and project status"
```
**→ 멈추고 사용자 확인** (이후 리뷰·push·PR은 사용자 확인 후)
