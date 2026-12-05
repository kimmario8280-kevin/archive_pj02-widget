import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import {
  addReminder,
  deleteReminder,
  getReminders,
  updateReminder,
  type Reminder,
} from "../../api/reminders";
import "./sections.css";

/** 오늘 잊지 말아야 할 내용 (FR-4.1~4.3). 로그도 자동 정리도 없다. */
export function ReminderSection() {
  const [items, setItems] = useState<Reminder[]>([]);
  const [text, setText] = useState("");
  const [editing, setEditingState] = useState<{ id: string; text: string } | null>(null);
  // Enter·Esc 직후 입력창이 사라지며 오는 blur가 다시 저장하지 않도록 최신 값을 ref로도 든다.
  const editingRef = useRef<{ id: string; text: string } | null>(null);
  const setEditing = (v: { id: string; text: string } | null) => {
    editingRef.current = v;
    setEditingState(v);
  };
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    getReminders()
      .then(setItems)
      .catch((e) => setError(String(e)));
  }, []);

  /** 명령 결과를 반영한다. 성공하면 true. */
  async function apply(call: Promise<Reminder[]>): Promise<boolean> {
    try {
      setItems(await call);
      setError(null);
      return true;
    } catch (e) {
      setError(String(e));
      return false;
    }
  }

  async function onAddKey(e: KeyboardEvent<HTMLInputElement>) {
    // 한글 조합 중의 Enter는 글자 확정용이라 무시한다.
    if (e.key !== "Enter" || e.nativeEvent.isComposing) return;
    if (await apply(addReminder(text))) setText("");
  }

  /** 수정 확정: 바뀌지 않았거나 비었으면 명령 없이 닫는다. */
  function commitEdit() {
    const cur = editingRef.current;
    if (!cur) return;
    const { id, text: next } = cur;
    setEditing(null);
    const before = items.find((r) => r.id === id)?.text;
    if (next.trim() === "" || next === before) return;
    void apply(updateReminder(id, next));
  }

  function onEditKey(e: KeyboardEvent<HTMLInputElement>) {
    if (e.nativeEvent.isComposing) return;
    if (e.key === "Enter") commitEdit();
    else if (e.key === "Escape") setEditing(null);
  }

  return (
    <div className="section-body">
      <input
        className="section-input"
        placeholder="잊지 말 것 추가"
        value={text}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={onAddKey}
      />
      {error && <p className="section-error">{error}</p>}
      {items.length === 0 ? (
        <p className="section-empty">잊지 말 것이 없습니다</p>
      ) : (
        <ul className="item-list">
          {items.map((r) => (
            <li key={r.id} className="item">
              {editing?.id === r.id ? (
                <input
                  className="section-input item-edit"
                  autoFocus
                  value={editing.text}
                  onChange={(e) => setEditing({ id: r.id, text: e.target.value })}
                  onKeyDown={onEditKey}
                  onBlur={commitEdit}
                />
              ) : (
                <span
                  className="item-text"
                  title="더블클릭해서 수정"
                  onDoubleClick={() => setEditing({ id: r.id, text: r.text })}
                >
                  {r.text}
                </span>
              )}
              <button
                className="item-delete"
                aria-label="삭제"
                onClick={() => apply(deleteReminder(r.id))}
              >
                ✕
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
