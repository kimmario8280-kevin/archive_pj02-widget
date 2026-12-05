# 설정 패널 구현 인계 (⚙ · 위치 · 크기 · 맨 앞 단축키)

> 작성일: 2026-12-05 · 설계·계획을 마친 세션에서 작성
> 새 세션은 **이 문서 → CLAUDE.md → [설계](../superpowers/specs/2026-12-05-settings-panel-design.md) → [계획](../superpowers/plans/2026-12-05-settings-panel.md)** 순서로 읽고, **계획의 Task 1부터** 실행한다. brainstorming·계획은 끝났으니 다시 하지 않는다.

---

## 0. 한눈에 보기

| 항목 | 상태 |
|------|------|
| 설계 | ✅ 사용자 승인 (2026-12-05) — `docs/superpowers/specs/2026-12-05-settings-panel-design.md` |
| 계획 | ✅ 작성 (Task 6개) — `docs/superpowers/plans/2026-12-05-settings-panel.md`. 사용자가 계획 검토 후 "새 세션에서 이어가기"를 선택 → **Task 1 시작 전 계획 내용 동의를 한 번 확인** |
| 브랜치 | `settings-panel` (최신 `main` `7587595`에서 분기, **upstream 없음·push 안 함**). 커밋: 설계 `3525c0b`, 계획 `9e75ce7`, 이 인계서 |
| 코드 변경 | 아직 없음 |
| 문서 PR #5 | 병합됨 (`7587595`) |

**⚠ 일하는 방식:** executing-plans(inline, 이 세션이 직접 구현). **Task 하나 끝날 때마다 멈추고 사용자 확인.** 새 의존성 다운로드(Task 3의 `tauri-plugin-global-shortcut`)·push·PR은 실행 전에 확인.

---

## 1. 사용자가 정한 것 (다시 묻지 않는다)

| 항목 | 결정 |
|---|---|
| 범위 | ⚙ 설정 패널 + 위치 + 크기 + 맨 앞 단축키. **색상 변경은 제외**(사용자 결정). 투명도·끌어서 옮기기·잠금도 이번엔 안 함 |
| 순서 | 캘린더(설계상 4단계)보다 먼저 |
| 설정 화면 형태 | 위젯 안 오버레이 패널 (별도 창은 메모리 때문에 안 씀) |
| 위치 방식 | **A안**: 모니터 고르기 + 자리 5곳(가운데·4모서리) + 크기 숫자, [적용] 즉시 이동·저장 |
| 주 모니터 | 목록 맨 위 `주 모니터 (자동)` = `monitor: null` → Windows 주 모니터가 바뀌면 따라감. 모니터 이름을 고르면 그 모니터에 고정 |
| 단축키 동작 | **누를 때마다 맨 앞 ↔ 바닥 전환**. 맨 앞일 때 다른 곳 클릭하면 바닥(기존 동작 유지) |
| 단축키 구현 | 공식 `tauri-plugin-global-shortcut`을 Rust에서만 등록 (다운로드 전 재확인) |
| 기본 키·여백 | `Ctrl+Alt+W`, 모서리 여백 16px — 제안에 이의 없음 |

설계자 판단(문서에 [내 판단] 표기, 사용자가 설계 승인 때 함께 받음): 단축키는 Ctrl/Alt 필수·`Ctrl+C/V/X/Z/A/S`·Win 조합 거절, 연결 안 된 모니터를 고른 채 적용하면 이름 유지·지금은 주 모니터, [끄기] 버튼, 시작 시 등록 실패는 `startup.log` + 패널 빨간 점, ⚙는 크게 보기 중 가려짐.

---

## 2. Task별 주의점 (계획에 다 있지만 놓치기 쉬운 것)

- **Task 1:** `Anchor`에 `#[serde(other)] Unknown`을 둬야 손으로 고친 엉터리 값이 **설정 파일 전체를 손상 처리**하지 않는다. `save_layout_to`는 새 `save_key_to`의 얇은 포장으로 남겨 기존 테스트를 그대로 통과시킨다.
- **Task 2:** `apply_window`가 저장하는 `monitor`는 **사용자가 고른 값 그대로**(연결 안 된 이름 유지). 저장 실패는 Err가 아니라 `saveError`(창은 이미 옮겨짐).
- **Task 3:** Step 1에서 **의존성 다운로드 확인**부터. 플러그인 `Shortcut` 파싱이 `"Ctrl+Alt+W"` 형식을 못 받으면 설정 형식은 그대로 두고 `hotkey.rs`에 변환 함수를 둔다. 맨 앞 상태는 `tray.rs`의 `AtomicBool`.
- **Task 4:** 키 변환은 `e.code` 기준(한글 입력 시 `e.key`가 `ㅈ`).
- **Task 5:** 녹음 시작 → `set_hotkey_recording(true)`, 취소·실패·언마운트 → `false`. 테스트 목(`mockInvoke`)에 없는 명령은 reject되므로 `WidgetLayout.test.tsx`의 `beforeEach`에 새 명령 3개 추가.
- **Task 6:** 실제 PC 확인은 **사용자가 탐색기에서 설치 파일 직접 실행**. 저장 내용은 UNC `//localhost/c$/Users/ktgma/AppData/Roaming/com.local.desktopwidget/settings.json`으로 본다.

---

## 3. 환경과 함정

- **Claude 앱 AppData 가상화:** Claude 셸에서 실행한 dev·설치본은 `%APPDATA%`가 `...\Packages\Claude_pzs8sxrjxfjjc\LocalCache\Roaming\`으로 간다. 자세히: [settings-window-handoff.md](settings-window-handoff.md) 3장.
- `npm run tauri dev` 끝나면 이 프로젝트의 `desktop-widget.exe`·Vite `node.exe`가 남지 않았는지 확인 (남으면 다음 실행 실패). 사용자가 띄운 실제 위젯과 구분은 `Get-Process desktop-widget`의 `Path`.
- Git Bash에서 Windows 경로 역슬래시가 사라짐 → `/` 경로 사용.
- 서브에이전트 리뷰는 Opus 사용 (Fable은 크레딧 없으면 429).
- 이 세션에서 만든 `settings-panel` 브랜치는 처음에 `origin/main`을 upstream으로 잡았다가 풀었다. **push할 때 `git push -u origin settings-panel`** 로 같은 이름 원격 브랜치에 올린다.
- 사용자 PC 현재: 실제 설치본(3단계 리뷰 수정본), 주 모니터 가운데 1536×1000, `monitor: null`.

---

## 4. 새 세션 시작 문장 (복사해서 사용)

```
docs/notes/settings-panel-handoff.md 를 읽고, 설정 패널 계획(docs/superpowers/plans/2026-12-05-settings-panel.md)을
Task 1부터 executing-plans(inline)로 실행해 줘. Task마다 멈추고 확인받아 줘.
```
