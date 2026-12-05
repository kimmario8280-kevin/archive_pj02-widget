import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import type { CalendarStatus } from "../../api/calendar";
import { mockInvoke } from "../../test/mockInvoke";
import { CalendarSettings } from "./CalendarSettings";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const FAKE_URL = "https://calendar.google.com/calendar/ical/fake%40example.com/private-0000/basic.ics";
const NONE: CalendarStatus = { hasUrl: false, refreshing: false, lastSuccess: null, lastAttempt: null, lastError: null };
const SAVED: CalendarStatus = {
  hasUrl: true,
  refreshing: false,
  lastSuccess: "2026-12-09T08:00:00",
  lastAttempt: "2026-12-09T08:00:00",
  lastError: null,
};
const SETTINGS = { calendarRefreshTimes: ["08:00", "12:00"] };

function setup(over: Record<string, unknown> = {}) {
  mockInvoke({ get_calendar_status: NONE, get_settings: SETTINGS, ...over });
  render(<CalendarSettings />);
}
const urlInput = () => screen.findByLabelText("ICS 주소");

test("input_is_password_and_cleared_after_save", async () => {
  setup({ set_ics_url: SAVED });
  const input = await urlInput();
  expect(input).toHaveAttribute("type", "password");
  expect(input).toHaveAttribute("autocomplete", "off");
  await userEvent.type(input, FAKE_URL);
  await userEvent.click(screen.getByRole("button", { name: "ICS 주소 저장" }));
  expect(invoke).toHaveBeenCalledWith("set_ics_url", { url: FAKE_URL });
  expect(input).toHaveValue("");
  expect(await screen.findByText("● 저장됨")).toBeInTheDocument();
});

test("shows_saved_state", async () => {
  setup({ get_calendar_status: SAVED });
  expect(await screen.findByText("● 저장됨")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "ICS 주소 지우기" })).toBeInTheDocument();
});

test("shows_not_saved_state_without_clear", async () => {
  setup();
  expect(await screen.findByText("저장 안 됨")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "ICS 주소 지우기" })).toBeNull();
});

test("clear_calls_clear", async () => {
  setup({ get_calendar_status: SAVED, clear_ics_url: NONE });
  await userEvent.click(await screen.findByRole("button", { name: "ICS 주소 지우기" }));
  expect(invoke).toHaveBeenCalledWith("clear_ics_url");
  expect(await screen.findByText("저장 안 됨")).toBeInTheDocument();
});

test("save_error_shown", async () => {
  setup({ set_ics_url: new Error("구글 캘린더 iCal 비공개 주소(https://calendar.google.com/….ics)만 넣을 수 있어요") });
  await userEvent.type(await urlInput(), "https://evil.example/x.ics");
  await userEvent.click(screen.getByRole("button", { name: "ICS 주소 저장" }));
  expect(await screen.findByText(/만 넣을 수 있어요/)).toBeInTheDocument();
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

test("last_result_line", async () => {
  setup({ get_calendar_status: { ...SAVED, lastSuccess: "2026-12-09T08:00:00", lastError: "http:404" } });
  expect(await screen.findByText("마지막 갱신 08:00 · 실패 (서버 응답 오류(404))")).toBeInTheDocument();
});

test("last_result_line_success", async () => {
  setup({ get_calendar_status: SAVED });
  expect(await screen.findByText("마지막 갱신 08:00 · 성공")).toBeInTheDocument();
});

test("saved_url_never_rendered", async () => {
  setup({ set_ics_url: SAVED });
  const input = await urlInput();
  await userEvent.type(input, FAKE_URL);
  await userEvent.click(screen.getByRole("button", { name: "ICS 주소 저장" }));
  await screen.findByText("● 저장됨");
  await act(async () => {});
  expect(document.body.textContent).not.toContain("private-0000");
  for (const el of document.querySelectorAll("input")) {
    expect((el as HTMLInputElement).value).not.toContain("private-0000");
  }
});
