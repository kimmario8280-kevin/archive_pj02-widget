import { invoke } from "@tauri-apps/api/core";

/** Rust `data::Favorite`와 같은 모양. url은 http/https만. */
export interface Favorite {
  id: string;
  name: string;
  url: string;
}

// 변경 명령은 변경 후 전체 목록을 돌려준다. 열기는 ID만 넘긴다(주소는 Rust가 다시 검사).
export const getFavorites = () => invoke<Favorite[]>("get_favorites");
export const addFavorite = (name: string, url: string) => invoke<Favorite[]>("add_favorite", { name, url });
export const deleteFavorite = (id: string) => invoke<Favorite[]>("delete_favorite", { id });
export const openFavorite = (id: string) => invoke<null>("open_favorite", { id });
