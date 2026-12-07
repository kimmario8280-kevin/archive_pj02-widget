//! 비밀값(ICS 주소) 보관: Windows 자격 증명 관리자(keyring)에만 둔다(NFR-3).
//! 개발 빌드는 이름을 달리해 사용자의 실제 값과 섞이지 않게 한다.
//! keyring 오류(값 조각이 들어 있을 수 있음)는 `FailKind::Keyring`으로만 바꾸고 버린다.

use crate::calendar::fetch::FailKind;
use keyring::{Entry, Error};

#[cfg(debug_assertions)]
pub const SERVICE: &str = "com.local.desktopwidget.dev";
#[cfg(not(debug_assertions))]
pub const SERVICE: &str = "com.local.desktopwidget";
pub const USER: &str = "ics-url";

fn entry() -> Result<Entry, FailKind> {
    Entry::new(SERVICE, USER).map_err(|_| FailKind::Keyring)
}

/// 캘린더 주소 저장소. 테스트에서는 메모리 가짜를 넣어 실제 자격 증명 관리자를 건드리지 않는다.
pub trait UrlStore {
    fn get(&self, id: &str) -> Result<Option<String>, FailKind>;
    fn set(&self, id: &str, url: &str) -> Result<(), FailKind>;
    /// 없으면 성공.
    fn delete(&self, id: &str) -> Result<(), FailKind>;
    /// 주소가 하나뿐이던 때의 항목(`ics-url`) — 이전할 때만 쓴다.
    fn legacy_get(&self) -> Result<Option<String>, FailKind>;
    fn legacy_delete(&self) -> Result<(), FailKind>;
}

/// 캘린더마다 항목 하나의 사용자 이름.
pub fn user_for(id: &str) -> String {
    format!("{USER}.{id}")
}

/// Windows 자격 증명 관리자.
pub struct Keyring;

impl UrlStore for Keyring {
    fn get(&self, id: &str) -> Result<Option<String>, FailKind> {
        read(&Entry::new(SERVICE, &user_for(id)).map_err(|_| FailKind::Keyring)?)
    }
    fn set(&self, id: &str, url: &str) -> Result<(), FailKind> {
        let entry = Entry::new(SERVICE, &user_for(id)).map_err(|_| FailKind::Keyring)?;
        entry.set_password(url).map_err(|_| FailKind::Keyring)
    }
    fn delete(&self, id: &str) -> Result<(), FailKind> {
        remove(&Entry::new(SERVICE, &user_for(id)).map_err(|_| FailKind::Keyring)?)
    }
    fn legacy_get(&self) -> Result<Option<String>, FailKind> {
        get_ics_url()
    }
    fn legacy_delete(&self) -> Result<(), FailKind> {
        clear_ics_url()
    }
}

fn read(entry: &Entry) -> Result<Option<String>, FailKind> {
    match entry.get_password() {
        Ok(url) => Ok(Some(url)),
        Err(Error::NoEntry) => Ok(None),
        Err(_) => Err(FailKind::Keyring),
    }
}

fn remove(entry: &Entry) -> Result<(), FailKind> {
    match entry.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(_) => Err(FailKind::Keyring),
    }
}

/// 저장된 주소. 항목이 없으면 `Ok(None)`.
pub fn get_ics_url() -> Result<Option<String>, FailKind> {
    read(&entry()?)
}

pub fn set_ics_url(url: &str) -> Result<(), FailKind> {
    entry()?.set_password(url).map_err(|_| FailKind::Keyring)
}

/// 주소 삭제. 없으면 성공.
pub fn clear_ics_url() -> Result<(), FailKind> {
    remove(&entry()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_name_differs_in_debug() {
        if cfg!(debug_assertions) {
            assert_eq!(SERVICE, "com.local.desktopwidget.dev");
        } else {
            assert_eq!(SERVICE, "com.local.desktopwidget");
        }
        assert_eq!(USER, "ics-url");
    }

    #[test]
    fn user_name_per_calendar() {
        assert_eq!(user_for("abc-1"), "ics-url.abc-1");
    }
}
