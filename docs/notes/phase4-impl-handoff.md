# 4단계 구현 인계 문서 (설계·계획 완료 → Task 1부터 실행)

> 작성일: 2026-12-05 · 설계·계획을 만든 세션에서 작성
> 새 세션은 **이 문서 → 계획 → 설계 → CLAUDE.md** 순서로 읽고 Task 1부터 시작한다.

---

## 0. 한눈에 보기

| 항목 | 상태 |
|------|------|
| 브랜치 | `phase4-calendar` (push 안 함) |
| 설계 | ✅ 승인 · [2026-12-05-phase4-calendar-design.md](../superpowers/specs/2026-12-05-phase4-calendar-design.md) |
| 계획 | ✅ 승인 · [2026-12-05-phase4-calendar.md](../superpowers/plans/2026-12-05-phase4-calendar.md) (Task 10개) |
| 실행 방식 | **executing-plans (inline)** — 사용자가 정함 |
| 다음 | ✅ Task 1~10 완료(2026-12-05). 결과: [phase4-checks.md](phase4-checks.md). 남은 것: 최종 리뷰 반영, push·PR(사용자 확인), 설치본 교체 |
| 테스트 기준선 | Rust 112, 프론트 69 통과, `tsc` 통과 (main 기준, 이 브랜치는 문서만 추가) |

## 1. 사용자가 정한 것 (다시 묻지 않는다)

- 캘린더 **1개**.
- 갱신 시각 **08:00 · 12:00** (기본값 변경), ⚙에서 바꿀 수 있게.
- ICS 주소 입력은 **⚙ 설정 패널 "캘린더" 묶음**, 가린 입력칸, 저장 후 다시 보여 주지 않음.
- 오늘일정 칸은 **[오늘] [이번 주] 탭**. 이번 주 = 월~금, **토·일이면 다음 주 월~금**.
- 다운로드 방식 **A**: `ureq` + `icalendar` + `rrule` + `chrono-tz` + `keyring`.
- 장소 표시·일정 클릭 동작 없음.
- 설계자 판단 10가지(설계 문서 [제 판단] 표기)는 사용자가 읽고 승인함.

## 2. 일하는 방식 (사용자가 매번 강조)

- **Task 하나 끝날 때마다 멈추고 사용자 확인.** executing-plans의 연속 실행보다 이 지시가 우선.
- **새 의존성 다운로드(Task 2), 설치본 끄기, 빌드 캐시 삭제, push, PR은 하기 전에 묻는다.**
- **빌드 전 `Get-PSDrive E`** (E: 24.6GB, 직전 여유 약 13.9GB). 정리는 사용자 확인 후.
- **ICS 주소는 비밀값.** 사용자는 채팅에 붙여 넣지 않는다. Claude는 주소를 명령 인자·로그·파일·커밋·테스트에 쓰지 않는다. 실제 연결 확인(Task 10)은 사용자가 위젯 입력칸에 직접 넣는다.
- 답변은 한국어, ADHD 친화(핵심 먼저, 작은 단계), 오류는 원인 → 해결 → 검증.
- 커밋 메시지 끝: `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`

## 3. Task 1 시작 메모

- 파일: `src-tauri/src/settings.rs` (기본값 :40, `sanitize` :153-159, `init` :227-239), `src-tauri/src/lib.rs`(명령 등록), `src/api/settings.ts`.
- 기존 테스트 `settings.rs:309`, `:484`가 `13:00`을 기대한다 → `12:00`으로 고친다.
- `save_key_to(state, dir, key, value, what, set)`가 최상위 키 하나만 저장하는 기존 함수. 새 명령은 `#[tauri::command(async)]`.
- `init`은 원래 전체 저장이므로 전환(migrate) 후 저장은 `init` 안에서 처리.
- 검증: `cargo test --manifest-path src-tauri/Cargo.toml --lib`, `npx tsc --noEmit`. Task 1은 새 의존성이 없어 다운로드 없음.

## 4. 환경 함정 (자세히: [phase4-handoff.md](phase4-handoff.md) 4~5장)

- Claude 앱 안 실행은 `%APPDATA%`가 가상화됨. **자격 증명 관리자도 가상화되는지는 미확인** → Task 10에서 `cmdkey /list`(이름만)로 실측. 디버그 빌드는 `com.local.desktopwidget.dev` 이름을 써서 실제 값과 섞이지 않게 설계함.
- 설치본이 켜져 있으면 `npm run tauri dev`가 바로 끝남 → 사용자 확인 후 끄기, 다시 켜기는 사용자.
- dev 강제 종료 후 `node_modules/.vite/lock/*.json` 잠금 정리.
- Tauri 2 sync 명령은 메인 스레드 → 새 명령은 모두 async.
