//! 전역 단축키 문자열 규칙 (순수 함수, 플러그인과 무관).
//! 형식: `Ctrl+Alt+Shift+<키>` 순서 고정, 키는 `A`–`Z`, `0`–`9`, `F1`–`F12`.
//! 프론트 `src/widget/settings/hotkey.ts`와 규칙·문구가 같아야 한다.

/// 수식키가 Ctrl 하나뿐일 때 거절하는 편집 단축키.
const EDIT_KEYS: [&str; 6] = ["C", "V", "X", "Z", "A", "S"];

fn is_allowed_key(k: &str) -> bool {
    let b = k.as_bytes();
    if b.len() == 1 {
        return b[0].is_ascii_uppercase() || b[0].is_ascii_digit();
    }
    k.strip_prefix('F')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=12).contains(&n) && !k.starts_with("F0"))
}

/// 대소문자·공백을 무시하고 `Ctrl+Alt+Shift+<키>` 순서로 정규화한다.
/// 오류 문자열은 화면에 그대로 보일 한국어.
pub fn normalize(s: &str) -> Result<String, String> {
    let (mut ctrl, mut alt, mut shift) = (false, false, false);
    let mut keys: Vec<String> = Vec::new();
    for part in s.split('+') {
        let p = part.trim().to_ascii_uppercase();
        match p.as_str() {
            "CTRL" | "CONTROL" => ctrl = true,
            "ALT" => alt = true,
            "SHIFT" => shift = true,
            "WIN" | "META" | "SUPER" => return Err("Win 키 조합은 쓸 수 없어요".into()),
            "" => {}
            _ => keys.push(p),
        }
    }
    if keys.len() != 1 {
        return Err("수식키와 함께 키 하나를 눌러 주세요".into());
    }
    let key = keys.remove(0);
    if !is_allowed_key(&key) {
        return Err("쓸 수 없는 키예요 (A–Z, 0–9, F1–F12)".into());
    }
    if !ctrl && !alt {
        return Err("Ctrl이나 Alt를 함께 눌러 주세요".into());
    }
    if ctrl && !alt && !shift && EDIT_KEYS.contains(&key.as_str()) {
        return Err("자주 쓰는 편집 단축키라 쓸 수 없어요".into());
    }
    let mut out = Vec::new();
    if ctrl {
        out.push("Ctrl");
    }
    if alt {
        out.push("Alt");
    }
    if shift {
        out.push("Shift");
    }
    out.push(&key);
    Ok(out.join("+"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_order_and_case() {
        assert_eq!(normalize("alt+ctrl+w").unwrap(), "Ctrl+Alt+W");
        assert_eq!(normalize(" Shift + Ctrl + f5 ").unwrap(), "Ctrl+Shift+F5");
        assert_eq!(normalize("Ctrl+Alt+1").unwrap(), "Ctrl+Alt+1");
    }

    #[test]
    fn rejects_disallowed_combos() {
        for bad in ["W", "Shift+A", "Win+Ctrl+W", "Ctrl+C", "ctrl+v", "Ctrl+X", "Ctrl+Z", "Ctrl+A", "Ctrl+S",
                    "Ctrl+Alt", "Ctrl+Alt+W+Q", "Ctrl+Alt+Space", "Ctrl+Alt+F13", ""] {
            assert!(normalize(bad).is_err(), "{bad} should be rejected");
        }
        // 거절 목록은 Ctrl 하나일 때만
        assert_eq!(normalize("Ctrl+Alt+C").unwrap(), "Ctrl+Alt+C");
    }
}
