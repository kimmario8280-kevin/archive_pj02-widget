//! 앱 시작 기록: 자동 실행 문제를 진단하기 위해 시작할 때마다 한 줄을 남긴다.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// `<unix초> start args=[...]` 한 줄 (개행 포함).
pub fn line(unix_secs: u64, args: &[String]) -> String {
    format!("{unix_secs} start args={args:?}\n")
}

/// `<dir>/startup.log`에 이어 쓴다. 폴더가 없으면 만든다.
pub fn append(dir: &Path, text: &str) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("startup.log"))?;
    f.write_all(text.as_bytes())
}

/// Tauri 초기화 전에도 쓸 수 있는 앱 데이터 폴더 (`%APPDATA%\<identifier>`).
pub fn early_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("com.local.desktopwidget"))
}

/// 현재 프로세스 시작을 기록한다. 실패해도 앱 실행에는 영향을 주지 않는다.
pub fn record_start() {
    let Some(dir) = early_dir() else { return };
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let _ = append(&dir, &line(secs, &args));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_contains_time_and_args() {
        let l = line(1_764_720_355, &["--autostart".to_string()]);
        assert_eq!(l, "1764720355 start args=[\"--autostart\"]\n");
    }

    #[test]
    fn append_creates_dir_and_appends() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().join("앱데이터");
        append(&d, "a\n").unwrap();
        append(&d, "b\n").unwrap();
        assert_eq!(std::fs::read_to_string(d.join("startup.log")).unwrap(), "a\nb\n");
    }
}
