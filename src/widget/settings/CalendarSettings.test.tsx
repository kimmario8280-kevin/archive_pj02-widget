import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import type { CalendarStatus } from "../../api/calendar";
import { mockInvoke } from "../../test/mockInvoke";
import { CalendarSettings } from "./CalendarSettings";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const FAKE_URL = "https://calendar.google.com/calendar/ical/fake%40example.com/private-0000/basic.ics";
const item = (id: string, name: string, color: number, lastError: string | null = null) => ({
  id,
  name,
  color,
  lastAttempt: "2026-12-09T08:00:00",
  lastSuccess: "2026-12-09T08:00:00",
  lastError,
});
const status = (...calendars: CalendarStatus["calendars"]): CalendarStatus => ({
  refreshing: false,
  lastSuccess: null,
  calendars,
});
const NONE = status();
const TWO = status(item("a", "개인", 0), item("b", "업무", 1, "timeout"));
const SETTINGS = { calendarRefreshTimes: ["08:00", "12:00"] };

function setup(over: Record<string, unknown> = {}) {
  mockInvoke({ get_calendar_status: NONE, get_settings: SETTINGS, ...over });
  render(<CalendarSettings />);
}
const nameInput = () => screen.findByLabelText("캘린더 이름");
const urlInput = () => screen.getByLabelText("ICS 주소");
const addButton = () => screen.getByRole("button", { name: "캘린더 추가" });
const row = async (name: string) => (await screen.findByRole("img", { name })).closest("li")!;

test("lists_calendars_with_status", async () => {
  setup({ get_calendar_status: TWO });
  const a = await row("개인");
  expect(within(a).getByText("마지막 갱신 08:00 · 성공")).toBeInTheDocument();
  expect(within(a).getByRole("button", { name: "개인 이름 바꾸기" })).toBeInTheDocument();
  expect(within(a).getByRole("button", { name: "개인 지우기" })).toBeInTheDocument();
  expect(within(await row("업무")).getByText("마지막 갱신 08:00 · 실패 (시간 초과)")).toBeInTheDocument();
});

test("add_sends_name_and_url_then_clears", async () => {
  setup({ add_calendar: status(item("a", "개인", 0)) });
  const name = await nameInput();
  expect(name).toHaveAttribute("maxlength", "10");
  expect(urlInput()).toHaveAttribute("type", "password");
  expect(urlInput()).toHaveAttribute("autocomplete", "off");
  expect(addButton()).toBeDisabled();
  await userEvent.type(name, "개인");
  expect(addButton()).toBeDisabled();
  await userEvent.type(urlInput(), FAKE_URL);
  await userEvent.click(addButton());
  expect(invoke).toHaveBeenCalledWith("add_calendar", { name: "개인", url: FAKE_URL });
  await screen.findByRole("img", { name: "개인" });
  expect(name).toHaveValue("");
  expect(urlInput()).toHaveValue("");
  await act(async () => {});
  expect(document.body.textContent).not.toContain("private-0000");
});

test("add_error_keeps_name_and_clears_nothing_secret", async () => {
  setup({ add_calendar: new Error("이미 등록한 주소예요") });
  await userEvent.type(await nameInput(), "개인");
  await userEvent.type(urlInput(), FAKE_URL);
  await userEvent.click(addButton());
  expect(await screen.findByText("이미 등록한 주소예요")).toBeInTheDocument();
  expect(screen.getByLabelText("캘린더 이름")).toHaveValue("개인");
  expect(urlInput()).toHaveValue("");
  expect(document.body.textContent).not.toContain("private-");
});

test("rename_sends_id_and_name", async () => {
  setup({ get_calendar_status: TWO, rename_calendar: status(item("a", "가족", 0)) });
  await userEvent.click(await screen.findByRole("button", { name: "개인 이름 바꾸기" }));
  const input = screen.getByLabelText("새 이름");
  expect(input).toHaveValue("개인");
  expect(input).toHaveAttribute("maxlength", "10");
  await userEvent.clear(input);
  await userEvent.type(input, "가족");
  await userEvent.click(screen.getByRole("button", { name: "저장" }));
  expect(invoke).toHaveBeenCalledWith("rename_calendar", { id: "a", name: "가족" });
  expect(await screen.findByRole("img", { name: "가족" })).toBeInTheDocument();
  expect(screen.queryByLabelText("새 이름")).toBeNull();
});

test("rename_enter_twice_sends_once", async () => {
  setup({ get_calendar_status: TWO });
  const base = vi.mocked(invoke).getMockImplementation()!;
  let finish!: (s: CalendarStatus) => void;
  vi.mocked(invoke).mockImplementation((cmd: string, args?: unknown) =>
    cmd === "rename_calendar" ? new Promise((r) => (finish = r as typeof finish)) : base(cmd, args as never),
  );
  await userEvent.click(await screen.findByRole("button", { name: "개인 이름 바꾸기" }));
  await userEvent.type(screen.getByLabelText("새 이름"), "{Enter}{Enter}");
  expect(vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "rename_calendar")).toHaveLength(1);
  await act(async () => finish(TWO));
});

test("rename_cancel_sends_nothing", async () => {
  setup({ get_calendar_status: TWO });
  await userEvent.click(await screen.findByRole("button", { name: "개인 이름 바꾸기" }));
  await userEvent.type(screen.getByLabelText("새 이름"), "x");
  await userEvent.click(screen.getByRole("button", { name: "취소" }));
  expect(screen.queryByLabelText("새 이름")).toBeNull();
  expect(invoke).not.toHaveBeenCalledWith("rename_calendar", expect.anything());
});

test("remove_sends_id", async () => {
  setup({ get_calendar_status: TWO, remove_calendar: status(item("a", "개인", 0)) });
  await userEvent.click(await screen.findByRole("button", { name: "업무 지우기" }));
  expect(invoke).toHaveBeenCalledWith("remove_calendar", { id: "b" });
  await screen.findByRole("img", { name: "개인" });
  expect(screen.queryByRole("img", { name: "업무" })).toBeNull();
});

test("five_calendars_hide_add_row", async () => {
  setup({ get_calendar_status: status(...[0, 1, 2, 3, 4].map((i) => item(`c${i}`, `달력${i}`, i))) });
  expect(await screen.findByText("5개까지 넣을 수 있어요")).toBeInTheDocument();
  expect(screen.queryByLabelText("캘린더 이름")).toBeNull();
  expect(screen.queryByLabelText("ICS 주소")).toBeNull();
});

test("apply_times", async () => {
  setup({ set_calendar_refresh_times: null });
  const first = await screen.findByLabelText("갱신 시각 1");
  expect(first).toHaveValue("08:00");
  await userEvent.clear(first);
  await userEvent.type(first, "07:30");
  await userEvent.click(screen.getByRole("button", { name: "갱신 시각 적용" }));
  expect(invoke).toHaveBeenCalledWith("set_calendar_refresh_times", { times: ["07:30", "12:00"] });
  expect(await screen.findByText("적용했어요")).toBeInTheDocument();
});

test("apply_times_error_shown", async () => {
  setup({ set_calendar_refresh_times: new Error("갱신 시각 2개가 서로 달라야 합니다") });
  await userEvent.click(await screen.findByRole("button", { name: "갱신 시각 적용" }));
  expect(await screen.findByText("갱신 시각 2개가 서로 달라야 합니다")).toBeInTheDocument();
});
