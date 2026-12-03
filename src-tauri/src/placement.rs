//! 창 기본 위치 계산 (논리 좌표, 순수 함수).

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub const DEFAULT_SIZE: (f64, f64) = (1200.0, 520.0);
pub const MARGIN: f64 = 16.0;

/// 작업 영역 오른쪽 위(여백 MARGIN). 화면이 좁으면 왼쪽 끝을 넘지 않는다.
pub fn default_position(work_area: Rect, size: (f64, f64)) -> (f64, f64) {
    let x = (work_area.x + work_area.width - size.0 - MARGIN).max(work_area.x);
    let y = work_area.y + MARGIN;
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_right_of_primary_with_margin() {
        let wa = Rect {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1040.0,
        };
        assert_eq!(
            default_position(wa, DEFAULT_SIZE),
            (1920.0 - 1200.0 - 16.0, 16.0)
        );
    }

    #[test]
    fn respects_work_area_offset() {
        let wa = Rect {
            x: -1920.0,
            y: 40.0,
            width: 1920.0,
            height: 1040.0,
        };
        assert_eq!(
            default_position(wa, DEFAULT_SIZE),
            (-1920.0 + 1920.0 - 1200.0 - 16.0, 56.0)
        );
    }

    #[test]
    fn never_left_of_work_area_on_small_screen() {
        let wa = Rect {
            x: 0.0,
            y: 0.0,
            width: 1024.0,
            height: 728.0,
        };
        assert_eq!(default_position(wa, DEFAULT_SIZE).0, 0.0);
    }
}
