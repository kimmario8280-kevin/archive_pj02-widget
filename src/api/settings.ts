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
  autostart: boolean;
}

export const DEFAULT_OPACITY = 0.85;

export function getSettings(): Promise<Settings> {
  return invoke<Settings>("get_settings");
}
