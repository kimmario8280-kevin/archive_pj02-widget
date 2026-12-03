//! Windows 시작 시 자동 실행 등록 (NFR-D.5).
//! HKCU\...\Run 에 따옴표로 감싼 경로 + `--autostart` 인자를 기록한다.
//!
//! `StartupApproved\Run` 값은 **쓰지 않는다** — Windows가 관리하게 둔다 (OneDrive/Edge와 동일).
//! 2026-12-03 이 PC에서 확인: auto-launch 0.6이 쓰는 `02 00..`이 있으면 Explorer가 로그인 시
//! 항목을 건너뛰었고, Windows가 '사용'으로 쓴 항목은 `04 00..`이었다.

use std::path::Path;

pub const APP_NAME: &str = "DesktopWidget";
pub const AUTOSTART_ARG: &str = "--autostart";

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// 예전에(auto-launch, 그리고 이 모듈 첫 버전) 우리가 직접 쓴 승인 값.
const LEGACY_APPROVAL: [u8; 12] = [0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

/// 우리가 예전에 쓴 값인지. 이 값만 지우고, Windows/사용자가 쓴 값은 그대로 둔다.
pub fn is_legacy_approval(bytes: &[u8]) -> bool {
    bytes == LEGACY_APPROVAL
}

/// Run 키에 기록할 명령: `"<exe>" --autostart`
pub fn run_value(exe: &Path) -> String {
    format!("\"{}\" {}", exe.display(), AUTOSTART_ARG)
}

/// 설정값에 맞춰 등록/해제한다. 등록 시에는 값을 항상 다시 써서 옛 형식을 고친다.
pub fn sync(wanted: bool) -> Result<(), String> {
    let hkcu = windows_registry::CURRENT_USER;
    fn reg(e: impl std::fmt::Display) -> String {
        e.to_string()
    }
    if wanted {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        hkcu.create(RUN_KEY)
            .and_then(|k| k.set_string(APP_NAME, run_value(&exe)))
            .map_err(reg)?;
        if let Ok(approved) = hkcu.options().read().write().open(APPROVED_KEY) {
            if let Ok(value) = approved.get_value(APP_NAME) {
                if is_legacy_approval(&value) {
                    approved.remove_value(APP_NAME).map_err(reg)?;
                }
            }
        }
    } else {
        let run = hkcu.create(RUN_KEY).map_err(reg)?;
        if run.get_string(APP_NAME).is_ok() {
            run.remove_value(APP_NAME).map_err(reg)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn run_value_quotes_path_and_adds_flag() {
        let v = run_value(Path::new(r"C:\Users\kim\AppData\Local\DesktopWidget\desktop-widget.exe"));
        assert_eq!(
            v,
            r#""C:\Users\kim\AppData\Local\DesktopWidget\desktop-widget.exe" --autostart"#
        );
    }

    #[test]
    fn run_value_handles_spaces_and_korean() {
        let v = run_value(Path::new(r"C:\Users\김 철수\AppData\Local\DesktopWidget\desktop-widget.exe"));
        assert!(v.starts_with(r#""C:\Users\김 철수\"#));
        assert!(v.ends_with(r#"desktop-widget.exe" --autostart"#));
        assert!(!v.ends_with(' '));
    }

    #[test]
    fn removes_only_the_legacy_value_we_wrote() {
        assert!(is_legacy_approval(&[0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
        // Windows가 '사용'으로 쓴 값, 사용자가 끈 값(03 + 시각)은 건드리지 않는다
        assert!(!is_legacy_approval(&[0x04, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
        assert!(!is_legacy_approval(&[0x03, 0, 0, 0, 0x10, 0x20, 0x30, 0x40, 1, 2, 3, 4]));
        assert!(!is_legacy_approval(&[0x02]));
    }
}
