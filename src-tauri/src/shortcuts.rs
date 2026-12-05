//! 프로그램 바로가기 (FR-5.1, 5.2).
//! 프론트는 ID만 넘긴다. 실행할 경로는 Rust가 저장소에서 꺼내고, 실행 직전에 존재 여부를 다시 본다.

use crate::data::{DataStore, Shortcut, new_id, not_found};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

/// 화면용: 저장 값 + 대상이 사라졌는지.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutView {
    pub id: String,
    pub name: String,
    pub path: String,
    pub missing: bool,
}

pub fn to_views(list: &[Shortcut], exists: impl Fn(&Path) -> bool) -> Vec<ShortcutView> {
    list.iter()
        .map(|s| ShortcutView {
            id: s.id.clone(),
            name: s.name.clone(),
            path: s.path.clone(),
            missing: !exists(Path::new(&s.path)),
        })
        .collect()
}

/// 파일은 확장자 뺀 이름, 폴더는 폴더 이름(점이 있어도 그대로), 드라이브 루트는 경로 그대로.
pub fn default_name(path: &Path) -> String {
    let part = if path.is_dir() { path.file_name() } else { path.file_stem() };
    match part {
        Some(n) => n.to_string_lossy().into_owned(),
        None => path.display().to_string(),
    }
}

/// ID로 찾고, 대상이 지금 있는지 확인한 경로. launch_shortcut은 이것으로만 실행한다.
pub fn path_to_launch(list: &[Shortcut], id: &str, exists: impl Fn(&Path) -> bool) -> Result<PathBuf, String> {
    let s = list.iter().find(|s| s.id == id).ok_or_else(not_found)?;
    let p = PathBuf::from(&s.path);
    if exists(&p) {
        Ok(p)
    } else {
        Err(format!("파일을 찾을 수 없습니다: {}\n옮겨졌거나 지워졌습니다. 삭제 후 다시 추가하세요.", s.path))
    }
}

fn exists(p: &Path) -> bool {
    p.exists()
}

fn add_to(store: &DataStore, name: &str, path: &str) -> Result<Vec<ShortcutView>, String> {
    let p = Path::new(path);
    if path.trim().is_empty() || !p.exists() {
        return Err(format!("파일을 찾을 수 없습니다: {path}"));
    }
    let n = name.replace(['\r', '\n'], " ").trim().to_string();
    let s = Shortcut {
        id: new_id(),
        name: if n.is_empty() { default_name(p) } else { n },
        path: path.to_string(),
    };
    let list = store.update(|d| {
        d.shortcuts.push(s);
        Ok(d.shortcuts.clone())
    })?;
    Ok(to_views(&list, exists))
}

fn delete_from(store: &DataStore, id: &str) -> Result<Vec<ShortcutView>, String> {
    let list = store.update(|d| {
        let i = d.shortcuts.iter().position(|s| s.id == id).ok_or_else(not_found)?;
        d.shortcuts.remove(i);
        Ok(d.shortcuts.clone())
    })?;
    Ok(to_views(&list, exists))
}

#[tauri::command(async)]
pub fn get_shortcuts(store: State<DataStore>) -> Vec<ShortcutView> {
    let list = store.read(|d| d.shortcuts.clone());
    to_views(&list, exists)
}

#[tauri::command(async)]
pub fn add_shortcut(store: State<DataStore>, name: String, path: String) -> Result<Vec<ShortcutView>, String> {
    add_to(&store, &name, &path)
}

#[tauri::command(async)]
pub fn delete_shortcut(store: State<DataStore>, id: String) -> Result<Vec<ShortcutView>, String> {
    delete_from(&store, &id)
}

#[tauri::command(async)]
pub fn launch_shortcut(app: AppHandle, store: State<DataStore>, id: String) -> Result<(), String> {
    let path = store.read(|d| path_to_launch(&d.shortcuts, &id, exists))?;
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| format!("실행하지 못했습니다: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_name_strips_extension() {
        assert_eq!(default_name(Path::new(r"C:\Windows\notepad.exe")), "notepad");
        assert_eq!(default_name(Path::new(r"C:\Users\김철수\Desktop\메모장.lnk")), "메모장");
        assert_eq!(default_name(Path::new(r"D:\작업\보고서")), "보고서");
        assert_eq!(default_name(Path::new(r"D:\")), r"D:\");
    }

    #[test]
    fn missing_target_is_flagged_and_not_launched() {
        let list = [Shortcut { id: "s".into(), name: "옛 프로그램".into(), path: r"C:\없음\old.exe".into() }];
        let views = to_views(&list, |_| false);
        assert!(views[0].missing);
        let err = path_to_launch(&list, "s", |_| false).unwrap_err();
        assert!(err.starts_with(r"파일을 찾을 수 없습니다: C:\없음\old.exe"));
    }

    #[test]
    fn existing_target_returns_stored_path() {
        let list = [Shortcut { id: "s".into(), name: "n".into(), path: r"C:\Windows\notepad.exe".into() }];
        assert_eq!(path_to_launch(&list, "s", |_| true).unwrap(), PathBuf::from(r"C:\Windows\notepad.exe"));
        assert_eq!(path_to_launch(&list, "x", |_| true).unwrap_err(), "항목을 찾을 수 없습니다");
    }

    #[test]
    fn add_requires_existing_path_and_uses_default_name() {
        let dir = tempfile::tempdir().unwrap();
        let (store, _) = crate::data::DataStore::open(dir.path());
        let exe = dir.path().join("도구.exe");
        std::fs::write(&exe, "x").unwrap();
        let p = exe.to_string_lossy().to_string();
        let v = add_to(&store, "  ", &p).unwrap();
        assert_eq!((v[0].name.as_str(), v[0].path.as_str(), v[0].missing), ("도구", p.as_str(), false));
        let gone = dir.path().join("없음.exe").to_string_lossy().to_string();
        assert_eq!(add_to(&store, "x", &gone).unwrap_err(), format!("파일을 찾을 수 없습니다: {gone}"));
        assert_eq!(store.read(|d| d.shortcuts.len()), 1);
        assert!(delete_from(&store, &v[0].id).unwrap().is_empty());
    }
}
