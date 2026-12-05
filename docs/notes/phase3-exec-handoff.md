# 3단계 실행 인계 (설계·계획 완료 → Task 1부터 실행)

> 작성일: 2026-12-05 · 설계·계획을 쓴 세션에서 작성
> 새 세션은 **이 문서 → [계획](../superpowers/plans/2026-12-05-phase3-rule-images.md) → [3단계 설계](../superpowers/specs/2026-12-05-phase3-rule-images-design.md) → [phase3-handoff.md](phase3-handoff.md) 5장(환경 함정)** 순서로 읽고 시작한다.

---

## 0. 한눈에 보기

| 항목 | 상태 |
|------|------|
| brainstorming | ✅ 완료 — 결정 12개는 설계 문서 2장 |
| 설계 문서 | ✅ 사용자 확정, 커밋 `0654622` |
| 계획 | ✅ 작성·커밋. **사용자 최종 승인 전** → 새 세션 첫 메시지에서 "계획대로 Task 1 시작해도 되는지" 한 번 확인 |
| 실행 | ⏳ Task 1부터 (코드 변경 아직 없음) |
| 브랜치 | `phase3-rule-images` (push 안 함) |
| 테스트 기준선 | Rust 69개, 프론트 21개 통과, `tsc` 통과, 빌드 경고 0 (2단계 끝 기준) |
| 설치본 | 2단계 최종 코드(`8d3530a`) 빌드, 꺼져 있음 |

**⚠ 일하는 방식:** executing-plans(inline). **Task 하나 끝날 때마다 멈추고 사용자 확인.** 계획과 다르게 한 것은 "Ruling"으로 기록. 진행 기록 `.superpowers/sdd/2026-12-05-phase3-rule-images/progress.md`(git 무시).

---

## 1. 범위가 처음 인계 문서보다 커졌다 (사용자 결정 A+D)

처음 범위는 FR-3(이미지 표시·등록·교체)뿐이었다. 사용자의 실제 이미지가 **글자가 많은 인포그래픽(약 1500×930, "파일 관리 규칙")**이라 지금 창(1200×520)의 Rule 칸(약 390×210)에서는 읽을 수 없다. 그래서 아래를 함께 넣기로 했다.

- **큰 창:** 보조 모니터 **DISPLAY2**(왼쪽, 1920×1080, 작업 영역 1920×1032) **가운데 1536×1000**. 없으면 주 모니터 가운데. 코드 기본값은 `monitor: null`(주 모니터), 사용자 PC의 settings.json에만 DISPLAY2를 적는다.
- **칸 경계 끌기**(5개) → 손을 떼면 `save_layout`으로 저장. 잠금과 상관없이 항상 가능(잠금 UI는 5단계).
- **크게 보기:** 이미지 클릭 → 위젯 전체를 덮는 오버레이, 클릭/Esc로 닫기.
- 이미지 **여러 장·삭제·교체 있음, 순서 바꾸기 없음**, **4000px 초과 거절**(`ruleImageMaxPx`).
- 기술: asset 프로토콜(`protocol-asset`), 직접 구현한 경계 끌기, `imagesize` 크레이트.
- 바탕화면 아이콘이 창 영역 안에 있으면 가려지는 것은 사용자가 감수.

이 PC 모니터 (2026-12-05 확인, 배율 100%):

| 모니터 | 해상도 | 작업 영역 |
|---|---|---|
| `\\.\DISPLAY1` (주) | 1920×1200 | 1920×1152 |
| `\\.\DISPLAY2` (왼쪽, x=-1920) | 1920×1080 | 1920×1032 |

---

## 2. 계획 요약 (Task 7개)

| Task | 내용 | 멈춤 포인트 |
|---|---|---|
| 1 | `protocol-asset` + `imagesize` 추가, assetProtocol scope **실측** | **다운로드 전 사용자 승인** |
| 2 | 설정: `window`, `layout`, `ruleImageMaxPx`, sanitize, `save_layout` | |
| 3 | Rust `rule_images.rs`: 등록·교체·삭제 | |
| 4 | 프론트 Rule 섹션 + 크게 보기 | |
| 5 | 창 배치 `pick_monitor`·`centered` | dev 실행 시 settings.json 백업·복원 |
| 6 | 칸 경계 끌기(`split.ts`의 `resizePair`) + 저장 | |
| 7 | release 빌드·설치, 수동 점검, 메모리 실측, `phase3-checks.md`, CLAUDE.md | **설치 전 사용자 확인**, 실데이터 백업 |

그다음(계획 밖): 가장 강한 모델 서브에이전트로 전체 브랜치 리뷰 → Important 수정 → push·PR(사용자 확인).

---

## 3. 아직 모르는 것 (추측하지 말고 실측)

1. **Tauri 2의 `$APPDATA`가 가리키는 폴더** — 계획은 `$APPDATA/images/**`(= 앱 식별자 폴더라고 가정). Task 1 Step 4에서 `images\` 안 파일은 200, 바깥 파일은 거절되는지 CDP로 확인. 다르면 `$APPDATA/com.local.desktopwidget/images/**`로 바꿔 재확인하고 Ruling 기록.
2. **`imagesize`가 PNG CRC를 검사하는지** — 테스트 헬퍼는 CRC 0으로 만든다. 실패하면 올바른 CRC로 바꾸고 Ruling.
3. **모니터 이름이 재부팅·재연결 후에도 같은지** — Task 5는 못 찾으면 startup.log에 연결된 모니터 이름을 남긴다. Task 7에서 사용자 협조로 확인, 못 하면 "미확인".
4. **이미지 표시 시 WebView 메모리** — 1500×930 디코딩 약 5.6MB 추정. Task 7에서 실측(목표 Private ≤ 200MB, 2단계 157MB).

---

## 4. 주의 (이번 세션에서 새로 알게 된 것)

- 사용자가 보여 준 화면 캡처는 **보조 모니터(DISPLAY2)** 화면이었다. "화면"이라고 하면 어느 모니터인지 확인할 것.
- 칸 경계·창 크기 관련 값은 모두 settings.json에. 설정 **전체** 저장 명령은 아직 없다(5단계). 이번엔 `save_layout`만 만든다.
- 그 밖의 환경 함정(설치본 켜져 있으면 dev 바로 종료, dev 프로세스 정리, PowerShell 한글·JSON, 파일 선택 창 자동 조작 금지 등)은 [phase3-handoff.md](phase3-handoff.md) 5장 그대로.

---

## 5. 새 세션 시작 문장 (복사해서 사용)

```
docs/notes/phase3-exec-handoff.md 를 읽고 3단계 계획(docs/superpowers/plans/2026-12-05-phase3-rule-images.md)을
executing-plans(inline)로 Task 1부터 실행해 줘. 브랜치는 phase3-rule-images 야. Task마다 멈추고 확인받아 줘.
```
