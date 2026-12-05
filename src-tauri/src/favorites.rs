//! 웹사이트 즐겨찾기 (FR-6.1, 6.2).
//! http/https만 저장하고, 열 때도 저장된 값을 다시 검사한다(손으로 고친 data.json 대비).
//! 프론트는 ID만 넘긴다 — 실제로 여는 주소는 Rust가 저장소에서 꺼낸다.

use crate::data::{DataStore, Favorite, new_id, not_found};
use tauri::{AppHandle, State, Url};
use tauri_plugin_opener::OpenerExt;

const BAD_URL: &str = "http:// 또는 https:// 주소만 등록할 수 있습니다";

/// 앞뒤 공백 제거 후 파싱. http/https + host가 있어야 통과.
pub fn validate_url(s: &str) -> Result<Url, String> {
    let u = Url::parse(s.trim()).map_err(|_| BAD_URL.to_string())?;
    let web = matches!(u.scheme(), "http" | "https");
    let has_host = u.host_str().is_some_and(|h| !h.is_empty());
    if web && has_host { Ok(u) } else { Err(BAD_URL.into()) }
}

/// 이름이 비면 host. 줄바꿈은 공백으로.
pub fn display_name(name: &str, url: &Url) -> String {
    let n = name.replace(['\r', '\n'], " ").trim().to_string();
    if n.is_empty() { url.host_str().unwrap_or_default().to_string() } else { n }
}

/// ID로 찾아 **다시 검사**한 주소. open_favorite은 이것으로만 연다.
pub fn url_to_open(list: &[Favorite], id: &str) -> Result<Url, String> {
    let f = list.iter().find(|f| f.id == id).ok_or_else(not_found)?;
    validate_url(&f.url)
}

fn add_to(store: &DataStore, name: &str, url: &str) -> Result<Vec<Favorite>, String> {
    let u = validate_url(url)?;
    let f = Favorite { id: new_id(), name: display_name(name, &u), url: u.to_string() };
    store.update(|d| {
        d.favorites.push(f);
        Ok(d.favorites.clone())
    })
}

fn delete_from(store: &DataStore, id: &str) -> Result<Vec<Favorite>, String> {
    store.update(|d| {
        let i = d.favorites.iter().position(|f| f.id == id).ok_or_else(not_found)?;
        d.favorites.remove(i);
        Ok(d.favorites.clone())
    })
}

#[tauri::command]
pub fn get_favorites(store: State<DataStore>) -> Vec<Favorite> {
    store.read(|d| d.favorites.clone())
}

#[tauri::command(async)]
pub fn add_favorite(store: State<DataStore>, name: String, url: String) -> Result<Vec<Favorite>, String> {
    add_to(&store, &name, &url)
}

#[tauri::command(async)]
pub fn delete_favorite(store: State<DataStore>, id: String) -> Result<Vec<Favorite>, String> {
    delete_from(&store, &id)
}

#[tauri::command(async)]
pub fn open_favorite(app: AppHandle, store: State<DataStore>, id: String) -> Result<(), String> {
    let url = store.read(|d| url_to_open(&d.favorites, &id))?;
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|e| format!("브라우저를 열지 못했습니다: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_http_and_https_only() {
        assert_eq!(validate_url(" https://example.com/a?b=1 ").unwrap().as_str(), "https://example.com/a?b=1");
        assert!(validate_url("http://localhost:8080").is_ok());
        for bad in ["javascript:alert(1)", "file:///C:/Windows/notepad.exe", "ms-settings:", "ftp://x.com", "example.com", "", "https://"] {
            assert_eq!(validate_url(bad).unwrap_err(), "http:// 또는 https:// 주소만 등록할 수 있습니다", "{bad}");
        }
    }

    #[test]
    fn blank_name_falls_back_to_host() {
        let u = validate_url("https://www.naver.com/").unwrap();
        assert_eq!(display_name("  ", &u), "www.naver.com");
        assert_eq!(display_name("네이버", &u), "네이버");
        assert_eq!(display_name(" 네이\n버 ", &u), "네이 버");
    }

    #[test]
    fn hand_edited_bad_url_is_refused_at_open_time() {
        // open_favorite이 쓰는 검사 함수: 저장소에서 꺼낸 값으로 검증
        let f = Favorite { id: "f".into(), name: "x".into(), url: "file:///C:/Windows/System32/cmd.exe".into() };
        assert!(url_to_open(&[f], "f").is_err());
    }

    #[test]
    fn url_to_open_finds_by_id() {
        let f = Favorite { id: "f".into(), name: "x".into(), url: "https://example.com/".into() };
        assert_eq!(url_to_open(&[f.clone()], "f").unwrap().as_str(), "https://example.com/");
        assert_eq!(url_to_open(&[f], "nope").unwrap_err(), "항목을 찾을 수 없습니다");
    }

    #[test]
    fn add_stores_normalized_url_and_rejects_bad_without_saving() {
        let dir = tempfile::tempdir().unwrap();
        let (store, _) = crate::data::DataStore::open(dir.path());
        let v = add_to(&store, "", "https://www.naver.com").unwrap();
        assert_eq!((v[0].name.as_str(), v[0].url.as_str()), ("www.naver.com", "https://www.naver.com/"));
        assert!(add_to(&store, "x", "javascript:alert(1)").is_err());
        assert_eq!(store.read(|d| d.favorites.len()), 1);
        let v = delete_from(&store, &v[0].id).unwrap();
        assert!(v.is_empty());
    }
}
