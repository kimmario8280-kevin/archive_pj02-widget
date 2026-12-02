import type { CSSProperties } from "react";
import "./WidgetLayout.css";

const COLUMNS: [string, string][] = [
  ["오늘일정", "할일"],
  ["개인 Rule", "오늘 잊지 말아야 할 내용"],
  ["자주 쓰는 프로그램", "웹사이트 즐겨찾기"],
];

export function WidgetLayout({ opacity }: { opacity: number }) {
  const style = { "--widget-bg-alpha": String(opacity) } as CSSProperties;
  return (
    <div className="widget" data-testid="widget" style={style}>
      {COLUMNS.map((sections, i) => (
        <div className="widget-col" data-testid={`col-${i + 1}`} key={i}>
          {sections.map((title) => (
            <section className="widget-section" key={title}>
              <h2>{title}</h2>
            </section>
          ))}
        </div>
      ))}
    </div>
  );
}
