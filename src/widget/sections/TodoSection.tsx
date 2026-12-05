import { useEffect, useState, type KeyboardEvent } from "react";
import {
  addTodo,
  deleteTodo,
  formatMD,
  getTodos,
  onTodosChanged,
  toggleTodo,
  type Todo,
  type TodosResponse,
} from "../../api/todos";
import "./sections.css";

export function TodoSection() {
  const [todos, setTodos] = useState<Todo[]>([]);
  const [text, setText] = useState("");
  const [logError, setLogError] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    getTodos()
      .then(setTodos)
      .catch((e) => setError(String(e)));
  }, []);

  // 아침 정리처럼 Rust가 목록을 바꾸면 이벤트로 받는다 (polling 없음).
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let gone = false;
    onTodosChanged(setTodos).then((u) => {
      if (gone) u();
      else unlisten = u;
    });
    return () => {
      gone = true;
      unlisten?.();
    };
  }, []);

  /** 명령 결과를 반영한다. 성공하면 true. */
  async function apply(call: Promise<TodosResponse>): Promise<boolean> {
    try {
      const r = await call;
      setTodos(r.todos);
      setLogError(r.logError);
      setError(null);
      return true;
    } catch (e) {
      setError(String(e));
      return false;
    }
  }

  async function onKeyDown(e: KeyboardEvent<HTMLInputElement>) {
    // 한글 조합 중의 Enter는 글자 확정용이라 무시한다 (두 번 등록 방지).
    if (e.key !== "Enter" || e.nativeEvent.isComposing) return;
    if (await apply(addTodo(text))) setText("");
  }

  return (
    <div className="section-body">
      <input
        className="section-input"
        placeholder="할일 추가"
        value={text}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={onKeyDown}
      />
      {logError && (
        <p className="section-warning" title={logError}>
          ⚠ 로그 기록 실패
        </p>
      )}
      {error && <p className="section-error">{error}</p>}
      {todos.length === 0 ? (
        <p className="section-empty">할일이 없습니다</p>
      ) : (
        <ul className="item-list">
          {todos.map((t) => (
            <li key={t.id} className={t.completedAt ? "item done" : "item"}>
              <input
                type="checkbox"
                checked={t.completedAt !== null}
                onChange={() => apply(toggleTodo(t.id))}
              />
              <span className="item-text">{t.text}</span>
              <span className="item-date">
                {t.completedAt
                  ? `${formatMD(t.createdAt)} → ${formatMD(t.completedAt)}`
                  : formatMD(t.createdAt)}
              </span>
              <button
                className="item-delete"
                aria-label="삭제"
                onClick={() => apply(deleteTodo(t.id))}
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
