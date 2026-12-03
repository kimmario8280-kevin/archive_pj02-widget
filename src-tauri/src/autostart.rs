//! 자동 실행 **정리** 전용.
//!
//! 2026-12-03 사용자 결정: Windows 시작 시 자동 실행하지 않고, 사용자가 직접 실행한다.
//! 예전 빌드가 남긴 등록(HKCU Run 값, 우리가 쓴 StartupApproved 값)을 앱 시작 때 지운다.
//! (참고: 이 PC에서 HKCU Run 등록은 로그인 시 3번 연속 실행되지 않았고 원인은 밝히지 못했다.)

pub const APP_NAME: &str = "DesktopWidget";

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// 예전에(auto-launch 0.6, 그리고 이 모듈 이전 버전) 우리가 직접 쓴 승인 값.
const LEGACY_APPROVAL: [u8; 12] = [0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

/// 우리가 예전에 쓴 값인지. 이 값만 지우고, Windows/사용자가 쓴 값은 그대로 둔다.
pub fn is_legacy_approval(bytes: &[u8]) -> bool {
    bytes == LEGACY_APPROVAL
}

/// 예전 빌드가 등록한 자동 실행 항목을 지운다. 없으면 아무것도 하지 않는다.
pub fn unregister() -> Result<(), String> {
    fn reg(e: impl std::fmt::Display) -> String {
        e.to_string()
    }
    let hkcu = windows_registry::CURRENT_USER;
    if let Ok(run) = hkcu.options().read().write().open(RUN_KEY) {
        if run.get_string(APP_NAME).is_ok() {
            run.remove_value(APP_NAME).map_err(reg)?;
        }
    }
    if let Ok(approved) = hkcu.options().read().write().open(APPROVED_KEY) {
        if let Ok(value) = approved.get_value(APP_NAME) {
            if is_legacy_approval(&value) {
                approved.remove_value(APP_NAME).map_err(reg)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_only_the_legacy_value_we_wrote() {
        assert!(is_legacy_approval(&[0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
        // Windows가 '사용'으로 쓴 값, 사용자가 끈 값(03 + 시각)은 건드리지 않는다
        assert!(!is_legacy_approval(&[0x04, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
        assert!(!is_legacy_approval(&[0x03, 0, 0, 0, 0x10, 0x20, 0x30, 0x40, 1, 2, 3, 4]));
        assert!(!is_legacy_approval(&[0x02]));
    }
}
