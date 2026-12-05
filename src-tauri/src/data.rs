//! 섹션 데이터(data.json): 모델 + 잠금을 쥔 원자적 저장소.
//! 순서는 배열 순서가 곧 화면 순서다 (설계의 `order` 필드는 두지 않음 — 2단계 계획 결정 1).

use crate::store;
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Todo {
    pub id: String,
    pub text: String,
    pub created_at: DateTime<Local>,
    pub completed_at: Option<DateTime<Local>>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub id: String,
    pub text: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Shortcut {
    pub id: String,
    pub name: String,
    pub path: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Favorite {
    pub id: String,
    pub name: String,
    pub url: String,
}

/// 규칙 이미지 한 장: 복사본 파일 이름(`<app_data_dir>\images\` 안).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RuleImage {
    pub id: String,
    pub file_name: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppData {
    pub version: u32,
    pub todos: Vec<Todo>,
    pub reminders: Vec<Reminder>,
    pub shortcuts: Vec<Shortcut>,
    pub favorites: Vec<Favorite>,
    pub rule_images: Vec<RuleImage>,
}

impl Default for AppData {
    fn default() -> Self {
        Self {
            version: 1,
            todos: vec![],
            reminders: vec![],
            shortcuts: vec![],
            favorites: vec![],
            rule_images: vec![],
        }
    }
}

static ID_SEQ: AtomicU64 = AtomicU64::new(0);

/// `<unix 나노초 16진수>-<프로세스 내 순번>` — 새 크레이트 없이 충분히 고유한 ID.
pub fn new_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{nanos:x}-{}", ID_SEQ.fetch_add(1, Ordering::Relaxed))
}

/// 모든 섹션 공용: 화면이 오래된 ID를 보냈을 때.
pub fn not_found() -> String {
    "항목을 찾을 수 없습니다".into()
}

/// `data.json`의 주인. 모든 변경은 `update` 한 길로만: 잠금 → 변경 → 저장(실패 시 되돌림).
pub struct DataStore {
    path: PathBuf,
    data: Mutex<AppData>,
    /// 시작할 때 파일을 읽지 못했으면 false: 빈 데이터로 원본을 덮어쓰지 않도록 저장을 막는다.
    writable: bool,
}

impl DataStore {
    /// `<app_data_dir>/data.json`을 연다. 두 번째 값은 기록할 문제(손상 보존·읽기 실패).
    pub fn open(app_data_dir: &Path) -> (DataStore, Option<String>) {
        let path = app_data_dir.join("data.json");
        let (data, problem, writable) = match store::load_or_default::<AppData>(&path) {
            Ok(l) => {
                let problem = l.preserved_corrupt.map(|p| {
                    format!("손상된 데이터 파일을 보존하고 빈 데이터로 시작합니다: {}", p.display())
                });
                (l.value, problem, true)
            }
            // 잠금·권한 문제이거나 손상 파일을 옮기지 못함 → 원본이 아직 그 자리에 있다.
            Err(e) => (
                AppData::default(),
                Some(format!("데이터를 읽지 못해 빈 화면으로 시작하고 저장을 막습니다: {} ({e})", path.display())),
                false,
            ),
        };
        (DataStore { path, data: Mutex::new(data), writable }, problem)
    }

    fn lock(&self) -> MutexGuard<'_, AppData> {
        // 다른 명령이 panic해도 데이터 자체는 저장된 상태와 같다 → 계속 쓴다.
        self.data.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn read<R>(&self, f: impl FnOnce(&AppData) -> R) -> R {
        f(&self.lock())
    }

    /// 잠금을 쥔 채 `f`를 실행하고 `Ok`면 저장한다.
    /// `f`가 `Err`이거나 저장이 실패하면 메모리를 변경 전으로 되돌린다.
    pub fn update<R>(&self, f: impl FnOnce(&mut AppData) -> Result<R, String>) -> Result<R, String> {
        if !self.writable {
            return Err("데이터 파일을 읽지 못해 저장할 수 없습니다. 앱을 다시 시작하세요.".into());
        }
        let mut guard = self.lock();
        let before = guard.clone();
        let result = f(&mut guard).and_then(|r| {
            store::save_atomic(&self.path, &*guard)
                .map(|_| r)
                .map_err(|e| format!("저장하지 못했습니다: {e}"))
        });
        if result.is_err() {
            *guard = before;
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    /// 읽기 자체가 실패하면(잠금·권한 등) 빈 데이터로 원본을 덮어쓰면 안 된다.
    #[test]
    fn unreadable_data_file_blocks_saving() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("data.json")).unwrap(); // 읽기가 IO 오류로 실패하는 자리
        let (store, problem) = DataStore::open(dir.path());
        assert!(problem.unwrap().contains("저장을 막습니다"));
        let err = store
            .update(|d| {
                d.reminders.push(Reminder { id: "r".into(), text: "t".into() });
                Ok(())
            })
            .unwrap_err();
        assert_eq!(err, "데이터 파일을 읽지 못해 저장할 수 없습니다. 앱을 다시 시작하세요.");
        assert!(store.read(|d| d.reminders.is_empty())); // 메모리도 되돌림
        assert!(dir.path().join("data.json").is_dir()); // 원래 자리 그대로
    }

    #[test]
    fn new_ids_are_unique() {
        let ids: std::collections::HashSet<_> = (0..1000).map(|_| new_id()).collect();
        assert_eq!(ids.len(), 1000);
    }

    #[test]
    fn update_saves_and_reopen_sees_it() {
        let dir = tempfile::tempdir().unwrap();
        let (s, _) = DataStore::open(dir.path());
        s.update(|d| {
            d.reminders.push(Reminder { id: "r1".into(), text: "우산".into() });
            Ok(())
        })
        .unwrap();
        let (again, problem) = DataStore::open(dir.path());
        assert!(problem.is_none());
        assert_eq!(again.read(|d| d.reminders[0].text.clone()), "우산");
    }

    #[test]
    fn failed_closure_rolls_back() {
        let dir = tempfile::tempdir().unwrap();
        let (s, _) = DataStore::open(dir.path());
        let r: Result<(), String> = s.update(|d| {
            d.reminders.push(Reminder { id: "x".into(), text: "t".into() });
            Err("no".into())
        });
        assert!(r.is_err());
        assert!(s.read(|d| d.reminders.is_empty()));
        assert!(!dir.path().join("data.json").exists());
    }

    #[test]
    fn failed_save_rolls_back() {
        let dir = tempfile::tempdir().unwrap();
        let (s, _) = DataStore::open(dir.path());
        std::fs::create_dir(dir.path().join("data.json")).unwrap(); // 파일 자리에 폴더 → rename 실패
        let r = s.update(|d| {
            d.reminders.push(Reminder { id: "x".into(), text: "t".into() });
            Ok(())
        });
        assert!(r.unwrap_err().starts_with("저장하지 못했습니다"));
        assert!(s.read(|d| d.reminders.is_empty()));
    }

    #[test]
    fn corrupt_data_file_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("data.json"), "{ broken").unwrap();
        let (s, problem) = DataStore::open(dir.path());
        assert!(problem.unwrap().contains("corrupt"));
        assert_eq!(s.read(|d| d.version), 1);
    }

    #[test]
    fn todo_json_is_camel_case_with_offset() {
        let t = Todo {
            id: "a".into(),
            text: "x".into(),
            created_at: chrono::Local.with_ymd_and_hms(2026, 11, 30, 9, 12, 0).unwrap(),
            completed_at: None,
        };
        let j = serde_json::to_value(&t).unwrap();
        assert!(j["createdAt"].as_str().unwrap().starts_with("2026-11-30T09:12:00"));
        assert!(j["completedAt"].is_null());
    }

    #[test]
    fn missing_sections_load_as_empty() {
        let d: AppData = serde_json::from_str(r#"{"version":1,"todos":[]}"#).unwrap();
        assert!(d.reminders.is_empty() && d.shortcuts.is_empty() && d.favorites.is_empty());
    }

    #[test]
    fn missing_rule_images_section_loads_as_empty() {
        let d: AppData = serde_json::from_str(r#"{"version":1,"todos":[]}"#).unwrap();
        assert!(d.rule_images.is_empty());
        let j = serde_json::to_value(RuleImage { id: "i".into(), file_name: "a.png".into() }).unwrap();
        assert_eq!(j["fileName"], "a.png");
    }
}
