import { useEffect, useState } from "react";
import {
  addRuleImage,
  deleteRuleImage,
  getRuleImages,
  imageSrc,
  pickImage,
  replaceRuleImage,
  type RuleImageView,
} from "../../api/ruleImages";
import "./sections.css";

/** 개인 Rule 이미지 (FR-3.1~3.3). 여러 장을 칸 폭에 맞춰 보여 주고, 클릭하면 크게 본다. */
export function RuleImageSection() {
  const [items, setItems] = useState<RuleImageView[]>([]);
  const [error, setError] = useState<string | null>(null);
  /** 표시에 실패한(onError) 복사본 경로. 경로는 교체 때마다 바뀌므로 경로로 기억한다. */
  const [broken, setBroken] = useState<Set<string>>(new Set());
  const [enlarged, setEnlarged] = useState<string | null>(null);

  useEffect(() => {
    getRuleImages()
      .then(setItems)
      .catch((e) => setError(String(e)));
  }, []);

  useEffect(() => {
    if (enlarged === null) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setEnlarged(null);
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [enlarged]);

  /** 명령을 부르고 오류는 섹션 안에 보여 준다. */
  async function run(call: () => Promise<void>) {
    try {
      await call();
      setError(null);
    } catch (e) {
      setError(String(e));
    }
  }

  const add = () =>
    run(async () => {
      const path = await pickImage();
      if (path === null) return; // 선택 창 취소
      setItems(await addRuleImage(path));
    });

  const replace = (id: string) =>
    run(async () => {
      const path = await pickImage();
      if (path === null) return;
      setItems(await replaceRuleImage(id, path));
    });

  return (
    <div className="section-body">
      <div className="section-row">
        <button className="section-button" onClick={() => void add()}>
          + 이미지
        </button>
      </div>
      {error && <p className="section-error">{error}</p>}
      {items.length === 0 ? (
        <p className="section-empty">규칙 이미지를 추가하세요</p>
      ) : (
        <ul className="item-list">
          {items.map((img, i) => {
            const missing = img.missing || broken.has(img.path);
            return (
              <li key={img.id} className={missing ? "item rule-image missing" : "item rule-image"}>
                {missing ? (
                  <p className="section-warning rule-image-missing">⚠ 이미지 파일이 없습니다</p>
                ) : (
                  <img
                    className="rule-image-thumb"
                    src={imageSrc(img.path)}
                    alt={`규칙 이미지 ${i + 1}`}
                    onClick={() => setEnlarged(img.path)}
                    onError={() => setBroken((s) => new Set(s).add(img.path))}
                  />
                )}
                <div className="rule-image-actions">
                  <button className="section-button" onClick={() => void replace(img.id)}>
                    교체
                  </button>
                  <button
                    className="item-delete"
                    aria-label="삭제"
                    onClick={() => run(async () => setItems(await deleteRuleImage(img.id)))}
                  >
                    ✕
                  </button>
                </div>
              </li>
            );
          })}
        </ul>
      )}
      {enlarged !== null && (
        <div
          className="rule-image-overlay"
          role="dialog"
          aria-label="크게 보기"
          onClick={() => setEnlarged(null)}
        >
          <img src={imageSrc(enlarged)} alt="크게 본 규칙 이미지" />
        </div>
      )}
    </div>
  );
}
