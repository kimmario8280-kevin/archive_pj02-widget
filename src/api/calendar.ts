import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** Rust `calendar::view::ViewEvent`. 종일이면 start/end가 "YYYY-MM-DD"(end 제외),
 *  시각이면 로컬 오프셋 RFC3339("2026-12-08T14:00:00+09:00"). */
export interface ViewEvent {
  title: string;
  allDay: boolean;
  start: string;
  end: string;
}

/** 하루. `known:false` = 캐시 범위 밖(불러오지 못함). */
export interface Day {
  date: string;
  isToday: boolean;
  isPast: boolean;
  known: boolean;
  events: ViewEvent[];
}

export interface WeekView {
  isNext: boolean;
  days: Day[];
}

export interface CalendarView {
  hasCache: boolean;
  today: Day;
  week: WeekView;
}

/** Rust `calendar::CalendarStatus`. 주소 자체는 오지 않는다. 시각은 로컬 "YYYY-MM-DDTHH:MM:SS". */
export interface CalendarStatus {
  hasUrl: boolean;
  refreshing: boolean;
  lastSuccess: string | null;
  lastAttempt: string | null;
  /** 실패 종류 코드: noUrl · network · timeout · http:N · tooLarge · notIcs · keyring · io */
  lastError: string | null;
}

export const getCalendarView = () => invoke<CalendarView>("get_calendar_view");
export const getCalendarStatus = () => invoke<CalendarStatus>("get_calendar_status");
export const refreshCalendar = () => invoke<CalendarStatus>("refresh_calendar");
export const setIcsUrl = (url: string) => invoke<CalendarStatus>("set_ics_url", { url });
export const clearIcsUrl = () => invoke<CalendarStatus>("clear_ics_url");

/** 갱신·주소 변경·자정 때 Rust가 보낸다 → view·status를 다시 부른다. */
export const onCalendarUpdated = (cb: () => void) => listen("calendar-updated", () => cb());
