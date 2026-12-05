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
  /** 맨 앞 ↔ 바닥 전역 단축키 (예: "Ctrl+Alt+W"). null = 끔. */
  hotkey: string | null;
}

/** 작업 영역 안의 자리. Rust `settings::Anchor`와 같은 값. */
export type Anchor = "center" | "topLeft" | "topRight" | "bottomLeft" | "bottomRight";

export interface WindowSettings {
  monitor: string | null;
  anchor: Anchor;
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

/** 설정 패널 모니터 목록 한 줄. Rust `window_place::MonitorView` (작업 영역 크기, 논리 px). */
export interface MonitorView {
  name: string | null;
  primary: boolean;
  width: number;
  height: number;
}

/** `apply_window` 결과. Rust `window_place::ApplyResult`. */
export interface ApplyResult {
  width: number;
  height: number;
  shrunk: boolean;
  monitorMissing: boolean;
  saveError: string | null;
}

export const listMonitors = () => invoke<MonitorView[]>("list_monitors");

export const applyWindow = (window: WindowSettings) => invoke<ApplyResult>("apply_window", { window });
