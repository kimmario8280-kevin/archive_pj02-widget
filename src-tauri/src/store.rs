//! 범용 JSON 저장소: 원자적 저장 + 깨진 파일에 강한 읽기.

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
        let s = Sample { a: 7, b: "할일".into() };
        save_atomic(&p, &s).unwrap();
        assert_eq!(load_or_default::<Sample>(&p).unwrap(), s);
        assert!(!p.with_extension("json.tmp").exists());
    }

    #[test]
    fn save_overwrites_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.json");
        save_atomic(&p, &Sample { a: 1, b: "첫번째".into() }).unwrap();
        let second = Sample { a: 2, b: "두번째".into() };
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
