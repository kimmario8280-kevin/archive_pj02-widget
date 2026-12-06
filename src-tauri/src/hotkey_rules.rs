//! 전역 단축키 문자열 규칙 (순수 함수, 플러그인과 무관).
//! 형식: `Ctrl+Alt+Shift+<키>` 순서 고정, 키는 `A`–`Z`, `0`–`9`, `F1`–`F12`. Ctrl·Alt 중 하나는 필수,
//! 단 F4·F6–F10은 혼자 써도 된다. Alt+F4(창 닫기)는 거절.
//! 프론트 `src/widget/settings/hotkey.ts`와 규칙·문구가 같아야 한다.

/// 수식키가 Ctrl 하나뿐일 때 거절하는 편집 단축키.
const EDIT_KEYS: [&str; 6] = ["C", "V", "X", "Z", "A", "S"];

/// 수식키 없이 혼자 쓸 수 있는 F키 (2026-12-06 사용자 결정 B).
/// F1 도움말·F2 이름 바꾸기·F3 찾기·F5 새로고침·F11 전체 화면·F12 개발자 도구는 전역으로 빼앗지 않는다.
const SOLO_F_KEYS: [&str; 6] = ["F4", "F6", "F7", "F8", "F9", "F10"];

pub const NEED_CTRL_OR_ALT: &str = "Ctrl이나 Alt를 함께 눌러 주세요";
pub const COMMON_F_KEY: &str = "자주 쓰는 F키라 혼자 쓸 수 없어요 (F4, F6–F10만 가능)";
pub const ALT_F4: &str = "창 닫기 단축키(Alt+F4)라 쓸 수 없어요";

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
        let is_f = key.len() > 1 && key.starts_with('F'); // 글자 F 제외
        if is_f && !shift && SOLO_F_KEYS.contains(&key.as_str()) {
            return Ok(key);
        }
        if is_f && !shift {
            return Err(COMMON_F_KEY.into());
        }
        return Err(NEED_CTRL_OR_ALT.into());
    }
    if alt && !ctrl && !shift && key == "F4" {
        return Err(ALT_F4.into());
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

    #[test]
    fn ctrl_or_alt_alone_is_enough() {
        assert_eq!(normalize("ctrl+g").unwrap(), "Ctrl+G");
        assert_eq!(normalize("alt+r").unwrap(), "Alt+R");
    }

    #[test]
    fn some_f_keys_work_alone() {
        for k in ["F4", "F6", "F7", "F8", "F9", "F10"] {
            assert_eq!(normalize(&k.to_lowercase()).unwrap(), k);
        }
    }

    #[test]
    fn common_f_keys_need_ctrl_or_alt() {
        for k in ["F1", "F2", "F3", "F5", "F11", "F12"] {
            assert_eq!(normalize(k).unwrap_err(), COMMON_F_KEY, "{k}");
            assert_eq!(normalize(&format!("Ctrl+{k}")).unwrap(), format!("Ctrl+{k}"));
        }
        // Shift만 붙은 F키는 Ctrl/Alt 규칙 그대로
        assert_eq!(normalize("Shift+F4").unwrap_err(), NEED_CTRL_OR_ALT);
        // 글자 F는 F키가 아니다
        assert_eq!(normalize("F").unwrap_err(), NEED_CTRL_OR_ALT);
    }

    #[test]
    fn alt_f4_is_refused() {
        assert_eq!(normalize("Alt+F4").unwrap_err(), ALT_F4);
        assert_eq!(normalize("Ctrl+Alt+F4").unwrap(), "Ctrl+Alt+F4");
    }
}
