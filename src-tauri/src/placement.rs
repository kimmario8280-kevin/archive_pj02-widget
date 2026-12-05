//! 창 배치 계산 (논리 좌표, 순수 함수): 어느 모니터에, 어디에, 어떤 크기로.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// 연결된 모니터 하나 (작업 영역은 논리 좌표).
#[derive(Debug, Clone, PartialEq)]
pub struct MonitorInfo {
    pub name: Option<String>,
    pub work_area: Rect,
    pub primary: bool,
}

/// 이름이 같은 모니터 → 없으면 주 모니터 → 없으면 첫 번째. 빈 목록이면 None.
pub fn pick_monitor(list: &[MonitorInfo], wanted: Option<&str>) -> Option<usize> {
    wanted
        .and_then(|w| list.iter().position(|m| m.name.as_deref() == Some(w)))
        .or_else(|| list.iter().position(|m| m.primary))
        .or(if list.is_empty() { None } else { Some(0) })
}

/// 크기를 작업 영역 안으로 줄인 뒤 작업 영역 가운데에 놓는다.
pub fn centered(work_area: Rect, size: (f64, f64)) -> Rect {
    let width = size.0.min(work_area.width);
    let height = size.1.min(work_area.height);
    Rect {
        x: work_area.x + (work_area.width - width) / 2.0,
        y: work_area.y + (work_area.height - height) / 2.0,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mon(name: &str, x: f64, primary: bool) -> MonitorInfo {
        MonitorInfo {
            name: Some(name.into()),
            work_area: Rect { x, y: 0.0, width: 1920.0, height: 1032.0 },
            primary,
        }
    }

    #[test]
    fn picks_named_monitor() {
        let list = [mon(r"\\.\DISPLAY1", 0.0, true), mon(r"\\.\DISPLAY2", -1920.0, false)];
        assert_eq!(pick_monitor(&list, Some(r"\\.\DISPLAY2")), Some(1));
    }

    #[test]
    fn falls_back_to_primary_when_name_missing_or_none() {
        let list = [mon(r"\\.\DISPLAY2", -1920.0, false), mon(r"\\.\DISPLAY1", 0.0, true)];
        assert_eq!(pick_monitor(&list, Some(r"\\.\DISPLAY9")), Some(1));
        assert_eq!(pick_monitor(&list, None), Some(1));
    }

    #[test]
    fn falls_back_to_first_without_primary() {
        let list = [mon(r"\\.\DISPLAY2", -1920.0, false), mon(r"\\.\DISPLAY1", 0.0, false)];
        assert_eq!(pick_monitor(&list, None), Some(0));
    }

    #[test]
    fn empty_list_is_none() {
        assert_eq!(pick_monitor(&[], Some("x")), None);
    }

    #[test]
    fn centers_in_work_area_with_offset() {
        let wa = Rect { x: -1920.0, y: 0.0, width: 1920.0, height: 1032.0 };
        assert_eq!(
            centered(wa, (1536.0, 1000.0)),
            Rect { x: -1920.0 + 192.0, y: 16.0, width: 1536.0, height: 1000.0 }
        );
    }

    #[test]
    fn shrinks_to_work_area_when_too_big() {
        let wa = Rect { x: 0.0, y: 0.0, width: 1024.0, height: 728.0 };
        assert_eq!(centered(wa, (1536.0, 1000.0)), Rect { x: 0.0, y: 0.0, width: 1024.0, height: 728.0 });
    }
}
