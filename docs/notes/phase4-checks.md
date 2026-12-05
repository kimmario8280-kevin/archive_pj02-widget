# 4단계(오늘일정 · 구글 캘린더 ICS) 실측 · 수동 점검 결과

> 측정일: 2026-12-05 (토)
> 대상: dev 실행(`npm run tauri dev`, debug 빌드, 커밋 `c7f9cbd`) — Claude 앱 안에서 실행해 `%APPDATA%`가 `Packages\Claude_pzs8sxrjxfjjc\LocalCache\`로 가상화된 상태
> 계획: [2026-12-05-phase4-calendar.md](../superpowers/plans/2026-12-05-phase4-calendar.md) · 설계: [2026-12-05-phase4-calendar-design.md](../superpowers/specs/2026-12-05-phase4-calendar-design.md)
> ICS 주소는 사용자가 위젯 입력칸에 직접 넣었다. 주소는 이 문서·채팅·명령 인자 어디에도 쓰지 않았다.

## 1. 자동 테스트

| 종류 | 명령 | 결과 |
|------|------|------|
| Rust | `cargo test --manifest-path src-tauri/Cargo.toml --lib` | **191개 통과** (main 112 → +79) |
| 프론트 | `npm test` | **94개 통과** (파일 12개, main 69 → +25), act 경고·unmocked 없음 |
| 타입 | `npx tsc --noEmit` | 오류 없음 |
| 빌드 | `cargo build` (debug) | 성공, 경고 0 |
| release 빌드 | `npm run tauri build` | 성공 — 설치본 `808fd2b` 빌드로 교체, 사용자 확인(주소 다시 입력 → 일정 표시) |

## 2. 수동 점검 (dev)

| # | 항목 | 결과 |
|---|------|------|
| 1 | 주소 없을 때 칸 문구 | ✅ "⚙ 설정에서 ICS 주소를 넣어 주세요" (사용자 확인). 시작 시 갱신 → `state.json` `lastCalendarError: "noUrl"` |
| 2 | ⚙ → 캘린더 → 주소 저장 | ✅ `● 저장됨`, 바로 갱신 성공. `lastCalendarSuccess` 기록, `lastCalendarError: null` |
| 3 | 오늘·이번 주 탭이 구글 화면과 일치 (종일·반복 포함) | ✅ 사용자 대조 "잘 보여요" |
| 4 | 캐시 범위 | ✅ 토요일 12/5 기준 `2026-11-30 ~ 2026-12-12`(이번 주 월 ~ 다음 주 토, 끝 제외), 일정 3개 |
| 5 | 인터넷 끊고 ↻ | ✅ 머리줄 "· 실패", **목록 유지** (사용자 확인). 다시 연결 후 ↻ → 성공(19:56), 오류 기록 지워짐 |
| 6 | 주소 흔적 검사 | ✅ `Select-String 'private-','calendar/ical','calendar.google.com/calendar'` — dev 폴더(`startup.log`·`state.json`·`calendar-cache.json`·`settings.json`) + 실제 폴더(UNC) 7개 파일, **일치 0건** (주소 저장 직후·실패 시험 후 두 번) |
| 7 | 설정 v1→v2 전환 | ✅ dev(가상화) 폴더: `08:00·13:00` → `08:00·12:00`, `version: 2`, `startup.log`에 전환 기록. **실제 설치본 설정(UNC)은 그대로** `version 1, 08:00·13:00` — 새 설치본을 처음 켤 때 한 번 바뀐다 |

## 3. 자격 증명 관리자 (설계 4장 미확인 항목)

- `cmdkey /list | Select-String desktopwidget` (Claude 앱 안에서, 이름만):
  `LegacyGeneric:target=ics-url.com.local.desktopwidget.dev`
- 개발 빌드는 `.dev` 이름을 쓴다 → 설치본(`ics-url.com.local.desktopwidget`)과 섞이지 않음 ✅
- ✅ **가상화되지 않음** (2026-12-05 설치 후): 사용자가 탐색기에서 실행한 설치본(Claude 앱 바깥)이 저장한 `LegacyGeneric:target=ics-url.com.local.desktopwidget`가 Claude 앱 안의 `cmdkey /list`에 그대로 보임 → 자격 증명 관리자는 하나를 같이 쓴다(`%APPDATA%`와 다름). 그래서 dev 빌드의 `.dev` 이름 분리가 필요하다.
- 시험용 dev 항목은 사용자가 삭제함(`cmdkey /list`에 없음).

## 4. 성능 (NFR-1)

| 항목 | 결과 |
|------|------|
| 메모리 Private 합계 (`scripts/measure-memory.ps1`, dev, 일정 3개, 규칙 이미지 등록 상태 그대로) | **187.8MB** / 목표 200MB ✅ (WorkingSet 합계 448.8MB, 프로세스 7개) |
| 유휴 CPU (`desktop-widget.exe`, 10초) | **0ms** ✅ |
| 새 스레드·주기 타이머 | 없음. 갱신·자정은 기존 스케줄러 스레드(대기 최대 5분), 화면은 "다음 일정이 끝나는 때" 타이머 1개 |

## 5. 디스크 (E: 24.6GB)

| 시점 | E: 여유 | `target/debug` |
|------|---------|----------------|
| 시작 전 | 13.9GB | — |
| Task 2 (새 크레이트 5개) | 13.0GB | 9.25GB |
| Task 7 (`cargo build`) | 11.0GB | 11.58GB |

release 빌드 전에 다시 확인할 것.

## 6. 구현 중 판단 (Ruling)

계획과 다르게 하거나 계획에 없던 것을 정한 것. 전체 목록은 실행 기록(ledger)에서 옮김.

| Task | 판단 | 틀렸을 때 비용 |
|------|------|------|
| 1 | 명령 본문을 테스트 가능한 `set_refresh_times_to`로 분리 | 없음 |
| 2 | **keyring 3.6** (최신 4.2 아님) — 4.x는 API가 keyring-core 기반으로 바뀜, 설계는 3.x `Entry::new` 전제 | 4.x로 올리면 `secrets.rs`만 바뀜 |
| 2 | ureq gzip 끔(rustls만) | 다운로드가 조금 큼 |
| 3 | **반복 전개를 벽시계 시각 기준**으로: rrule에 벽시계 시각을 가짜 UTC로 넘기고 `UNTIL`도 같은 기준으로 바꾼 뒤, 회차마다 원래 시간대로 UTC 결정 (rrule `Tz`가 계획의 `local: &impl TimeZone`을 받지 못함). DST·UNTIL 경계 테스트로 확인 | UNTIL 근처 회차가 시간대 차이만큼 어긋남(테스트로 막음) |
| 3 | EXDATE·RECURRENCE-ID는 해석한 시작 시각끼리 직접 비교 | 없음 |
| 3 | RDATE 무시 (설계·계획 범위 밖, 구글이 거의 안 씀) | RDATE 회차가 안 보임 |
| 4 | `build_view`를 `<Tz: TimeZone> where Tz::Offset: Display`로 (RFC3339 출력에 필요) | 없음 |
| 4 | cache.rs는 store 함수를 얇게 감싸 테스트와 함께 작성 — RED 단계 없음 | 없음 |
| 5 | 동시 저장 테스트: 스레드 8개가 한 필드에 덧붙임, 잠금을 빼면 실패함을 확인 | 없음 |
| 6 | 본문이 UTF-8이 아니면 `notIcs`, 분류 안 되는 ureq 오류는 `network` | 코드만 부정확, 주소는 안 샘 |
| 7 | 명령은 `async fn` + `spawn_blocking` | 없음 |
| 7 | 자격 증명 읽기 실패에도 `get_calendar_status`는 성공(`hasUrl:false`, `lastError:"keyring"`) | 오류 토스트 대신 코드 표시 |
| 7 | 주소 저장·삭제는 진행 중 갱신이 끝날 때까지 기다림(예전 주소의 결과가 새 캐시를 덮지 않게) | 갱신 중 [저장] 시 최대 약 20초 대기 |
| 7 | 자정 알림은 그 바퀴에 갱신이 없을 때만(갱신이 이미 알림) | 없음 |
| 8 | 테스트는 Date만 가짜로(userEvent가 멈추지 않게) | 없음 |
| 8 | 주소 없으면 ↻ 비활성·마지막 갱신 표시 숨김 | 없음 |
| 9 | 캘린더 버튼은 화면 글자 그대로, 접근성 이름만 "ICS 주소 저장"·"ICS 주소 지우기"·"갱신 시각 적용"(기존 [적용]과 구별) | 없음 |
| 9 | 실패 줄은 실패한 시도 시각, 성공 줄은 성공 시각 | 실패 때 마지막 성공 시각을 기대할 수 있음(칸 머리줄에 있음) |
| 9 | 바꾼 갱신 시각은 스케줄러가 다음에 깰 때(≤5분)부터 | 최대 5분 늦게 반영 |

## 7. 미룬 항목 · 다음에 할 일

- ✅ 설치본 교체: 사용자가 탐색기에서 설치, 설치본 이름으로 주소 다시 입력 → 일정 표시 확인
- ✅ 자격 증명 가상화 여부 (3장): 가상화되지 않음
- ⏳ release 빌드 메모리 실측
- ⏳ 실제 08:00·12:00 스케줄 갱신과 자정 탭 전환은 시각이 되어야 볼 수 있음 (단위 테스트로는 확인: `refresh_due_*`, `midnight_detected`, `sunday_to_monday_uses_cache`)
- 명령·스케줄러 연결부는 단위 테스트가 없음(AppHandle·실제 자격 증명 필요) — 이번 수동 점검으로 대신함

## 8. 최종 브랜치 리뷰 (Opus, `b4b76a3..1b20b85`)

판정: **병합 가능** — Critical 0, Important 1, Minor 7. Review Focus 5개 모두 통과, 틀린 Ruling 없음.

**고친 것** (테스트 먼저 실패 확인 → 통과, Rust 195·프론트 94):

| 지적 | 등급 | 고친 내용 | 테스트 |
|------|------|-----------|--------|
| state.json 저장이 계속 실패하면 08:00 이후 5분마다 다시 다운로드 | Important | 스케줄러가 마지막 시도 시각을 메모리에도 들고, 파일 기록과 늦은 쪽으로 판단(할일 정리 `last_run`과 같은 장치) | `state_save_failure_does_not_repeat_download`, `tick_first_refreshes_and_midnight_only_redraws` |
| 예전 주소를 읽지 못했으면 주소를 바꿔도 옛 캐시가 남음 → 새 주소 첫 갱신이 실패하면 **다른 캘린더 일정**이 보임 (설계 위반) | Minor → **Important로 올림** | 새 주소 저장 성공 뒤 **항상** 옛 캐시·기록 삭제 | `replace_url_forgets_old_calendar_after_saving` |
| 삭제 → 저장 순서가 설계(저장 → 삭제)와 반대 | Minor → 위와 함께 | 저장이 실패하면 아무것도 지우지 않음 | `replace_url_keeps_old_calendar_when_save_fails` |

**미룬 Minor** (고치지 않음):
- 버전 필드가 빠진 settings.json(손으로 만든 파일)은 v2로 읽혀 13:00이 남음
- 위치·크기나 단축키 상태를 못 불러오면 ⚙ 캘린더 묶음도 안 보임
- 오늘일정 칸 오류가 코드(`io`) 그대로 보임
- `load()` 응답이 순서가 뒤바뀌어 도착하면 ↻가 다음 이벤트까지 비활성으로 남을 수 있음(확률 낮음)
- 주소가 없어도 시작·정해진 시각에 갱신을 시도해 `noUrl`을 기록함(무해, 설계는 "주소가 있으면")

## 9. 병합 전 추가: ⚙ 누르면 맨 앞으로 (사용자 요청)

- `808fd2b`: ⚙ 클릭 → 설정 패널을 열면서 `bring_widget_to_front` 명령(`tray::bring_to_front`와 같음). 포커스를 잃으면 예전처럼 바닥으로. 실패해도 패널은 연다.
- 테스트 `gear_brings_widget_to_front` (실패 확인 → 통과), 프론트 95·Rust 195 통과
- 사용자가 설치본에서 확인: "⚙ 누르면 맨 앞으로 잘 나와요". PR #8에 포함해 병합(`98d205a`)
