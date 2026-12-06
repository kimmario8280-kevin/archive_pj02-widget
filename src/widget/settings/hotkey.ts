/**
 * 단축키 녹음 규칙. Rust `hotkey_rules.rs`와 규칙·문구·검사 순서가 같아야 한다.
 * 형식: `Ctrl+Alt+Shift+<키>` 순서 고정, 키는 A–Z, 0–9, F1–F12. Ctrl·Alt 중 하나는 필수,
 * 단 F4·F6–F10은 혼자 써도 된다. Alt+F4(창 닫기)는 거절.
 * 키 이름은 `e.code` 기준 (한글 입력 상태에서는 `e.key`가 `ㅈ` 같은 글자라서).
 */

type KeyInfo = Pick<KeyboardEvent, "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">;

const MODIFIER_CODE = /^(Control|Alt|Shift|Meta|OS)(Left|Right)?$/;

/** 수식키가 Ctrl 하나뿐일 때 거절하는 편집 단축키. */
const EDIT_KEYS = ["C", "V", "X", "Z", "A", "S"];

/** 수식키 없이 혼자 쓸 수 있는 F키 (F1·F2·F3·F5·F11·F12는 전역으로 빼앗지 않는다). */
const SOLO_F_KEYS = ["F4", "F6", "F7", "F8", "F9", "F10"];

const NEED_CTRL_OR_ALT = "Ctrl이나 Alt를 함께 눌러 주세요";
const COMMON_F_KEY = "자주 쓰는 F키라 혼자 쓸 수 없어요 (F4, F6–F10만 가능)";
const ALT_F4 = "창 닫기 단축키(Alt+F4)라 쓸 수 없어요";

/** `KeyA`→`A`, `Digit1`→`1`, `F1`~`F12` 그대로. 그 밖은 null. */
function keyName(code: string): string | null {
  let m = /^Key([A-Z])$/.exec(code);
  if (m) return m[1];
  m = /^Digit([0-9])$/.exec(code);
  if (m) return m[1];
  m = /^F([1-9]|1[0-2])$/.exec(code);
  if (m) return code;
  return null;
}

/**
 * 키 이벤트 → 조합 문자열. 수식키만 눌린 상태면 null(다음 키를 기다림).
 * 규칙에 어긋나면 화면에 보일 오류 문구.
 */
export function comboFromEvent(e: KeyInfo): { combo: string } | { error: string } | null {
  if (MODIFIER_CODE.test(e.code)) return null;
  if (e.metaKey) return { error: "Win 키 조합은 쓸 수 없어요" };
  const key = keyName(e.code);
  if (!key) return { error: "쓸 수 없는 키예요 (A–Z, 0–9, F1–F12)" };
  if (!e.ctrlKey && !e.altKey) {
    const isF = key.length > 1 && key.startsWith("F"); // 글자 F 제외
    if (isF && !e.shiftKey && SOLO_F_KEYS.includes(key)) return { combo: key };
    if (isF && !e.shiftKey) return { error: COMMON_F_KEY };
    return { error: NEED_CTRL_OR_ALT };
  }
  if (e.altKey && !e.ctrlKey && !e.shiftKey && key === "F4") return { error: ALT_F4 };
  if (e.ctrlKey && !e.altKey && !e.shiftKey && EDIT_KEYS.includes(key))
    return { error: "자주 쓰는 편집 단축키라 쓸 수 없어요" };
  const parts: string[] = [];
  if (e.ctrlKey) parts.push("Ctrl");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  parts.push(key);
  return { combo: parts.join("+") };
}

/** 화면 표시용: `"Ctrl+Alt+W"` → `"Ctrl + Alt + W"`. */
export function formatCombo(combo: string): string {
  return combo.split("+").join(" + ");
}
