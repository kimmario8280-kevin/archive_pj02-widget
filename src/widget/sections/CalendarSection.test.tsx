import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import type { CalendarStatus, CalendarView, Day, ViewEvent } from "../../api/calendar";
import { mockInvoke } from "../../test/mockInvoke";
import { CalendarSection } from "./CalendarSection";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));

// 시계만 가짜로 (setTimeout은 진짜 — userEvent가 멈추지 않게)
beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date("2026-12-09T10:00:00+09:00")); // 수요일
});
afterEach(() => vi.useRealTimers());

const timed = (title: string, s: string, e: string, calendarId = "a"): ViewEvent => ({
  calendarId,
  title,
  allDay: false,
  start: `2026-12-09T${s}:00+09:00`,
  end: `2026-12-09T${e}:00+09:00`,
});
const LEGEND = [
  { id: "a", name: "개인", color: 0 },
  { id: "b", name: "업무", color: 1 },
];
const item = (id: string, name: string, color: number, lastError: string | null = null) => ({
  id,
  name,
  color,
  lastAttempt: "2026-12-09T08:00:00",
  lastSuccess: "2026-12-09T08:00:00",
  lastError,
});
const day = (date: string, events: ViewEvent[] = [], extra: Partial<Day> = {}): Day => ({
  date,
  isToday: false,
  isPast: false,
  known: true,
  events,
  ...extra,
});
const view = (today: Day, week: Partial<CalendarView["week"]> = {}): CalendarView => ({
  hasCache: true,
  calendars: LEGEND,
  today,
  week: {
    isNext: false,
    days: ["2026-12-07", "2026-12-08", "2026-12-09", "2026-12-10", "2026-12-11"].map((d) => day(d)),
    ...week,
  },
});
const ok: CalendarStatus = {
  refreshing: false,
  lastSuccess: "2026-12-09T08:00:00",
  calendars: [item("a", "개인", 0), item("b", "업무", 1)],
};
const sorted = [
  { calendarId: "a", title: "종일 일", allDay: true, start: "2026-12-09", end: "2026-12-10" },
  timed("오전 회의", "09:00", "09:30"),
  timed("오후 회의", "14:00", "15:00"),
];

test("empty_list_shows_add_hint_and_disables_refresh", async () => {
  mockInvoke({
    get_calendar_view: { ...view(day("2026-12-09")), calendars: [] },
    get_calendar_status: { refreshing: false, lastSuccess: null, calendars: [] },
  });
  render(<CalendarSection />);
  expect(await screen.findByText("⚙ 설정에서 캘린더를 추가해 주세요")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "새로고침" })).toBeDisabled();
});

test("legend_shows_each_calendar", async () => {
  mockInvoke({ get_calendar_view: view(day("2026-12-09")), get_calendar_status: ok });
  render(<CalendarSection />);
  await screen.findByText("개인");
  const legend = document.querySelector<HTMLElement>(".cal-legend")!;
  expect(legend.textContent).toBe("개인업무");
  expect(within(legend).getByRole("img", { name: "업무" })).toHaveClass("cal-dot", "color-1");
});

test("event_row_has_dot_of_its_calendar", async () => {
  mockInvoke({
    get_calendar_view: view(day("2026-12-09", [timed("팀 회의", "14:00", "15:00", "b")])),
    get_calendar_status: ok,
  });
  render(<CalendarSection />);
  const row = (await screen.findByText("팀 회의")).closest("li")!;
  const dot = within(row).getByRole("img", { name: "업무" });
  expect(dot).toHaveClass("color-1");
  expect(dot).toHaveAttribute("title", "업무");
});

test("header_shows_failure_if_any_calendar_failed", async () => {
  mockInvoke({
    get_calendar_view: view(day("2026-12-09")),
    get_calendar_status: { ...ok, calendars: [item("a", "개인", 0), item("b", "업무", 1, "timeout")] },
  });
  render(<CalendarSection />);
  expect(await screen.findByText("08:00 · 실패")).toBeInTheDocument();
});

test("shows_today_sorted", async () => {
  mockInvoke({ get_calendar_view: view(day("2026-12-09", sorted, { isToday: true })), get_calendar_status: ok });
  render(<CalendarSection />);
  await screen.findByText("오전 회의");
  const items = within(document.querySelector<HTMLElement>(".cal-list")!).getAllByRole("listitem").map((li) => li.textContent);
  expect(items).toEqual(["종일종일 일", "09:00–09:30오전 회의", "14:00–15:00오후 회의"]);
});

test("empty_today_text", async () => {
  mockInvoke({ get_calendar_view: view(day("2026-12-09")), get_calendar_status: ok });
  render(<CalendarSection />);
  expect(await screen.findByText("오늘 일정 없음")).toBeInTheDocument();
});

test("unknown_day_text", async () => {
  mockInvoke({ get_calendar_view: view(day("2026-12-09", [], { known: false })), get_calendar_status: ok });
  render(<CalendarSection />);
  expect(await screen.findByText("일정을 불러오지 못했어요")).toBeInTheDocument();
});

test("week_tab_shows_five_days_and_next_label", async () => {
  const days = ["2026-12-14", "2026-12-15", "2026-12-16", "2026-12-17", "2026-12-18"].map((d) => day(d));
  mockInvoke({ get_calendar_view: view(day("2026-12-09"), { isNext: true, days }), get_calendar_status: ok });
  render(<CalendarSection />);
  await userEvent.click(await screen.findByRole("tab", { name: "이번 주" }));
  for (const t of ["월 12/14", "화 12/15", "수 12/16", "목 12/17", "금 12/18"]) {
    expect(screen.getByText(t)).toBeInTheDocument();
  }
  expect(screen.getByText("다음 주")).toBeInTheDocument();
  expect(screen.getAllByText("일정 없음")).toHaveLength(5);
});

test("past_event_dimmed", async () => {
  mockInvoke({ get_calendar_view: view(day("2026-12-09", sorted, { isToday: true })), get_calendar_status: ok });
  render(<CalendarSection />);
  expect((await screen.findByText("오전 회의")).closest("li")).toHaveClass("is-past");
  expect(screen.getByText("오후 회의").closest("li")).not.toHaveClass("is-past");
  expect(screen.getByText("종일 일").closest("li")).not.toHaveClass("is-past");
});

test("failure_without_success_label", async () => {
  mockInvoke({
    get_calendar_view: view(day("2026-12-09")),
    get_calendar_status: { refreshing: false, lastSuccess: null, calendars: [item("a", "개인", 0, "http:404")] },
  });
  render(<CalendarSection />);
  expect(await screen.findByText("실패")).toBeInTheDocument();
});

test("refresh_button_calls_and_disables", async () => {
  mockInvoke({ get_calendar_view: view(day("2026-12-09")), get_calendar_status: ok });
  let finish!: (s: CalendarStatus) => void;
  const base = vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation((cmd: string, args?: unknown) =>
    cmd === "refresh_calendar" ? new Promise((r) => (finish = r as typeof finish)) : base(cmd, args as never),
  );
  render(<CalendarSection />);
  const btn = await screen.findByRole("button", { name: "새로고침" });
  await userEvent.click(btn);
  expect(invoke).toHaveBeenCalledWith("refresh_calendar");
  expect(btn).toBeDisabled();
  await act(async () => finish(ok));
  expect(btn).toBeEnabled();
});

test("empty_title_shows_placeholder", async () => {
  mockInvoke({
    get_calendar_view: view(day("2026-12-09", [timed("", "14:00", "15:00")])),
    get_calendar_status: ok,
  });
  render(<CalendarSection />);
  expect(await screen.findByText("(제목 없음)")).toBeInTheDocument();
});

test("today_tab_is_default", async () => {
  mockInvoke({ get_calendar_view: view(day("2026-12-09")), get_calendar_status: ok });
  render(<CalendarSection />);
  const tab = await screen.findByRole("tab", { name: "오늘" });
  expect(tab).toHaveAttribute("aria-selected", "true");
  expect(within(screen.getByRole("tablist")).getAllByRole("tab")).toHaveLength(2);
});
