import type { ComponentType, CSSProperties } from "react";
import { FavoriteSection } from "./sections/FavoriteSection";
import { RuleImageSection } from "./sections/RuleImageSection";
import { ShortcutSection } from "./sections/ShortcutSection";
import { ReminderSection } from "./sections/ReminderSection";
import { TodoSection } from "./sections/TodoSection";
import "./WidgetLayout.css";

const COLUMNS: [string, string][] = [
  ["오늘일정", "할일"],
  ["개인 Rule", "오늘 잊지 말아야 할 내용"],
  ["자주 쓰는 프로그램", "웹사이트 즐겨찾기"],
];

/** 섹션 제목 → 본문. 아직 없는 섹션은 제목만 보인다. */
const BODIES: Partial<Record<string, ComponentType>> = {
  할일: TodoSection,
  "개인 Rule": RuleImageSection,
  "오늘 잊지 말아야 할 내용": ReminderSection,
  "자주 쓰는 프로그램": ShortcutSection,
  "웹사이트 즐겨찾기": FavoriteSection,
};

export function WidgetLayout({ opacity }: { opacity: number }) {
  const style = { "--widget-bg-alpha": String(opacity) } as CSSProperties;
  return (
    <div className="widget" data-testid="widget" style={style}>
      {COLUMNS.map((sections, i) => (
        <div className="widget-col" data-testid={`col-${i + 1}`} key={i}>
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
    </div>
  );
}
