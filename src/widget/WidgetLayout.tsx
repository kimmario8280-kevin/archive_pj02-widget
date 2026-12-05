import { useRef, useState, type ComponentType, type CSSProperties, type PointerEvent } from "react";
import { bringWidgetToFront, saveLayout, type Layout } from "../api/settings";
import { CalendarSection } from "./sections/CalendarSection";
import { FavoriteSection } from "./sections/FavoriteSection";
import { RuleImageSection } from "./sections/RuleImageSection";
import { ShortcutSection } from "./sections/ShortcutSection";
import { ReminderSection } from "./sections/ReminderSection";
import { TodoSection } from "./sections/TodoSection";
import { SettingsPanel } from "./settings/SettingsPanel";
import { resizePair } from "./split";
import "./WidgetLayout.css";

const COLUMNS: [string, string][] = [
  ["오늘일정", "할일"],
  ["개인 Rule", "오늘 잊지 말아야 할 내용"],
  ["자주 쓰는 프로그램", "웹사이트 즐겨찾기"],
];

/** 섹션 제목 → 본문. 아직 없는 섹션은 제목만 보인다. */
const BODIES: Partial<Record<string, ComponentType>> = {
  오늘일정: CalendarSection,
  할일: TodoSection,
  "개인 Rule": RuleImageSection,
  "오늘 잊지 말아야 할 내용": ReminderSection,
  "자주 쓰는 프로그램": ShortcutSection,
  "웹사이트 즐겨찾기": FavoriteSection,
};

/** 칸 최소 크기(px). */
const MIN_WIDTH = 160;
const MIN_HEIGHT = 80;

/** 끌고 있는 경계: 열 경계 k(열 k와 k+1 사이) 또는 열 i 안의 위·아래 경계. */
type Drag =
  | { kind: "col"; k: number; start: number; from: Layout }
  | { kind: "row"; i: number; start: number; from: Layout };

const sum = (v: number[]) => v.reduce((a, b) => a + b, 0);

/** 비율이 사실상 같은지 (끌었다 제자리로 와도 부동소수 오차가 남을 수 있음). */
const near = (a: number, b: number) => Math.abs(a - b) < 1e-9;
const sameLayout = (a: Layout, b: Layout) =>
  a.columns.every((c, i) => near(c, b.columns[i])) &&
  a.rows.every((r, i) => r.every((v, j) => near(v, b.rows[i][j])));
const pct = (part: number, total: number) => `${(part / total) * 100}%`;

export function WidgetLayout({ opacity: initialOpacity, layout: initial }: { opacity: number; layout: Layout }) {
  const [layout, setLayout] = useState(initial);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [opacity, setOpacity] = useState(initialOpacity);
  const widgetRef = useRef<HTMLDivElement>(null);
  const drag = useRef<Drag | null>(null);
  const latest = useRef(layout);
  latest.current = layout;

  const style = {
    "--widget-bg-alpha": String(opacity),
    gridTemplateColumns: layout.columns.map((c) => `${c}fr`).join(" "),
  } as CSSProperties;

  function begin(e: PointerEvent<HTMLDivElement>, d: Drag) {
    e.preventDefault();
    e.currentTarget.setPointerCapture?.(e.pointerId);
    drag.current = d;
  }

  /** 화면 값을 바꾸고, 놓을 때 저장할 값으로도 기억한다(다시 그리기 전에도 최신). */
  function apply(next: Layout) {
    latest.current = next;
    setLayout(next);
  }

  function move(e: PointerEvent<HTMLDivElement>) {
    const d = drag.current;
    const box = widgetRef.current?.getBoundingClientRect();
    if (!d || !box) return;
    const { columns, rows } = d.from;
    if (d.kind === "col") {
      const pair: [number, number] = [columns[d.k], columns[d.k + 1]];
      const pairPx = (sum(pair) / sum(columns)) * box.width;
      const next = resizePair(pair, e.clientX - d.start, pairPx, MIN_WIDTH);
      const cols = [...columns];
      cols[d.k] = next[0];
      cols[d.k + 1] = next[1];
      apply({ columns: cols, rows });
    } else {
      const pair: [number, number] = [rows[d.i][0], rows[d.i][1]];
      const next = resizePair(pair, e.clientY - d.start, box.height, MIN_HEIGHT);
      apply({ columns, rows: rows.map((r, j) => (j === d.i ? next : r)) });
    }
  }

  function end(e: PointerEvent<HTMLDivElement>) {
    const d = drag.current;
    if (!d) return;
    move(e);
    drag.current = null;
    if (sameLayout(latest.current, d.from)) return; // 움직이지 않았거나 제자리로 돌아옴
    // 놓을 때 한 번만 저장. 실패해도 화면 값은 유지한다.
    saveLayout(latest.current).catch((err) => console.error("칸 크기를 저장하지 못했습니다", err));
  }

  const handlers = { onPointerMove: move, onPointerUp: end, onPointerCancel: end };
  const total = sum(layout.columns);
  let left = 0;

  return (
    <div className="widget" data-testid="widget" style={style} ref={widgetRef}>
      {COLUMNS.map((sections, i) => (
        <div
          className="widget-col"
          data-testid={`col-${i + 1}`}
          key={i}
          style={{ gridTemplateRows: layout.rows[i].map((r) => `${r}fr`).join(" ") }}
        >
          {sections.map((title) => {
            const Body = BODIES[title];
            return (
              <section className="widget-section" key={title}>
                <h2>{title}</h2>
                {Body && <Body />}
              </section>
            );
          })}
        </div>
      ))}
      {layout.columns.slice(0, 2).map((_, k) => {
        left += layout.columns[k];
        return (
          <div
            key={`col-${k}`}
            className="split split-col"
            data-testid={`split-col-${k + 1}`}
            role="separator"
            aria-orientation="vertical"
            style={{ left: pct(left, total) }}
            onPointerDown={(e) => begin(e, { kind: "col", k, start: e.clientX, from: layout })}
            {...handlers}
          />
        );
      })}
      {layout.rows.map((r, i) => {
        const colLeft = sum(layout.columns.slice(0, i));
        return (
          <div
            key={`row-${i}`}
            className="split split-row"
            data-testid={`split-row-${i + 1}`}
            role="separator"
            aria-orientation="horizontal"
            style={{
              left: pct(colLeft, total),
              width: pct(layout.columns[i], total),
              top: pct(r[0], sum(r)),
            }}
            onPointerDown={(e) => begin(e, { kind: "row", i, start: e.clientY, from: layout })}
            {...handlers}
          />
        );
      })}
      <button className="widget-gear" aria-label="설정" title="설정" onClick={() => {
          setSettingsOpen(true);
          bringWidgetToFront().catch(() => {}); // 실패해도 패널은 연다
        }}>
        ⚙
      </button>
      {settingsOpen && (
        <SettingsPanel onClose={() => setSettingsOpen(false)} opacity={opacity} onOpacityChange={setOpacity} />
      )}
    </div>
  );
}
