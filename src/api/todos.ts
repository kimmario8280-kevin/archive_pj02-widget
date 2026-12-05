import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** Rust `data::Todo`와 같은 모양. 날짜는 로컬 오프셋이 붙은 ISO 문자열. */
export interface Todo {
  id: string;
  text: string;
  createdAt: string;
  completedAt: string | null;
}

/** Rust `todos::TodosResponse`. logError가 있으면 저장은 됐지만 로그를 못 쓴 것. */
export interface TodosResponse {
  todos: Todo[];
  logError: string | null;
}

export const getTodos = () => invoke<Todo[]>("get_todos");
export const addTodo = (text: string) => invoke<TodosResponse>("add_todo", { text });
export const toggleTodo = (id: string) => invoke<TodosResponse>("toggle_todo", { id });
export const deleteTodo = (id: string) => invoke<TodosResponse>("delete_todo", { id });

/** 아침 정리 등 Rust가 목록을 바꿨을 때. 반환값은 구독 해제 함수. */
export const onTodosChanged = (cb: (todos: Todo[]) => void) =>
  listen<Todo[]>("todos-changed", (e) => cb(e.payload));

/**
 * `"2026-11-30T09:12:00+09:00"` → `"11/30"`.
 * Rust가 로컬 오프셋으로 저장하므로 시간대 변환 없이 날짜 부분만 자른다.
 */
export const formatMD = (iso: string) => `${iso.slice(5, 7)}/${iso.slice(8, 10)}`;
