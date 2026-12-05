//! 오늘 잊지 말아야 할 내용 (FR-4.1~4.3).
//! 할일과 달리 **로그를 남기지 않고, 자동으로 비우지 않는다.** 문구 정리 규칙만 `todos::clean_text`를 쓴다.

use crate::data::{DataStore, Reminder, new_id, not_found};
use crate::todos::clean_text;
use tauri::State;

pub fn add(v: &mut Vec<Reminder>, text: String) -> Reminder {
    let r = Reminder { id: new_id(), text };
    v.push(r.clone());
    r
}

pub fn edit(v: &mut [Reminder], id: &str, text: String) -> Result<(), String> {
    let r = v.iter_mut().find(|r| r.id == id).ok_or_else(not_found)?;
    r.text = text;
    Ok(())
}

pub fn remove(v: &mut Vec<Reminder>, id: &str) -> Result<(), String> {
    let i = v.iter().position(|r| r.id == id).ok_or_else(not_found)?;
    v.remove(i);
    Ok(())
}

/// 변경 → 저장(실패 시 되돌림) → 전체 목록.
fn change(store: &DataStore, f: impl FnOnce(&mut Vec<Reminder>) -> Result<(), String>) -> Result<Vec<Reminder>, String> {
    store.update(|d| {
        f(&mut d.reminders)?;
        Ok(d.reminders.clone())
    })
}

#[tauri::command]
pub fn get_reminders(store: State<DataStore>) -> Vec<Reminder> {
    store.read(|d| d.reminders.clone())
}

#[tauri::command(async)]
pub fn add_reminder(store: State<DataStore>, text: String) -> Result<Vec<Reminder>, String> {
    let text = clean_text(&text)?;
    change(&store, |v| {
        add(v, text);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn update_reminder(store: State<DataStore>, id: String, text: String) -> Result<Vec<Reminder>, String> {
    let text = clean_text(&text)?;
    change(&store, |v| edit(v, &id, text))
}

#[tauri::command(async)]
pub fn delete_reminder(store: State<DataStore>, id: String) -> Result<Vec<Reminder>, String> {
    change(&store, |v| remove(v, &id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_edit_remove_roundtrip() {
        let mut v = vec![];
        let id = add(&mut v, "우산".into()).id;
        edit(&mut v, &id, "우산 챙기기".into()).unwrap();
        assert_eq!(v[0].text, "우산 챙기기");
        remove(&mut v, &id).unwrap();
        assert!(v.is_empty());
    }

    #[test]
    fn edit_unknown_id_fails() {
        assert_eq!(edit(&mut vec![], "x", "a".into()).unwrap_err(), "항목을 찾을 수 없습니다");
    }
}
