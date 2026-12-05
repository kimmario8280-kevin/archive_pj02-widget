//! 범용 JSON 저장소: 원자적 저장 + 깨진 파일에 강한 읽기.

use serde::{Serialize, de::DeserializeOwned};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// 읽기 결과. 깨진 파일을 보존했다면 그 경로를 함께 돌려준다 (호출한 쪽이 기록).
#[derive(Debug)]
pub struct Loaded<T> {
    pub value: T,
    pub preserved_corrupt: Option<PathBuf>,
}

/// 파일을 읽어 `T`로 변환한다.
/// - 파일 없음 → `T::default()`
/// - JSON이 깨짐 → `<파일명>.corrupt-<unix초>`로 보존하고 `T::default()` (+ 보존 경로)
/// - 그 외 IO 오류 → `Err`
pub fn load_or_default<T: DeserializeOwned + Default>(path: &Path) -> io::Result<Loaded<T>> {
    let fresh = |value| Loaded { value, preserved_corrupt: None };
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(fresh(T::default())),
        Err(e) => return Err(e),
    };
    // 메모장/PowerShell 5.1이 붙이는 UTF-8 BOM은 건너뛴다 (serde_json은 BOM을 오류로 본다).
    let json = text.strip_prefix('\u{feff}').unwrap_or(&text);
    match serde_json::from_str(json) {
        Ok(v) => Ok(fresh(v)),
        Err(_) => {
            let kept = corrupt_path(path);
            std::fs::rename(path, &kept)?;
            Ok(Loaded { value: T::default(), preserved_corrupt: Some(kept) })
        }
    }
}

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// 임시 파일에 쓴 뒤 rename으로 교체한다. 저장 중 꺼져도 원본이 깨지지 않는다.
/// 임시 파일 이름은 `<파일>.<pid>-<순번>.tmp`로 고유해서 동시 저장끼리 부딪치지 않는다.
pub fn save_atomic<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = with_suffix(path, &format!(".{}-{seq}.tmp", std::process::id()));
    let json = serde_json::to_vec_pretty(value).map_err(io::Error::other)?;
    let written = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(&json)?;
        f.sync_all()?;
        rename_with_retry(&tmp, path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written
}

/// Windows에서는 백신·검색 색인기가 대상 파일을 삭제 공유 없이 잠깐 열고 있으면
/// rename이 액세스 거부(5)·공유 위반(32)으로 실패한다. 그 경우만 짧게(최대 약 150ms) 다시 시도한다.
fn rename_with_retry(from: &Path, to: &Path) -> io::Result<()> {
    let mut delay_ms = 10;
    loop {
        match std::fs::rename(from, to) {
            Err(e) if delay_ms <= 80 && is_transient_lock(&e) => {
                std::thread::sleep(std::time::Duration::from_millis(delay_ms));
                delay_ms *= 2;
            }
            other => return other,
        }
    }
}

fn is_transient_lock(e: &io::Error) -> bool {
    matches!(e.raw_os_error(), Some(5) | Some(32))
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}

fn corrupt_path(path: &Path) -> PathBuf {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    with_suffix(path, &format!(".corrupt-{secs}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Serialize, Deserialize, Default, PartialEq, Debug)]
    struct Sample {
        a: u32,
        b: String,
    }

    /// 백신·색인기가 대상 파일을 삭제 공유 없이 잠깐 열고 있는 상황 → 잠시 뒤 저장은 성공해야 한다.
    #[cfg(windows)]
    #[test]
    fn save_retries_while_target_is_briefly_locked() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.json");
        save_atomic(&p, &Sample { a: 1, b: "처음".into() }).unwrap();
        let locked = std::fs::OpenOptions::new().read(true).share_mode(1 /* FILE_SHARE_READ */).open(&p).unwrap();
        let holder = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(50));
            drop(locked);
        });
        let r = save_atomic(&p, &Sample { a: 2, b: "다음".into() });
        holder.join().unwrap();
        r.unwrap();
        assert_eq!(load_or_default::<Sample>(&p).unwrap().value.b, "다음");
    }

    #[test]
    fn missing_file_returns_default() {
        let dir = tempfile::tempdir().unwrap();
        let v: Sample = load_or_default(&dir.path().join("x.json")).unwrap().value;
        assert_eq!(v, Sample::default());
    }

    #[test]
    fn save_then_load_roundtrip_in_korean_path() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("김철수").join("설정.json");
        let s = Sample {
            a: 7,
            b: "할일".into(),
        };
        save_atomic(&p, &s).unwrap();
        assert_eq!(load_or_default::<Sample>(&p).unwrap().value, s);
        assert!(std::fs::read_dir(p.parent().unwrap()).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".tmp")));
    }

    #[test]
    fn save_overwrites_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.json");
        save_atomic(
            &p,
            &Sample {
                a: 1,
                b: "첫번째".into(),
            },
        )
        .unwrap();
        let second = Sample {
            a: 2,
            b: "두번째".into(),
        };
        save_atomic(&p, &second).unwrap();
        assert_eq!(load_or_default::<Sample>(&p).unwrap().value, second);
    }

    #[test]
    fn file_with_utf8_bom_loads_normally() {
        // 메모장 "UTF-8(BOM)" / PowerShell 5.1 Set-Content -Encoding UTF8 로 저장한 경우
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        std::fs::write(&p, "\u{feff}{\"a\":1,\"b\":\"x\"}").unwrap();
        let v: Sample = load_or_default(&p).unwrap().value;
        assert_eq!(v, Sample { a: 1, b: "x".into() });
        assert!(p.exists());
        let corrupt = std::fs::read_dir(dir.path())
            .unwrap()
            .filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().contains("corrupt"))
            .count();
        assert_eq!(corrupt, 0);
    }

    #[test]
    fn corrupt_file_reports_preserved_path() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("data.json");
        std::fs::write(&p, "{ broken").unwrap();
        let l: Loaded<Sample> = load_or_default(&p).unwrap();
        assert_eq!(l.value, Sample::default());
        let kept = l.preserved_corrupt.unwrap();
        assert!(kept.file_name().unwrap().to_string_lossy().starts_with("data.json.corrupt-"));
        assert!(kept.exists());
    }

    #[test]
    fn concurrent_saves_do_not_collide() {
        let dir = tempfile::tempdir().unwrap();
        let p = std::sync::Arc::new(dir.path().join("x.json"));
        let hs: Vec<_> = (0..8)
            .map(|i| {
                let p = p.clone();
                std::thread::spawn(move || save_atomic(&p, &Sample { a: i, b: "동시".into() }))
            })
            .collect();
        for h in hs {
            h.join().unwrap().unwrap();
        }
        let left: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| n.ends_with(".tmp"))
            .collect();
        assert!(left.is_empty());
        assert_eq!(load_or_default::<Sample>(&p).unwrap().value.b, "동시");
    }

    #[test]
    fn corrupt_file_is_preserved_and_default_returned() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        std::fs::write(&p, "{ not json").unwrap();
        let v: Sample = load_or_default(&p).unwrap().value;
        assert_eq!(v, Sample::default());
        assert!(!p.exists());
        let kept: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| n.starts_with("settings.json.corrupt-"))
            .collect();
        assert_eq!(kept.len(), 1);
    }
}
