import { fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { mockInvoke } from "../../test/mockInvoke";
import { OpacitySettings } from "./OpacitySettings";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const slider = () => screen.getByRole("slider", { name: "배경 진하기" });
const saves = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "set_opacity");

test("shows_current_value_as_percent", () => {
  mockInvoke({ set_opacity: null });
  render(<OpacitySettings value={0.85} onChange={vi.fn()} />);
  expect(slider()).toHaveValue("0.85");
  expect(screen.getByText("85%")).toBeInTheDocument();
  expect(saves()).toHaveLength(0);
});

test("moving_slider_previews_and_saves", async () => {
  mockInvoke({ set_opacity: null });
  const onChange = vi.fn();
  render(<OpacitySettings value={0.85} onChange={onChange} />);
  fireEvent.change(slider(), { target: { value: "0.6" } });
  expect(onChange).toHaveBeenCalledWith(0.6);
  expect(saves()).toEqual([["set_opacity", { opacity: 0.6 }]]);
});

test("save_failure_shows_error", async () => {
  mockInvoke({ set_opacity: new Error("투명도를 저장하지 못했습니다: 디스크") });
  render(<OpacitySettings value={0.85} onChange={vi.fn()} />);
  fireEvent.change(slider(), { target: { value: "0.5" } });
  expect(await screen.findByText(/투명도를 저장하지 못했습니다/)).toBeInTheDocument();
});
