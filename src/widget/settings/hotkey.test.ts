import { comboFromEvent, formatCombo } from "./hotkey";

const ev = (code: string, m: Partial<Record<"ctrlKey" | "altKey" | "shiftKey" | "metaKey", boolean>> = {}) =>
  ({ code, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...m });

test("builds ordered combo", () => {
  expect(comboFromEvent(ev("KeyW", { altKey: true, ctrlKey: true }))).toEqual({ combo: "Ctrl+Alt+W" });
  expect(comboFromEvent(ev("F5", { shiftKey: true, ctrlKey: true }))).toEqual({ combo: "Ctrl+Shift+F5" });
  expect(comboFromEvent(ev("Digit1", { altKey: true }))).toEqual({ combo: "Alt+1" });
});

test("uses_code_not_key_for_korean_ime", () => {
  expect(comboFromEvent({ ...ev("KeyW", { ctrlKey: true, altKey: true }), key: "ㅈ" } as never)).toEqual({ combo: "Ctrl+Alt+W" });
});

test("waits while only modifiers are down", () => {
  expect(comboFromEvent(ev("ControlLeft", { ctrlKey: true }))).toBeNull();
  expect(comboFromEvent(ev("AltRight", { altKey: true, ctrlKey: true }))).toBeNull();
  expect(comboFromEvent(ev("ShiftLeft", { shiftKey: true }))).toBeNull();
  expect(comboFromEvent(ev("MetaLeft", { metaKey: true }))).toBeNull();
});

test("rejects disallowed combos", () => {
  for (const e of [ev("KeyA", { shiftKey: true }), ev("KeyW"), ev("KeyW", { metaKey: true, ctrlKey: true }),
                   ev("KeyC", { ctrlKey: true }), ev("Space", { ctrlKey: true, altKey: true }), ev("F13", { ctrlKey: true })])
    expect(comboFromEvent(e)).toHaveProperty("error");
  expect(comboFromEvent(ev("KeyC", { ctrlKey: true, altKey: true }))).toEqual({ combo: "Ctrl+Alt+C" });
});

test("error messages match rust hotkey_rules", () => {
  expect(comboFromEvent(ev("KeyW", { metaKey: true, ctrlKey: true }))).toEqual({ error: "Win 키 조합은 쓸 수 없어요" });
  expect(comboFromEvent(ev("KeyW", { shiftKey: true }))).toEqual({ error: "Ctrl이나 Alt를 함께 눌러 주세요" });
  expect(comboFromEvent(ev("KeyS", { ctrlKey: true }))).toEqual({ error: "자주 쓰는 편집 단축키라 쓸 수 없어요" });
  expect(comboFromEvent(ev("Space", { ctrlKey: true }))).toEqual({ error: "쓸 수 없는 키예요 (A–Z, 0–9, F1–F12)" });
});

test("ctrl_or_alt_alone_is_enough", () => {
  expect(comboFromEvent(ev("KeyG", { ctrlKey: true }))).toEqual({ combo: "Ctrl+G" });
  expect(comboFromEvent(ev("KeyR", { altKey: true }))).toEqual({ combo: "Alt+R" });
});

test("some_f_keys_work_alone", () => {
  for (const k of ["F4", "F6", "F7", "F8", "F9", "F10"]) expect(comboFromEvent(ev(k))).toEqual({ combo: k });
});

test("common_f_keys_need_ctrl_or_alt", () => {
  for (const k of ["F1", "F2", "F3", "F5", "F11", "F12"]) {
    expect(comboFromEvent(ev(k))).toEqual({ error: "자주 쓰는 F키라 혼자 쓸 수 없어요 (F4, F6–F10만 가능)" });
    expect(comboFromEvent(ev(k, { ctrlKey: true }))).toEqual({ combo: `Ctrl+${k}` });
  }
  expect(comboFromEvent(ev("F4", { shiftKey: true }))).toEqual({ error: "Ctrl이나 Alt를 함께 눌러 주세요" });
  // 글자 F는 F키가 아니다
  expect(comboFromEvent(ev("KeyF"))).toEqual({ error: "Ctrl이나 Alt를 함께 눌러 주세요" });
});

test("alt_f4_is_refused", () => {
  expect(comboFromEvent(ev("F4", { altKey: true }))).toEqual({ error: "창 닫기 단축키(Alt+F4)라 쓸 수 없어요" });
  expect(comboFromEvent(ev("F4", { altKey: true, ctrlKey: true }))).toEqual({ combo: "Ctrl+Alt+F4" });
});

test("formats for display", () => expect(formatCombo("Ctrl+Alt+W")).toBe("Ctrl + Alt + W"));
