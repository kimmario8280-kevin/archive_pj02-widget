import "./sections.css";

/** 어느 캘린더의 일정인지 알려 주는 색 점. 색만으로 구별하지 않게 이름을 함께 단다. */
export function CalendarDot({ color, name }: { color: number; name: string }) {
  return <span className={`cal-dot color-${color}`} role="img" aria-label={name} title={name} />;
}
