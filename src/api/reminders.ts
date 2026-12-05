import { invoke } from "@tauri-apps/api/core";

/** Rust `data::Reminder`와 같은 모양. 로그·자동 정리 없음 (FR-4.2, 4.3). */
export interface Reminder {
  id: string;
  text: string;
}

// 변경 명령은 모두 변경 후 전체 목록을 돌려준다.
export const getReminders = () => invoke<Reminder[]>("get_reminders");
export const addReminder = (text: string) => invoke<Reminder[]>("add_reminder", { text });
export const updateReminder = (id: string, text: string) =>
  invoke<Reminder[]>("update_reminder", { id, text });
export const deleteReminder = (id: string) => invoke<Reminder[]>("delete_reminder", { id });
