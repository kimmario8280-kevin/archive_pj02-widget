//! 위젯 창 배치: 모니터 정보 수집, 창 이동·크기 변경, `list_monitors`·`apply_window` 명령.
//! 계산은 `placement.rs`(순수 함수), 여기는 실제 창·모니터를 다룬다. 시작 시와 설정 패널이 같이 쓴다.

use crate::placement::{self, MonitorInfo, Plan, Rect};
use crate::settings::{self, Anchor, SettingsState, WindowSettings, MIN_WINDOW};
use crate::tray;
use serde::Serialize;
use tauri::{AppHandle, Manager, Monitor, PhysicalPosition, PhysicalSize, WebviewWindow};

/// 연결된 모니터와, 작업 영역을 논리 좌표로 바꾼 정보(같은 순서).
pub fn monitor_infos(window: &WebviewWindow) -> (Vec<Monitor>, Vec<MonitorInfo>) {
    let monitors = window.available_monitors().unwrap_or_default();
    let primary_name = window.primary_monitor().ok().flatten().and_then(|m| m.name().cloned());
    let infos = monitors
        .iter()
        .map(|m| {
            let scale = m.scale_factor();
            let wa = m.work_area();
            MonitorInfo {
                name: m.name().cloned(),
                work_area: Rect {
                    x: wa.position.x as f64 / scale,
                    y: wa.position.y as f64 / scale,
                    width: wa.size.width as f64 / scale,
                    height: wa.size.height as f64 / scale,
                },
                primary: m.name().is_some() && m.name() == primary_name.as_ref(),
            }
        })
        .collect();
    (monitors, infos)
}

/// 설정대로 창을 옮기고 크기를 바꾼다. 창이 없거나 모니터 목록이 비면 None.
pub fn place(app: &AppHandle, w: &WindowSettings) -> Option<Plan> {
    let window = app.get_webview_window(tray::MAIN)?;
    let (monitors, infos) = monitor_infos(&window);
    let plan = placement::plan_window(&infos, w)?;
    // 모니터마다 배율이 다를 수 있어, 그 모니터의 배율로 물리 좌표를 만들어 놓는다.
    let scale = monitors[plan.index].scale_factor();
    let r = plan.rect;
    let _ = window.set_position(PhysicalPosition::new((r.x * scale).round() as i32, (r.y * scale).round() as i32));
    let _ = window.set_size(PhysicalSize::new((r.width * scale).round() as u32, (r.height * scale).round() as u32));
    Some(plan)
}

/// 설정 패널의 모니터 목록 한 줄 (작업 영역 크기, 논리 px).
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MonitorView {
    pub name: Option<String>,
    pub primary: bool,
    pub width: f64,
    pub height: f64,
}

#[tauri::command]
pub fn list_monitors(app: AppHandle) -> Vec<MonitorView> {
    let Some(window) = app.get_webview_window(tray::MAIN) else {
        return Vec::new();
    };
    monitor_infos(&window)
        .1
        .into_iter()
        .map(|m| MonitorView { name: m.name, primary: m.primary, width: m.work_area.width, height: m.work_area.height })
        .collect()
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ApplyResult {
    /// 실제로 적용한 크기(줄였으면 줄인 값).
    pub width: f64,
    pub height: f64,
    pub shrunk: bool,
    pub monitor_missing: bool,
    /// 창은 옮겼지만 설정 저장에 실패했을 때의 이유.
    pub save_error: Option<String>,
}

/// 크기 검사: 숫자이고 최소 400×300 이상.
pub fn check_size(w: &WindowSettings) -> Result<(), String> {
    let ok = w.width.is_finite() && w.height.is_finite() && w.width >= MIN_WINDOW.0 && w.height >= MIN_WINDOW.1;
    if ok {
        Ok(())
    } else {
        Err("크기는 400×300 이상이어야 해요".into())
    }
}

/// 저장할 값: 모니터 이름은 사용자가 고른 그대로(연결 안 된 이름 유지), 크기는 실제 적용한 값.
pub fn to_save(chosen: &WindowSettings, plan: &Plan) -> WindowSettings {
    WindowSettings {
        monitor: chosen.monitor.clone(),
        anchor: chosen.anchor,
        width: plan.rect.width,
        height: plan.rect.height,
    }
}

/// 창을 옮긴 뒤 `window` 칸만 저장한다. 크기가 잘못되면 창을 움직이지 않고 Err.
/// 저장 실패는 Err가 아니라 `saveError`(창은 이미 옮겨짐).
#[tauri::command(async)]
pub fn apply_window(
    app: AppHandle,
    state: tauri::State<SettingsState>,
    window: WindowSettings,
) -> Result<ApplyResult, String> {
    check_size(&window)?;
    let mut chosen = window;
    if chosen.anchor == Anchor::Unknown {
        chosen.anchor = Anchor::Center;
    }
    let plan = place(&app, &chosen).ok_or_else(|| "모니터를 찾지 못해 옮기지 못했어요".to_string())?;
    let saved = to_save(&chosen, &plan);
    let save_error = match app.path().app_data_dir() {
        Ok(dir) => settings::save_key_to(&state, &dir, "window", &saved, "위치", |s, v| s.window = v).err(),
        Err(e) => Some(format!("설정을 저장하지 못했습니다: {e}")),
    };
    Ok(ApplyResult {
        width: plan.rect.width,
        height: plan.rect.height,
        shrunk: plan.shrunk,
        monitor_missing: plan.monitor_missing,
        save_error,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ws(monitor: Option<&str>, width: f64, height: f64) -> WindowSettings {
        WindowSettings { monitor: monitor.map(Into::into), anchor: Anchor::TopRight, width, height }
    }

    #[test]
    fn check_size_refuses_small_or_non_finite() {
        assert!(check_size(&ws(None, 400.0, 300.0)).is_ok());
        for (w, h) in [(399.0, 600.0), (800.0, 299.0), (f64::NAN, 600.0), (800.0, f64::INFINITY)] {
            assert_eq!(check_size(&ws(None, w, h)), Err("크기는 400×300 이상이어야 해요".to_string()), "{w}x{h}");
        }
    }

    #[test]
    fn saves_chosen_monitor_name_and_actual_size() {
        let chosen = ws(Some(r"\\.\DISPLAY2"), 3000.0, 800.0);
        let plan = Plan {
            index: 0,
            rect: Rect { x: 0.0, y: 16.0, width: 1920.0, height: 800.0 },
            shrunk: true,
            monitor_missing: true,
        };
        let saved = to_save(&chosen, &plan);
        assert_eq!(saved.monitor.as_deref(), Some(r"\\.\DISPLAY2"));
        assert_eq!((saved.anchor, saved.width, saved.height), (Anchor::TopRight, 1920.0, 800.0));
    }

    #[test]
    fn apply_result_json_is_camel_case() {
        let r = ApplyResult { width: 1.0, height: 2.0, shrunk: false, monitor_missing: true, save_error: None };
        let j = serde_json::to_value(r).unwrap();
        assert_eq!(j["monitorMissing"], true);
        assert!(j.get("saveError").is_some());
    }
}
