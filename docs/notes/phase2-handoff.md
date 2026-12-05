# 2단계 인계 문서 (1단계 → 2단계)

> **2단계 완료 (2026-12-05).** 결과는 [phase2-checks.md](phase2-checks.md).

> 작성일: 2026-12-03 · 1단계를 진행한 세션에서 작성
> 새 세션은 **이 문서 → CLAUDE.md → 설계 문서 5·7장** 순서로 읽고 시작한다.

---

## 0. 한눈에 보기

| 항목 | 상태 |
|------|------|
| 1단계(기반) | ✅ 완료 · 최종 리뷰 "머지 가능" |
| 저장소 | https://github.com/kimmario8280-kevin/pj02-widget (`origin`) |
| PR | [#1](https://github.com/kimmario8280-kevin/pj02-widget/pull/1) `phase1-foundation` → `main` · **병합은 사용자가 직접** |
| 설치본 | `%LOCALAPPDATA%\DesktopWidget\desktop-widget.exe` (시작 메뉴 "DesktopWidget") |
| 다음 할 일 | **2단계(로컬 CRUD) 구현 계획 작성** → 확인 → 실행 |

**2단계 시작 전 확인:** PR #1이 병합됐는지 본다.
- 병합됨 → `main`을 받은 뒤(`git checkout main; git pull`) 새 브랜치 `phase2-local-crud`를 만든다.
- 아직 안 됨 → 사용자에게 먼저 병합할지 묻는다. 기다리기 어려우면 `phase1-foundation`에서 분기한다.

---

## 1. 꼭 읽을 문서

- [Requirement.md](../../Requirement.md) — FR/NFR ID 기준. 2026-12-02~03에 바뀐 항목은 취소선으로 표시돼 있다.
- [CLAUDE.md](../../CLAUDE.md) — 명령어, 코드 구조, 놓치기 쉬운 규칙
- [설계 문서](../superpowers/specs/2026-12-02-desktop-widget-design.md) — **5.2·5.4·5.5·5.6장**(2단계 범위), **4장**(데이터 저장), **7장**(스케줄러)
- [1단계 계획](../superpowers/plans/2026-12-02-phase1-foundation.md) — 형식 참고용. ⚠️ Global Constraints의 "자동 실행 `true`", `tauri-plugin-autostart` 문구는 **낡은 내용**이다(Task 6 머리말 참고).
- [1단계 실측](phase1-checks.md) — 메모리·CPU·Win+D 결과

---

## 2. 사용자가 내린 결정 (다시 묻지 말 것)

| 날짜 | 결정 | 반영 위치 |
|------|------|-----------|
| 12-02 | 앱 틀은 **Tauri 2** (WebView2 + Rust + React/TS) | 설계 2장 |
| 12-02 | 창은 "항상 위"가 아니라 **다른 앱 창 아래로 깔리는** 바탕화면 고정 | NFR-D.1, 설계 6장 |
| 12-02 | "오늘 잊지 말아야 할 내용"은 **자동으로 비우지 않음** | FR-4.3 |
| 12-03 | **자동 실행 안 함** → 시작 메뉴에서 수동 실행 | NFR-D.5 |
| 12-03 | 메모리 목표: WebView2 포함 **Private 합계 200MB 이하** | NFR-1 |
| 12-03 | Win+D 때 위젯이 숨겨졌다가 다시 누르면 돌아오는 동작은 **일단 수용** (5단계에서 다시 검토) | phase1-checks 3장 |

**아직 [제안] 상태라 2단계 계획 때 사용자 확인이 필요한 값**
- 할일 아침 정리 시각: `06:00`
- 할일 로그: 폴더 `%USERPROFILE%\Documents\DesktopWidget\logs`, 파일 `YYYY-MM-DD.md`, 기록 사건 "등록/완료/완료취소/삭제"(삭제는 요구사항 외 추가)
- 완료 항목은 아침 정리 전까지 다시 체크 해제 가능

---

## 3. 일하는 방식 (사용자 선호)

- **답변은 한국어**, 핵심 요약 먼저, 작은 단계로 나눠서.
- superpowers 흐름: 설계(완료) → **writing-plans** → 실행. 실행 방식은 1단계와 같이 **이 세션에서 직접(inline)** 진행.
- **Task 하나가 끝날 때마다 멈추고 사용자 확인을 받은 뒤 다음 Task로 넘어간다.**
- 각 Task는 TDD(실패하는 테스트 먼저 → 통과) → 커밋. 커밋 메시지 끝에 `Co-Authored-By` 줄.
- 계획과 다르게 한 것은 기록(ledger)에 "Ruling"으로 남기고 마지막에 사용자에게 목록으로 보고.
- 설치·다운로드·push 같은 외부 작업은 먼저 묻는다.

---

## 4. 2단계 범위 (설계 8장 "개발 단계 2")

순서: **저장소 → 할일(로그·아침 정리) → 잊지 말 것 → 즐겨찾기 → 프로그램 바로가기**

| 섹션 | 요구사항 | 설계 | 핵심 |
|------|----------|------|------|
| 할일 | FR-2.1~2.7 | 5.2, 7 | 체크 시 회색+취소선, 등록/완료일 표시, **아침 정리 + 날짜별 로그**, 스케줄러 |
| 잊지 말 것 | FR-4.1~4.3 | 5.4 | 추가/수정/삭제, **로그 없음, 자동 정리 없음** |
| 즐겨찾기 | FR-6.1~6.2 | 5.6 | `http/https`만 허용, 기본 브라우저로 열기 |
| 프로그램 바로가기 | FR-5.1~5.2 | 5.5 | exe/lnk/폴더 선택, 실행, 없는 파일은 ⚠ |

**1단계 리뷰에서 넘어온 항목 — 2단계 계획에 넣는다**
1. 설정·데이터 읽기 오류를 release 빌드에서도 남기기 (`startup.log` 등). 지금은 `eprintln!`뿐이라 안 보인다.
2. 저장 명령에서 값 검증 (예: `opacity`를 0~1로 제한, 시각 `HH:MM` 형식).
3. **프로그램 실행은 Rust 명령이 저장된 바로가기 ID로 실행**하는 방식으로 한다. 프론트가 임의 경로를 넘기지 않게 하기 위해서다. opener 권한은 필요한 최소만 capability에 추가한다(지금은 `core:default`만 있음).
4. `store::save_atomic`은 임시 파일 이름이 `<파일>.tmp`로 고정이다. 저장이 동시에 여러 번 일어나면 충돌할 수 있으니 저장을 직렬화(Mutex)하거나 임시 파일 이름을 고유하게 만든다.
5. 손상 파일을 보존한 직후 `settings.json`이 다음 실행 때까지 없는 문제 (`settings::init`에서 load 뒤 존재 여부를 다시 검사).

**나중 단계로 미뤄 둔 사소한 항목 (2단계와 무관하면 건드리지 않음)**
- 두 번째 실행 시 포커스 획득에 실패하면 위젯이 맨 위에 머물 가능성 (`tray.rs`, 아직 관찰되지 않음)
- `autostart::unregister()`가 Run 값을 이름만 보고 지움
- `startup_log.rs`의 식별자 하드코딩, 모듈 주석이 낡음
- 스캐폴드 흔적: `index.html` 제목·`lang`·지워진 `/vite.svg` 참조, Cargo `description/authors`, 번들 대상 `"all"`(MSI도 빌드됨)

---

## 5. 개발 환경 (이 PC, 2026-12-03 기준)

| 도구 | 버전·위치 |
|------|-----------|
| Node / npm | v26.13.1 / 11.20.0 |
| Rust | 1.100.1 (stable-msvc), `~/.cargo/bin` |
| MSVC | VS 2022 Build Tools (C++ 워크로드) |
| WebView2 | 158.x |
| GitHub CLI | `C:\Program Files\GitHub CLI\gh.exe` (PATH에 없을 수 있음), `kimmario8280-kevin`으로 로그인됨 |
| 셸 | PowerShell 5.1 + Git Bash |

명령어는 CLAUDE.md "명령어" 섹션에 있다. 현재 테스트: Rust 16개, 프론트 2개 모두 통과.

---

## 6. 1단계에서 겪은 함정 (반복하지 않기)

1. **설치본이 떠 있으면 `npm run tauri dev`가 바로 끝난다.** 중복 실행 방지 플러그인이 새 프로세스를 종료시키기 때문이다. 개발 실행 전에 설치본(`%LOCALAPPDATA%\DesktopWidget\desktop-widget.exe`)을 트레이 "종료"로 끈다.
2. **개발 서버 찌꺼기:** `tauri dev`를 백그라운드로 띄웠다가 멈추면 Vite `node.exe`가 남아 다음 실행이 "Found another Vite dev process"로 실패한다. 이 프로젝트의 `desktop-widget.exe`와 명령줄에 `pj02_windows_wijet` + `vite`가 들어간 `node.exe`만 골라서 종료한다. **모든 node.exe를 끄는 명령은 거부된다.**
3. **PowerShell 5.1과 한글:** `.ps1`에 한글이 있으면 **UTF-8 BOM**으로 저장해야 깨지지 않는다. 반대로 JSON을 PowerShell 5.1로 쓰면 BOM이 붙는다(`store`는 이제 BOM을 허용함).
4. **자동 실행(HKCU Run)은 이 PC에서 원인 불명으로 실패했다.** 플러그인 형식, 따옴표 경로, 승인 값 제거를 다 해 봤지만 3번 모두 Explorer가 이 항목만 건너뛰었다. 다시 필요해지면 시작프로그램 폴더 바로가기나 작업 스케줄러부터 검토한다.
5. **CSP가 켜져 있다** (`tauri.conf.json`). 외부 URL로 fetch하거나 인라인 스크립트를 쓰면 막힌다. 이미지(`asset:`)는 허용돼 있다. 2단계에서 막히면 CSP를 넓히지 말고 Rust 명령으로 처리하는 쪽을 먼저 검토한다.
6. **화면 검증:** 개발 빌드는 시작 메뉴 앱이 아니라서 화면 제어 권한을 받을 수 없다. release 빌드를 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9223`로 실행하면 CDP(`http://127.0.0.1:9223/json`)로 DOM을 확인하고 `invoke`를 호출할 수 있다. 확인이 끝나면 꼭 종료한다.

---

## 7. 새 세션 시작 문장 (복사해서 사용)

```
docs/notes/phase2-handoff.md 를 읽고 2단계(로컬 CRUD)를 시작해 줘.
먼저 PR #1 병합 여부를 확인하고, superpowers writing-plans로 2단계 구현 계획을 써 줘.
[제안] 상태인 값(할일 정리 시각, 로그 폴더·형식)은 계획 전에 나에게 확인해 줘.
```
