import { useEffect, useState, type KeyboardEvent } from "react";
import {
  addFavorite,
  deleteFavorite,
  getFavorites,
  openFavorite,
  type Favorite,
} from "../../api/favorites";
import "./sections.css";

/** 웹사이트 즐겨찾기 (FR-6.1, 6.2). 클릭하면 Rust가 기본 브라우저로 연다. */
export function FavoriteSection() {
  const [items, setItems] = useState<Favorite[]>([]);
  const [name, setName] = useState("");
  const [url, setUrl] = useState("");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    getFavorites()
      .then(setItems)
      .catch((e) => setError(String(e)));
  }, []);

  async function add() {
    try {
      setItems(await addFavorite(name, url));
      setName("");
      setUrl("");
      setError(null);
    } catch (e) {
      setError(String(e));
    }
  }

  function onUrlKey(e: KeyboardEvent<HTMLInputElement>) {
    if (e.key === "Enter" && !e.nativeEvent.isComposing) void add();
  }

  /** 명령을 부르고 오류는 섹션 안에 보여 준다. */
  async function run(call: () => Promise<void>) {
    try {
      await call();
      setError(null);
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <div className="section-body">
      <div className="section-row">
        <input
          className="section-input fav-name"
          placeholder="이름(선택)"
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
        <input
          className="section-input"
          placeholder="https://…"
          value={url}
          onChange={(e) => setUrl(e.target.value)}
          onKeyDown={onUrlKey}
        />
        <button className="section-button" onClick={() => void add()}>
          추가
        </button>
      </div>
      {error && <p className="section-error">{error}</p>}
      {items.length === 0 ? (
        <p className="section-empty">즐겨찾기가 없습니다</p>
      ) : (
        <ul className="item-list">
          {items.map((f) => (
            <li key={f.id} className="item">
              <button className="item-text item-link" title={f.url} onClick={() => run(async () => void (await openFavorite(f.id)))}>
                {f.name}
              </button>
              <button
                className="item-delete"
                aria-label="삭제"
                onClick={() => run(async () => setItems(await deleteFavorite(f.id)))}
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
