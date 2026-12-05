import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

/** Rust `shortcuts::ShortcutView`. missing = 대상 파일/폴더가 지금 없음. */
export interface ShortcutView {
  id: string;
  name: string;
  path: string;
  missing: boolean;
}

// 변경 명령은 변경 후 전체 목록을 돌려준다. 실행은 ID만 넘긴다(경로는 Rust가 꺼냄).
export const getShortcuts = () => invoke<ShortcutView[]>("get_shortcuts");
export const addShortcut = (name: string, path: string) =>
  invoke<ShortcutView[]>("add_shortcut", { name, path });
export const deleteShortcut = (id: string) => invoke<ShortcutView[]>("delete_shortcut", { id });
export const launchShortcut = (id: string) => invoke<null>("launch_shortcut", { id });

/** 파일 또는 폴더 하나를 고른다. 취소하면 null. 파일 필터 없음(.exe·.lnk·일반 파일 모두). */
export async function pickPath(directory: boolean): Promise<string | null> {
  const r = await open({ directory, multiple: false });
  return typeof r === "string" ? r : null;
}
