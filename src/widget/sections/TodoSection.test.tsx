import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { mockInvoke } from "../../test/mockInvoke";
import { TodoSection } from "./TodoSection";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));

const open = { id: "a", text: "견적서 보내기", createdAt: "2026-11-30T09:12:00+09:00", completedAt: null };
const done = {
  id: "b",
  text: "회의실 예약",
  createdAt: "2026-11-30T10:00:00+09:00",
  completedAt: "2026-12-02T17:40:00+09:00",
};

test("목록을 불러와 등록일과 완료일을 보여 준다", async () => {
  mockInvoke({ get_todos: [open, done] });
  render(<TodoSection />);
  expect(await screen.findByText("견적서 보내기")).toBeInTheDocument();
  expect(screen.getByText("11/30")).toBeInTheDocument();
  expect(screen.getByText("11/30 → 12/02")).toBeInTheDocument();
  expect(screen.getByText("회의실 예약").closest("li")).toHaveClass("done");
  expect(screen.getByText("견적서 보내기").closest("li")).not.toHaveClass("done");
});

test("Enter로 등록하면 add_todo를 부르고 받은 목록을 그린다", async () => {
  mockInvoke({ get_todos: [], add_todo: { todos: [open], logError: null } });
  render(<TodoSection />);
  const input = screen.getByPlaceholderText("할일 추가");
  await userEvent.type(input, "견적서 보내기{Enter}");
  expect(invoke).toHaveBeenCalledWith("add_todo", { text: "견적서 보내기" });
  expect(await screen.findByText("견적서 보내기")).toBeInTheDocument();
  expect(input).toHaveValue("");
});

test("체크박스와 ✕가 toggle_todo / delete_todo를 부른다", async () => {
  mockInvoke({
    get_todos: [open],
    toggle_todo: { todos: [open], logError: null },
    delete_todo: { todos: [], logError: null },
  });
  render(<TodoSection />);
  await userEvent.click(await screen.findByRole("checkbox"));
  expect(invoke).toHaveBeenCalledWith("toggle_todo", { id: "a" });
  await userEvent.click(screen.getByRole("button", { name: "삭제" }));
  expect(invoke).toHaveBeenCalledWith("delete_todo", { id: "a" });
  expect(await screen.findByText("할일이 없습니다")).toBeInTheDocument();
});

test("로그 실패 경고를 보여 주고 다음 성공 때 지운다", async () => {
  mockInvoke({
    get_todos: [],
    add_todo: { todos: [open], logError: "로그 기록 실패: 접근 거부" },
    toggle_todo: { todos: [open], logError: null },
  });
  render(<TodoSection />);
  await userEvent.type(screen.getByPlaceholderText("할일 추가"), "x{Enter}");
  expect(await screen.findByText("⚠ 로그 기록 실패")).toHaveAttribute("title", "로그 기록 실패: 접근 거부");
  await userEvent.click(screen.getByRole("checkbox"));
  expect(screen.queryByText("⚠ 로그 기록 실패")).not.toBeInTheDocument();
});

test("명령 오류 문구를 보여 주고 입력은 남겨 둔다", async () => {
  mockInvoke({ get_todos: [], add_todo: new Error("저장하지 못했습니다: 디스크 가득 참") });
  render(<TodoSection />);
  const input = screen.getByPlaceholderText("할일 추가");
  await userEvent.type(input, "x{Enter}");
  expect(await screen.findByText("저장하지 못했습니다: 디스크 가득 참")).toBeInTheDocument();
  expect(input).toHaveValue("x");
});

test("todos-changed 이벤트(아침 정리)를 받으면 목록을 바꾼다", async () => {
  let handler: (e: { payload: unknown }) => void = () => {};
  vi.mocked(listen).mockImplementation(async (name, cb) => {
    expect(name).toBe("todos-changed");
    handler = cb as typeof handler;
    return () => {};
  });
  mockInvoke({ get_todos: [open, done] });
  render(<TodoSection />);
  await screen.findByText("회의실 예약");
  act(() => handler({ payload: [open] }));
  expect(screen.queryByText("회의실 예약")).not.toBeInTheDocument();
  expect(screen.getByText("견적서 보내기")).toBeInTheDocument();
});

test("화면이 사라지면 구독을 해제한다", async () => {
  const unlisten = vi.fn();
  vi.mocked(listen).mockResolvedValue(unlisten);
  mockInvoke({ get_todos: [] });
  const { unmount } = render(<TodoSection />);
  await screen.findByText("할일이 없습니다");
  unmount();
  await vi.waitFor(() => expect(unlisten).toHaveBeenCalled());
});
