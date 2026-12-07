# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## 프로젝트 현황

- **1단계(기반) 구현 완료** (브랜치 `phase1-foundation`): 빈 3열 위젯, 바탕화면 고정 창, 트레이, 중복 실행 방지, 설정 저장. 섹션 기능(할일 등)은 2단계부터. 실측 결과: [docs/notes/phase1-checks.md](docs/notes/phase1-checks.md)
- **2단계(로컬 CRUD) 완료 · PR #3 병합** (2026-12-05): 할일(주간 로그·아침 정리), 오늘 잊지 말 것, 즐겨찾기, 프로그램 바로가기. 실측·점검·Ruling·미룬 항목: [docs/notes/phase2-checks.md](docs/notes/phase2-checks.md)
- **3단계(개인 Rule 이미지 + 큰 창 + 칸 크기 조절) 완료 · PR #4 병합** (2026-12-05 13:38, 병합 커밋 `8230c70`): 규칙 이미지 여러 장 등록·교체·삭제·크게 보기, 지정 모니터 가운데 1536×1000(기본 주 모니터), 칸 경계 끌기·저장. 실측·Ruling·미룬 항목: [docs/notes/phase3-checks.md](docs/notes/phase3-checks.md)
- **설정 패널(⚙·위치·크기·맨 앞 단축키) 완료 · PR #6 병합** (2026-12-05, 병합 커밋 `fef6dc1`): 모니터·자리 5곳·크기 [적용], 전역 단축키(기본 `Ctrl+Alt+W`) 맨 앞↔바닥·바꾸기·끄기. 사용자 설치본도 `fef6dc1` 빌드로 교체·확인. 실측·Ruling·최종 리뷰·미룬 항목: [docs/notes/settings-panel-checks.md](docs/notes/settings-panel-checks.md) (6~7장). 색상 변경은 범위 제외.
- **4단계(오늘일정 · 구글 캘린더 ICS) 완료 · PR #8 병합** (2026-12-05, 병합 커밋 `98d205a`, 설치본 `808fd2b` 빌드로 교체·확인): 오늘/이번 주 탭, ⚙ 캘린더 묶음(ICS 주소는 자격 증명 관리자에만), 시작 시 1회 + 08:00·12:00 갱신, 자정에 탭 전환. ⚙를 누르면 위젯이 맨 앞으로(`tray::bring_widget_to_front`). 실측·Ruling·미룬 항목(자격 증명 가상화 확인): [docs/notes/phase4-checks.md](docs/notes/phase4-checks.md)
- **여러 캘린더(최대 5개)** (2026-12-07, PR #13 병합 `21ac971`, 버전 0.2.0 설치본 교체·예전 주소 이전 확인): 캘린더마다 이름·색 점·ICS 주소, 오늘/이번 주에 합쳐 표시. 실측·Ruling·미룬 항목: [docs/notes/multi-calendar-checks.md](docs/notes/multi-calendar-checks.md)
- **투명도 설정(5단계 창 다듬기)** (2026-12-05, PR #10 병합 `1ed77d3`, Release v0.1.0): ⚙ "투명도" 묶음의 배경 진하기 슬라이더(10~100%, 5% 단위, 기본 0.85), 끄는 동안 바로 미리 보기·값마다 저장(`set_opacity`, 동기 명령이라 순서 유지). 글자·이미지는 그대로. 클릭 통과·위치 잠금은 **넣지 않기로 결정**(설정 모델의 `locked`·`clickThrough` 칸은 쓰지 않음).
- **단축키 F키 허용** (2026-12-06, PR #11 병합 `7926e9b`, Release v0.1.1): Ctrl·Alt 중 하나는 필수(원래 규칙), 단 **F4·F6–F10은 혼자** 가능. F1·F2·F3·F5·F11·F12는 단독 금지(전역으로 빼앗지 않음, 사용자 결정 B), **Alt+F4는 거절**. 규칙은 `hotkey_rules.rs`·`hotkey.ts` 두 곳이 같아야 한다. dev에서 F6 등록·전환 사용자 확인.
- ⚠ **E: 드라이브가 24.6GB뿐**: `src-tauri/target/debug`가 빌드마다 커져 "디스크 공간이 부족합니다 (os error 112)"로 빌드가 실패할 수 있다. 빌드 전 여유 확인, 정리는 사용자 확인 후([settings-panel-handoff.md](docs/notes/settings-panel-handoff.md) 5장).
- ⚠ **Claude 앱 안에서 설치·실행하면 `%APPDATA%`·`%LOCALAPPDATA%`가 `Packages\Claude_pzs8sxrjxfjjc\LocalCache\`로 가상화된다.** 사용자 실제 설치는 사용자가 탐색기에서 설치 파일을 직접 실행하고, 실제 데이터 확인은 UNC(`//localhost/c$/Users/ktgma/AppData/...`)로. 자세히: settings-window-handoff.md 3장
- 기능 ID(FR-x.x, NFR-x)는 Requirement.md 기준이다. 구현·커밋·논의 시 이 ID로 참조한다.
- **설계 문서:** [docs/superpowers/specs/2026-12-02-desktop-widget-design.md](docs/superpowers/specs/2026-12-02-desktop-widget-design.md) — 구조·데이터 저장·스케줄러·개발 단계의 기준. [결정]/[제안] 표기를 구분해서 읽는다.
- superpowers 플러그인이 프로젝트 범위로 설치되어 있다 (`.claude/settings.json`). 설계 → 계획(writing-plans) → 구현 흐름을 따른다.

## 명령어

- 개발 실행: `npm run tauri dev` (Vite 1420 포트 + debug exe). 끝낼 때 이 프로젝트의 `desktop-widget.exe`와 Vite `node.exe`가 남지 않았는지 확인 — 남으면 다음 실행이 "Found another Vite dev process"로 실패한다. 프로세스가 없는데도 이 오류가 나면 강제 종료로 남은 잠금 기록 `node_modules/.vite/lock/*.json` 때문(PID 재사용)이니 지우면 된다.
- 설치 파일 빌드: `npm run tauri build` → `src-tauri/target/release/bundle/nsis/DesktopWidget_<버전>_x64-setup.exe` (버전은 `tauri.conf.json`·`Cargo.toml`·`package.json`(+lock) 네 곳을 같이 올린다. 배포는 GitHub Release `v<버전>`) (조용히 설치: `/S`, 설치 위치 `%LOCALAPPDATA%\DesktopWidget`)
- 프론트 테스트: `npm test` / 단일 파일: `npx vitest run src/widget/WidgetLayout.test.tsx`
- 타입 검사: `npx tsc --noEmit`
- Rust 테스트: `cargo test --manifest-path src-tauri/Cargo.toml --lib` / 모듈 하나: 끝에 `store::` 처럼 모듈 이름을 붙인다
- 메모리 실측: `powershell -ExecutionPolicy Bypass -File scripts/measure-memory.ps1` (앱 실행 중일 때)

## 코드 구조 (4단계 기준)

- `src-tauri/src/lib.rs` — 빌더: 플러그인(single-instance, opener, dialog), setup(설정 로드 → 자동 실행 정리 → 데이터 열기 → 트레이 → 창 배치 → 스케줄러), 창 포커스 잃으면 다시 바닥으로, 명령 등록(`generate_handler!`).
- `store.rs` 원자적 JSON 저장(임시 파일 → rename, 깨진 파일은 `.corrupt-<초>`로 보존) / `settings.rs` 설정 모델(camelCase, 빠진 필드는 기본값) / `placement.rs` 기본 위치 계산(순수 함수) / `tray.rs` 트레이·맨 앞↔바닥 전환 / `autostart.rs` 예전 자동 실행 등록 정리 / `startup_log.rs` 시작 기록(`%APPDATA%\com.local.desktopwidget\startup.log`).
- `data.rs` 4개 섹션 모델 + `DataStore`(Mutex, `update` = 잠금 → 변경 → 원자적 저장, 실패 시 되돌림) / `todos.rs` 할일 명령·문구 정리(`clean_text`)·아침 정리(`cleanup_if_due`) / `todo_log.rs` 주간 로그 파일 쓰기 / `scheduler.rs` 아침 정리 스레드(다음 시각까지, 최대 5분 대기)·`state.json` / `reminders.rs` 잊지 말 것(로그·정리 없음) / `favorites.rs` http(s)만, 열 때 재검사 / `shortcuts.rs` 바로가기, 실행 직전 존재 확인.
- `rule_images.rs` 규칙 이미지: 원본을 `<app_data_dir>\images\<새 ID>.<소문자 확장자>`로 복사(등록·교체마다 새 이름), 목록은 `data.json`의 `ruleImages`. `imagesize`(png·jpeg·webp·gif 기능만)로 `max(가로,세로) > settings.ruleImageMaxPx`(기본 4000)면 거절, 장수는 `settings.ruleImageMaxCount`(기본 3, 메모리 때문). data.json의 `fileName`은 이름 하나일 때만 경로로 쓴다. 표시는 asset 프로토콜(`convertFileSrc`), scope는 `$APPDATA/images/**`만(`tauri.conf.json`).
- 설정 패널: `settings.rs`의 `Anchor`·`hotkey`·`save_key_to`(최상위 키 하나만 교체 저장, `save_layout_to`도 이것을 씀) / `hotkey_rules.rs` 단축키 문자열 정규화·검사(프론트 `src/widget/settings/hotkey.ts`와 규칙·문구 동일) / `placement.rs` `anchored`·`plan_window`(여백 16) / `window_place.rs` 창 배치·`list_monitors`·`apply_window` / `hotkey.rs` 전역 단축키(`tauri-plugin-global-shortcut`, Rust에서만)·`get_hotkey_status`·`set_hotkey`·`set_hotkey_recording` / `tray.rs` `toggle_front`(맨 앞 상태 `AtomicBool`). 프론트 `src/widget/settings/SettingsPanel.tsx`: `WidgetLayout`의 ⚙(`.widget-gear`, z-index 20)로 여는 오버레이(`.settings-overlay`, z-index 90 — 크게 보기 100보다 아래). 열 때마다 `get_settings`·`list_monitors`·`get_hotkey_status`를 다시 부르고, 녹음 시작 `setHotkeyRecording(true)`, 취소·실패·언마운트 때 `false`(성공 때는 부르지 않음).
- `settings.rs`의 `window`(monitor·anchor·width·height)와 `layout`(columns 3개, rows 3×2 비율), `save_layout` 명령(경계를 놓을 때, 값이 바뀌었을 때만 1회 — 파일을 다시 읽어 `layout` 칸만 바꾸고, 읽지 못하면 저장 거절). `placement.rs`의 `pick_monitor`(이름 → 주 모니터 → 첫 번째)·`plan_window`로 `window_place::place`가 배치하고, `lib.rs` `place_and_show`가 시작 시 이를 부른다. 모니터를 못 찾으면 `startup.log`에 연결된 모니터 이름을 남긴다.
- 실행 명령은 **ID만** 받는다(`open_favorite(id)`, `launch_shortcut(id)`): 경로·URL은 Rust가 저장소에서 꺼낸다. capability는 `core:default`, `dialog:allow-open`뿐(opener는 Rust에서 직접 호출). 프론트는 이미지 경로를 표시만 한다.
- 4단계 캘린더(`src-tauri/src/calendar/`): `parse.rs` ICS → 창과 겹치는 `CalEvent`(순수; `icalendar` 파서 + 직접 시각 해석, 반복은 `rrule`로 **벽시계 기준 전개** 후 회차마다 시간대 적용, EXDATE·RECURRENCE-ID는 직접 비교, 일정당 최대 500회) / `view.rs` 캐시 범위(이번 주 월 ~ 다음 주 토, 끝 제외)·`build_view`(오늘·이번 주 월~금, 토·일이면 다음 주, 범위 밖 날은 `known:false`) / `cache.rs` `calendar-cache.json`(v2: 캘린더 ID마다 일정·범위·갱신 기록, 예전 버전은 빈 캐시) / `fetch.rs` 주소 검사(`https://calendar.google.com/…ics`만, 거절 문구 고정)·`download`(ureq 20초·10MB·리다이렉트 3)·`FailKind` 코드 / `list.rs` 이름·색·개수 규칙(최대 5, 이름 1~10자, 색 0~4) / `manage.rs` 추가·이름 변경·삭제·예전 주소 이전(`secrets::UrlStore` 주입) / `refresh.rs` `refresh_all`(캘린더를 차례로, fetch 주입, 실패한 것만 캐시 유지) / `mod.rs` `CalendarState`(갱신 잠금, 한 번에 하나)·명령 6개(`add_calendar`·`rename_calendar`·`remove_calendar` 포함)(async + `spawn_blocking`)·`on_scheduler_tick`. `secrets.rs` keyring 3(`windows-native`) — 서비스 `com.local.desktopwidget`(debug는 `.dev`), 사용자 `ics-url.<id>`(캘린더마다 하나; 예전 `ics-url`은 시작 시 "캘린더 1"로 이전). 목록(id·이름·색)은 `settings.calendars`. `scheduler.rs` `update_state`(전역 잠금으로 state.json 읽기→변경→저장 직렬화)·`refresh_due`·`next_wake_any`(작업 시각들 + 자정). ICS 주소는 파일·로그·이벤트·명령 반환값에 넣지 않는다 — 오류는 종류 코드(`noUrl`·`network`·`timeout`·`http:N`·`tooLarge`·`notIcs`·`keyring`·`io`)로만. 프론트: `src/api/calendar.ts`, `sections/CalendarSection.tsx`·`calendarTime.ts`, `sections/CalendarDot.tsx`(색 점), `settings/CalendarSettings.tsx`(캘린더 목록, 가린 입력). 화면은 `calendar-updated` 이벤트로 다시 읽는다.
- 데이터 폴더: `%APPDATA%\com.local.desktopwidget\` (settings.json, data.json, state.json, calendar-cache.json, startup.log, images\). 할일 로그 기본 폴더: `%USERPROFILE%\DesktopWidget\logs\` (`settings.logDir`로 변경). WebView2 데이터는 `%LOCALAPPDATA%\com.local.desktopwidget\`.
- 프론트: `src/api/*.ts`가 `invoke` 래퍼(Rust 구조체와 같은 camelCase 타입), `src/widget/`가 화면. 섹션은 `src/widget/sections/*Section.tsx`(공통 스타일 `sections.css`)이고 `WidgetLayout.tsx`의 `BODIES`에서 제목과 연결한다. `WidgetLayout`은 `layout` 비율로 grid를 그리고 경계 손잡이 5개(`split-col-1·2`, `split-row-1~3`)를 끌면 `split.ts`의 `resizePair`로 계산한다(최소 폭 160·높이 80px). 테스트는 `src/test/mockInvoke.ts`로 명령을 흉내 낸다.

## 무엇을 만드는가

Windows 바탕화면에 붙어 있는 **위젯형 로컬 데스크톱 앱** (Windows 전용).
**항상 위가 아니라 다른 앱 창 아래로 깔리는 방식**(2026-12-02 변경, `alwaysOnBottom`), 테두리 없는 반투명 창, 3열 레이아웃:

| 1열 | 2열 | 3열 |
|-----|-----|-----|
| 오늘일정 (구글 캘린더) | 개인 Rule (이미지 표시) | 프로그램 바로가기 |
| 할일 | 오늘 잊지 말아야 할 내용 | 웹사이트 즐겨찾기 |

## 아키텍처 결정 사항 (Requirement.md 2장)

- **반드시 로컬 앱**이어야 한다: 로컬 프로그램(.exe) 실행(FR-5.2)이 핵심 기능이라 웹 샌드박스로는 불가.
- **틀은 Tauri 2로 결정** (2026-12-02): WebView2 + Rust 백엔드 + React/TS/Vite 프론트. 상태의 주인은 Rust 백엔드이고, 프론트는 `invoke`로 명령하고 이벤트로 갱신받는다.
- ICS 주소는 파일이 아니라 Windows 자격 증명 관리자(`keyring`)에 저장한다.
- 데이터는 로컬 저장(JSON 또는 경량 DB). 외부 전송 금지(NFR-2).
- 유일한 외부 연동: **구글 캘린더 비공개 ICS 주소** (OAuth 없음). ICS URL은 비밀값으로 취급 — 코드·로그·커밋에 넣지 말고 로컬 설정에만 보관(NFR-3).
- Outlook/M365 메일 연동은 **범위 외**. 제안하지 않는다.

## 구현 시 놓치기 쉬운 규칙

- **갱신 방식이 두 종류**: 캘린더만 스케줄 갱신(하루 2회, 시각 설정 가능), 나머지 섹션은 조작 즉시 반영.
- **할일 일일 정리(FR-2.5~2.7)**: 매일 아침 1회(기본 06:00) 완료 항목을 화면에서 제거하고 미완료만 남긴다. 등록/완료/완료취소/삭제는 **주 1개 로그 파일**(`YYYY-MM-DD_week.md`, 월요일 시작, 날짜 제목 아래 한 줄씩)에 남긴다(2026-12-03 결정). 완료 시 회색+취소선, 등록일/완료일 표시.
- **"오늘 잊지 말아야 할 내용"은 로그를 남기지 않고, 자동으로 비우지도 않는다** (FR-4.2, 4.3) — 할일과 저장·정리 로직을 공유할 때 주의.
- 갱신 시각, 로그 폴더, 이미지 경로, 위젯 위치/모니터 등은 하드코딩하지 말고 설정값으로 (NFR-4).
- 성능 목표: 유휴 CPU ≈ 0%, 메모리 WebView2 포함 **Private 합계 200MB 이하** (NFR-1, 2026-12-03 변경; 1단계 빈 화면 실측 약 155MB, 2단계 157MB, 3단계 이미지 2장 191MB — 크게 보기를 연 동안·연 뒤에는 약 212~217MB로 초과, 사용자가 예외로 받아들임). 폴링/타이머 남용 금지 — 스케줄 작업은 다음 실행 시각까지 대기하는 방식으로.
- 다중 모니터에서 지정 위치 고정 (NFR-D.4).
- **자동 실행하지 않는다** (NFR-D.5, 2026-12-03 변경): 사용자가 직접 실행. 앱 시작 시 `autostart::unregister()`가 예전 빌드의 Run 등록을 지운다. 배경: 이 PC에서 HKCU Run 등록이 로그인 때 3번 연속 실행되지 않았고(따옴표 경로·승인 값 제거 후에도), **원인은 밝히지 못했다.** 자동 실행을 다시 넣게 되면 Run 키 대신 다른 방식(시작프로그램 폴더, 작업 스케줄러)부터 검토할 것.

## 미정 항목 (Requirement.md 8장)

8장 항목은 2026-12-05에 모두 결정됐다(캘린더 08:00·12:00, 주 모니터 가운데 1536×1000, 투명도 0.85, 클릭 통과 없음, 캘린더 1개 → 2026-12-07에 최대 5개로 변경). 새로 정할 것이 생기면 임의로 정하지 말고 사용자에게 확인한다.
