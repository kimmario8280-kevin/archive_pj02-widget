//! 창 배치 계산 (논리 좌표, 순수 함수): 어느 모니터에, 어디에, 어떤 크기로.

use crate::settings::{Anchor, WindowSettings};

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

/// 모서리 자리일 때 작업 영역 가장자리와 띄우는 여백(논리 px). 화면 다듬기 값이라 상수.
pub const EDGE_MARGIN: f64 = 16.0;

/// 크기를 작업 영역 안으로 줄인 뒤 `anchor` 자리에 놓는다.
/// 여백은 `min(margin, 남는 공간/2)`로 줄여 결과가 항상 작업 영역 안에 있게 한다. `Unknown`은 가운데.
pub fn anchored(work_area: Rect, size: (f64, f64), anchor: Anchor, margin: f64) -> Rect {
    let width = size.0.min(work_area.width);
    let height = size.1.min(work_area.height);
    let mx = margin.min((work_area.width - width) / 2.0).max(0.0);
    let my = margin.min((work_area.height - height) / 2.0).max(0.0);
    let left = work_area.x + mx;
    let right = work_area.x + work_area.width - mx - width;
    let top = work_area.y + my;
    let bottom = work_area.y + work_area.height - my - height;
    let (x, y) = match anchor {
        Anchor::TopLeft => (left, top),
        Anchor::TopRight => (right, top),
        Anchor::BottomLeft => (left, bottom),
        Anchor::BottomRight => (right, bottom),
        Anchor::Center | Anchor::Unknown => (
            work_area.x + (work_area.width - width) / 2.0,
            work_area.y + (work_area.height - height) / 2.0,
        ),
    };
    Rect { x, y, width, height }
}

/// 창 배치 계획: 고른 모니터 번호, 놓을 사각형(논리 px), 크기를 줄였는지, 저장된 모니터가 없는지.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub index: usize,
    pub rect: Rect,
    pub shrunk: bool,
    pub monitor_missing: bool,
}

/// 설정대로 모니터를 고르고(`pick_monitor`) 자리를 계산한다(`anchored`, `EDGE_MARGIN`). 빈 목록이면 None.
pub fn plan_window(list: &[MonitorInfo], w: &WindowSettings) -> Option<Plan> {
    let wanted = w.monitor.as_deref();
    let index = pick_monitor(list, wanted)?;
    let rect = anchored(list[index].work_area, (w.width, w.height), w.anchor, EDGE_MARGIN);
    Some(Plan {
        index,
        rect,
        shrunk: rect.width < w.width || rect.height < w.height,
        monitor_missing: wanted.is_some_and(|n| !list.iter().any(|m| m.name.as_deref() == Some(n))),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const WA: Rect = Rect { x: -1920.0, y: 0.0, width: 1920.0, height: 1032.0 };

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
            anchored(wa, (1536.0, 1000.0), Anchor::Center, 16.0),
            Rect { x: -1920.0 + 192.0, y: 16.0, width: 1536.0, height: 1000.0 }
        );
    }

    #[test]
    fn shrinks_to_work_area_when_too_big() {
        let wa = Rect { x: 0.0, y: 0.0, width: 1024.0, height: 728.0 };
        assert_eq!(anchored(wa, (1536.0, 1000.0), Anchor::Center, 16.0), Rect { x: 0.0, y: 0.0, width: 1024.0, height: 728.0 });
    }

    #[test]
    fn anchors_with_margin() {
        let s = (1536.0, 1000.0);
        assert_eq!(anchored(WA, s, Anchor::Center, 16.0), Rect { x: -1920.0 + 192.0, y: 16.0, width: 1536.0, height: 1000.0 });
        assert_eq!(anchored(WA, (800.0, 600.0), Anchor::TopLeft, 16.0), Rect { x: -1904.0, y: 16.0, width: 800.0, height: 600.0 });
        assert_eq!(anchored(WA, (800.0, 600.0), Anchor::BottomRight, 16.0), Rect { x: -16.0 - 800.0, y: 1032.0 - 16.0 - 600.0, width: 800.0, height: 600.0 });
    }

    #[test]
    fn anchored_never_leaves_work_area() {
        for a in [Anchor::Center, Anchor::TopLeft, Anchor::TopRight, Anchor::BottomLeft, Anchor::BottomRight, Anchor::Unknown] {
            for size in [(1536.0, 1000.0), (1910.0, 1030.0), (5000.0, 3000.0)] {
                let r = anchored(WA, size, a, 16.0);
                assert!(r.x >= WA.x && r.y >= WA.y && r.x + r.width <= WA.x + WA.width && r.y + r.height <= WA.y + WA.height, "{a:?} {size:?}");
            }
        }
    }

    #[test]
    fn plan_reports_shrunk_and_missing_monitor() {
        let list = [mon(r"\.\DISPLAY1", 0.0, true)];
        let w = WindowSettings { monitor: Some(r"\.\DISPLAY2".into()), anchor: Anchor::TopRight, width: 3000.0, height: 800.0 };
        let p = plan_window(&list, &w).unwrap();
        assert_eq!((p.index, p.shrunk, p.monitor_missing), (0, true, true));
        assert_eq!(p.rect.width, 1920.0);
    }

    #[test]
    fn plan_for_fitting_size_on_named_monitor_is_not_shrunk_or_missing() {
        let list = [mon(r"\.\DISPLAY1", 0.0, true), mon(r"\.\DISPLAY2", -1920.0, false)];
        let w = WindowSettings { monitor: Some(r"\.\DISPLAY2".into()), anchor: Anchor::TopLeft, width: 800.0, height: 600.0 };
        let p = plan_window(&list, &w).unwrap();
        assert_eq!((p.index, p.shrunk, p.monitor_missing), (1, false, false));
        assert_eq!(p.rect, Rect { x: -1904.0, y: 16.0, width: 800.0, height: 600.0 });
        assert!(plan_window(&[], &w).is_none());
    }
}
