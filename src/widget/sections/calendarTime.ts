import type { Day, ViewEvent } from "../../api/calendar";

const WEEKDAYS = ["일", "월", "화", "수", "목", "금", "토"];

/** "YYYY-MM-DD" → 그 날 로컬 00:00. */
function localDate(ymd: string): Date {
  const [y, m, d] = ymd.split("-").map(Number);
  return new Date(y, m - 1, d);
}

/** 끝 시각(ms). 종일은 끝 날짜(제외) 로컬 00:00. */
function endMs(e: ViewEvent): number {
  return e.allDay ? localDate(e.end).getTime() : new Date(e.end).getTime();
}

/** "종일" / 길이 0이면 "09:00" / 그 외 "14:00–15:30" (Rust가 준 로컬 시각 그대로). */
export function timeLabel(e: ViewEvent): string {
  if (e.allDay) return "종일";
  const s = e.start.slice(11, 16);
  return e.start === e.end ? s : `${s}–${e.end.slice(11, 16)}`;
}

/** 이미 끝난 일정인가 (흐리게 표시). 길이 0인 일정은 시작 시각이 지나면 끝난 것. */
export function isEventPast(e: ViewEvent, now: Date): boolean {
  return endMs(e) <= now.getTime();
}

/** 아직 안 끝난 일정 중 가장 가까운 끝까지 남은 ms (그때 다시 그려 흐림을 반영). 없으면 null. */
export function nextChangeMs(days: Day[], now: Date): number | null {
  const t = now.getTime();
  const left = days
    .flatMap((d) => d.events)
    .map((e) => endMs(e) - t)
    .filter((ms) => ms > 0);
  return left.length ? Math.min(...left) : null;
}

/** "월 12/7" */
export function dayTitle(d: Day): string {
  const dt = localDate(d.date);
  return `${WEEKDAYS[dt.getDay()]} ${dt.getMonth() + 1}/${dt.getDate()}`;
}
