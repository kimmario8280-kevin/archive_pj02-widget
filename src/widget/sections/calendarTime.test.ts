import type { Day, ViewEvent } from "../../api/calendar";
import { dayTitle, isEventPast, nextChangeMs, timeLabel } from "./calendarTime";

const timed = (start: string, end: string, title = "일정"): ViewEvent => ({ calendarId: "a", title, allDay: false, start, end });
const allDay = (start: string, end: string, title = "종일"): ViewEvent => ({ calendarId: "a", title, allDay: true, start, end });
const day = (date: string, events: ViewEvent[]): Day => ({ date, isToday: false, isPast: false, known: true, events });

test("timeLabel: 종일 / 길이 0 / 시작–끝", () => {
  expect(timeLabel(allDay("2026-12-09", "2026-12-10"))).toBe("종일");
  expect(timeLabel(timed("2026-12-09T09:00:00+09:00", "2026-12-09T09:00:00+09:00"))).toBe("09:00");
  expect(timeLabel(timed("2026-12-09T14:00:00+09:00", "2026-12-09T15:30:00+09:00"))).toBe("14:00–15:30");
});

test("isEventPast: 끝난 일정만, 종일은 다음 날 0시(로컬)에", () => {
  const e = timed("2026-12-09T09:00:00+09:00", "2026-12-09T10:00:00+09:00");
  expect(isEventPast(e, new Date("2026-12-09T09:30:00+09:00"))).toBe(false); // 진행 중
  expect(isEventPast(e, new Date("2026-12-09T10:00:00+09:00"))).toBe(true);
  const a = allDay("2026-12-09", "2026-12-10");
  expect(isEventPast(a, new Date(2026, 11, 9, 23, 59))).toBe(false);
  expect(isEventPast(a, new Date(2026, 11, 10, 0, 0))).toBe(true);
});

test("nextChangeMs: 아직 안 끝난 일정 중 가장 가까운 끝, 모두 끝났으면 null", () => {
  const now = new Date("2026-12-09T10:00:00+09:00");
  const days = [
    day("2026-12-09", [
      timed("2026-12-09T08:00:00+09:00", "2026-12-09T09:00:00+09:00"),
      timed("2026-12-09T14:00:00+09:00", "2026-12-09T15:00:00+09:00"),
      timed("2026-12-09T09:30:00+09:00", "2026-12-09T10:30:00+09:00"),
    ]),
  ];
  expect(nextChangeMs(days, now)).toBe(30 * 60 * 1000);
  expect(nextChangeMs(days, new Date("2026-12-09T16:00:00+09:00"))).toBeNull();
  expect(nextChangeMs([], now)).toBeNull();
});

test("dayTitle: 요일 월/일", () => {
  expect(dayTitle(day("2026-12-07", []))).toBe("월 12/7");
  expect(dayTitle(day("2026-12-13", []))).toBe("일 12/13");
});
