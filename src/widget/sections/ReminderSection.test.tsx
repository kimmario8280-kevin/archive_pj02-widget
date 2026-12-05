import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { mockInvoke } from "../../test/mockInvoke";
import { ReminderSection } from "./ReminderSection";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

test("더블클릭으로 수정하고 Enter로 저장한다", async () => {
  mockInvoke({ get_reminders: [{ id: "r", text: "우산" }], update_reminder: [{ id: "r", text: "우산 챙기기" }] });
  render(<ReminderSection />);
  await userEvent.dblClick(await screen.findByText("우산"));
  const box = screen.getByDisplayValue("우산");
  await userEvent.clear(box);
  await userEvent.type(box, "우산 챙기기{Enter}");
  expect(invoke).toHaveBeenCalledWith("update_reminder", { id: "r", text: "우산 챙기기" });
  expect(await screen.findByText("우산 챙기기")).toBeInTheDocument();
});

test("Esc는 수정을 취소한다", async () => {
  mockInvoke({ get_reminders: [{ id: "r", text: "우산" }] });
  render(<ReminderSection />);
  await userEvent.dblClick(await screen.findByText("우산"));
  await userEvent.type(screen.getByDisplayValue("우산"), "xx{Escape}");
  expect(invoke).not.toHaveBeenCalledWith("update_reminder", expect.anything());
  expect(screen.getByText("우산")).toBeInTheDocument();
});

test("blur도 저장하고, 빈 문구는 취소로 처리한다", async () => {
  mockInvoke({ get_reminders: [{ id: "r", text: "우산" }], update_reminder: [{ id: "r", text: "우산!" }] });
  render(<ReminderSection />);
  await userEvent.dblClick(await screen.findByText("우산"));
  await userEvent.clear(screen.getByDisplayValue("우산"));
  await userEvent.tab(); // 빈 문구로 blur → 명령 없이 원래 문구
  expect(invoke).not.toHaveBeenCalledWith("update_reminder", expect.anything());
  expect(screen.getByText("우산")).toBeInTheDocument();

  await userEvent.dblClick(screen.getByText("우산"));
  await userEvent.type(screen.getByDisplayValue("우산"), "!");
  await userEvent.tab();
  expect(invoke).toHaveBeenCalledWith("update_reminder", { id: "r", text: "우산!" });
  expect(await screen.findByText("우산!")).toBeInTheDocument();
});

test("명령 오류는 화면에 보여 준다", async () => {
  mockInvoke({ get_reminders: [], add_reminder: new Error("내용을 입력하세요") });
  render(<ReminderSection />);
  const input = screen.getByPlaceholderText("잊지 말 것 추가");
  await userEvent.type(input, " {Enter}");
  expect(await screen.findByText("내용을 입력하세요")).toBeInTheDocument();
  expect(input).toHaveValue(" ");
});

test("Enter로 추가, ✕로 삭제", async () => {
  mockInvoke({ get_reminders: [], add_reminder: [{ id: "r", text: "우산" }], delete_reminder: [] });
  render(<ReminderSection />);
  await userEvent.type(screen.getByPlaceholderText("잊지 말 것 추가"), "우산{Enter}");
  await userEvent.click(await screen.findByRole("button", { name: "삭제" }));
  expect(invoke).toHaveBeenCalledWith("delete_reminder", { id: "r" });
});
