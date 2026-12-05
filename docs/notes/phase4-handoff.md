# 4단계 인계 문서 (설정 패널 → 4단계: 오늘일정 · 구글 캘린더)

> 작성일: 2026-12-05 · 설정 패널을 마무리한 세션에서 작성
> 새 세션은 **이 문서 → CLAUDE.md → 설계 문서 5.1장·3장·7장 → Requirement.md FR-1·NFR-2·NFR-3·8장** 순서로 읽고 시작한다.
> 설계 문서: [2026-12-02-desktop-widget-design.md](../superpowers/specs/2026-12-02-desktop-widget-design.md) · 요구사항: [Requirement.md](../../Requirement.md)

---

## 0. 한눈에 보기

| 항목 | 상태 |
|------|------|
| 1단계(기반) | ✅ PR #1·#2 |
| 2단계(로컬 CRUD) | ✅ PR #3 |
| 3단계(규칙 이미지·큰 창·칸 조절) | ✅ PR #4 (+ 문서 PR #5) |
| 설정 패널(⚙·위치·크기·맨 앞 단축키) | ✅ PR #6 (`fef6dc1`) + 문서 PR #7 (`b4b76a3`) — 결과 [settings-panel-checks.md](settings-panel-checks.md) |
| **4단계 캘린더** | ⏭ **다음 — 아직 아무것도 시작 안 함** (brainstorming부터) |
| 작업 브랜치 | `phase4-calendar` (`main` `b4b76a3`에서 분기, push 안 함). 이 인계 문서만 커밋돼 있다 |
| 테스트 | Rust 112, 프론트 69 통과, `tsc` 통과 (main 기준) |
| 설치본 | `%LOCALAPPDATA%\DesktopWidget\desktop-widget.exe` = `fef6dc1` 빌드, 사용자가 켜 둔 상태일 수 있음 |
| 실측 | release 메모리 Private 약 182MB (기준 200MB 이하) |

**⚠ 일하는 방식 (사용자가 매번 강조):**
- superpowers 흐름: **brainstorming → 설계 문서 → writing-plans → executing-plans(inline)**.
- 계획 실행 중 **Task 하나 끝날 때마다 멈추고 사용자 확인**. executing-plans의 "연속 실행"보다 사용자 지시가 우선.
- **새 의존성 다운로드, 설치본 끄기, 빌드 캐시 삭제, push, PR은 하기 전에 물어본다.**
- 빌드 전 E: 드라이브 여유부터 확인(아래 5장).
- 답변은 한국어, ADHD 친화(핵심 먼저, 작은 단계), 오류는 원인 → 해결 → 검증 형식.

---

## 1. 4단계 범위 (설계 8장 "개발 단계 4")

| 요구사항 | 내용 |
|----------|------|
| FR-1.1 | 구글 캘린더에서 **오늘 일정**을 불러와 1열 위쪽 "오늘일정" 섹션에 표시 (지금은 제목만 있고 본문 없음 — `WidgetLayout.tsx` `BODIES`에 없음) |
| FR-1.2 | 구글 캘린더 **iCal 비공개 주소(secret ICS)** 사용. OAuth 없음, 읽기 전용 |
| FR-1.3 | **하루 2회 자동 갱신**, 갱신 시각은 설정 가능 |
| NFR-2 | 외부로 데이터 전송 금지 — ICS를 **받기만** 한다 |
| NFR-3 | ICS 주소는 **Windows 자격 증명 관리자(`keyring`)에만** 저장. 파일·로그·커밋·테스트 픽스처에 넣지 않는다 |

설계 문서 5.1장이 정해 둔 흐름: ICS 다운로드 → 파싱 → **반복 일정(RRULE) 전개 + 예외(EXDATE, 수정된 회차 RECURRENCE-ID)** → 로컬 시간대 변환 → 캐시 저장 → `calendar-updated` 이벤트.
- 표시: 시작 시각 순, 종일 일정 맨 위, 지난 일정 흐리게 [제안]
- 갱신: 정해진 시각 2회 + 앱 시작 시 1회 + 섹션 ↻ 버튼 [제안]
- 자정: 캐시에 오늘~+2일을 담아 두고, 날짜가 바뀌면 다운로드 없이 캐시에서 새 "오늘"을 고른다
- 실패: 마지막 캐시를 계속 보이고 "마지막 갱신 HH:MM · 실패" 표시
- 크레이트 [제안]: `reqwest`(rustls), `icalendar` 또는 `ical`, `rrule`, `chrono-tz`, `keyring`

**범위 밖:** 캘린더 쓰기(등록·수정), OAuth, Outlook/M365(제안하지 않는다), 설계 8장 "5단계"의 투명도·잠금·클릭 통과(별도 작업).

---

## 2. 사용자에게 먼저 물어볼 것 (Requirement 8장 미정 — 임의로 정하지 않는다)

1. **캘린더 갱신 시각 2회** — 설계 [제안] 08:00, 13:00. `settings.json`의 `calendarRefreshTimes`에 이미 이 기본값과 HH:MM 검사가 있다(`settings.rs`).
2. **연동할 구글 캘린더 계정과 ICS 주소 확보** — 사용자가 구글 캘린더 설정 → "iCal 형식의 비공개 주소"를 복사해 둬야 한다. 캘린더가 여러 개면 하나만인지 여러 개인지도 확인.
3. **ICS 주소 입력 위치** — 설계 3장은 "설정 창"에 ICS 주소 입력을 둔다. 지금 있는 ⚙ 설정 패널(`SettingsPanel.tsx`)에 "캘린더" 묶음을 추가하는 것이 자연스럽다 [제안].
4. 표시 [제안] 확인: 지난 일정 흐리게, ↻ 버튼, 실패 문구.

**⚠ ICS 주소는 비밀값:** 사용자에게 **채팅에 붙여 넣지 말고 위젯 입력칸에 직접 넣도록** 안내한다. Claude는 주소를 명령 인자·로그·파일·커밋·테스트에 쓰지 않는다. 테스트 픽스처는 손으로 만든 가짜 ICS나 개인정보·주소를 지운 샘플만 쓴다.

---

## 3. 이미 있는 것 (4단계가 쓸 수 있는 것)

- `settings.rs`: `calendar_refresh_times: Vec<String>`(기본 `["08:00","13:00"]`, HH:MM 아니면 기본값 + `startup.log`), `save_key_to(…)`(최상위 키 하나만 저장 — 갱신 시각 저장에 그대로 쓸 수 있음).
- `scheduler.rs`: 아침 정리 스레드 하나. `next_wake`가 다음 시각까지 자되 **최대 5분**(`MAX_SLEEP`). 설계 7장 "스케줄러는 하나" — 캘린더 갱신 2개·자정 날짜 변경을 **이 스레드에 더한다** (새 스레드·타이머 폴링 금지, NFR-1).
- `state.json`(`RunState`): 마지막 할일 정리 날짜. 설계 4장대로 **마지막 캘린더 갱신 시각**도 여기에 둔다.
- `store.rs`: 원자적 JSON 저장(임시 파일 → rename) — 캘린더 캐시 파일에 그대로 쓸 수 있다.
- `startup_log.rs`: 문제 기록. ICS 주소는 **가린 형태**로만(설계 4장: `https://calendar.google.com/…/basic.ics` 수준).
- 프론트: 섹션 추가 방식은 `src/widget/sections/*Section.tsx` + `WidgetLayout.tsx` `BODIES`. 이벤트 갱신 예시: 아침 정리가 Rust `todos.rs`에서 `app.emit("todos-changed", …)` → 프론트 `src/api/todos.ts`의 `listen`으로 받는다(`calendar-updated`도 같은 방식). 테스트는 `src/test/mockInvoke.ts`(Vitest globals 방식).
- capability: `core:default`, `dialog:allow-open`뿐. 다운로드·keyring은 Rust에서 하므로 프론트 권한을 늘릴 필요가 없다.
- `Cargo.toml`에는 `chrono`만 있다. `reqwest`·`keyring`·ICS 파서·`rrule`·`chrono-tz`는 **새로 받아야 한다 → 다운로드 전 사용자 승인**.

---

## 4. 4단계에서 조심할 것

- **난이도 최고 지점은 반복 일정과 시간대**(설계 5.1). 픽스처: 종일 / 시간대(TZID·UTC `Z`) / 반복(RRULE) / 예외(EXDATE) / 수정된 회차(RECURRENCE-ID) / 자정 걸친 일정 / 일광절약시간 있는 시간대.
- **keyring과 Claude 앱 가상화:** 파일(`%APPDATA%`)은 가상화되지만 **자격 증명 관리자도 가상화되는지는 모른다(미확인)**. dev에서 저장한 값이 사용자 실제 자격 증명 관리자에 남을 수 있으니 시험용 항목 이름·정리 방법을 계획에 넣고, 실측해서 기록한다.
- **메모리:** `reqwest`+rustls 추가로 늘 수 있다. 200MB 기준과 비교 실측(`scripts/measure-memory.ps1`).
- **디스크:** 새 크레이트(특히 TLS) 빌드로 `target/debug`가 크게 늘 수 있다(5장).
- 네트워크 실패·느린 응답이 UI·스케줄러를 막지 않게(async 명령, 타임아웃).
- Tauri 2에서 **sync 명령은 메인 스레드**에서 돈다. 메인 스레드 작업을 기다리는 동안 잠금을 쥐는 코드와 sync 명령이 같은 잠금을 잡으면 교착 — 설정 패널 최종 리뷰에서 실제로 나온 문제([settings-panel-checks.md](settings-panel-checks.md) 7장).

---

## 5. 환경과 함정 (계속 유효)

- **E: 드라이브가 24.6GB로 작다**(2026-12-05 끝 기준 여유 약 13.9GB). `src-tauri/target/debug`가 빌드마다 커진다(옛 `target/debug/build/desktop-widget/<해시>` 폴더가 ~1GB씩 쌓임). "디스크 공간이 부족합니다 (os error 112)"가 나면 **사용자 확인 후** 옛 폴더·`incremental` 정리. `target/release`는 건드리지 않는다. 빌드 전 `Get-PSDrive E`.
- **설치본이 켜져 있으면 `npm run tauri dev`가 바로 끝난다**(중복 실행 방지) → dev 전에 사용자 확인 후 끄기. **다시 켜기는 사용자가 직접**(Claude 셸에서 켜면 가상 AppData라 빈 위젯).
- **Claude 앱 AppData 가상화:** dev·Claude 셸 실행은 `C:\Users\ktgma\AppData\Local\Packages\Claude_pzs8sxrjxfjjc\LocalCache\Roaming\com.local.desktopwidget\`를 쓴다. 실제 데이터는 UNC `//localhost/c$/Users/ktgma/AppData/Roaming/com.local.desktopwidget/`로 확인. 점검 전 백업 → 끝나면 복원(해시 확인).
- **Vite 잠금:** dev를 강제 종료하면 `node_modules/.vite/lock/*.json`이 남아 다음 실행이 "Found another Vite dev process (PID …)"로 실패한다(PID가 다른 프로세스에 재사용되면 살아 있다고 오판). 이 프로젝트 Vite가 없는 것을 확인하고 잠금 파일을 지운다. dev 끝나면 `desktop-widget.exe`(Path에 `target\debug`)·Vite `node.exe`(CommandLine에 `pj02_windows_wijet`) 정리.
- **화면 점검:** `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9223`로 실행 → `node scripts/cdp-eval.mjs '<JS 식>'`. 명령 직접 호출은 `window.__TAURI_INTERNALS__.invoke("명령", {...})`.
- 창 위치 측정은 `MainWindowHandle` 말고 `EnumWindows`로 제목 `DesktopWidget` 창을 찾는다. 가상 키 입력(`keybd_event`)은 `MapVirtualKey`로 스캔 코드를 넣어야 WebView `e.code`가 채워진다.
- 모니터 구성(2026-12-05 기준): `\\.\DISPLAY2` **주** 3440×1440(작업 3440×1392, x=0), `\\.\DISPLAY1` 왼쪽 1920×1200(작업 1920×1152, x=-1920), 배율 100%.
- Git Bash에서 Windows 경로 역슬래시가 사라짐 → `/` 경로 사용.
- 최종 리뷰 서브에이전트는 **Opus**(Fable은 크레딧 없으면 429). 로컬 `main`이 원격보다 뒤처질 수 있으니 리뷰 범위는 `git merge-base origin/main HEAD` 기준.
- 작업 브랜치 push는 `git push -u origin phase4-calendar`(upstream 없음). 저장소에 CI 없음, 자동 병합 꺼져 있음 — 병합은 사용자가 직접.

---

## 6. 앞 작업에서 미룬 것 (4단계 범위 아님, 참고만)

[settings-panel-checks.md](settings-panel-checks.md) 6~7장: 다른 앱이 잡은 단축키는 녹음 화면에 반응 없음, `Alt+F4`·`Ctrl+W` 같은 공용 단축키도 녹음 가능, 배율 다른 모니터 미검증, 소수 배율에서 크기 소수 표시. 3단계 미룬 것은 [phase3-checks.md](phase3-checks.md) 7장.
