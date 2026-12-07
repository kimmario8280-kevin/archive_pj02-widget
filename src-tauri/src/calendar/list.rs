//! 캘린더 목록 규칙(순수): 개수·이름·색. 목록 자체는 `settings.json`의 `calendars`.

use crate::settings::CalendarEntry;

pub const MAX_CALENDARS: usize = 5;
pub const COLOR_COUNT: u8 = 5;
const MAX_NAME_CHARS: usize = 10;

/// 앞뒤 공백을 지우고 1~10자.
pub fn clean_name(s: &str) -> Result<String, String> {
    let name = s.trim();
    if name.is_empty() {
        return Err("이름을 넣어 주세요".into());
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err("이름은 10자까지예요".into());
    }
    Ok(name.to_string())
}

/// 안 쓰는 첫 색. 다 쓰였으면(5개 초과는 막으므로 오지 않음) 0.
pub fn next_color(entries: &[CalendarEntry]) -> u8 {
    (0..COLOR_COUNT).find(|c| entries.iter().all(|e| e.color != *c)).unwrap_or(0)
}

pub fn check_room(entries: &[CalendarEntry]) -> Result<(), String> {
    if entries.len() >= MAX_CALENDARS {
        return Err("캘린더는 5개까지 넣을 수 있어요".into());
    }
    Ok(())
}

/// 파일에서 읽은 목록을 쓸 수 있게 고친다(손으로 고친 설정). `(고친 목록, 바뀌었는지)`.
/// id는 비어 있지 않고 ASCII 영숫자·`-`만, 중복은 첫 번째만, 5개까지. 색 범위 밖이면 안 쓰는 색, 빈 이름은 "캘린더".
pub fn sanitize(entries: Vec<CalendarEntry>) -> (Vec<CalendarEntry>, bool) {
    let before = entries.clone();
    let mut out: Vec<CalendarEntry> = Vec::new();
    for e in entries {
        let id_ok = !e.id.is_empty() && e.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        if id_ok && out.len() < MAX_CALENDARS && out.iter().all(|o| o.id != e.id) {
            out.push(e);
        }
    }
    for i in 0..out.len() {
        if out[i].color >= COLOR_COUNT {
            out[i].color = next_color(&out);
        }
        if out[i].name.trim().is_empty() {
            out[i].name = "캘린더".into();
        }
    }
    let changed = out != before;
    (out, changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(color: u8) -> CalendarEntry {
        CalendarEntry { id: format!("c{color}"), name: "x".into(), color }
    }

    #[test]
    fn name_is_trimmed_and_limited() {
        assert_eq!(clean_name("  개인 "), Ok("개인".into()));
        assert_eq!(clean_name("가나다라마바사아자차"), Ok("가나다라마바사아자차".into())); // 10자
        assert_eq!(clean_name("가나다라마바사아자차카"), Err("이름은 10자까지예요".into()));
        assert_eq!(clean_name("   "), Err("이름을 넣어 주세요".into()));
    }

    #[test]
    fn next_color_is_first_unused() {
        assert_eq!(next_color(&[]), 0);
        assert_eq!(next_color(&[e(0), e(2)]), 1);
    }

    #[test]
    fn room_for_five() {
        let five: Vec<_> = (0..5).map(e).collect();
        assert!(check_room(&five[..4]).is_ok());
        assert_eq!(check_room(&five), Err("캘린더는 5개까지 넣을 수 있어요".into()));
    }
}
