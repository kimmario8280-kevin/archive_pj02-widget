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

/** ⚙ 캘린더 갱신 시각 2개(HH:MM, 서로 다름) 저장. */
export const setCalendarRefreshTimes = (times: string[]) =>
  invoke<null>("set_calendar_refresh_times", { times }).then(() => undefined);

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

/** 전역 단축키 상태. Rust `hotkey::HotkeyStatus`. */
export interface HotkeyStatus {
  /** 설정된 키 (null = 끔). */
  hotkey: string | null;
  /** OS에 등록됐는지. */
  registered: boolean;
  /** 등록 실패 이유. */
  error: string | null;
}

export const getHotkeyStatus = () => invoke<HotkeyStatus>("get_hotkey_status");

/** 단축키 바꾸기 (null = 끄기). 실패하면 화면 문구로 reject. */
export const setHotkey = (hotkey: string | null) => invoke<HotkeyStatus>("set_hotkey", { hotkey });

/** 키를 녹음하는 동안 지금 단축키를 잠시 풀기(true) / 다시 등록(false). */
/** 투명도(배경 진하기, 0~1) 저장. */
export const setOpacity = (opacity: number) => invoke<null>("set_opacity", { opacity });

/** 위젯을 맨 앞으로 꺼낸다(⚙를 열 때). 포커스를 잃으면 다시 바닥으로. */
export const bringWidgetToFront = () => invoke<null>("bring_widget_to_front");

export const setHotkeyRecording = (on: boolean) => invoke<null>("set_hotkey_recording", { on });
