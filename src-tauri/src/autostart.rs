//! Windows 시작 시 자동 실행 등록 (NFR-D.5).
//! HKCU\...\Run 에 따옴표로 감싼 경로 + `--autostart` 인자를 기록한다.
//!
//! tauri-plugin-autostart(auto-launch 0.6)는 `경로 ` 처럼 따옴표 없이 끝에 공백을 붙여
//! 기록했고, 그 상태에서 로그인 시 Explorer가 항목을 실행하지 않았다(2026-12-03).

use std::path::Path;

pub const APP_NAME: &str = "DesktopWidget";
pub const AUTOSTART_ARG: &str = "--autostart";

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// 작업 관리자 "시작 앱"에서 '사용'으로 보이는 값.
const APPROVED_ENABLED: [u8; 12] = [0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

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
        hkcu.create(APPROVED_KEY)
            .and_then(|k| k.set_bytes(APP_NAME, windows_registry::Type::Bytes, &APPROVED_ENABLED))
            .map_err(reg)?;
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
}
