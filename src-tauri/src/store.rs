//! 범용 JSON 저장소: 원자적 저장 + 깨진 파일에 강한 읽기.

use serde::{Serialize, de::DeserializeOwned};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// 파일을 읽어 `T`로 변환한다.
/// - 파일 없음 → `T::default()`
/// - JSON이 깨짐 → `<파일명>.corrupt-<unix초>`로 보존하고 `T::default()`
/// - 그 외 IO 오류 → `Err`
pub fn load_or_default<T: DeserializeOwned + Default>(path: &Path) -> io::Result<T> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(T::default()),
        Err(e) => return Err(e),
    };
    match serde_json::from_str(&text) {
        Ok(v) => Ok(v),
        Err(err) => {
            let kept = corrupt_path(path);
            eprintln!("손상된 JSON 파일을 보존합니다: {} ({err})", kept.display());
            std::fs::rename(path, &kept)?;
            Ok(T::default())
        }
    }
}

/// 임시 파일에 쓴 뒤 rename으로 교체한다. 저장 중 꺼져도 원본이 깨지지 않는다.
pub fn save_atomic<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = with_suffix(path, ".tmp");
    let json = serde_json::to_vec_pretty(value).map_err(io::Error::other)?;
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(&json)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)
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

    #[test]
    fn missing_file_returns_default() {
        let dir = tempfile::tempdir().unwrap();
        let v: Sample = load_or_default(&dir.path().join("x.json")).unwrap();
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
        assert_eq!(load_or_default::<Sample>(&p).unwrap(), s);
        assert!(!p.with_extension("json.tmp").exists());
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
        assert_eq!(load_or_default::<Sample>(&p).unwrap(), second);
    }

    #[test]
    fn corrupt_file_is_preserved_and_default_returned() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        std::fs::write(&p, "{ not json").unwrap();
        let v: Sample = load_or_default(&p).unwrap();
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
