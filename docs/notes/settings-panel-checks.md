# 설정 패널(⚙ · 위치 · 크기 · 맨 앞 단축키) 실측 · 수동 점검 결과

> 측정일: 2026-12-05
> 대상: dev 빌드(`npm run tauri dev`, Claude 앱 가상 AppData) + release 빌드(`src-tauri/target/release/desktop-widget.exe`, 커밋 `2f28067`)
> 환경: Windows 11 Home 10.0.26200, 모니터 2대(배율 100%로 보임 — 논리 = 물리 px)
> - `\\.\DISPLAY2` **주**, x=0, 3440×1440, 작업 영역 3440×1392
> - `\\.\DISPLAY1` 왼쪽, x=-1920, 1920×1200, 작업 영역 1920×1152
> (3단계 점검 때와 주 모니터·해상도가 바뀌었다.)
>
> 점검은 `scripts/cdp-eval.mjs`(디버그 포트 9223)로 화면을 조작하고, 창 위치·겹침 순서는 `EnumWindows`로 제목 `DesktopWidget` 창을 찾아 쟀다. 단축키는 가상 입력(`keybd_event`, 스캔 코드 포함)으로 눌렀다. 가상 폴더의 `settings.json`·`startup.log`는 점검 전에 백업했고 끝나고 복원했다(해시 일치).
> 계획: [2026-12-05-settings-panel.md](../superpowers/plans/2026-12-05-settings-panel.md) · 설계: [2026-12-05-settings-panel-design.md](../superpowers/specs/2026-12-05-settings-panel-design.md)

## 1. 자동 테스트

| 종류 | 명령 | 결과 |
|------|------|------|
| Rust | `cargo test --manifest-path src-tauri/Cargo.toml --lib` | **112개 통과** (3단계 94개) |
| 프론트 | `npm test` | **69개 통과** (파일 9개, 3단계 42개, 최종 리뷰 수정 전 67개) |
| 타입 | `npx tsc --noEmit` | 오류 없음 |
| 빌드 | `npm run tauri build` | 성공, 경고 0, 설치 파일 1.73MB |

## 2. 위치 · 크기 (dev)

| # | 항목 | 결과 |
|---|------|------|
| 1 | ⚙ 열기 · 닫기 | ✅ 오버레이 z-index 90, 패널 460×353. Esc · [×] · 배경 클릭 모두 닫힘 |
| 2 | 모니터 목록 | ✅ `주 모니터 (자동) — 지금 DISPLAY2`, `DISPLAY1 (1920×1152)`, `DISPLAY2 (3440×1392)`, 저장값 DISPLAY2 선택됨 |
| 3 | DISPLAY1 자리 5곳 (1200×800, 여백 16) | ✅ 왼쪽 위 (-1904,16) · 오른쪽 위 (-1216,16) · 왼쪽 아래 (-1904,336) · 오른쪽 아래 (-1216,336) · 가운데 (-1560,176) — 계산값과 같음 |
| 4 | 주 모니터(자동) · 오른쪽 아래 · 1536×1000 | ✅ (1888,376), `settings.json`에 `monitor: null` |
| 5 | 모니터보다 큰 크기 3000×2000 | ✅ "모니터에 맞게 줄였어요 (1920×1152)", 입력칸도 1920·1152로 바뀜, 창 (-1920,0) |
| 6 | 400×300 미만 (300×200) | ✅ "크기는 400×300 이상이어야 해요", 창 그대로(명령 안 부름) |
| 7 | `logDir`를 손으로 바꾼 뒤 [적용] | ✅ `logDir`·`layout` 그대로, `window`만 바뀜 |
| 8 | 다시 실행해도 위치 유지 | ✅ 2회: DISPLAY2 가운데, DISPLAY1 오른쪽 아래 1200×800 그대로 |
| 9 | `"anchor":"middle"`, `"hotkey":"Shift+A"`로 시작 | ✅ 정상 시작, DISPLAY1 가운데. `startup.log`에 2줄: `window.anchor가 알 수 없는 값이라 center로 바꿉니다` / `hotkey "Shift+A"를 쓸 수 없어(Ctrl이나 Alt를 함께 눌러 주세요) Ctrl+Alt+W로 바꿉니다`. 단축키 `Ctrl+Alt+W` 등록됨 |

## 3. 맨 앞 단축키 (dev, 가상 입력)

| # | 항목 | 결과 |
|---|------|------|
| 1 | `Ctrl+Alt+W` 누를 때마다 전환 | ✅ 맨 앞일 때 위 창 0개, 바닥일 때 14~16개 — 4회 반복 모두 일정. 첫 회에 위 창 2개로 잰 적이 1번 있음(시스템 창 "Windows 입력 환경" 등으로 보임) |
| 2 | 녹음 중 지금 키를 눌러도 위젯이 안 바뀜 | ✅ 바닥 그대로 |
| 3 | 새 키 녹음 (`Ctrl+Alt+K`) | ✅ 저장, "지금: Ctrl + Alt + K ● 등록됨". K로 전환, W는 반응 없음 |
| 4 | 같은 키를 다시 녹음 | ✅ 저장 없이 재등록(Ruling), 계속 동작 |
| 5 | 충돌 | ⚠ 아래 "발견" 참고. 충돌 문구 경로는 페이지에 keydown을 직접 넣어 확인: "이미 다른 프로그램이 쓰는 조합이에요" 표시, 옛 키 K 복구·동작 |
| 6 | 녹음 중 Esc | ✅ 녹음만 취소(패널은 열린 채), 옛 키 다시 등록 |
| 7 | [끄기] | ✅ "꺼짐", `hotkey: null` 저장, K 눌러도 반응 없음, 재실행 후에도 꺼짐 |

**발견 — 다른 앱이 잡은 조합은 녹음 화면에 오지 않는다:** 다른 프로세스가 `RegisterHotKey`로 잡은 `Ctrl+Alt+J`를 누르면 Windows가 먼저 가로채서 위젯에 keydown이 오지 않는다. 그래서 녹음은 계속되고 아무 문구도 나오지 않는다. "이미 다른 프로그램이 쓰는 조합이에요"는 키가 화면까지 왔는데 등록이 실패할 때만 보인다(예: 다른 앱이 키보드 후킹 방식으로 쓰는 조합). 고치려면 녹음 화면에 "반응이 없으면 다른 프로그램이 쓰는 키일 수 있어요" 같은 안내를 넣는 정도가 현실적이다 — 미룸(아래 6장).

**시험 도구 주의:** `keybd_event`에 스캔 코드를 0으로 주면 WebView의 `e.code`가 비어 "쓸 수 없는 키예요"가 뜬다. `MapVirtualKey`로 스캔 코드를 넣으면 정상. 실제 키보드와는 무관하다.

## 4. 메모리 (NFR-1: Private 합계 200MB 이하)

| 빌드 | 패널 열기 전 | 연 동안 | 닫은 뒤 |
|------|------|------|------|
| dev (Vite·디버그 포트 포함) | 204.5MB | 203.1MB | — |
| release (디버그 포트 켬, 규칙 이미지 파일 없음) | **182.5MB** | **181.7MB** | **182.1MB** |

패널은 메모리를 늘리지 않는다(별도 창을 쓰지 않은 효과). 측정: `scripts/measure-memory.ps1`.

## 5. 설치본 (사용자 실제 PC)

| # | 항목 | 결과 |
|---|------|------|
| 1 | 탐색기에서 설치 파일 직접 실행·설치 | ✅ 사용자가 설치·실행 (`%LOCALAPPDATA%\DesktopWidget\desktop-widget.exe` 18:27 빌드, 18:31 시작) |
| 2 | 실제 키보드: 다른 앱 클릭 → `Ctrl+Alt+W` 한 번에 맨 앞 (Task 3 가상 입력 때 1회 안 올라온 적 있음) | ✅ 사용자 확인 "확인 끝났어요" (문제 보고 없음 — 세부 관찰은 기록 없음) |
| 3 | 실제 폴더 저장 확인 (UNC `//localhost/c$/Users/ktgma/AppData/Roaming/com.local.desktopwidget/settings.json`) | ✅ `window: { monitor: "\\.\DISPLAY2", anchor: "topRight", width: 1536, height: 1000 }`, `hotkey: "Ctrl+Alt+W"`, `logDir: null` (18:34 저장). 창 실측 (1888,16) 1536×1000 = 3440−16−1536 ✔ |

## 6. Ruling · 미룬 항목

**Ruling (계획과 다르게 하거나 계획에 없던 판단)**
1. (Task 2) `window_place`에 `check_size`·`to_save`와 테스트 3개 추가 — 구현과 함께 작성(RED 미관찰).
2. (Task 2) `apply_window`에 `anchor: Unknown`이 오면 center로 적용·저장. 모니터가 하나도 없으면 `Err("모니터를 찾지 못해 옮기지 못했어요")`.
3. (Task 2·3) `apply_window`·`set_hotkey`·`set_hotkey_recording`은 `#[tauri::command(async)]`.
4. (Task 3) `set_hotkey`에 지금과 같은 키 → 저장 없이 재등록만.
5. (Task 3) 옛 키 복구·녹음 끝 재등록은 `status.registered`가 true였을 때만.
6. (Task 4) 프론트 오류 문구·검사 순서를 Rust와 같게 고정하는 테스트 추가.
7. (Task 5) 녹음 중에는 배경 클릭으로 닫지 않음(Esc는 녹음 취소), [×]로는 닫힘.
8. (Task 5) [끄기]는 단축키가 켜져 있을 때만 보임.
9. (Task 5) 크기는 반올림 후 400×300 검사, 숫자가 아니면 같은 문구.

**미룬 항목**
- 다른 앱이 잡은 조합을 누르면 녹음 화면이 아무 반응 없음(3장 "발견") — 안내 문구 추가 검토.
- 배율이 다른 모니터에서 이동·크기: **미검증** (배율 변경은 시스템 설정이라 하지 않았다).
- 모니터를 꽉 채우게 줄일 때는 여백 16 없이 (작업 영역 왼쪽 위, 크기 = 작업 영역)으로 놓인다 — 의도대로인지 사용자 확인 필요하면 확인.

## 7. 최종 리뷰 (전체 브랜치, Opus)

판정: "고치면 병합 가능". Critical 0, Important 1, Minor 5.

**고친 것**
- (Important) 녹음 중 위젯이 포커스를 잃으면(다른 앱 클릭·Win 키) 위젯은 바닥으로 내려가고 전역 단축키는 풀린 채 남음 → 창 `blur` 때 녹음 끝 + `setHotkeyRecording(false)`. 테스트 `losing_focus_while_recording_cancels_and_resumes_hotkey` RED→GREEN.
- (Minor → Important로 올림) `get_hotkey_status`가 sync(메인 스레드) 명령이라, async 명령이 hotkey 잠금을 쥔 채 플러그인의 메인 스레드 작업을 기다리는 순간 겹치면 앱이 멈춤(교착) → `#[tauri::command(async)]`. 일어나면 강제 종료뿐이라 영향 기준으로 올림. Tauri 실행 환경 없이는 재현 테스트를 만들 수 없어 코드 근거(플러그인 2.4.1 `register`가 `run_on_main_thread` 후 `recv`)로 판단.

**미룬 것 (Minor)**
- 배율이 다른 모니터로 옮길 때 `WM_DPICHANGED`로 오른쪽·아래 자리가 수 px 어긋날 수 있음 (미검증, 대비책: `set_size` 뒤 `set_position` 한 번 더).
- 소수 배율(125%·150%)에서 모니터 목록·줄인 크기가 소수로 보임 → `floor`해서 보내기.
- `Alt+F4`·`Ctrl+W` 같은 공용 단축키도 녹음되면 모든 앱에서 빼앗음 — 거절 목록을 넓힐지는 사용자 결정.
- 녹음 시작 직후(ms 단위) 바로 닫으면 `true`/`false` 명령 순서가 뒤바뀔 수 있음.

## 8. 알아 둘 것

- dev를 강제 종료하면 `node_modules/.vite/lock/*.json`이 남아 다음 `npm run tauri dev`가 "Found another Vite dev process (PID …)"로 실패한다. 그 PID를 다른 프로세스(svchost 등)가 재사용하면 Vite가 살아 있다고 오판한다. 이 프로젝트 Vite가 없는 것을 확인하고 잠금 파일을 지우면 된다.
