import { render, screen, within } from "@testing-library/react";
import { mockInvoke } from "../test/mockInvoke";
import { WidgetLayout } from "./WidgetLayout";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(), convertFileSrc: (p: string) => "asset://" + p }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));

// 섹션 본문이 마운트될 때 부르는 명령들 (섹션이 늘 때마다 여기 추가)
beforeEach(() => mockInvoke({ get_todos: [], get_reminders: [], get_favorites: [], get_shortcuts: [], get_rule_images: [] }));

const headings = (id: string) =>
  within(screen.getByTestId(id))
    .getAllByRole("heading")
    .map((h) => h.textContent);

test("3열에 6개 섹션이 정해진 순서로 놓인다", () => {
  render(<WidgetLayout opacity={0.85} />);
  expect(headings("col-1")).toEqual(["오늘일정", "할일"]);
  expect(headings("col-2")).toEqual(["개인 Rule", "오늘 잊지 말아야 할 내용"]);
  expect(headings("col-3")).toEqual(["자주 쓰는 프로그램", "웹사이트 즐겨찾기"]);
});

test("투명도가 CSS 변수로 전달된다", () => {
  render(<WidgetLayout opacity={0.6} />);
  expect(
    screen.getByTestId("widget").style.getPropertyValue("--widget-bg-alpha"),
  ).toBe("0.6");
});
