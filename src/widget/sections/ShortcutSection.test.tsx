import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { mockInvoke } from "../../test/mockInvoke";
import { ShortcutSection } from "./ShortcutSection";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

test("파일을 고르면 add_shortcut에 이름과 경로를 넘긴다", async () => {
  vi.mocked(open).mockResolvedValue("C:\\Windows\\notepad.exe");
  mockInvoke({ get_shortcuts: [], add_shortcut: [{ id: "s", name: "notepad", path: "C:\\Windows\\notepad.exe", missing: false }] });
  render(<ShortcutSection />);
  await userEvent.click(screen.getByRole("button", { name: "파일 추가" }));
  expect(open).toHaveBeenCalledWith(expect.objectContaining({ directory: false }));
  expect(invoke).toHaveBeenCalledWith("add_shortcut", { name: "", path: "C:\\Windows\\notepad.exe" });
  expect(await screen.findByRole("button", { name: "notepad" })).toHaveAttribute("title", "C:\\Windows\\notepad.exe");
});

test("선택 창을 취소하면 아무것도 추가하지 않는다", async () => {
  vi.mocked(open).mockResolvedValue(null);
  mockInvoke({ get_shortcuts: [] });
  render(<ShortcutSection />);
  await userEvent.click(screen.getByRole("button", { name: "폴더 추가" }));
  expect(open).toHaveBeenCalledWith(expect.objectContaining({ directory: true }));
  expect(invoke).not.toHaveBeenCalledWith("add_shortcut", expect.anything());
});

test("없는 파일은 ⚠로 표시하고 클릭하면 안내를 보여 준다", async () => {
  mockInvoke({
    get_shortcuts: [{ id: "s", name: "옛 프로그램", path: "C:\\없음\\old.exe", missing: true }],
    launch_shortcut: new Error("파일을 찾을 수 없습니다: C:\\없음\\old.exe\n옮겨졌거나 지워졌습니다. 삭제 후 다시 추가하세요."),
  });
  render(<ShortcutSection />);
  await userEvent.click(await screen.findByRole("button", { name: "⚠ 옛 프로그램" }));
  expect(invoke).toHaveBeenCalledWith("launch_shortcut", { id: "s" });
  expect(await screen.findByText(/옮겨졌거나 지워졌습니다/)).toBeInTheDocument();
});

test("이름을 넣어 추가하면 이름칸을 비우고, ✕는 delete_shortcut을 부른다", async () => {
  vi.mocked(open).mockResolvedValue("D:\\작업");
  mockInvoke({
    get_shortcuts: [],
    add_shortcut: [{ id: "d", name: "작업 폴더", path: "D:\\작업", missing: false }],
    delete_shortcut: [],
  });
  render(<ShortcutSection />);
  await userEvent.type(screen.getByPlaceholderText("이름(선택)"), "작업 폴더");
  await userEvent.click(screen.getByRole("button", { name: "폴더 추가" }));
  expect(invoke).toHaveBeenCalledWith("add_shortcut", { name: "작업 폴더", path: "D:\\작업" });
  expect(screen.getByPlaceholderText("이름(선택)")).toHaveValue("");
  await userEvent.click(await screen.findByRole("button", { name: "삭제" }));
  expect(invoke).toHaveBeenCalledWith("delete_shortcut", { id: "d" });
});
