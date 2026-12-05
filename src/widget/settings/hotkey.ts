/**
 * 단축키 녹음 규칙. Rust `hotkey_rules.rs`와 규칙·문구·검사 순서가 같아야 한다.
 * 형식: `Ctrl+Alt+Shift+<키>` 순서 고정, 키는 A–Z, 0–9, F1–F12.
 * 키 이름은 `e.code` 기준 (한글 입력 상태에서는 `e.key`가 `ㅈ` 같은 글자라서).
 */

type KeyInfo = Pick<KeyboardEvent, "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">;

const MODIFIER_CODE = /^(Control|Alt|Shift|Meta|OS)(Left|Right)?$/;

/** 수식키가 Ctrl 하나뿐일 때 거절하는 편집 단축키. */
const EDIT_KEYS = ["C", "V", "X", "Z", "A", "S"];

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
  if (!e.ctrlKey && !e.altKey) return { error: "Ctrl이나 Alt를 함께 눌러 주세요" };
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
