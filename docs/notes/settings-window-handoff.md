# 옵션 설정 기능 인계 (⚙ 설정 화면 · 위치 이동 · 맨 앞 단축키)

> 작성일: 2026-12-05 · 3단계를 마무리한 세션에서 작성
> 새 세션은 **이 문서 → CLAUDE.md → 상위 설계 문서 6장(위젯 창)·5장 개발 단계 → [phase3-checks.md](phase3-checks.md) 7장** 순서로 읽고 **brainstorming부터** 시작한다. 코드는 설계·계획을 사용자가 확정한 뒤에 쓴다.

---

## 0. 한눈에 보기

| 항목 | 상태 |
|------|------|
| 3단계 | ✅ 구현·리뷰 수정 완료, **PR #4 병합** (2026-12-05 13:38, 병합 커밋 `8230c70`, https://github.com/kimmario8280-kevin/pj02-widget/pull/4). 이 인계 문서는 병합 뒤 별도 문서 PR로 `main`에 들어감 |
| 이번 기능 | ⏳ 시작 전 — 사용자가 2026-12-05에 요청. 설계 문서의 **5단계(창 다듬기 & 설정 창)** 일부를 4단계(캘린더)보다 먼저 하는 셈 → 순서 바꾸는 것을 첫머리에 사용자와 확인 |
| 브랜치 | 아직 없음. 최신 `main`에서 새로 딴다 (문서 PR이 병합됐는지 먼저 확인) |
| 사용자 PC 현재 상태 | 실제 설치본(13:50 직접 설치, 리뷰 수정본 `00ded29` 빌드), **주 모니터 가운데 1536×1000**(`window.monitor = null`), 인포그래픽 2장·칸 비율은 Claude 가상 폴더에서 실제 폴더로 옮김(아래 3장). **사용자 확인(2026-12-05): 재부팅 후 바탕 화면 바로가기로 실행 → 주 모니터에 인포그래픽 포함 정상 표시** |

**⚠ 일하는 방식:** brainstorming → writing-plans → executing-plans(inline). **Task 하나 끝날 때마다 멈추고 사용자 확인.** 새 의존성·설치·push·PR은 실행 전에 확인.

---

## 1. 사용자 요청 (원문 요지)

1. 위젯 **오른쪽 위에 설정(⚙) 아이콘** → 클릭하면 **설정 화면**으로 들어간다.
2. 설정 화면에서 **위젯 위치를 옮길 수 있게** (지금은 `settings.json`을 손으로 고쳐야 한다 — 그게 이번 문제의 원인이 됐다).
3. **위젯을 맨 앞으로 보이게 하는 단축키**를 설정할 수 있게.
4. 기본 표시는 **주 모니터** (사용자 결정 2026-12-05: 처음엔 DISPLAY2를 원했으나 주 모니터로 쓰고, 옮기는 것은 설정 화면으로).

---

## 2. brainstorming에서 정해야 할 것 (추측하지 말고 사용자에게)

| # | 질문 | 참고 |
|---|------|------|
| 1 | 설정 화면 형태: **위젯 안 오버레이/패널** vs **별도 창(Tauri 두 번째 WebviewWindow)** | 별도 창은 메모리 증가(WebView 프로세스 공유되지만 렌더러 추가 가능) — NFR-1 200MB, 지금 168~191MB. 오버레이는 구현 단순, 크게 보기 오버레이와 같은 방식 |
| 2 | 위치 이동 방식: (a) 모니터 선택 + 가운데/모서리 프리셋, (b) 잠금 해제 후 **끌어서 이동**(설계 6장 "드래그 바"), (c) 좌표 숫자 입력 | 설계 6장 원안은 (b) + 모니터 이름·상대 좌표 저장. 지금 코드는 "모니터 가운데"만 계산(`placement::centered`) → 저장 형식에 위치(상대 좌표) 추가 필요 |
| 3 | 크기도 바꾸게 할지 (지금 1536×1000 고정, 설정값은 있음) | |
| 4 | 단축키 기본값과 동작: 누르면 맨 앞 → 다시 누르면 바닥? 다른 곳 클릭하면 바닥(지금 `Focused(false)` → `send_to_bottom`) | 트레이 클릭 → `tray::bring_to_front`가 이미 있음. 단축키는 같은 함수를 부르면 됨 |
| 5 | 단축키 충돌·등록 실패 시 안내 방법 | 다른 앱이 이미 쓰는 조합이면 등록 실패 |
| 6 | 설정 화면에 함께 넣을 항목 범위: 투명도·아침 정리 시각·로그 폴더·이미지 상한 등 (설계 5단계 범위) vs 이번엔 위치·단축키만 | `Settings` 전체 저장 명령은 아직 없음 → `save_layout`처럼 **파일을 다시 읽어 바꾼 칸만 쓰는 방식**(리뷰 I-1 교훈) 유지 권장 |
| 7 | 잠금 UI(설계 6장)와 칸 경계 끌기(지금 항상 가능)를 이번에 묶을지 | |

---

## 3. 이번 세션에서 새로 알게 된 함정 — **Claude 앱의 AppData 가상화** (중요)

Claude 데스크톱 앱(MSIX) 셸에서 실행한 프로세스는 AppData 쓰기가 가상화된다.

| 경로 | Claude 안에서 실행 시 실제 위치 |
|------|--------------------------------|
| `%LOCALAPPDATA%\DesktopWidget\` (설치본) | `C:\Users\ktgma\AppData\Local\Packages\Claude_pzs8sxrjxfjjc\LocalCache\Local\DesktopWidget\` |
| `%APPDATA%\com.local.desktopwidget\` (데이터) | `...\LocalCache\Roaming\com.local.desktopwidget\` |
| 시작 메뉴 바로가기 | 가상 쪽에만 생김 |

- 3단계 점검에서 "설치본에서 확인"한 것은 **모두 가상 쪽** 기준이었다. 사용자가 바탕 화면에서 실행한 위젯은 **실제** 폴더를 읽어서 DISPLAY2 설정·이미지가 없었다(주 모니터에 뜬 원인).
- **실제 폴더 확인:** Bash에서 UNC 경로 `//localhost/c$/Users/ktgma/AppData/Roaming/com.local.desktopwidget/` (가상화를 거치지 않음).
- **설치는 사용자가 탐색기에서 직접** `src-tauri\target\release\bundle\nsis\DesktopWidget_0.1.0_x64-setup.exe` 더블클릭. Claude 셸에서 `/S` 설치하면 가상 쪽에 들어간다.
- **dev 실행(`npm run tauri dev`)도 가상 데이터 폴더를 쓴다.** dev 점검은 그대로 가능(사용자 실데이터와 분리돼 오히려 안전). 단 "사용자 PC 실제 동작" 확인은 사용자가 직접 실행.
- Claude 셸에서 실행한 프로그램이 띄운 위젯(가상)과 사용자가 띄운 위젯(실제)은 단일 인스턴스 검사도 서로 다를 수 있다 — 확인 안 함. 둘 다 떠 있지 않은지 `Get-Process desktop-widget`의 `Path`로 확인.
- 할일 로그 `%USERPROFILE%\DesktopWidget\logs`는 AppData 밖이라 가상화되지 않는다.
- 가상 쪽 사본(설치본·데이터)은 지우지 않았다. 필요 없으면 사용자 확인 후 정리.

2026-12-05 이전(옮기기 전) 실제 폴더 백업: `.superpowers/sdd/2026-12-05-phase3-rule-images/backup-real-before-migrate/` (git 무시).

---

## 4. 지금 코드에서 이번 기능이 쓸 것

- `settings.rs`: `Settings.window { monitor: Option<String>, width, height }`, `sanitize`(창 400×300 미만 → 기본값), `save_layout_to`(파일을 다시 읽어 `layout`만 교체, 읽기 실패 시 거절) — **설정 저장 명령을 늘릴 때 이 패턴을 일반화**하는 것이 자연스럽다(예: 바꿀 키 목록만 쓰기).
- `placement.rs`: `MonitorInfo`, `pick_monitor`(이름 → 주 모니터 → 첫 번째), `centered`. 위치(상대 좌표)를 저장하게 되면 여기에 "작업 영역 안으로 끌어오기(clamp)" 순수 함수 추가.
- `lib.rs` `place_and_show`: 시작 시 배치. 모니터 배율별 물리 좌표 사용(Ruling, 배율 다른 환경 미검증). 실행 중 위치를 바꾸려면 이 로직을 명령으로 꺼내야 한다.
- `tray.rs`: `bring_to_front`, `send_to_bottom`, `toggle_visible`, 트레이 메뉴. `lib.rs`의 `on_window_event(Focused(false))` → `send_to_bottom`.
- `tauri.conf.json`: 창 `alwaysOnBottom`, `resizable: false`, `decorations: false`, `skipTaskbar`. capability는 `core:default`, `dialog:allow-open`뿐.
- 프론트: `WidgetLayout.tsx`(⚙ 아이콘 자리 — 섹션 grid 위 절대 위치로 둘 수 있음, 크게 보기 오버레이 `z-index: 100`, 경계 손잡이 `z-index: 10`), `api/settings.ts`(`getSettings`, `saveLayout`).
- 단축키: **전역 단축키는 새 의존성 필요** (`tauri-plugin-global-shortcut` 또는 Win32 `RegisterHotKey` 직접) → **다운로드 전 사용자 확인**. 플러그인을 쓰면 capability 추가 여부도 검토(Rust에서만 등록하면 프론트 권한 불필요).

---

## 5. 3단계에서 미룬 것 중 관련 항목 ([phase3-checks.md](phase3-checks.md) 6·7장)

- M8 `pointercancel`에서도 마지막 좌표로 계산 / M9 `Layout::is_valid` 상한 없음 — 설정 화면에서 칸 비율 초기화 버튼을 넣는다면 같이 보기.
- 크게 보기를 닫아도 메모리가 바로 안 내려감(사용자 받아들임) — 설정 창을 별도 WebView로 만들면 메모리 실측 필수.
- 배율이 다른 모니터에서 창 크기·위치 미검증.
- 크게 보기 가독성 — 사용자 명시 확인은 아직 없음. 재부팅 후 주 모니터 표시는 확인됨(모니터 이름 유지 문제는 주 모니터 사용이라 해당 없음, 설정 화면에서 다른 모니터를 고르게 되면 다시 확인).

---

## 6. 환경과 함정 (기존)

[phase3-handoff.md](phase3-handoff.md) 5장 그대로, 추가로:
- Git Bash에서 Windows 경로 역슬래시가 사라짐 → JS `String.fromCharCode(92)`, Python `chr(92)` 또는 `/` 경로.
- release 빌드는 CSP 때문에 asset 주소 `fetch` 불가 → `Image` 로드로 확인.
- CDP 점검 뒤에는 디버그 포트 없이 다시 실행해 둔다(사용자가 평소 쓰는 앱에 9223 포트를 열어 두지 않기).
- 서브에이전트 리뷰: Fable 모델은 사용 크레딧이 없으면 429로 실패 → Opus 사용.

---

## 7. 새 세션 시작 문장 (복사해서 사용)

```
docs/notes/settings-window-handoff.md 를 읽고, 위젯 옵션 설정 기능(⚙ 설정 화면, 위치 이동, 맨 앞 단축키)을
brainstorming부터 시작해 줘. 계획 실행은 Task마다 멈추고 확인받아 줘.
```
