# 2단계 중간 인계 (Task 6 완료 → Task 7부터)

> 작성일: 2026-12-05 · Task 1~6을 진행한 세션에서 작성
> 새 세션은 **이 문서 → [계획](../superpowers/plans/2026-12-03-phase2-local-crud.md)의 Task 7 → 진행 기록(ledger)** 순서로 읽고 시작한다.
> 처음 2단계 인계 문서([phase2-handoff.md](phase2-handoff.md))의 "일하는 방식"·"환경 함정"은 그대로 유효하다.

---

## 0. 한눈에 보기

| 항목 | 상태 |
|------|------|
| 브랜치 | `phase2-local-crud` (`main`에서 분기, **push 안 함**) |
| 완료 | Task 1~6 + 로그 폴더 변경 (커밋 `39494e4` … `4b0a997`) |
| 다음 | **Task 7: 오늘 잊지 말아야 할 내용** → 8 즐겨찾기 → 9 바로가기 → 10 점검·문서 → 전체 브랜치 리뷰 |
| 테스트 | Rust 55개, 프론트 9개 모두 통과, `tsc` 통과, 빌드 경고 0 |
| 진행 기록 | `.superpowers/sdd/2026-12-03-phase2-local-crud/progress.md` (git 무시 폴더. `Task N: complete` 줄이 있는 Task는 다시 하지 않는다) |
| 실행 방식 | superpowers **executing-plans (inline)**. 스크립트: `task-start PLAN N` → TDD → 커밋 → `task-done PLAN N BASE -- <테스트 명령>` |

**⚠ 가장 중요한 규칙:** Task 하나가 끝나면 **반드시 멈추고 사용자 확인을 받는다.** executing-plans의 "연속 실행" 규칙보다 사용자 지시가 우선한다(2026-12-02, 12-05 두 번 강조).

---

## 1. 1~6에서 생긴 사용자 결정 (다시 묻지 말 것)

| 날짜 | 결정 |
|------|------|
| 12-03 | 아침 정리 06:00 / 로그는 **주 1개 파일, 월요일 시작, `YYYY-MM-DD_week.md`**, 날짜 제목 `## 2026-12-03 (목)` 아래 한 줄씩 / 사건: 등록·완료·완료취소·삭제 / 정리 전까지 체크 해제 가능 |
| 12-03 | **기본 로그 폴더 = `%USERPROFILE%\DesktopWidget\logs`** (Tauri `home_dir()`). 이 PC의 "문서"는 `C:\Users\ktgma\OneDrive\문서`라 클라우드 동기화 → NFR-2 위반이라 바꿈 |
| 12-03 | 계획의 "계획에서 정한 것" 5개 승인: `order` 필드 없음(배열 순서) / 바로가기 `args` 없음 / 빈 이름 → 파일 이름·호스트 / 정리는 로그 안 남김 / 설정 검증은 읽을 때 |
| 12-03~05 | 의존성 승인됨: `chrono`, `@testing-library/user-event`. **아직 승인 안 됨: `tauri-plugin-dialog`, `@tauri-apps/plugin-dialog`(Task 9) → 설치 전 물어볼 것** |

---

## 2. 지금 코드에서 Task 7~9가 쓰는 것

- `data.rs`: `DataStore::{open, read, update}`, `new_id()`, `not_found()` (= `"항목을 찾을 수 없습니다"`), 모델 `Reminder{id,text}`, `Shortcut{id,name,path}`, `Favorite{id,name,url}`. `update`는 잠금 → 변경 → 저장, 실패하면 되돌림.
- `todos::clean_text(&str) -> Result<String,String>` — Task 7이 문구 정리에 재사용(빈 문자열 → `"내용을 입력하세요"`).
- `startup_log::problem(dir, msg)` — release에서도 남는 문제 기록.
- 프론트: `src/test/mockInvoke.ts`의 `mockInvoke({명령: 값})` — 값이 `Error`면 문자열로 reject, 없는 명령은 `"unmocked: <cmd>"`로 reject. `src/widget/sections/sections.css`에 공통 클래스(`section-body`, `section-input`, `section-error`, `section-empty`, `item-list`, `item`, `item-text`, `item-delete`).
- `WidgetLayout.tsx`의 `BODIES`에 섹션 한 줄씩 추가. **`WidgetLayout.test.tsx`의 `mockInvoke({ get_todos: [] })`에 새 섹션의 `get_*: []`도 추가해야 한다.**
- 명령 등록은 `lib.rs`의 `generate_handler![...]`.

---

## 3. 계획과 다르게 한 것 (Ruling, 마지막 보고용)

1. T1: 테스트 2개 추가, `settings::load`가 `(Settings, Vec<String>)` 반환
2. T2: 섹션이 빠진 옛 `data.json` 테스트 추가
3. T3: 계획 예시 요일 오류(12-03은 **목요일**) → 테스트·계획 수정. 계획 파일 별도 커밋
4. T4: `apply_and_log`의 로그 폴더 인자를 `Option<&Path>`로 (폴더 못 찾으면 경고만)
5. T5: 빈 목록 문구 `할일이 없습니다`, 한글 IME Enter 무시, 오류 표시 테스트 추가
6. T5 후: 기본 로그 폴더 문서 → 사용자 폴더 (사용자 결정)
7. T6: 테스트 가능한 `todos::cleanup_if_due(store, state_path, now, at)` 추가
8. T6: 유휴 CPU 측정은 Task 10으로 미룸 / 실행 중 06:00 경과 시 화면 갱신은 단위 테스트로만 확인

---

## 4. 이번에 겪은 함정 (반복하지 않기)

1. **heredoc 뒤에 `< /dev/null`을 붙이지 말 것.** `python - <<'EOF' < /dev/null`은 스크립트 대신 빈 입력을 받아 Python 대화형 모드로 멈춘다(10분 타임아웃). Task 6 구현이 이것 때문에 통째로 빠졌었다. 파일 수정은 **Edit/Write 도구**를 우선 쓴다.
2. `cat > 파일`을 입력 없이 쓰면 멈춘다.
3. **설치본이 켜져 있으면 dev 실행이 바로 끝난다.** `%LOCALAPPDATA%\DesktopWidget\desktop-widget.exe`를 먼저 끄고, 확인 후 원래 켜져 있었으면 다시 켠다.
4. dev 종료 후에는 이 프로젝트의 `desktop-widget.exe`와 명령줄에 `pj02_windows_wijet`+`vite`가 있는 `node.exe`만 골라 끈다. dev 서버가 "exit code 127"로 끝났다는 알림은 직접 끈 결과라 정상.
5. **실제 데이터 파일을 건드리는 확인은 백업 → 확인 → 복원.** (`%APPDATA%\com.local.desktopwidget\data.json`, `state.json`은 원래 없었음)
6. 로그 확인 시 위치는 `C:\Users\ktgma\DesktopWidget\logs\`.

---

## 5. 화면 확인 방법 (dev 빌드)

```bash
# 1) 개발 실행 (백그라운드)
WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9223 npm run tauri dev
# 2) 포트가 열릴 때까지 기다린 뒤 (curl http://127.0.0.1:9223/json)
node scripts/cdp-eval.mjs 'document.querySelector("[data-testid=col-2]").innerText'
```

입력창에 글자를 넣고 Enter를 누르는 예 (React 이벤트 경로 그대로):

```js
const input = document.querySelector('input[placeholder="잊지 말 것 추가"]');
Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, "[점검] 우산");
input.dispatchEvent(new Event("input", { bubbles: true }));
input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
```

---

## 6. 남은 일 요약

| Task | 핵심 | 주의 |
|------|------|------|
| 7 잊지 말 것 | 추가 / 더블클릭 수정(Enter·blur 저장, Esc 취소) / 삭제 | **로그 없음, 자동 정리 없음**(FR-4.2, 4.3) |
| 8 즐겨찾기 | `http`/`https`만, 열 때 다시 검사, `open_favorite(id)` | capability에 opener 권한 추가 **안 함**(Rust에서 호출) |
| 9 바로가기 | 파일/폴더 선택 → `launch_shortcut(id)`, 없는 파일 ⚠ | dialog 플러그인 **설치 전 확인**, capability는 `dialog:allow-open`만 |
| 10 점검·문서 | 전체 테스트, release 빌드·설치(실행 전 확인), 수동 점검표, 메모리·**유휴 CPU** 측정, CLAUDE.md 갱신 | push·PR은 사용자 확인 후 |
| 마무리 | executing-plans "Final Review": 전체 브랜치 리뷰(가장 강한 모델로), 지적 수정, Ruling 목록 보고 | |

---

## 7. 새 세션 시작 문장 (복사해서 사용)

```
docs/notes/phase2-task7-handoff.md 를 읽고 2단계 Task 7부터 이어서 진행해 줘.
계획은 docs/superpowers/plans/2026-12-03-phase2-local-crud.md, 진행 기록은 .superpowers/sdd/2026-12-03-phase2-local-crud/progress.md 야.
executing-plans(inline)로 하고, Task 하나 끝날 때마다 멈추고 나한테 확인받아 줘.
```
