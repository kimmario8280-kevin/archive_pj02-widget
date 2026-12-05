# 설정 패널 구현 인계 (⚙ · 위치 · 크기 · 맨 앞 단축키)

> 처음 작성: 2026-12-05 (설계·계획 세션) · **갱신: 2026-12-05 15:10 (Task 1~4 구현 세션)**
> 새 세션은 **이 문서 → CLAUDE.md → [계획](../superpowers/plans/2026-12-05-settings-panel.md) Task 5·6 → 필요하면 [설계](../superpowers/specs/2026-12-05-settings-panel-design.md)** 순서로 읽고, **계획의 Task 5부터** 실행한다. brainstorming·계획·Task 1~4는 끝났으니 다시 하지 않는다.

---

## 0. 한눈에 보기

| 항목 | 상태 |
|------|------|
| 설계 | ✅ 사용자 승인 — `docs/superpowers/specs/2026-12-05-settings-panel-design.md` |
| 계획 | ✅ Task 6개 — `docs/superpowers/plans/2026-12-05-settings-panel.md` (사용자 동의 후 실행 중) |
| Task 1 설정 모델·키 하나 저장 | ✅ `2e36fc2` |
| Task 2 자리 계산·`apply_window`·`list_monitors` | ✅ `4294525` (dev 시작 위치 확인) |
| Task 3 전역 단축키·맨 앞 전환 | ✅ `36e8027` (플러그인 다운로드 승인됨, dev 확인) |
| Task 4 키 녹음 규칙(프론트 순수 함수) | ✅ `3212d8e` |
| **Task 5 설정 패널 UI + ⚙ 버튼** | ⏭ **다음** |
| Task 6 실제 점검·메모리·문서 | 대기 |
| 브랜치 | `settings-panel` (upstream 없음·**push 안 함**). 이 인계서 갱신 커밋까지 포함 |
| 테스트 | Rust 112 통과, 프론트 48 통과, `tsc` 통과 (Task 4 끝 기준) |

**⚠ 일하는 방식:** executing-plans(inline, 세션이 직접 구현). **Task 하나 끝날 때마다 멈추고 사용자 확인.** push·PR은 실행 전에 확인.

**진행 기록(ledger):** `.superpowers/sdd/2026-12-05-settings-panel/progress.md` (git 제외, 디스크에 있음). executing-plans 스킬이 이 파일을 읽어 Task 1~4를 완료로 보고 Task 5부터 잇는다. `Ruling:` 줄은 마지막 보고에 모아서 사용자에게 알려야 한다(아래 2장에 요약).

---

## 1. 사용자가 정한 것 (다시 묻지 않는다)

| 항목 | 결정 |
|---|---|
| 범위 | ⚙ 설정 패널 + 위치 + 크기 + 맨 앞 단축키. **색상 변경은 제외**. 투명도·끌어서 옮기기·잠금도 이번엔 안 함 |
| 설정 화면 형태 | 위젯 안 오버레이 패널 (별도 창은 메모리 때문에 안 씀) |
| 위치 방식 | **A안**: 모니터 고르기 + 자리 5곳(가운데·4모서리) + 크기 숫자, [적용] 즉시 이동·저장 |
| 주 모니터 | 목록 맨 위 `주 모니터 (자동)` = `monitor: null` |
| 단축키 | 누를 때마다 맨 앞 ↔ 바닥, 기본 `Ctrl+Alt+W`, 공식 `tauri-plugin-global-shortcut`(Rust에서만) — **다운로드 완료** |
| 모서리 여백 | 16px |

---

## 2. Task 1~4에서 만든 것 (Task 5가 쓰는 인터페이스)

**Rust**
- `settings.rs`: `Anchor`(`center|topLeft|topRight|bottomLeft|bottomRight`, 모르는 값 → `Unknown` → sanitize가 center), `WindowSettings.anchor`, `Settings.hotkey: Option<String>`(기본 `"Ctrl+Alt+W"`, `null`=끔), `save_key_to(state, dir, key, &value, what, set)` — 파일을 다시 읽어 최상위 키 하나만 교체. `save_layout_to`는 이것의 얇은 포장. `MIN_WINDOW`는 이제 `pub`.
- `hotkey_rules.rs`: `normalize(&str) -> Result<String, String>` (오류 문구는 화면용 한국어).
- `placement.rs`: `EDGE_MARGIN`, `anchored`, `Plan`, `plan_window` (`centered` 삭제).
- `window_place.rs`: `monitor_infos`, `place`, 명령 `list_monitors`, `apply_window`(async), 보조 `check_size`·`to_save`.
- `tray.rs`: `FRONT: AtomicBool`, `toggle_front`.
- `hotkey.rs`: `HotkeyState`/`HotkeyStatus`, `plugin()`, `init()`, 명령 `get_hotkey_status`, `set_hotkey`(async), `set_hotkey_recording`(async), 상수 `CONFLICT = "이미 다른 프로그램이 쓰는 조합이에요"`.

**프론트 (`src/api/settings.ts`)**: `Anchor`, `WindowSettings.anchor`, `Settings.hotkey`, `MonitorView`, `ApplyResult`, `listMonitors()`, `applyWindow(window)`, `HotkeyStatus`, `getHotkeyStatus()`, `setHotkey(hotkey | null)`, `setHotkeyRecording(on)`.
**프론트 (`src/widget/settings/hotkey.ts`)**: `comboFromEvent(e)` → `{combo}` | `{error}` | `null`, `formatCombo(combo)`.

**계획과 다르게 정한 것 (Ruling — 마지막 보고에 포함할 것)**
1. `window_place`에 `check_size`·`to_save`와 테스트 3개 추가 (구현과 함께 작성, RED 미관찰).
2. `apply_window`에 `anchor: Unknown`이 오면 center로 적용·저장. 모니터가 하나도 없으면 `Err("모니터를 찾지 못해 옮기지 못했어요")`.
3. `apply_window`·`set_hotkey`·`set_hotkey_recording`은 `#[tauri::command(async)]` (파일 저장이 메인 스레드를 막지 않게).
4. `set_hotkey`에 지금과 같은 키가 오면 저장 없이 재등록만 (플러그인은 이미 등록된 키 재등록을 오류로 돌려줌).
5. 옛 키 복구·녹음 끝 재등록은 `status.registered`가 true였을 때만 (시작 때 실패한 키를 몰래 되살리지 않게).
6. Task 4: 프론트 오류 문구·검사 순서를 Rust와 같게 고정하는 테스트 1개 추가.

---

## 3. Task 5 주의점

- 녹음 시작 → `setHotkeyRecording(true)`, Esc 취소·`setHotkey` 실패·언마운트 → `setHotkeyRecording(false)`. **`setHotkey` 성공 때는 부르지 않는다**(새 키가 이미 등록됨).
- `setHotkey` 실패는 **reject(문자열)** 로 온다 — 문구를 그대로 표시.
- `applyWindow` 결과: `shrunk`이면 입력칸을 돌려받은 `width/height`로 바꾸고, `monitorMissing`·`saveError` 문구는 계획 Task 5 그대로.
- 테스트 목(`src/test/mockInvoke.ts`)에 없는 명령은 reject → `WidgetLayout.test.tsx`의 `beforeEach`에 `get_settings`, `list_monitors`, `get_hotkey_status` 추가.
- 프론트 테스트는 Vitest **globals 방식**(`test`·`expect`를 import 없이 사용) — 기존 파일과 같게.
- 오버레이 z-index 90(크게 보기 100보다 아래), ⚙ z-index 20.

## 4. Task 6 주의점

- **단축키 실제 키보드 재확인:** Task 3 dev 확인은 가상 입력(`keybd_event`)으로 했다. 1회, 다른 창에 포커스가 있을 때 맨 앞으로 안 올라온 적이 있고(시험용 메모장 실행이 오류 난 직후) **재현·원인 규명 못 함**. 실제 키보드로 "다른 앱 클릭 → `Ctrl+Alt+W` 한 번에 맨 앞"을 꼭 본다.
- `WS_EX_TOPMOST` 플래그는 들쭉날쭉했지만 겹침 순서(위젯 위 창 0개)·포커스는 매번 맞았다. 판정은 겹침 순서로.
- 실제 PC 확인은 **사용자가 탐색기에서 설치 파일 직접 실행**. 저장 내용은 UNC `//localhost/c$/Users/ktgma/AppData/Roaming/com.local.desktopwidget/settings.json`.

---

## 5. 환경과 함정

- **E: 드라이브가 24.6GB로 작다.** `src-tauri/target/debug`가 금방 20GB 넘게 찬다(옛 빌드 스크립트 출력 `target/debug/build/desktop-widget/<해시>`가 빌드마다 ~1GB씩 쌓임). 2026-12-05에 "디스크 공간이 부족합니다 (os error 112)"로 빌드 실패 → 사용자 승인 후 옛 폴더 45개 + `incremental` 삭제(13.77GB 확보). **빌드 전 `Get-PSDrive E`로 여유 확인**, 부족하면 사용자 확인 후 같은 방식으로 정리. `target/release`(설치 파일)는 건드리지 않는다.
- **설치본이 켜져 있으면 `npm run tauri dev`가 바로 끝난다**(중복 실행 방지). dev 전에 사용자 확인 후 설치본 종료. **다시 켜기는 사용자가 직접**(Claude 셸에서 켜면 가상 AppData라 빈 위젯이 뜸). 2026-12-05 15시 기준 설치본은 꺼진 상태로 세션 종료 — 사용자가 켰는지 `Get-Process desktop-widget`의 `Path`로 확인.
- **Claude 앱 AppData 가상화:** dev·Claude 셸 실행은 `...\Packages\Claude_pzs8sxrjxfjjc\LocalCache\Roaming\`을 쓴다. 가상 쪽 설정은 `monitor: DISPLAY2`라 dev 위젯은 보조 모니터 가운데에 뜬다. 자세히: [settings-window-handoff.md](settings-window-handoff.md) 3장.
- dev 끝나면 이 프로젝트의 `desktop-widget.exe`(Path에 `target\debug`)·Vite `node.exe`(CommandLine에 `pj02_windows_wijet`)를 정리.
- 창 상태 측정: `MainWindowHandle`은 숨은 16×16 창을 잡는다 → `EnumWindows`로 제목 `DesktopWidget` 창을 찾아야 한다.
- Git Bash에서 Windows 경로 역슬래시가 사라짐 → `/` 경로 사용.
- 서브에이전트 리뷰는 Opus 사용 (Fable은 크레딧 없으면 429).
- **push할 때 `git push -u origin settings-panel`** (upstream 없음).

---

## 6. 새 세션 시작 문장 (복사해서 사용)

```
docs/notes/settings-panel-handoff.md 를 읽고, 설정 패널 계획(docs/superpowers/plans/2026-12-05-settings-panel.md)을
Task 5부터 executing-plans(inline)로 이어서 실행해 줘. Task마다 멈추고 확인받아 줘.
```
