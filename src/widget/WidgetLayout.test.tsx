import { fireEvent, render, screen, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { DEFAULT_LAYOUT, type Layout } from "../api/settings";
import { mockInvoke } from "../test/mockInvoke";
import { WidgetLayout } from "./WidgetLayout";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(), convertFileSrc: (p: string) => "asset://" + p }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));

// 섹션 본문이 마운트될 때 부르는 명령들 (섹션이 늘 때마다 여기 추가)
beforeEach(() =>
  mockInvoke({
    get_todos: [],
    get_reminders: [],
    get_favorites: [],
    get_shortcuts: [],
    get_rule_images: [],
    get_calendar_view: {
      hasCache: false,
      today: { date: "2026-12-09", isToday: true, isPast: false, known: false, events: [] },
      week: { isNext: false, days: [] },
    },
    get_calendar_status: { hasUrl: false, refreshing: false, lastSuccess: null, lastAttempt: null, lastError: null },
    save_layout: null,
    bring_widget_to_front: null,
    set_opacity: null,
    // 설정 패널(⚙)이 열릴 때 부르는 명령들
    get_settings: {
      window: { monitor: null, anchor: "center", width: 1536, height: 1000 },
      hotkey: "Ctrl+Alt+W",
    },
    list_monitors: [{ name: "\\\\.\\DISPLAY1", primary: true, width: 1920, height: 1032 }],
    get_hotkey_status: { hotkey: "Ctrl+Alt+W", registered: true, error: null },
  }),
);
afterEach(() => vi.restoreAllMocks());

const headings = (id: string) =>
  within(screen.getByTestId(id))
    .getAllByRole("heading")
    .map((h) => h.textContent);

/** 위젯 크기를 1536×1000으로 흉내 낸다 (jsdom은 레이아웃을 계산하지 않음). */
function fakeWidgetSize() {
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue({
    x: 0, y: 0, left: 0, top: 0, right: 1536, bottom: 1000, width: 1536, height: 1000,
    toJSON: () => ({}),
  } as DOMRect);
}

const saveCalls = () => vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "save_layout");

test("3열에 6개 섹션이 정해진 순서로 놓인다", () => {
  render(<WidgetLayout opacity={0.85} layout={DEFAULT_LAYOUT} />);
  expect(headings("col-1")).toEqual(["오늘일정", "할일"]);
  expect(headings("col-2")).toEqual(["개인 Rule", "오늘 잊지 말아야 할 내용"]);
  expect(headings("col-3")).toEqual(["자주 쓰는 프로그램", "웹사이트 즐겨찾기"]);
});

test("투명도가 CSS 변수로 전달된다", () => {
  render(<WidgetLayout opacity={0.6} layout={DEFAULT_LAYOUT} />);
  expect(
    screen.getByTestId("widget").style.getPropertyValue("--widget-bg-alpha"),
  ).toBe("0.6");
});

test("layout 비율이 grid 값에 반영된다", () => {
  const layout: Layout = { columns: [1, 1.2, 1.2], rows: [[1, 1], [2, 1], [1, 3]] };
  render(<WidgetLayout opacity={0.85} layout={layout} />);
  expect(screen.getByTestId("widget").style.gridTemplateColumns).toBe("1fr 1.2fr 1.2fr");
  expect(screen.getByTestId("col-2").style.gridTemplateRows).toBe("2fr 1fr");
  expect(screen.getByTestId("col-3").style.gridTemplateRows).toBe("1fr 3fr");
});

test("경계 손잡이 5개가 separator로 있다", () => {
  render(<WidgetLayout opacity={0.85} layout={DEFAULT_LAYOUT} />);
  expect(screen.getAllByRole("separator")).toHaveLength(5);
  for (const id of ["split-col-1", "split-col-2", "split-row-1", "split-row-2", "split-row-3"]) {
    expect(screen.getByTestId(id)).toHaveAttribute("role", "separator");
  }
});

test("경계를 끌고 놓으면 save_layout이 한 번 불린다", () => {
  fakeWidgetSize();
  render(<WidgetLayout opacity={0.85} layout={DEFAULT_LAYOUT} />);
  const h = screen.getByTestId("split-col-1");
  fireEvent.pointerDown(h, { clientX: 450, clientY: 100, pointerId: 1 });
  fireEvent.pointerMove(h, { clientX: 500, clientY: 100, pointerId: 1 });
  fireEvent.pointerMove(h, { clientX: 550, clientY: 100, pointerId: 1 });
  expect(saveCalls()).toHaveLength(0); // 움직이는 동안은 저장하지 않음
  fireEvent.pointerUp(h, { clientX: 550, clientY: 100, pointerId: 1 });
  const calls = saveCalls();
  expect(calls).toHaveLength(1);
  const saved = (calls[0][1] as { layout: Layout }).layout;
  expect(saved.columns[0]).toBeGreaterThan(1);
  expect(saved.columns[0] + saved.columns[1]).toBeCloseTo(2.2, 10);
  expect(saved.columns[2]).toBe(1.2);
  // 화면도 저장한 값과 같다 (브라우저가 fr 값을 소수 6자리로 줄여 표시하므로 근사 비교)
  const shown = screen.getByTestId("widget").style.gridTemplateColumns.split(" ").map(parseFloat);
  saved.columns.forEach((c, i) => expect(shown[i]).toBeCloseTo(c, 5));
});

test("열 안 위·아래 경계를 끌면 그 열의 rows만 바뀐다", () => {
  fakeWidgetSize();
  render(<WidgetLayout opacity={0.85} layout={DEFAULT_LAYOUT} />);
  const h = screen.getByTestId("split-row-2");
  fireEvent.pointerDown(h, { clientX: 700, clientY: 500, pointerId: 1 });
  fireEvent.pointerMove(h, { clientX: 700, clientY: 600, pointerId: 1 });
  fireEvent.pointerUp(h, { clientX: 700, clientY: 600, pointerId: 1 });
  const saved = (saveCalls()[0][1] as { layout: Layout }).layout;
  expect(saved.rows[1][0]).toBeCloseTo(1.2, 10); // 1000px 중 100px → 비율 2 중 0.2
  expect(saved.rows[0]).toEqual([1, 1]);
  expect(saved.rows[2]).toEqual([1, 1]);
});

test("gear_opens_and_closes_panel", async () => {
  render(<WidgetLayout opacity={0.85} layout={DEFAULT_LAYOUT} />);
  expect(screen.queryByRole("heading", { name: "설정" })).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "설정" }));
  expect(await screen.findByRole("heading", { name: "설정" })).toBeInTheDocument();
  await screen.findByRole("combobox", { name: "모니터" });
  fireEvent.click(screen.getByRole("button", { name: "닫기" }));
  expect(screen.queryByRole("heading", { name: "설정" })).not.toBeInTheDocument();
});

test("gear_brings_widget_to_front", async () => {
  render(<WidgetLayout opacity={0.85} layout={DEFAULT_LAYOUT} />);
  const fronts = () => vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "bring_widget_to_front");
  expect(fronts()).toHaveLength(0);
  fireEvent.click(screen.getByRole("button", { name: "설정" }));
  expect(fronts()).toHaveLength(1);
  await screen.findByRole("combobox", { name: "모니터" });
});

test("opacity_slider_changes_widget_background", async () => {
  render(<WidgetLayout opacity={0.85} layout={DEFAULT_LAYOUT} />);
  expect(screen.getByTestId("widget").style.getPropertyValue("--widget-bg-alpha")).toBe("0.85");
  fireEvent.click(screen.getByRole("button", { name: "설정" }));
  fireEvent.change(await screen.findByRole("slider", { name: "배경 진하기" }), { target: { value: "0.5" } });
  expect(screen.getByTestId("widget").style.getPropertyValue("--widget-bg-alpha")).toBe("0.5");
  await screen.findByRole("combobox", { name: "모니터" });
});

test("누르기만 하고 움직이지 않으면 저장하지 않는다", () => {
  fakeWidgetSize();
  render(<WidgetLayout opacity={0.85} layout={DEFAULT_LAYOUT} />);
  const h = screen.getByTestId("split-col-2");
  fireEvent.pointerDown(h, { clientX: 900, clientY: 100, pointerId: 1 });
  fireEvent.pointerUp(h, { clientX: 900, clientY: 100, pointerId: 1 });
  expect(saveCalls()).toHaveLength(0);
});

test("끌었다가 제자리로 돌아와 놓아도 저장하지 않는다", () => {
  fakeWidgetSize();
  render(<WidgetLayout opacity={0.85} layout={DEFAULT_LAYOUT} />);
  const h = screen.getByTestId("split-row-1");
  fireEvent.pointerDown(h, { clientX: 100, clientY: 500, pointerId: 1 });
  fireEvent.pointerMove(h, { clientX: 100, clientY: 600, pointerId: 1 });
  fireEvent.pointerUp(h, { clientX: 100, clientY: 500, pointerId: 1 });
  expect(saveCalls()).toHaveLength(0);
});
