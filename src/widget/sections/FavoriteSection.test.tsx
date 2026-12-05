import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { mockInvoke } from "../../test/mockInvoke";
import { FavoriteSection } from "./FavoriteSection";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

test("URL과 이름으로 추가하고 클릭하면 open_favorite(id)를 부른다", async () => {
  mockInvoke({ get_favorites: [], add_favorite: [{ id: "f", name: "네이버", url: "https://www.naver.com/" }], open_favorite: null });
  render(<FavoriteSection />);
  await userEvent.type(screen.getByPlaceholderText("이름(선택)"), "네이버");
  await userEvent.type(screen.getByPlaceholderText("https://…"), "https://www.naver.com{Enter}");
  expect(invoke).toHaveBeenCalledWith("add_favorite", { name: "네이버", url: "https://www.naver.com" });
  await userEvent.click(await screen.findByRole("button", { name: "네이버" }));
  expect(invoke).toHaveBeenCalledWith("open_favorite", { id: "f" });
  expect(screen.getByRole("button", { name: "네이버" })).toHaveAttribute("title", "https://www.naver.com/");
  expect(screen.getByPlaceholderText("https://…")).toHaveValue("");
  expect(screen.getByPlaceholderText("이름(선택)")).toHaveValue("");
});

test("거부된 URL의 오류 문구를 보여 준다", async () => {
  mockInvoke({ get_favorites: [], add_favorite: new Error("http:// 또는 https:// 주소만 등록할 수 있습니다") });
  render(<FavoriteSection />);
  await userEvent.type(screen.getByPlaceholderText("https://…"), "javascript:alert(1){Enter}");
  expect(await screen.findByText("http:// 또는 https:// 주소만 등록할 수 있습니다")).toBeInTheDocument();
});

test("추가 버튼과 ✕, 열기 실패 문구", async () => {
  mockInvoke({
    get_favorites: [{ id: "f", name: "나쁜 주소", url: "file:///C:/x" }],
    add_favorite: [{ id: "f", name: "나쁜 주소", url: "file:///C:/x" }, { id: "g", name: "a.com", url: "https://a.com/" }],
    open_favorite: new Error("http:// 또는 https:// 주소만 등록할 수 있습니다"),
    delete_favorite: [],
  });
  render(<FavoriteSection />);
  await userEvent.click(await screen.findByRole("button", { name: "나쁜 주소" }));
  expect(await screen.findByText("http:// 또는 https:// 주소만 등록할 수 있습니다")).toBeInTheDocument();
  await userEvent.type(screen.getByPlaceholderText("https://…"), "https://a.com");
  await userEvent.click(screen.getByRole("button", { name: "추가" }));
  expect(invoke).toHaveBeenCalledWith("add_favorite", { name: "", url: "https://a.com" });
  await userEvent.click((await screen.findAllByRole("button", { name: "삭제" }))[0]);
  expect(invoke).toHaveBeenCalledWith("delete_favorite", { id: "f" });
});
