import { invoke } from "@tauri-apps/api/core";

/** Rust `settings::Settings`와 같은 모양 (camelCase JSON). */
export interface Settings {
  version: number;
  todoCleanupTime: string;
  calendarRefreshTimes: string[];
  logDir: string | null;
  opacity: number;
  locked: boolean;
  clickThrough: boolean;
  window: WindowSettings;
  layout: Layout;
  ruleImageMaxPx: number;
  ruleImageMaxCount: number;
}

export interface WindowSettings {
  monitor: string | null;
  width: number;
  height: number;
}

/** 칸 비율: 3열 폭, 열마다 위·아래 섹션 높이. Rust `settings::Layout`과 같은 모양. */
export interface Layout {
  columns: number[];
  rows: number[][];
}

export const DEFAULT_OPACITY = 0.85;

export const DEFAULT_LAYOUT: Layout = {
  columns: [1, 1.2, 1.2],
  rows: [
    [1, 1],
    [1, 1],
    [1, 1],
  ],
};

export function getSettings(): Promise<Settings> {
  return invoke<Settings>("get_settings");
}

export const saveLayout = (layout: Layout) => invoke<null>("save_layout", { layout });
