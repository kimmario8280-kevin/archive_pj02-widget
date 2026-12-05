import { useEffect, useState } from "react";
import {
  addShortcut,
  deleteShortcut,
  getShortcuts,
  launchShortcut,
  pickPath,
  type ShortcutView,
} from "../../api/shortcuts";
import "./sections.css";

/** 자주 쓰는 프로그램 (FR-5.1, 5.2). 클릭하면 Rust가 저장된 경로를 확인한 뒤 실행한다. */
export function ShortcutSection() {
  const [items, setItems] = useState<ShortcutView[]>([]);
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    getShortcuts()
      .then(setItems)
      .catch((e) => setError(String(e)));
  }, []);

  /** 명령을 부르고 오류는 섹션 안에 보여 준다. */
  async function run(call: () => Promise<void>) {
    try {
      await call();
      setError(null);
    } catch (e) {
      setError(String(e));
    }
  }

  function add(directory: boolean) {
    return run(async () => {
      const path = await pickPath(directory);
      if (path === null) return; // 선택 창 취소
      setItems(await addShortcut(name, path));
      setName("");
    });
  }

  return (
    <div className="section-body">
      <div className="section-row">
        <input
          className="section-input"
          placeholder="이름(선택)"
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
        <button className="section-button" onClick={() => void add(false)}>
          파일 추가
        </button>
        <button className="section-button" onClick={() => void add(true)}>
          폴더 추가
        </button>
      </div>
      {error && <p className="section-error">{error}</p>}
      {items.length === 0 ? (
        <p className="section-empty">바로가기가 없습니다</p>
      ) : (
        <ul className="item-list">
          {items.map((s) => (
            <li key={s.id} className={s.missing ? "item missing" : "item"}>
              <button
                className="item-text item-link"
                title={s.path}
                onClick={() => run(async () => void (await launchShortcut(s.id)))}
              >
                {s.missing ? `⚠ ${s.name}` : s.name}
              </button>
              <button
                className="item-delete"
                aria-label="삭제"
                onClick={() => run(async () => setItems(await deleteShortcut(s.id)))}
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
