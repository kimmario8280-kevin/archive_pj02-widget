# 3단계 인계 문서 (2단계 → 3단계: 개인 Rule 이미지)

> 작성일: 2026-12-05 · 2단계를 마무리한 세션에서 작성
> 새 세션은 **이 문서 → CLAUDE.md → 설계 문서 5.3장·4장 → [phase2-checks.md](phase2-checks.md) 5·6장** 순서로 읽고 시작한다.

---

## 0. 한눈에 보기

| 항목 | 상태 |
|------|------|
| 1단계(기반) | ✅ PR #1·#2 병합 |
| 2단계(로컬 CRUD) | ✅ **PR #3 병합 (2026-12-05 12:23, 병합 커밋 `ad2578a`)** — 할일·잊지 말 것·즐겨찾기·바로가기 |
| 3단계 | ✅ 구현·실측 완료 (2026-12-05), PR 전 — 결과는 [phase3-checks.md](phase3-checks.md). 이 문서의 아래 내용은 시작 전 기준 |
| 작업 브랜치 | `phase3-rule-images` (`main` `ad2578a`에서 분기, push 안 함). 이 인계 문서만 커밋돼 있다 |
| 테스트 | Rust 69개, 프론트 21개 모두 통과, `tsc` 통과, 빌드 경고 0 |
| 설치본 | `%LOCALAPPDATA%\DesktopWidget\desktop-widget.exe` = 2단계 최종 코드(`8d3530a`) 빌드. 지금은 꺼져 있음 |
| 실측 | 메모리 Private 156.7MB (목표 200MB 이하), 유휴 CPU 0.007% |

**⚠ 일하는 방식 (사용자가 여러 번 강조함):** 계획을 실행할 때 **Task 하나가 끝날 때마다 멈추고 사용자 확인**을 받는다. executing-plans의 "연속 실행" 규칙보다 사용자 지시가 우선한다.

---

## 1. 3단계 범위 (설계 8장 "개발 단계 3")

| 요구사항 | 내용 |
|----------|------|
| FR-3.1 | 개인 규칙(파일관리 규칙, 메모 규칙 등)을 **이미지로 표시** (2열 위쪽 "개인 Rule" 섹션) |
| FR-3.2 | 표시할 이미지를 **등록** |
| FR-3.3 | 등록된 이미지를 **변경(교체)** |
| NFR-4 | 이미지 경로는 하드코딩하지 않는다 |

설계 5.3장 [제안]:
- 여러 장 등록 가능, 세로로 쌓고 넘치면 섹션 안에서 스크롤
- 등록·교체는 파일 선택 창 → 고른 파일을 `%APPDATA%\com.local.desktopwidget\images\`로 **복사** (원본이 지워져도 표시 유지)
- 형식: png / jpg / webp / gif, 섹션 폭에 맞추고 비율 유지
- 데이터 모델: `RuleImage { id, fileName, order }` → 2단계 결정대로 `order` 없이 **배열 순서 = 화면 순서**로 할 가능성이 높음(확인 필요)

### 계획 전에 사용자에게 확인할 것 (임의로 정하지 말 것)

1. **이미지 개수:** 여러 장(설계 [제안]) vs 1장
2. **삭제 기능:** FR은 등록·교체만 있다. 삭제도 넣을지
3. **순서 바꾸기:** 필요 여부 (2단계 섹션들은 순서 바꾸기 없음)
4. **크게 보기:** 클릭하면 원본 크기로 보기가 필요한지
5. **파일 크기 상한:** 메모리 목표(200MB) 때문에 큰 이미지(예: 10MB 이상)를 막거나 줄일지
6. **의존성:** 아래 2장의 표시 방식에 따라 새 의존성·설정이 생기면 설치 전에 확인

---

## 2. 기술적으로 먼저 정해야 할 것 (계획에서 결정)

**이미지를 화면에 어떻게 보여 줄까** — 두 가지 방법이 있다.

| 방법 | 내용 | 장단점 |
|------|------|--------|
| A. asset 프로토콜 | `tauri.conf.json`에 `assetProtocol` 사용 + scope를 `$APPDATA/com.local.desktopwidget/images/**`로 제한, 프론트는 `convertFileSrc(path)` | 빠르고 메모리 효율적. CSP `img-src`에 `asset: http://asset.localhost`가 **이미 허용돼 있음**. scope를 좁게 잡아야 한다. Cargo feature `protocol-asset` 필요 |
| B. Rust 명령이 바이트 반환 | `get_rule_image(id)` → base64 data URL | 설정 변경 없음. 큰 이미지는 IPC·메모리 부담 |

2단계 원칙("프론트는 ID만 넘기고 Rust가 경로를 꺼낸다")을 그대로 이어 가려면 **복사·삭제·교체는 Rust 명령이 ID로** 처리하고, 표시만 A 방식으로 하는 조합이 자연스럽다. 결정은 계획 단계에서 사용자 확인 후.

그 밖에:
- 파일 선택: `tauri-plugin-dialog`는 이미 설치됨, capability `dialog:allow-open`도 있음 → 이미지 필터(`png, jpg, jpeg, webp, gif`)만 추가
- 복사본 이름은 충돌하지 않게 `<id>.<확장자>`로. 교체 시 옛 복사본 삭제 순서(새 파일 복사 성공 → 데이터 저장 → 옛 파일 삭제)
- `data.json`에 `ruleImages` 섹션 추가 → 섹션이 빠진 옛 `data.json`도 읽혀야 한다(2단계 `missing_sections_load_as_empty` 테스트 방식)
- 복사본 파일이 지워진 경우 표시(바로가기의 ⚠와 비슷하게)

---

## 3. 지금 코드에서 3단계가 쓸 것

- `data.rs`: `AppData`(섹션 추가 위치), `DataStore::{open, read, update}`, `new_id()`, `not_found()`. 읽기 실패 시 저장을 막는 `writable` 표시가 있다.
- `store.rs`: `save_atomic`(rename 재시도 포함), `load_or_default`
- `shortcuts.rs`: 파일 선택 → Rust 명령 → `ShortcutView{missing}` 패턴이 가장 비슷한 본보기
- 명령은 파일 IO가 있으면 **`#[tauri::command(async)]`**로 (UI 스레드 멈춤 방지, 2단계 최종 리뷰 I-3)
- 프론트: `src/api/shortcuts.ts`의 `pickPath`(dialog `open`), `src/widget/sections/sections.css` 공통 클래스, `src/test/mockInvoke.ts`
- `WidgetLayout.tsx`의 `BODIES`에 `"개인 Rule": RuleImageSection` 한 줄 추가, **`WidgetLayout.test.tsx`의 `mockInvoke`에 새 `get_*: []`도 추가**

---

## 4. 2단계에서 미룬 항목 (3단계와 관련 있으면 같이 검토)

[phase2-checks.md](phase2-checks.md) 6장 "미룬 항목":
- M-1 바로가기 ⚠ 표시는 목록 불러올 때·추가·삭제 때만 갱신 → **이미지 섹션도 같은 문제를 가질 수 있음**
- M-2 상대 경로 `logDir`이 프로세스 현재 폴더 기준으로 풀림
- M-3 `lastTodoCleanup`이 미래 날짜면 정리가 멈춤
- M-4 손상 파일로 빈 데이터 시작 시 화면 알림 없음
- M-5 06:00 근처 명령 응답과 이벤트 순서
- 권장: 앱 실행 중 정리 시각이 지날 때 화면 갱신을 직접 확인 (정리 시각을 2분 뒤로 설정)

1단계에서 미룬 사소한 항목은 [phase2-handoff.md](phase2-handoff.md) 4장 끝에 있다(스캐폴드 흔적 등).

---

## 5. 환경과 함정 (1·2단계에서 겪음 — 반복하지 않기)

환경: Node v26 / Rust 1.100 (stable-msvc) / VS 2022 Build Tools / WebView2 158.x / gh는 `C:\Program Files\GitHub CLI\gh.exe`(PATH에 없을 수 있음, `kimmario8280-kevin` 로그인)

1. **설치본이 켜져 있으면 `npm run tauri dev`가 바로 끝난다** (중복 실행 방지). 먼저 설치본을 끈다.
2. dev 종료 후 이 프로젝트의 `desktop-widget.exe`와 명령줄에 `pj02_windows_wijet` + `vite`가 있는 `node.exe`만 골라 끈다. 백그라운드 dev가 "exit code 127"로 끝났다는 알림은 직접 끈 결과라 정상.
3. **실제 데이터를 건드리는 확인은 백업 → 확인 → 복원.** `%APPDATA%\com.local.desktopwidget\`(data.json, settings.json, state.json, startup.log), 로그 `C:\Users\ktgma\DesktopWidget\logs\`. 이미지 단계에서는 `images\` 폴더도 백업 대상.
4. **heredoc 뒤에 `< /dev/null`을 붙이지 말 것** (Python이 대화형으로 멈춤). 파일 수정은 Edit/Write 도구 우선.
5. **PowerShell 5.1:** 한글 `.ps1`은 UTF-8 BOM 필요. JSON을 PowerShell로 읽으면 한글이 깨져 보이니(`ConvertFrom-Json` 오류) Python이나 Bash로 확인. 여러 줄 JS를 `node` 인자로 넘길 때는 PowerShell 말고 Bash에서 `"$(cat 파일)"`로.
6. **settings.json을 손으로 고칠 때 역슬래시 이스케이프 주의** — 한 번 잘못 써서 손상 파일로 처리됨. Python `json.dump`로 쓴다.
7. **화면 확인:** dev든 release든 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9223`로 실행 → `node scripts/cdp-eval.mjs '<JS 식>'`. 명령 직접 호출은 `window.__TAURI_INTERNALS__.invoke("명령", {...})`. 입력창 조작 예시는 [phase2-task7-handoff.md](phase2-task7-handoff.md) 5장.
8. **파일 선택 창은 자동으로 고르지 말 것.** UI Automation으로 "취소"를 누르려다 파일 목록 항목을 눌러 엉뚱한 파일이 추가된 적이 있다. 창을 닫으려면 `WindowPattern.Close()`, 추가 테스트는 명령을 직접 호출.
9. CSP가 켜져 있다. 막히면 CSP를 넓히기 전에 Rust 명령으로 처리할 수 있는지 먼저 본다.
10. 새 의존성은 **다운로드 전에 사용자 확인**.

---

## 6. 진행 방식 (2단계와 같게)

1. superpowers **brainstorming**으로 1장의 확인 사항을 사용자와 정한다 (필요하면 설계 5.3장을 [결정]으로 갱신)
2. **writing-plans**로 `docs/superpowers/plans/2026-12-XX-phase3-rule-images.md` 작성 → 사용자 승인
3. **executing-plans (inline)**, Task마다 멈추고 확인. 진행 기록은 `.superpowers/sdd/<계획 이름>/progress.md`(git 무시)
4. 마지막 Task에서 release 빌드·설치(설치 전 확인), 수동 점검표, 메모리·유휴 CPU 재측정, `docs/notes/phase3-checks.md`, CLAUDE.md 갱신
5. 새 리뷰어(가장 강한 모델 서브에이전트)로 전체 브랜치 리뷰 → Important 수정(테스트 먼저) → push·PR(사용자 확인)

커밋 메시지 끝: `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` (세션 모델에 맞게)

---

## 7. 새 세션 시작 문장 (복사해서 사용)

```
docs/notes/phase3-handoff.md 를 읽고 3단계(개인 Rule 이미지)를 시작해 줘.
브랜치는 phase3-rule-images 야. 먼저 brainstorming으로 1장의 확인 사항을 나와 정하고,
그다음 writing-plans로 3단계 계획을 써 줘. 실행은 executing-plans(inline)로 하고 Task마다 멈추고 확인받아 줘.
```
