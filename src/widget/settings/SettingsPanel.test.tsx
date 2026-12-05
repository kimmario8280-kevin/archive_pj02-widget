import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { DEFAULT_LAYOUT, DEFAULT_OPACITY, type Settings } from "../../api/settings";
import { mockInvoke } from "../../test/mockInvoke";
import { SettingsPanel } from "./SettingsPanel";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const SETTINGS: Settings = {
  version: 1,
  todoCleanupTime: "06:00",
  calendarRefreshTimes: ["06:00", "12:00"],
  logDir: null,
  opacity: DEFAULT_OPACITY,
  locked: false,
  clickThrough: false,
  window: { monitor: null, anchor: "center", width: 1536, height: 1000 },
  layout: DEFAULT_LAYOUT,
  ruleImageMaxPx: 4000,
  ruleImageMaxCount: 3,
  hotkey: "Ctrl+Alt+W",
};

const MONITORS = [
  { name: "\\\\.\\DISPLAY1", primary: true, width: 1920, height: 1032 },
  { name: "\\\\.\\DISPLAY2", primary: false, width: 1920, height: 1032 },
];

const STATUS = { hotkey: "Ctrl+Alt+W", registered: true, error: null };

const OK = { width: 1536, height: 1000, shrunk: false, monitorMissing: false, saveError: null };

function setup(over: Record<string, unknown> = {}) {
  mockInvoke({
    get_settings: SETTINGS,
    list_monitors: MONITORS,
    get_hotkey_status: STATUS,
    get_calendar_status: { hasUrl: false, refreshing: false, lastSuccess: null, lastAttempt: null, lastError: null },
    apply_window: OK,
    set_hotkey_recording: null,
    ...over,
  });
}

const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd);

/** 패널을 열고 세 명령의 응답이 화면에 반영될 때까지 기다린다. */
async function open(onClose = vi.fn()) {
  const r = render(<SettingsPanel onClose={onClose} opacity={DEFAULT_OPACITY} onOpacityChange={vi.fn()} />);
  await screen.findByRole("combobox", { name: "모니터" });
  await screen.findByText(/^지금:|^꺼짐$/);
  return { ...r, onClose };
}

test("shows_auto_primary_first_and_selected_when_monitor_null", async () => {
  setup();
  await open();
  const select = screen.getByRole("combobox", { name: "모니터" }) as HTMLSelectElement;
  expect(select.options[0].textContent).toBe("주 모니터 (자동) — 지금 DISPLAY1");
  expect(select.value).toBe("");
});

test("shows_missing_saved_monitor", async () => {
  setup({ get_settings: { ...SETTINGS, window: { ...SETTINGS.window, monitor: "\\\\.\\DISPLAY3" } } });
  await open();
  const select = screen.getByRole("combobox", { name: "모니터" }) as HTMLSelectElement;
  expect(select.selectedOptions[0].textContent).toBe("DISPLAY3 (연결 안 됨 — 주 모니터에 표시 중)");
});

test("apply_sends_chosen_values", async () => {
  setup();
  await open();
  await userEvent.selectOptions(screen.getByRole("combobox", { name: "모니터" }), "\\\\.\\DISPLAY2");
  await userEvent.click(screen.getByRole("radio", { name: "오른쪽 위" }));
  const w = screen.getByRole("spinbutton", { name: "가로" });
  const h = screen.getByRole("spinbutton", { name: "세로" });
  await userEvent.clear(w);
  await userEvent.type(w, "1200");
  await userEvent.clear(h);
  await userEvent.type(h, "800");
  await userEvent.click(screen.getByRole("button", { name: "적용" }));
  expect(invoke).toHaveBeenCalledWith("apply_window", {
    window: { monitor: "\\\\.\\DISPLAY2", anchor: "topRight", width: 1200, height: 800 },
  });
  expect(await screen.findByText("적용했어요")).toBeInTheDocument();
});

test("auto_primary_sends_null_monitor", async () => {
  setup();
  await open();
  await userEvent.click(screen.getByRole("button", { name: "적용" }));
  expect(invoke).toHaveBeenCalledWith("apply_window", {
    window: { monitor: null, anchor: "center", width: 1536, height: 1000 },
  });
});

test("shows_shrunk_result_and_updates_inputs", async () => {
  setup({ apply_window: { width: 1920, height: 1032, shrunk: true, monitorMissing: false, saveError: null } });
  await open();
  await userEvent.click(screen.getByRole("button", { name: "적용" }));
  expect(await screen.findByText("모니터에 맞게 줄였어요 (1920×1032)")).toBeInTheDocument();
  expect(screen.getByRole("spinbutton", { name: "가로" })).toHaveValue(1920);
  expect(screen.getByRole("spinbutton", { name: "세로" })).toHaveValue(1032);
});

test("shows_monitor_missing_and_save_error_results", async () => {
  setup({
    get_settings: { ...SETTINGS, window: { ...SETTINGS.window, monitor: "\\\\.\\DISPLAY3" } },
    apply_window: { ...OK, monitorMissing: true },
  });
  await open();
  await userEvent.click(screen.getByRole("button", { name: "적용" }));
  expect(await screen.findByText("DISPLAY3가 연결되면 그쪽으로 옮겨요")).toBeInTheDocument();

  setup({ apply_window: { ...OK, saveError: "디스크 가득" } });
  await userEvent.click(screen.getByRole("button", { name: "적용" }));
  expect(await screen.findByText("옮겼지만 저장하지 못했어요: 디스크 가득")).toBeInTheDocument();

  setup({ apply_window: new Error("모니터를 찾지 못해 옮기지 못했어요") });
  await userEvent.click(screen.getByRole("button", { name: "적용" }));
  expect(await screen.findByText("모니터를 찾지 못해 옮기지 못했어요")).toBeInTheDocument();
});

test("too_small_size_is_refused_without_calling", async () => {
  setup();
  await open();
  const w = screen.getByRole("spinbutton", { name: "가로" });
  const h = screen.getByRole("spinbutton", { name: "세로" });
  await userEvent.clear(w);
  await userEvent.type(w, "300");
  await userEvent.clear(h);
  await userEvent.type(h, "200");
  await userEvent.click(screen.getByRole("button", { name: "적용" }));
  expect(screen.getByText("크기는 400×300 이상이어야 해요")).toBeInTheDocument();
  expect(calls("apply_window")).toHaveLength(0);
});

test("recording_suspends_and_resumes_hotkey", async () => {
  setup();
  await open();
  await userEvent.click(screen.getByRole("button", { name: "바꾸기" }));
  expect(invoke).toHaveBeenCalledWith("set_hotkey_recording", { on: true });
  expect(screen.getByText("새 키를 누르세요 (Esc 취소)")).toBeInTheDocument();
  fireEvent.keyDown(window, { key: "Escape", code: "Escape" });
  expect(invoke).toHaveBeenCalledWith("set_hotkey_recording", { on: false });
  expect(calls("set_hotkey")).toHaveLength(0);
});

test("records_and_saves_new_hotkey", async () => {
  setup({ set_hotkey: { hotkey: "Ctrl+Alt+K", registered: true, error: null } });
  await open();
  await userEvent.click(screen.getByRole("button", { name: "바꾸기" }));
  await act(async () => {
    fireEvent.keyDown(window, { key: "k", code: "KeyK", ctrlKey: true, altKey: true });
  });
  expect(invoke).toHaveBeenCalledWith("set_hotkey", { hotkey: "Ctrl+Alt+K" });
  expect(await screen.findByText("지금: Ctrl + Alt + K")).toBeInTheDocument();
  // 성공하면 새 키가 이미 등록됐으므로 녹음 끝 명령을 부르지 않는다
  expect(invoke).not.toHaveBeenCalledWith("set_hotkey_recording", { on: false });
});

test("invalid_key_shows_error_and_keeps_recording", async () => {
  setup();
  await open();
  await userEvent.click(screen.getByRole("button", { name: "바꾸기" }));
  fireEvent.keyDown(window, { key: "k", code: "KeyK" });
  expect(screen.getByText("Ctrl이나 Alt를 함께 눌러 주세요")).toBeInTheDocument();
  expect(screen.getByText("새 키를 누르세요 (Esc 취소)")).toBeInTheDocument();
  expect(calls("set_hotkey")).toHaveLength(0);
});

test("shows_conflict_error_and_resumes", async () => {
  setup({ set_hotkey: new Error("이미 다른 프로그램이 쓰는 조합이에요") });
  await open();
  await userEvent.click(screen.getByRole("button", { name: "바꾸기" }));
  await act(async () => {
    fireEvent.keyDown(window, { key: "k", code: "KeyK", ctrlKey: true, altKey: true });
  });
  expect(await screen.findByText("이미 다른 프로그램이 쓰는 조합이에요")).toBeInTheDocument();
  expect(invoke).toHaveBeenCalledWith("set_hotkey_recording", { on: false });
});

test("shows_unregistered_status", async () => {
  setup({ get_hotkey_status: { hotkey: "Ctrl+Alt+W", registered: false, error: "충돌" } });
  render(<SettingsPanel onClose={vi.fn()} opacity={DEFAULT_OPACITY} onOpacityChange={vi.fn()} />);
  expect(await screen.findByText("● 등록 안 됨: 충돌")).toBeInTheDocument();
});

test("shows_off_status_when_hotkey_null", async () => {
  setup({ get_hotkey_status: { hotkey: null, registered: false, error: null } });
  render(<SettingsPanel onClose={vi.fn()} opacity={DEFAULT_OPACITY} onOpacityChange={vi.fn()} />);
  expect(await screen.findByText("꺼짐")).toBeInTheDocument();
});

test("turn_off_sends_null", async () => {
  setup({ set_hotkey: { hotkey: null, registered: false, error: null } });
  await open();
  await userEvent.click(screen.getByRole("button", { name: "끄기" }));
  expect(invoke).toHaveBeenCalledWith("set_hotkey", { hotkey: null });
  expect(await screen.findByText("꺼짐")).toBeInTheDocument();
});

test("unmount_while_recording_resumes_hotkey", async () => {
  setup();
  const { unmount } = await open();
  await userEvent.click(screen.getByRole("button", { name: "바꾸기" }));
  unmount();
  expect(invoke).toHaveBeenCalledWith("set_hotkey_recording", { on: false });
});

test("losing_focus_while_recording_cancels_and_resumes_hotkey", async () => {
  setup();
  await open();
  await userEvent.click(screen.getByRole("button", { name: "바꾸기" }));
  fireEvent.blur(window); // 다른 앱 클릭 → 위젯이 바닥으로 내려감
  expect(invoke).toHaveBeenCalledWith("set_hotkey_recording", { on: false });
  expect(screen.queryByText("새 키를 누르세요 (Esc 취소)")).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: "바꾸기" })).toBeInTheDocument();
});

test("losing_focus_when_not_recording_does_nothing", async () => {
  setup();
  await open();
  fireEvent.blur(window);
  expect(calls("set_hotkey_recording")).toHaveLength(0);
});

test("escape_closes_when_not_recording", async () => {
  setup();
  const { onClose } = await open();
  fireEvent.keyDown(window, { key: "Escape", code: "Escape" });
  expect(onClose).toHaveBeenCalledTimes(1);
});

test("escape_while_recording_does_not_close", async () => {
  setup();
  const { onClose } = await open();
  await userEvent.click(screen.getByRole("button", { name: "바꾸기" }));
  fireEvent.keyDown(window, { key: "Escape", code: "Escape" });
  expect(onClose).not.toHaveBeenCalled();
});

test("close_button_and_backdrop_close", async () => {
  setup();
  const { onClose } = await open();
  await userEvent.click(screen.getByRole("button", { name: "닫기" }));
  await userEvent.click(screen.getByTestId("settings-overlay"));
  expect(onClose).toHaveBeenCalledTimes(2);
  // 패널 안쪽 클릭은 닫지 않는다
  await userEvent.click(screen.getByRole("heading", { name: "설정" }));
  expect(onClose).toHaveBeenCalledTimes(2);
});
