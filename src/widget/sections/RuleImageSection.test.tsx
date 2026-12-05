import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { mockInvoke } from "../../test/mockInvoke";
import { RuleImageSection } from "./RuleImageSection";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  convertFileSrc: (p: string) => "asset://" + p,
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

const A = { id: "a", path: "C:\\data\\images\\a.png", missing: false };
const B = { id: "b", path: "C:\\data\\images\\b.png", missing: false };

test("빈 목록이면 안내 문구", async () => {
  mockInvoke({ get_rule_images: [] });
  render(<RuleImageSection />);
  expect(await screen.findByText("규칙 이미지를 추가하세요")).toBeInTheDocument();
});

test("이미지가 순서대로 asset 주소로 보인다", async () => {
  mockInvoke({ get_rule_images: [A, B] });
  render(<RuleImageSection />);
  expect(await screen.findByAltText("규칙 이미지 1")).toHaveAttribute("src", "asset://" + A.path);
  expect(screen.getByAltText("규칙 이미지 2")).toHaveAttribute("src", "asset://" + B.path);
});

test("missing 항목은 ⚠ 문구를 보이고 교체·삭제 버튼은 있다", async () => {
  mockInvoke({ get_rule_images: [{ ...A, missing: true }] });
  render(<RuleImageSection />);
  expect(await screen.findByText("⚠ 이미지 파일이 없습니다")).toBeInTheDocument();
  expect(screen.queryByAltText("규칙 이미지 1")).toBeNull();
  expect(screen.getByRole("button", { name: "교체" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "삭제" })).toBeInTheDocument();
});

test("이미지를 불러오지 못하면(onError) ⚠ 문구로 바뀐다", async () => {
  mockInvoke({ get_rule_images: [A] });
  render(<RuleImageSection />);
  fireEvent.error(await screen.findByAltText("규칙 이미지 1"));
  expect(await screen.findByText("⚠ 이미지 파일이 없습니다")).toBeInTheDocument();
});

test("추가: 고른 파일로 add_rule_image를 부르고 목록을 다시 그린다", async () => {
  vi.mocked(open).mockResolvedValue("D:\\규칙.png");
  mockInvoke({ get_rule_images: [], add_rule_image: [A] });
  render(<RuleImageSection />);
  await userEvent.click(screen.getByRole("button", { name: "+ 이미지" }));
  expect(open).toHaveBeenCalledWith(
    expect.objectContaining({
      multiple: false,
      filters: [{ name: "이미지", extensions: ["png", "jpg", "jpeg", "webp", "gif"] }],
    }),
  );
  expect(invoke).toHaveBeenCalledWith("add_rule_image", { sourcePath: "D:\\규칙.png" });
  expect(await screen.findByAltText("규칙 이미지 1")).toBeInTheDocument();
});

test("선택 취소면 아무것도 부르지 않는다", async () => {
  vi.mocked(open).mockResolvedValue(null);
  mockInvoke({ get_rule_images: [] });
  render(<RuleImageSection />);
  await userEvent.click(screen.getByRole("button", { name: "+ 이미지" }));
  expect(invoke).not.toHaveBeenCalledWith("add_rule_image", expect.anything());
});

test("교체는 그 항목 id와 고른 경로로 replace_rule_image", async () => {
  vi.mocked(open).mockResolvedValue("D:\\새규칙.webp");
  mockInvoke({ get_rule_images: [A, B], replace_rule_image: [A, B] });
  render(<RuleImageSection />);
  await screen.findByAltText("규칙 이미지 2");
  await userEvent.click(screen.getAllByRole("button", { name: "교체" })[1]);
  expect(invoke).toHaveBeenCalledWith("replace_rule_image", { id: "b", sourcePath: "D:\\새규칙.webp" });
});

test("삭제는 delete_rule_image(id)", async () => {
  mockInvoke({ get_rule_images: [A], delete_rule_image: [] });
  render(<RuleImageSection />);
  await userEvent.click(await screen.findByRole("button", { name: "삭제" }));
  expect(invoke).toHaveBeenCalledWith("delete_rule_image", { id: "a" });
  expect(await screen.findByText("규칙 이미지를 추가하세요")).toBeInTheDocument();
});

test("명령 오류는 섹션 안에 보인다", async () => {
  vi.mocked(open).mockResolvedValue("D:\\큰.png");
  const msg = "이미지가 너무 큽니다 (5000×3000). 가로·세로 4000px 이하로 줄여서 다시 등록하세요.";
  mockInvoke({ get_rule_images: [], add_rule_image: new Error(msg) });
  render(<RuleImageSection />);
  await userEvent.click(screen.getByRole("button", { name: "+ 이미지" }));
  expect(await screen.findByText(msg)).toBeInTheDocument();
});

test("이미지 클릭 → 크게 보기, Esc로 닫힘, 오버레이 클릭으로 닫힘", async () => {
  mockInvoke({ get_rule_images: [A] });
  render(<RuleImageSection />);
  await userEvent.click(await screen.findByAltText("규칙 이미지 1"));
  const dialog = screen.getByRole("dialog", { name: "크게 보기" });
  expect(dialog.querySelector("img")).toHaveAttribute("src", "asset://" + A.path);
  await userEvent.keyboard("{Escape}");
  expect(screen.queryByRole("dialog")).toBeNull();

  await userEvent.click(screen.getByAltText("규칙 이미지 1"));
  await userEvent.click(screen.getByRole("dialog", { name: "크게 보기" }));
  expect(screen.queryByRole("dialog")).toBeNull();
});
