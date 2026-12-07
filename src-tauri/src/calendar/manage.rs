//! 캘린더 추가·이름 바꾸기·삭제와, 주소 1개 시절(`ics-url`) 항목의 이전.
//! 목록은 설정 파일에, 주소는 `UrlStore`(자격 증명 관리자)에만. 오류는 고정 문구 또는 종류 코드 — 주소 없음.

use super::fetch::{FailKind, validate_ics_url};
use super::list::{check_room, clean_name, next_color};
use crate::data::{new_id, not_found};
use crate::secrets::UrlStore;
use crate::settings::{CalendarEntry, SettingsState, save_key_to};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

/// 목록을 읽기 → 고치기 → 저장하는 동안 잠근다. 겹치면 한쪽 변경이 사라진다.
static LIST_LOCK: Mutex<()> = Mutex::new(());

fn lock_list() -> MutexGuard<'static, ()> {
    LIST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// 주소가 하나뿐이던 때의 캘린더에 붙이는 이름.
const LEGACY_NAME: &str = "캘린더 1";
const DUPLICATE: &str = "이미 등록한 주소예요";

fn entries(state: &SettingsState) -> Vec<CalendarEntry> {
    state.0.lock().unwrap_or_else(|e| e.into_inner()).calendars.clone()
}

fn save_list(state: &SettingsState, dir: &Path, list: &Vec<CalendarEntry>) -> Result<(), String> {
    save_key_to(state, dir, "calendars", list, "캘린더 목록", |s, v| s.calendars = v)
}

/// 이미 등록한 주소인지. 읽지 못한 항목은 비교에서 건너뛴다.
fn is_registered(store: &dyn UrlStore, list: &[CalendarEntry], url: &str) -> bool {
    list.iter().any(|c| matches!(store.get(&c.id), Ok(Some(u)) if u == url))
}

/// 주소 저장 → 목록 저장. 목록 저장이 실패하면 방금 넣은 주소를 지운다(주인 없는 항목을 남기지 않음).
fn insert(
    state: &SettingsState,
    dir: &Path,
    store: &dyn UrlStore,
    mut list: Vec<CalendarEntry>,
    name: String,
    url: &str,
) -> Result<String, String> {
    let id = new_id();
    store.set(&id, url).map_err(|k| k.code())?;
    let color = next_color(&list);
    list.push(CalendarEntry { id: id.clone(), name, color });
    if let Err(e) = save_list(state, dir, &list) {
        let _ = store.delete(&id);
        return Err(e);
    }
    Ok(id)
}

/// 새 캘린더: 이름 → 주소 검사 → 자리 → 중복 → 저장. 새 id를 돌려준다.
pub fn add(state: &SettingsState, dir: &Path, store: &dyn UrlStore, name: &str, url: &str) -> Result<String, String> {
    let name = clean_name(name)?;
    let url = url.trim();
    validate_ics_url(url)?;
    let _lock = lock_list();
    let list = entries(state);
    check_room(&list)?;
    if is_registered(store, &list, url) {
        return Err(DUPLICATE.into());
    }
    insert(state, dir, store, list, name, url)
}

pub fn rename(state: &SettingsState, dir: &Path, id: &str, name: &str) -> Result<(), String> {
    let name = clean_name(name)?;
    let _lock = lock_list();
    let mut list = entries(state);
    list.iter_mut().find(|c| c.id == id).ok_or_else(not_found)?.name = name;
    save_list(state, dir, &list)
}

/// 주소를 **먼저** 지운다: 못 지우면 목록에 남겨 "지워졌다"고 보이지 않게 한다.
pub fn remove(state: &SettingsState, dir: &Path, store: &dyn UrlStore, id: &str) -> Result<(), String> {
    let _lock = lock_list();
    let mut list = entries(state);
    let at = list.iter().position(|c| c.id == id).ok_or_else(not_found)?;
    // 이전 때 못 지운 예전 항목이 같은 주소면 함께 지운다: 남으면 다음 실행에 "캘린더 1"로 되살아난다.
    if let (Ok(Some(url)), Ok(Some(old))) = (store.get(id), store.legacy_get()) {
        if url == old {
            store.legacy_delete().map_err(|k| k.code())?;
        }
    }
    store.delete(id).map_err(|k| k.code())?;
    list.remove(at);
    save_list(state, dir, &list)
}

/// 앱 시작 때 한 번: 예전 `ics-url` 항목을 "캘린더 1"로 옮긴다. 중간에 실패하면 예전 항목을 남겨
/// 다음 실행에 다시 시도한다. 돌려준 줄은 startup.log용(주소 없음).
pub fn migrate_legacy(state: &SettingsState, dir: &Path, store: &dyn UrlStore) -> Vec<String> {
    let _lock = lock_list();
    let url = match store.legacy_get() {
        Ok(Some(url)) => url,
        Ok(None) => return Vec::new(),
        Err(k) => return vec![failed(&k)],
    };
    let list = entries(state);
    if !list.is_empty() {
        // 옮긴 뒤 예전 항목 삭제만 실패했던 경우. 다른 주소면(옛 버전에서 다시 넣음) 남긴다.
        if !is_registered(store, &list, &url) {
            return Vec::new();
        }
    } else if let Err(e) = insert(state, dir, store, list, LEGACY_NAME.into(), &url) {
        return vec![format!("예전 캘린더 주소를 옮기지 못했습니다: {e}")];
    }
    match store.legacy_delete() {
        Ok(()) => Vec::new(),
        Err(k) => vec![failed(&k)],
    }
}

fn failed(kind: &FailKind) -> String {
    format!("예전 캘린더 주소를 옮기지 못했습니다: {}", kind.code())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::fetch::URL_RULE;
    use crate::settings::{Settings, settings_path};
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::sync::Mutex;

    const A: &str = "https://calendar.google.com/calendar/ical/a%40example.com/private-0000/basic.ics";
    const B: &str = "https://calendar.google.com/calendar/ical/b%40example.com/private-0000/basic.ics";

    /// 메모리 저장소. `fail_*`를 켜면 자격 증명 관리자 오류를 흉내 낸다.
    #[derive(Default)]
    struct Fake {
        items: RefCell<HashMap<String, String>>,
        legacy: RefCell<Option<String>>,
        fail_set: Cell<bool>,
        fail_delete: Cell<bool>,
    }

    impl UrlStore for Fake {
        fn get(&self, id: &str) -> Result<Option<String>, FailKind> {
            Ok(self.items.borrow().get(id).cloned())
        }
        fn set(&self, id: &str, url: &str) -> Result<(), FailKind> {
            if self.fail_set.get() {
                return Err(FailKind::Keyring);
            }
            self.items.borrow_mut().insert(id.into(), url.into());
            Ok(())
        }
        fn delete(&self, id: &str) -> Result<(), FailKind> {
            if self.fail_delete.get() {
                return Err(FailKind::Keyring);
            }
            self.items.borrow_mut().remove(id);
            Ok(())
        }
        fn legacy_get(&self) -> Result<Option<String>, FailKind> {
            Ok(self.legacy.borrow().clone())
        }
        fn legacy_delete(&self) -> Result<(), FailKind> {
            *self.legacy.borrow_mut() = None;
            Ok(())
        }
    }

    fn setup() -> (tempfile::TempDir, SettingsState, Fake) {
        (tempfile::tempdir().unwrap(), SettingsState(Mutex::new(Settings::default())), Fake::default())
    }
    fn list(state: &SettingsState) -> Vec<(String, u8)> {
        state.0.lock().unwrap().calendars.iter().map(|c| (c.name.clone(), c.color)).collect()
    }
    fn break_settings_file(dir: &Path) {
        std::fs::write(settings_path(dir), "{bad").unwrap();
    }

    #[test]
    fn add_stores_url_and_list() {
        let (dir, state, store) = setup();
        let id = add(&state, dir.path(), &store, " 개인 ", &format!("  {A}  ")).unwrap();
        assert_eq!(list(&state), [("개인".to_string(), 0)]);
        assert_eq!(store.get(&id).unwrap().as_deref(), Some(A));
        let file = std::fs::read_to_string(settings_path(dir.path())).unwrap();
        assert!(file.contains("개인") && !file.contains("private-"), "{file}");
    }

    #[test]
    fn add_rejects() {
        let (dir, state, store) = setup();
        add(&state, dir.path(), &store, "개인", A).unwrap();
        assert_eq!(add(&state, dir.path(), &store, "또", A), Err("이미 등록한 주소예요".into()));
        assert_eq!(add(&state, dir.path(), &store, "x", "https://evil.example/x.ics"), Err(URL_RULE.into()));
        assert_eq!(add(&state, dir.path(), &store, "", B), Err("이름을 넣어 주세요".into()));
        for i in 0..4 {
            add(&state, dir.path(), &store, "x", &B.replace("0000", &i.to_string())).unwrap();
        }
        assert_eq!(add(&state, dir.path(), &store, "여섯", B), Err("캘린더는 5개까지 넣을 수 있어요".into()));
        assert_eq!(list(&state).iter().map(|c| c.1).collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
    }

    #[test]
    fn add_secret_failure_keeps_list_empty() {
        let (dir, state, store) = setup();
        store.fail_set.set(true);
        assert_eq!(add(&state, dir.path(), &store, "개인", A), Err("keyring".into()));
        assert!(list(&state).is_empty());
    }

    #[test]
    fn add_list_save_failure_removes_secret() {
        let (dir, state, store) = setup();
        break_settings_file(dir.path());
        let err = add(&state, dir.path(), &store, "개인", A).unwrap_err();
        assert!(!err.contains("private-"));
        assert!(store.items.borrow().is_empty());
        assert!(list(&state).is_empty());
    }

    #[test]
    fn rename_changes_only_name() {
        let (dir, state, store) = setup();
        add(&state, dir.path(), &store, "개인", A).unwrap();
        let id = add(&state, dir.path(), &store, "업무", B).unwrap();
        rename(&state, dir.path(), &id, " 회사 ").unwrap();
        assert_eq!(list(&state), [("개인".to_string(), 0), ("회사".to_string(), 1)]);
        assert_eq!(state.0.lock().unwrap().calendars[1].id, id);
        assert_eq!(rename(&state, dir.path(), &id, "  "), Err("이름을 넣어 주세요".into()));
        assert_eq!(rename(&state, dir.path(), "nope", "x"), Err(not_found()));
    }

    #[test]
    fn remove_deletes_secret_then_entry() {
        let (dir, state, store) = setup();
        let a = add(&state, dir.path(), &store, "개인", A).unwrap();
        add(&state, dir.path(), &store, "업무", B).unwrap();
        remove(&state, dir.path(), &store, &a).unwrap();
        assert_eq!(list(&state), [("업무".to_string(), 1)], "남은 캘린더 색은 그대로");
        assert_eq!(store.get(&a).unwrap(), None);
        assert_eq!(remove(&state, dir.path(), &store, &a), Err(not_found()));
    }

    #[test]
    fn remove_secret_failure_keeps_entry() {
        let (dir, state, store) = setup();
        let a = add(&state, dir.path(), &store, "개인", A).unwrap();
        store.fail_delete.set(true);
        assert_eq!(remove(&state, dir.path(), &store, &a), Err("keyring".into()));
        assert_eq!(list(&state).len(), 1);
    }

    /// `set`이 느린 저장소: 추가가 진행 중인 틈에 다른 변경을 끼워 넣는다.
    struct Slow {
        entered: Mutex<std::sync::mpsc::Sender<()>>,
    }

    impl UrlStore for Slow {
        fn get(&self, _: &str) -> Result<Option<String>, FailKind> {
            Ok(None)
        }
        fn set(&self, _: &str, _: &str) -> Result<(), FailKind> {
            self.entered.lock().unwrap().send(()).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(200));
            Ok(())
        }
        fn delete(&self, _: &str) -> Result<(), FailKind> {
            Ok(())
        }
        fn legacy_get(&self) -> Result<Option<String>, FailKind> {
            Ok(None)
        }
        fn legacy_delete(&self) -> Result<(), FailKind> {
            Ok(())
        }
    }

    #[test]
    fn rename_during_add_keeps_both_changes() {
        let (dir, state, store) = setup();
        let a = add(&state, dir.path(), &store, "개인", A).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let slow = Slow { entered: Mutex::new(tx) };
        std::thread::scope(|sc| {
            sc.spawn(|| add(&state, dir.path(), &slow, "업무", B).unwrap());
            rx.recv().unwrap(); // 추가가 목록을 읽고 주소를 저장하는 중
            rename(&state, dir.path(), &a, "가족").unwrap();
        });
        assert_eq!(list(&state), [("가족".to_string(), 0), ("업무".to_string(), 1)]);
    }

    #[test]
    fn removed_migrated_calendar_does_not_come_back() {
        let (dir, state, store) = setup();
        // 이전은 됐지만 예전 항목 삭제만 실패해 남아 있는 상태
        let a = add(&state, dir.path(), &store, "캘린더 1", A).unwrap();
        *store.legacy.borrow_mut() = Some(A.into());
        remove(&state, dir.path(), &store, &a).unwrap();
        assert_eq!(*store.legacy.borrow(), None);
        migrate_legacy(&state, dir.path(), &store);
        assert!(list(&state).is_empty());
    }

    #[test]
    fn remove_keeps_a_different_legacy_url() {
        let (dir, state, store) = setup();
        let a = add(&state, dir.path(), &store, "개인", A).unwrap();
        *store.legacy.borrow_mut() = Some(B.into());
        remove(&state, dir.path(), &store, &a).unwrap();
        assert_eq!(store.legacy.borrow().as_deref(), Some(B));
    }

    #[test]
    fn migrate_moves_legacy() {
        let (dir, state, store) = setup();
        *store.legacy.borrow_mut() = Some(A.into());
        let notes = migrate_legacy(&state, dir.path(), &store);
        assert_eq!(list(&state), [("캘린더 1".to_string(), 0)]);
        let id = state.0.lock().unwrap().calendars[0].id.clone();
        assert_eq!(store.get(&id).unwrap().as_deref(), Some(A));
        assert_eq!(*store.legacy.borrow(), None);
        assert!(notes.iter().all(|n| !n.contains("private-")), "{notes:?}");
    }

    #[test]
    fn migrate_keeps_legacy_when_set_fails() {
        let (dir, state, store) = setup();
        *store.legacy.borrow_mut() = Some(A.into());
        store.fail_set.set(true);
        let notes = migrate_legacy(&state, dir.path(), &store);
        assert_eq!(store.legacy.borrow().as_deref(), Some(A));
        assert!(list(&state).is_empty());
        assert!(!notes.is_empty() && notes.iter().all(|n| !n.contains("private-")), "{notes:?}");
    }

    #[test]
    fn migrate_keeps_legacy_when_list_save_fails() {
        let (dir, state, store) = setup();
        *store.legacy.borrow_mut() = Some(A.into());
        break_settings_file(dir.path());
        let notes = migrate_legacy(&state, dir.path(), &store);
        assert_eq!(store.legacy.borrow().as_deref(), Some(A));
        assert!(store.items.borrow().is_empty());
        assert!(!notes.is_empty() && notes.iter().all(|n| !n.contains("private-")), "{notes:?}");
    }

    #[test]
    fn migrate_cleans_duplicate_legacy_only() {
        let (dir, state, store) = setup();
        add(&state, dir.path(), &store, "개인", A).unwrap();
        *store.legacy.borrow_mut() = Some(B.into());
        migrate_legacy(&state, dir.path(), &store);
        assert_eq!(store.legacy.borrow().as_deref(), Some(B), "다른 주소는 남긴다");
        *store.legacy.borrow_mut() = Some(A.into());
        migrate_legacy(&state, dir.path(), &store);
        assert_eq!(*store.legacy.borrow(), None, "이미 옮긴 주소는 지운다");
        assert_eq!(list(&state).len(), 1);
    }

    #[test]
    fn migrate_without_legacy_does_nothing() {
        let (dir, state, store) = setup();
        assert!(migrate_legacy(&state, dir.path(), &store).is_empty());
        assert!(list(&state).is_empty());
        assert!(!settings_path(dir.path()).exists());
    }
}
