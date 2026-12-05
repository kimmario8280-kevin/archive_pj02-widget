//! 개인 Rule 이미지 (FR-3.1~3.3).
//! 원본은 `<app_data_dir>\images\<새 ID>.<확장자>`로 복사해 두고 그 복사본만 쓴다.
//! 프론트는 ID(와 사용자가 고른 원본 경로)만 넘긴다. 복사·삭제는 Rust가 한다.

use crate::data::{DataStore, RuleImage, new_id, not_found};
use crate::settings::SettingsState;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};

const EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "gif"];

/// 화면용: 복사본 절대 경로 + 복사본이 사라졌는지.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RuleImageView {
    pub id: String,
    pub path: String,
    pub missing: bool,
}

pub fn images_dir(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("images")
}

/// 등록 가능한 이미지인지 검사하고 소문자 확장자를 돌려준다.
pub fn check_image(src: &Path, max_px: u32) -> Result<String, String> {
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|e| EXTENSIONS.contains(&e.as_str()))
        .ok_or_else(|| "지원하지 않는 형식입니다. png, jpg, webp, gif만 등록할 수 있습니다.".to_string())?;
    if !src.is_file() {
        return Err(format!("파일을 찾을 수 없습니다: {}", src.display()));
    }
    let size = imagesize::size(src)
        .map_err(|_| format!("이미지 파일이 아니거나 읽을 수 없습니다: {}", src.display()))?;
    let (w, h) = (size.width, size.height);
    if w.max(h) > max_px as usize {
        return Err(format!("이미지가 너무 큽니다 ({w}×{h}). 가로·세로 {max_px}px 이하로 줄여서 다시 등록하세요."));
    }
    Ok(ext)
}

/// 복사본 경로. 이름이 폴더 구분자·`..`·드라이브 없이 이름 하나일 때만 (손으로 고친 data.json 대비).
/// None이면 그 항목은 "없음"으로 보이고, 파일 삭제는 하지 않는다.
fn copy_path(dir: &Path, file_name: &str) -> Option<PathBuf> {
    let mut parts = Path::new(file_name).components();
    match (parts.next(), parts.next()) {
        (Some(std::path::Component::Normal(_)), None) => Some(dir.join(file_name)),
        _ => None,
    }
}

fn remove_copy(dir: &Path, file_name: &str) {
    if let Some(p) = copy_path(dir, file_name) {
        let _ = std::fs::remove_file(p);
    }
}

pub fn to_views(list: &[RuleImage], dir: &Path) -> Vec<RuleImageView> {
    list.iter()
        .map(|r| match copy_path(dir, &r.file_name) {
            Some(p) => RuleImageView { id: r.id.clone(), missing: !p.is_file(), path: p.to_string_lossy().into_owned() },
            None => RuleImageView { id: r.id.clone(), missing: true, path: String::new() },
        })
        .collect()
}

/// 검사 → 새 이름으로 복사. 돌려준 파일 이름은 `dir` 안에 있다.
fn copy_in(dir: &Path, src: &Path, max_px: u32) -> Result<String, String> {
    let ext = check_image(src, max_px)?;
    std::fs::create_dir_all(dir).map_err(|e| format!("이미지를 복사하지 못했습니다: {e}"))?;
    let name = format!("{}.{ext}", new_id());
    std::fs::copy(src, dir.join(&name)).map_err(|e| format!("이미지를 복사하지 못했습니다: {e}"))?;
    Ok(name)
}

fn add_to(store: &DataStore, dir: &Path, src: &Path, max_px: u32, max_count: u32) -> Result<Vec<RuleImageView>, String> {
    let full = || format!("이미지는 최대 {max_count}장까지 등록할 수 있습니다. 다른 이미지를 삭제하거나 교체하세요.");
    if store.read(|d| d.rule_images.len()) >= max_count as usize {
        return Err(full()); // 복사하기 전에 미리 거절
    }
    let name = copy_in(dir, src, max_px)?;
    let result = store.update(|d| {
        if d.rule_images.len() >= max_count as usize {
            return Err(full()); // 동시에 들어온 추가
        }
        d.rule_images.push(RuleImage { id: new_id(), file_name: name.clone() });
        Ok(d.rule_images.clone())
    });
    match result {
        Ok(list) => Ok(to_views(&list, dir)),
        Err(e) => {
            let _ = std::fs::remove_file(dir.join(&name));
            Err(e)
        }
    }
}

fn replace_in(store: &DataStore, dir: &Path, id: &str, src: &Path, max_px: u32) -> Result<Vec<RuleImageView>, String> {
    let name = copy_in(dir, src, max_px)?;
    let result = store.update(|d| {
        let item = d.rule_images.iter_mut().find(|r| r.id == id).ok_or_else(not_found)?;
        let old = std::mem::replace(&mut item.file_name, name.clone());
        Ok((old, d.rule_images.clone()))
    });
    match result {
        Ok((old, list)) => {
            remove_copy(dir, &old);
            Ok(to_views(&list, dir))
        }
        Err(e) => {
            let _ = std::fs::remove_file(dir.join(&name));
            Err(e)
        }
    }
}

fn delete_from(store: &DataStore, dir: &Path, id: &str) -> Result<Vec<RuleImageView>, String> {
    let (removed, list) = store.update(|d| {
        let i = d.rule_images.iter().position(|r| r.id == id).ok_or_else(not_found)?;
        let removed = d.rule_images.remove(i);
        Ok((removed, d.rule_images.clone()))
    })?;
    remove_copy(dir, &removed.file_name);
    Ok(to_views(&list, dir))
}

fn dir_of(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|d| images_dir(&d))
        .map_err(|e| format!("데이터 폴더를 찾지 못했습니다: {e}"))
}

fn max_px(settings: &SettingsState) -> u32 {
    settings.0.lock().expect("settings lock poisoned").rule_image_max_px
}

fn max_count(settings: &SettingsState) -> u32 {
    settings.0.lock().expect("settings lock poisoned").rule_image_max_count
}

#[tauri::command(async)]
pub fn get_rule_images(app: AppHandle, store: State<DataStore>) -> Result<Vec<RuleImageView>, String> {
    let dir = dir_of(&app)?;
    let list = store.read(|d| d.rule_images.clone());
    Ok(to_views(&list, &dir))
}

#[tauri::command(async)]
pub fn add_rule_image(
    app: AppHandle,
    store: State<DataStore>,
    settings: State<SettingsState>,
    source_path: String,
) -> Result<Vec<RuleImageView>, String> {
    add_to(&store, &dir_of(&app)?, Path::new(&source_path), max_px(&settings), max_count(&settings))
}

#[tauri::command(async)]
pub fn replace_rule_image(
    app: AppHandle,
    store: State<DataStore>,
    settings: State<SettingsState>,
    id: String,
    source_path: String,
) -> Result<Vec<RuleImageView>, String> {
    replace_in(&store, &dir_of(&app)?, &id, Path::new(&source_path), max_px(&settings))
}

#[tauri::command(async)]
pub fn delete_rule_image(app: AppHandle, store: State<DataStore>, id: String) -> Result<Vec<RuleImageView>, String> {
    delete_from(&store, &dir_of(&app)?, &id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::DataStore;

    /// 크기만 맞는 최소 PNG 머리(시그니처 + IHDR). CRC는 0.
    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut v = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        v.extend_from_slice(&13u32.to_be_bytes());
        v.extend_from_slice(b"IHDR");
        v.extend_from_slice(&w.to_be_bytes());
        v.extend_from_slice(&h.to_be_bytes());
        v.extend_from_slice(&[8, 6, 0, 0, 0]);
        v.extend_from_slice(&[0, 0, 0, 0]);
        v
    }

    fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }

    /// (데이터 폴더, 원본 폴더, 저장소, images 폴더)
    fn setup() -> (tempfile::TempDir, tempfile::TempDir, DataStore, PathBuf) {
        let data = tempfile::tempdir().unwrap();
        let src = tempfile::tempdir().unwrap();
        let (store, _) = DataStore::open(data.path());
        let dir = images_dir(data.path());
        (data, src, store, dir)
    }

    fn files_in(dir: &Path) -> usize {
        std::fs::read_dir(dir).map(|r| r.count()).unwrap_or(0)
    }

    #[test]
    fn check_accepts_uppercase_extension_and_returns_lowercase() {
        let src = tempfile::tempdir().unwrap();
        let p = write(src.path(), "A.PNG", &png(10, 10));
        assert_eq!(check_image(&p, 4000), Ok("png".to_string()));
    }

    #[test]
    fn check_rejects_unsupported_missing_fake_and_too_large() {
        let src = tempfile::tempdir().unwrap();
        let bmp = write(src.path(), "a.bmp", &png(10, 10));
        assert_eq!(
            check_image(&bmp, 4000).unwrap_err(),
            "지원하지 않는 형식입니다. png, jpg, webp, gif만 등록할 수 있습니다."
        );
        let gone = src.path().join("b.png");
        assert_eq!(check_image(&gone, 4000).unwrap_err(), format!("파일을 찾을 수 없습니다: {}", gone.display()));
        let fake = write(src.path(), "c.png", "그냥 글자입니다".as_bytes());
        assert_eq!(
            check_image(&fake, 4000).unwrap_err(),
            format!("이미지 파일이 아니거나 읽을 수 없습니다: {}", fake.display())
        );
        let big = write(src.path(), "d.png", &png(5000, 3000));
        assert_eq!(
            check_image(&big, 4000).unwrap_err(),
            "이미지가 너무 큽니다 (5000×3000). 가로·세로 4000px 이하로 줄여서 다시 등록하세요."
        );
        let edge = write(src.path(), "e.png", &png(4000, 4000));
        assert_eq!(check_image(&edge, 4000), Ok("png".to_string()));
    }

    #[test]
    fn add_copies_and_survives_source_deletion() {
        let (_data, src, store, dir) = setup();
        let p = write(src.path(), "규칙.png", &png(10, 10));
        let v = add_to(&store, &dir, &p, 4000, 10).unwrap();
        assert_eq!(v.len(), 1);
        let copy = PathBuf::from(&v[0].path);
        assert_eq!(copy.parent(), Some(dir.as_path()));
        assert_eq!(copy.extension().and_then(|e| e.to_str()), Some("png"));
        assert!(!v[0].missing);
        std::fs::remove_file(&p).unwrap();
        let list = store.read(|d| d.rule_images.clone());
        assert!(!to_views(&list, &dir)[0].missing);
    }

    #[test]
    fn replace_keeps_position_uses_new_file_and_removes_old() {
        let (_data, src, store, dir) = setup();
        let a = write(src.path(), "a.png", &png(10, 10));
        let b = write(src.path(), "b.jpg", &png(10, 10)); // 확장자만 jpg — imagesize는 내용으로 판별
        add_to(&store, &dir, &a, 4000, 10).unwrap();
        let before = add_to(&store, &dir, &a, 4000, 10).unwrap();
        let after = replace_in(&store, &dir, &before[0].id, &b, 4000).unwrap();
        assert_eq!(after.iter().map(|v| &v.id).collect::<Vec<_>>(), before.iter().map(|v| &v.id).collect::<Vec<_>>());
        assert_ne!(after[0].path, before[0].path);
        assert!(after[0].path.ends_with(".jpg"));
        assert_eq!(after[1].path, before[1].path);
        assert!(!Path::new(&before[0].path).exists());
        assert_eq!(files_in(&dir), 2);
    }

    #[test]
    fn replace_save_failure_keeps_old_and_removes_new_copy() {
        let (data, src, store, dir) = setup();
        let a = write(src.path(), "a.png", &png(10, 10));
        let v = add_to(&store, &dir, &a, 4000, 10).unwrap();
        let json = data.path().join("data.json");
        std::fs::remove_file(&json).unwrap();
        std::fs::create_dir(&json).unwrap(); // 파일 자리에 폴더 → 저장 실패
        let err = replace_in(&store, &dir, &v[0].id, &a, 4000).unwrap_err();
        assert!(err.starts_with("저장하지 못했습니다"), "{err}");
        assert_eq!(files_in(&dir), 1);
        assert!(Path::new(&v[0].path).exists());
        let list = store.read(|d| d.rule_images.clone());
        assert_eq!(to_views(&list, &dir)[0].path, v[0].path);
    }

    #[test]
    fn add_save_failure_removes_copy() {
        let (data, src, store, dir) = setup();
        let a = write(src.path(), "a.png", &png(10, 10));
        std::fs::create_dir(data.path().join("data.json")).unwrap();
        assert!(add_to(&store, &dir, &a, 4000, 10).unwrap_err().starts_with("저장하지 못했습니다"));
        assert_eq!(files_in(&dir), 0);
    }

    #[test]
    fn delete_removes_entry_and_file() {
        let (_data, src, store, dir) = setup();
        let a = write(src.path(), "a.png", &png(10, 10));
        let v = add_to(&store, &dir, &a, 4000, 10).unwrap();
        assert!(delete_from(&store, &dir, &v[0].id).unwrap().is_empty());
        assert!(!Path::new(&v[0].path).exists());
    }

    #[test]
    fn unknown_id_is_not_found() {
        let (_data, src, store, dir) = setup();
        let a = write(src.path(), "a.png", &png(10, 10));
        assert_eq!(replace_in(&store, &dir, "x", &a, 4000).unwrap_err(), "항목을 찾을 수 없습니다");
        assert_eq!(files_in(&dir), 0); // 새 복사본도 남지 않음
        assert_eq!(delete_from(&store, &dir, "x").unwrap_err(), "항목을 찾을 수 없습니다");
    }

    #[test]
    fn missing_copy_is_flagged_and_can_still_be_replaced_or_deleted() {
        let (_data, src, store, dir) = setup();
        let a = write(src.path(), "a.png", &png(10, 10));
        let v = add_to(&store, &dir, &a, 4000, 10).unwrap();
        std::fs::remove_file(&v[0].path).unwrap();
        let list = store.read(|d| d.rule_images.clone());
        assert!(to_views(&list, &dir)[0].missing);
        let r = replace_in(&store, &dir, &v[0].id, &a, 4000).unwrap();
        assert!(!r[0].missing);
        assert!(delete_from(&store, &dir, &v[0].id).unwrap().is_empty());
    }

    /// 리뷰 I-2: 장수 상한(메모리 NFR-1). 넘으면 거절하고 복사본도 남기지 않는다.
    #[test]
    fn add_rejects_over_max_count_and_leaves_no_copy() {
        let (_data, src, store, dir) = setup();
        let a = write(src.path(), "a.png", &png(10, 10));
        add_to(&store, &dir, &a, 4000, 2).unwrap();
        add_to(&store, &dir, &a, 4000, 2).unwrap();
        assert_eq!(
            add_to(&store, &dir, &a, 4000, 2).unwrap_err(),
            "이미지는 최대 2장까지 등록할 수 있습니다. 다른 이미지를 삭제하거나 교체하세요."
        );
        assert_eq!(store.read(|d| d.rule_images.len()), 2);
        assert_eq!(files_in(&dir), 2);
    }

    /// 리뷰 M4: WebView2가 표시하지 못하는 형식은 확장자가 맞아도 거절한다.
    #[test]
    fn check_rejects_other_formats_renamed_to_supported_extension() {
        let src = tempfile::tempdir().unwrap();
        // 리틀 엔디언 TIFF 머리(II*) + IFD 오프셋
        let tiff = write(src.path(), "t.png", &[0x49, 0x49, 0x2A, 0x00, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert!(check_image(&tiff, 4000).unwrap_err().starts_with("이미지 파일이 아니거나 읽을 수 없습니다"));
        // BMP 머리: "BM" + 크기 + 예약 + 오프셋 + DIB 헤더(40) + 가로·세로
        let mut bmp = vec![b'B', b'M', 0, 0, 0, 0, 0, 0, 0, 0, 54, 0, 0, 0, 40, 0, 0, 0];
        bmp.extend_from_slice(&10i32.to_le_bytes());
        bmp.extend_from_slice(&10i32.to_le_bytes());
        bmp.extend_from_slice(&[0; 28]);
        let bmp = write(src.path(), "b.jpg", &bmp);
        assert!(check_image(&bmp, 4000).unwrap_err().starts_with("이미지 파일이 아니거나 읽을 수 없습니다"));
    }

    /// 리뷰 M6: 손으로 고친 data.json의 fileName이 images 밖을 가리키면 파일 작업을 하지 않는다.
    #[test]
    fn unsafe_file_name_is_missing_and_never_deleted() {
        let (data, src, store, dir) = setup();
        let outside = write(data.path(), "outside.png", &png(10, 10));
        std::fs::create_dir_all(&dir).unwrap();
        for (id, name) in [("up", r"..\outside.png".to_string()), ("abs", outside.to_string_lossy().into_owned())] {
            store
                .update(|d| {
                    d.rule_images.push(RuleImage { id: id.into(), file_name: name.clone() });
                    Ok(())
                })
                .unwrap();
        }
        let list = store.read(|d| d.rule_images.clone());
        assert!(to_views(&list, &dir).iter().all(|v| v.missing));
        let a = write(src.path(), "a.png", &png(10, 10));
        replace_in(&store, &dir, "up", &a, 4000).unwrap();
        delete_from(&store, &dir, "abs").unwrap();
        assert!(outside.exists());
    }
}
