mod config;
mod desk;
mod models;
mod news;
mod providers;
mod reconnect;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, State, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_notification::NotificationExt;

use crate::models::SystemResourceSnapshot;
use crate::models::{AppSettings, ProviderActivity, UsageDashboard};
use crate::providers::activity::ActivityTracker;
use crate::providers::system_monitor::SystemMonitor;
use crate::providers::ProviderCache;

const APP_DISPLAY_NAME: &str = "강인T 조교실";
const TRAY_ID: &str = "main-tray";
const SNAP_THRESHOLD_LOGICAL: f64 = 28.0;
const PEEK_WIDTH_LOGICAL: f64 = 12.0;
const PEEK_HEIGHT_LOGICAL: f64 = 128.0;

pub struct AppState {
    system_monitor: Arc<Mutex<SystemMonitor>>,
    pub inbox: Mutex<desk::Inbox>,
    pub client: reqwest::Client,
    pub cache: ProviderCache,
    pub settings: Mutex<AppSettings>,
    pub alerted: Mutex<HashMap<String, String>>,
    pub cli_cancel: providers::cli::Cancel,
    pub startup_warnings: Mutex<Vec<String>>,
    usage_gate: tokio::sync::Mutex<()>,
    pub scan_gate: tokio::sync::Mutex<()>,
    pub activity_tracker: Mutex<ActivityTracker>,
    pub move_seq: AtomicU64,
    pub programmatic_move: AtomicBool,
    pub is_peeking: AtomicBool,
}

fn toggle_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if app.state::<AppState>().is_peeking.load(Ordering::SeqCst) {
            let _ = window.show();
            let _ = app.emit("office:expand", ());
            let _ = window.set_focus();
            return;
        }
        let visible = window.is_visible().unwrap_or(false);
        if visible {
            let _ = window.hide();
        } else {
            let _ = window.show();
            let _ = window.set_focus();
        }
    }
}

fn monitor_work_bounds(window: &tauri::WebviewWindow) -> Option<(i32, i32, i32, i32, f64)> {
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten())?;
    let scale = monitor.scale_factor();
    let wa = monitor.work_area();
    let left = wa.position.x;
    let top = wa.position.y;
    let right = wa.position.x + wa.size.width as i32;
    let bottom = wa.position.y + wa.size.height as i32;
    Some((left, top, right, bottom, scale))
}

fn set_pos_silently(window: &tauri::WebviewWindow, state: &AppState, x: i32, y: i32) {
    state.programmatic_move.store(true, Ordering::SeqCst);
    let _ = window.set_position(PhysicalPosition::new(x, y));
    // Clear flag slightly after move event drains
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(80)).await;
        app.state::<AppState>()
            .programmatic_move
            .store(false, Ordering::SeqCst);
    });
}

fn restore_or_default_position(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let state = app.state::<AppState>();
    let saved_pos = state.settings.lock().ok().map(|s| (s.window_x, s.window_y));

    let win_size = window.outer_size().unwrap_or(tauri::PhysicalSize {
        width: 376,
        height: 504,
    });

    // If we have a saved position, verify it's still inside one of the connected monitors
    if let Some((Some(sx), Some(sy))) = saved_pos {
        if let Ok(monitors) = window.available_monitors() {
            let inside_any = monitors.iter().any(|m| {
                let wa = m.work_area();
                let left = wa.position.x - 40;
                let top = wa.position.y - 40;
                let right = wa.position.x + wa.size.width as i32 + 40;
                let bottom = wa.position.y + wa.size.height as i32 + 40;
                sx >= left && sx <= right - 60 && sy >= top && sy <= bottom - 40
            });
            if inside_any {
                set_pos_silently(&window, &state, sx, sy);
                return;
            }
        }
    }

    // Default: dock cleanly to right-bottom corner of primary monitor work area
    if let Some((left, top, right, bottom, scale)) = monitor_work_bounds(&window) {
        let margin_y = (16.0 * scale) as i32;
        let x = (right - win_size.width as i32).max(left);
        let y = (bottom - win_size.height as i32 - margin_y).max(top);
        set_pos_silently(&window, &state, x, y);
    }
}

fn snap_window_to_monitor_edges(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let state = app.state::<AppState>();
    if state.is_peeking.load(Ordering::SeqCst) {
        return;
    }

    let snap_enabled = state
        .settings
        .lock()
        .map(|s| s.snap_to_edges)
        .unwrap_or(true);

    let Ok(pos) = window.outer_position() else {
        return;
    };
    let Ok(size) = window.outer_size() else {
        return;
    };
    let Some((left, top, right, bottom, scale)) = monitor_work_bounds(&window) else {
        return;
    };

    let threshold = (SNAP_THRESHOLD_LOGICAL * scale) as i32;
    let w = size.width as i32;
    let h = size.height as i32;

    let mut target_x = pos.x;
    let mut target_y = pos.y;
    let mut docked_edge = "none".to_string();

    if snap_enabled {
        if (pos.x - left).abs() <= threshold {
            target_x = left;
            docked_edge = "left".to_string();
        } else if (pos.x + w - right).abs() <= threshold {
            target_x = (right - w).max(left);
            docked_edge = "right".to_string();
        }

        if (pos.y - top).abs() <= threshold {
            target_y = top;
        } else if (pos.y + h - bottom).abs() <= threshold {
            target_y = (bottom - h).max(top);
        }

        // Clamp so window stays reachable inside monitor bounds
        target_x = target_x.clamp(left, (right - w).max(left));
        target_y = target_y.clamp(top, (bottom - h).max(top));

        if target_x != pos.x || target_y != pos.y {
            set_pos_silently(&window, &state, target_x, target_y);
        }
    } else {
        if (pos.x - left).abs() <= 6 {
            docked_edge = "left".to_string();
        } else if (pos.x + w - right).abs() <= 6 {
            docked_edge = "right".to_string();
        }
    }

    if let Ok(mut guard) = state.settings.lock() {
        let changed = guard.docked_edge != docked_edge
            || guard.window_x != Some(target_x)
            || guard.window_y != Some(target_y);
        guard.window_x = Some(target_x);
        guard.window_y = Some(target_y);
        guard.docked_edge = docked_edge;
        if changed {
            if let Err(error) = config::save_settings(&guard) {
                let _ = app.emit("settings:error", error);
            }
            let _ = app.emit("settings:updated", guard.clone());
        }
    };
}

fn apply_dock_to_edge(app: &AppHandle, edge: &str) -> Result<AppSettings, String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "메인 창을 찾을 수 없습니다.".to_string())?;
    let state = app.state::<AppState>();
    state.is_peeking.store(false, Ordering::SeqCst);

    let (left, top, right, bottom, scale) = monitor_work_bounds(&window)
        .ok_or_else(|| "모니터 정보를 가져올 수 없습니다.".to_string())?;
    let size = window.outer_size().unwrap_or(tauri::PhysicalSize {
        width: (376.0 * scale) as u32,
        height: (504.0 * scale) as u32,
    });
    let w = size.width as i32;
    let h = size.height as i32;
    let cur_y = window.outer_position().map(|p| p.y).unwrap_or(top + 40);

    let (tx, ty, docked) = match edge {
        "left" => (
            left,
            cur_y.clamp(top, (bottom - h).max(top)),
            "left".to_string(),
        ),
        "right" => (
            (right - w).max(left),
            cur_y.clamp(top, (bottom - h).max(top)),
            "right".to_string(),
        ),
        _ => (
            (right - w).max(left),
            (bottom - h - (12.0 * scale) as i32).max(top),
            "right".to_string(),
        ),
    };

    set_pos_silently(&window, &state, tx, ty);
    let _ = window.show();

    let updated = {
        let mut guard = state
            .settings
            .lock()
            .map_err(|_| "설정 잠금 오류".to_string())?;
        guard.docked_edge = docked;
        guard.window_x = Some(tx);
        guard.window_y = Some(ty);
        let saved = config::save_settings(&guard)?;
        *guard = saved.clone();
        saved
    };

    let _ = app.emit("settings:updated", updated.clone());
    Ok(updated)
}

fn current_window(w: &crate::models::QuotaWindow) -> bool {
    w.used_percent.is_finite()
        && w.resets_at
            .as_deref()
            .and_then(|x| chrono::DateTime::parse_from_rfc3339(x).ok())
            .is_none_or(|t| t > chrono::Utc::now())
}

fn percentage(n: f64) -> String {
    let n = n.clamp(0., 100.);
    if n > 0. && n < 1. {
        "<1%".into()
    } else if n > 99. && n < 100. {
        ">99%".into()
    } else {
        format!("{n:.0}%")
    }
}

fn update_tray_tooltip(app: &AppHandle, dashboard: &UsageDashboard, settings: &AppSettings) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let mut lines = vec![APP_DISPLAY_NAME.to_string()];
    for p in &dashboard.providers {
        if !p.windows.is_empty() {
            let summary: Vec<String> = p
                .windows
                .iter()
                .filter(|w| current_window(w))
                .take(2)
                .map(|w| {
                    let used = w.used_percent.clamp(0.0, 100.0);
                    if settings.display_mode == "remaining" {
                        format!("{} {} 남음", w.label, percentage(100.0 - used))
                    } else {
                        format!("{} {} 사용", w.label, percentage(used))
                    }
                })
                .collect();
            if summary.is_empty() {
                continue;
            }
            lines.push(format!(
                "{}: {}",
                settings.assistant_name(&p.id, &p.name),
                summary.join(" · ")
            ));
        }
    }
    let _ = tray.set_tooltip(Some(lines.join("\n")));
}

fn check_and_notify_thresholds(
    app: &AppHandle,
    state: &AppState,
    settings: &AppSettings,
    dashboard: &UsageDashboard,
) {
    if !settings.notifications_enabled {
        return;
    }
    let Ok(mut alerted) = state.alerted.lock() else {
        return;
    };

    for provider in &dashboard.providers {
        if !settings.enabled_providers.includes(&provider.id)
            || !matches!(provider.status.as_str(), "ok" | "local_only")
        {
            continue;
        }
        for win in &provider.windows {
            if !current_window(win) {
                continue;
            }
            let level = if win.used_percent >= settings.critical_threshold {
                Some("critical")
            } else if win.used_percent >= settings.warn_threshold {
                Some("warn")
            } else {
                None
            };

            let key = format!("{}:{}", provider.id, win.label);
            let Some(level) = level else {
                alerted.remove(&key);
                continue;
            };

            let reset_sig = win.resets_at.as_deref().unwrap_or("none");
            let token = format!("{level}:{reset_sig}");
            if alerted.get(&key).map(String::as_str) == Some(token.as_str()) {
                continue;
            }
            if level == "warn"
                && alerted
                    .get(&key)
                    .is_some_and(|prev| prev == &format!("critical:{reset_sig}"))
            {
                continue;
            }

            let title = if level == "critical" {
                format!(
                    "[경고] {} {} 한도 {} 도달",
                    settings.assistant_name(&provider.id, &provider.name),
                    win.label,
                    percentage(win.used_percent)
                )
            } else {
                format!(
                    "[주의] {} {} 사용량 {}",
                    settings.assistant_name(&provider.id, &provider.name),
                    win.label,
                    percentage(win.used_percent)
                )
            };
            let body = "위젯에서 남은 한도와 초기화 시간을 확인하세요.";

            if app
                .notification()
                .builder()
                .title(&title)
                .body(body)
                .show()
                .is_ok()
            {
                alerted.insert(key, token);
            }
        }
    }
}

#[tauri::command]
async fn fetch_all_usage(
    app: AppHandle,
    state: State<'_, AppState>,
    force: Option<bool>,
    progress: tauri::ipc::Channel<crate::models::ProviderUsage>,
) -> Result<UsageDashboard, String> {
    let _usage = state.usage_gate.lock().await;
    let settings = state
        .settings
        .lock()
        .map_err(|_| "설정 잠금 오류".to_string())?
        .clone();

    let dashboard = providers::fetch_dashboard(
        &state.client,
        &state.cache,
        &settings,
        force.unwrap_or(false),
        Some(&progress),
    )
    .await;

    // A slow initial scan can finish after a provider has been switched off.
    let settings = state.settings.lock().map_err(|_| "설정 잠금 오류")?.clone();
    let mut dashboard = dashboard;
    dashboard
        .providers
        .retain(|p| settings.enabled_providers.includes(&p.id));
    update_tray_tooltip(&app, &dashboard, &settings);
    check_and_notify_thresholds(&app, &state, &settings, &dashboard);
    Ok(dashboard)
}

#[tauri::command]
fn cancel_refresh(state: State<'_, AppState>) {
    state.cli_cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
async fn retry_provider(
    app: AppHandle,
    state: State<'_, AppState>,
    provider_id: String,
) -> Result<crate::models::ProviderUsage, String> {
    let _usage = state.usage_gate.lock().await;
    let mut settings = state.settings.lock().map_err(|_| "설정 잠금 오류")?.clone();
    if !settings.enabled_providers.includes(&provider_id) {
        return Err("표시를 끈 조교입니다.".into());
    }
    reconnect::subset(&mut settings, |id| id == provider_id);
    let result =
        providers::fetch_dashboard(&state.client, &state.cache, &settings, true, None).await;
    check_and_notify_thresholds(&app, &state, &settings, &result);
    result
        .providers
        .into_iter()
        .next()
        .ok_or_else(|| "조회 결과가 없습니다.".into())
}

#[tauri::command]
async fn refresh_provider_token(
    app: AppHandle,
    state: State<'_, AppState>,
    provider_id: String,
) -> Result<UsageDashboard, String> {
    let _usage = state.usage_gate.lock().await;
    state.cli_cancel.store(false, Ordering::SeqCst);
    match provider_id.as_str() {
        "claude" => {
            providers::claude::delegate_claude_cli_refresh(&state.cache, state.cli_cancel.clone())
                .await?
        }
        "gemini" | "antigravity" => {
            providers::antigravity::fetch_via_agy_cli(&state.cache, state.cli_cancel.clone())
                .await?;
        }
        _ => return Err("해당 프로바이더는 수동 갱신을 지원하지 않습니다.".to_string()),
    }

    let settings = state
        .settings
        .lock()
        .map_err(|_| "설정 잠금 오류".to_string())?
        .clone();
    let dashboard =
        providers::fetch_dashboard(&state.client, &state.cache, &settings, false, None).await;
    update_tray_tooltip(&app, &dashboard, &settings);
    check_and_notify_thresholds(&app, &state, &settings, &dashboard);
    Ok(dashboard)
}

#[tauri::command]
fn take_startup_warnings(state: State<'_, AppState>) -> Vec<String> {
    state
        .startup_warnings
        .lock()
        .map(|mut w| std::mem::take(&mut *w))
        .unwrap_or_default()
}

#[tauri::command]
fn get_settings(app: AppHandle, state: State<'_, AppState>) -> Result<AppSettings, String> {
    let mut settings = state
        .settings
        .lock()
        .map_err(|_| "설정 잠금 오류".to_string())?
        .clone();
    config::populate_secret_flags(&mut settings);
    if let Ok(enabled) = app.autolaunch().is_enabled() {
        settings.autostart = enabled;
    }
    Ok(settings)
}

#[tauri::command]
fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    let mut next = settings;
    let previous = state.settings.lock().map_err(|_| "설정 잠금 오류")?.clone();
    if next.service_api_config.mode == "custom_server" {
        config::server_url(&next.service_api_config)?;
    }
    let autolaunch = app.autolaunch();
    let was_enabled = autolaunch.is_enabled().unwrap_or(previous.autostart);
    let change_startup = |enabled: bool| {
        if enabled {
            autolaunch.enable()
        } else {
            autolaunch.disable()
        }
    };
    if was_enabled != next.autostart {
        change_startup(next.autostart).map_err(|e| format!("시작 프로그램 설정 실패 · {e}"))?;
    }
    let apply_top = |on: bool| -> Result<(), String> {
        if let Some(w) = app.get_webview_window("main") {
            w.set_always_on_top(on)
                .map_err(|e| format!("항상 위 설정 실패 · {e}"))?;
        }
        Ok(())
    };
    let result = (|| -> Result<AppSettings, String> {
        if previous.always_on_top != next.always_on_top {
            apply_top(next.always_on_top)?;
        }
        let mut guard = state.settings.lock().map_err(|_| "설정 잠금 오류")?;
        // The native window owns its position, including moves on the same edge.
        next.window_x = guard.window_x;
        next.window_y = guard.window_y;
        next.docked_edge = guard.docked_edge.clone();
        let saved = config::save_settings(&next)?;
        *guard = saved.clone();
        Ok(saved)
    })();
    if result.is_err() {
        if previous.always_on_top != next.always_on_top {
            let _ = apply_top(previous.always_on_top);
        }
        if was_enabled != next.autostart {
            let _ = change_startup(was_enabled);
        }
    }
    let saved = result?;
    Ok(saved)
}

#[tauri::command]
fn save_secret(
    state: State<'_, AppState>,
    key_name: String,
    value: String,
    scope: Option<crate::models::ServiceApiConfig>,
) -> Result<AppSettings, String> {
    let value = if key_name == config::SECRET_CUSTOM_AUTH {
        config::wrap_server_secret(&scope.ok_or("리포트 주소가 필요합니다.")?, &value)?
    } else {
        value
    };
    config::set_secret(&key_name, &value)?;
    let mut guard = state
        .settings
        .lock()
        .map_err(|_| "설정 잠금 오류".to_string())?;
    config::populate_secret_flags(&mut guard);
    Ok(guard.clone())
}

#[tauri::command]
fn delete_secret(state: State<'_, AppState>, key_name: String) -> Result<AppSettings, String> {
    config::delete_secret(&key_name)?;
    let mut guard = state
        .settings
        .lock()
        .map_err(|_| "설정 잠금 오류".to_string())?;
    config::populate_secret_flags(&mut guard);
    Ok(guard.clone())
}

#[tauri::command]
fn set_always_on_top(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        window
            .set_always_on_top(enabled)
            .map_err(|e| format!("항상 위 설정 실패: {e}"))?;
    }
    if let Ok(mut guard) = state.settings.lock() {
        let old = guard.always_on_top;
        guard.always_on_top = enabled;
        if let Err(e) = config::save_settings(&guard) {
            guard.always_on_top = old;
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_always_on_top(old);
            }
            return Err(e);
        }
    }
    Ok(())
}

#[tauri::command]
fn set_window_size(
    app: AppHandle,
    state: State<'_, AppState>,
    width: f64,
    height: f64,
) -> Result<(), String> {
    if state.is_peeking.load(Ordering::SeqCst) {
        return Ok(());
    }
    let Some(window) = app.get_webview_window("main") else {
        return Ok(());
    };
    let w = width.clamp(280.0, 560.0);
    let h = height.clamp(44.0, 820.0);

    let docked_edge = state
        .settings
        .lock()
        .map(|s| s.docked_edge.clone())
        .unwrap_or_else(|_| "none".to_string());

    let prev_pos = window.outer_position().ok();
    window
        .set_size(LogicalSize::new(w, h))
        .map_err(|e| format!("창 크기 변경 실패: {e}"))?;

    // Keep flush against monitor edge when resized while docked
    if let Some((left, top, right, bottom, scale)) = monitor_work_bounds(&window) {
        let phys_w = (w * scale).round() as i32;
        let phys_h = (h * scale).round() as i32;
        let cur_x = prev_pos.map(|p| p.x).unwrap_or(right - phys_w);
        let cur_y = prev_pos.map(|p| p.y).unwrap_or(top);
        let new_x = match docked_edge.as_str() {
            "right" => (right - phys_w).max(left),
            "left" => left,
            _ => cur_x.clamp(left, (right - phys_w).max(left)),
        };
        let new_y = cur_y.clamp(top, (bottom - phys_h).max(top));
        if prev_pos.map(|p| (p.x, p.y)) != Some((new_x, new_y)) {
            set_pos_silently(&window, &state, new_x, new_y);
        }
    }

    Ok(())
}

#[tauri::command]
fn dock_to_edge(app: AppHandle, edge: String) -> Result<AppSettings, String> {
    apply_dock_to_edge(&app, &edge)
}

#[tauri::command]
fn set_edge_peek(
    app: AppHandle,
    state: State<'_, AppState>,
    peeking: bool,
    full_width: f64,
    full_height: f64,
) -> Result<(), String> {
    let Some(window) = app.get_webview_window("main") else {
        return Ok(());
    };
    let docked_edge = state
        .settings
        .lock()
        .map(|s| s.docked_edge.clone())
        .unwrap_or_else(|_| "none".to_string());

    if docked_edge != "left" && docked_edge != "right" {
        state.is_peeking.store(false, Ordering::SeqCst);
        return Ok(());
    }

    let pinned = state.settings.lock().is_ok_and(|s| s.always_on_top);
    let _ = window.set_always_on_top(peeking || pinned);
    state.is_peeking.store(peeking, Ordering::SeqCst);

    let Some((left, top, right, bottom, scale)) = monitor_work_bounds(&window) else {
        return Ok(());
    };
    let cur_y = window.outer_position().map(|p| p.y).unwrap_or(top + 80);

    if peeking {
        let pw = PEEK_WIDTH_LOGICAL;
        let ph = PEEK_HEIGHT_LOGICAL;
        let phys_w = (pw * scale).round() as i32;
        let phys_h = (ph * scale).round() as i32;
        let _ = window.set_size(LogicalSize::new(pw, ph));
        let tx = if docked_edge == "right" {
            (right - phys_w).max(left)
        } else {
            left
        };
        let ty = cur_y.clamp(top, (bottom - phys_h).max(top));
        set_pos_silently(&window, &state, tx, ty);
    } else {
        let fw = full_width.clamp(280.0, 560.0);
        let fh = full_height.clamp(44.0, 820.0);
        let phys_w = (fw * scale).round() as i32;
        let phys_h = (fh * scale).round() as i32;
        let _ = window.set_size(LogicalSize::new(fw, fh));
        let tx = if docked_edge == "right" {
            (right - phys_w).max(left)
        } else {
            left
        };
        let ty = cur_y.clamp(top, (bottom - phys_h).max(top));
        set_pos_silently(&window, &state, tx, ty);
    }

    Ok(())
}

#[tauri::command]
fn hide_to_tray(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

#[tauri::command]
fn send_test_notification(app: AppHandle) -> Result<(), String> {
    app.notification()
        .builder()
        .title(format!("{APP_DISPLAY_NAME} 알림 테스트"))
        .body("설정한 사용률에 도달하면 이곳에 알려 드립니다.")
        .show()
        .map_err(|e| format!("알림 전송 실패: {e}"))
}

#[tauri::command]
fn launch_cli_setup(provider_id: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        use base64::Engine;
        let script = match provider_id.as_str() {
            "claude" => {
                r#"
Write-Host "=== 강인T 조교실 : Claude Code 연결 ===" -ForegroundColor Cyan
$bin = (Get-Command claude -ErrorAction SilentlyContinue).Source
if (-not $bin -and (Test-Path "$env:USERPROFILE\.local\bin\claude.exe")) { $bin = "$env:USERPROFILE\.local\bin\claude.exe" }
if (-not $bin) {
  Write-Host "Claude Code CLI를 설치합니다..." -ForegroundColor Yellow
  irm https://claude.ai/install.ps1 | iex
  $env:Path = [System.Environment]::GetEnvironmentVariable("Path","User") + ";" + [System.Environment]::GetEnvironmentVariable("Path","Machine")
  $bin = (Get-Command claude -ErrorAction SilentlyContinue).Source
  if (-not $bin -and (Test-Path "$env:USERPROFILE\.local\bin\claude.exe")) { $bin = "$env:USERPROFILE\.local\bin\claude.exe" }
}
Write-Host "`nClaude가 실행되면 /login 입력 후 브라우저에서 로그인하세요." -ForegroundColor Green
if ($bin) { & $bin } else { Write-Host "새 PowerShell 창을 열고 claude 를 실행하세요." -ForegroundColor Yellow }
"#
            }
            "codex" => {
                r#"
Write-Host "=== 강인T 조교실 : OpenAI Codex 연결 ===" -ForegroundColor Cyan
$cmd = Get-Command codex -ErrorAction SilentlyContinue
if (-not $cmd) {
  Write-Host "OpenAI Codex CLI를 설치합니다..." -ForegroundColor Yellow
  npm install -g @openai/codex
}
Write-Host "`n브라우저 로그인을 진행합니다..." -ForegroundColor Green
codex login
"#
            }
            "antigravity" => {
                r#"
Write-Host "=== 강인T 조교실 : Antigravity (agy) 연결 ===" -ForegroundColor Cyan
$bin = (Get-Command agy -ErrorAction SilentlyContinue).Source
if (-not $bin) {
  foreach ($p in @("$env:LOCALAPPDATA\Antigravity\agy.exe", "$env:LOCALAPPDATA\Antigravity\bin\agy.exe", "$env:USERPROFILE\.local\bin\agy.exe")) {
    if (Test-Path $p) { $bin = $p; break }
  }
}
if (-not $bin) {
  Write-Host "Antigravity CLI (agy)를 설치합니다..." -ForegroundColor Yellow
  irm https://antigravity.google/cli/install.ps1 | iex
  foreach ($p in @("$env:LOCALAPPDATA\Antigravity\agy.exe", "$env:LOCALAPPDATA\Antigravity\bin\agy.exe", "$env:USERPROFILE\.local\bin\agy.exe")) {
    if (Test-Path $p) { $bin = $p; break }
  }
}
Write-Host "`n1. Google OAuth 선택 -> 브라우저 로그인 -> 인증 코드 붙여넣기 후 /exit 로 종료하세요." -ForegroundColor Green
if ($bin) { & $bin } else { Write-Host "새 PowerShell 창을 열고 agy 를 실행하세요." -ForegroundColor Yellow }
"#
            }
            "gemini" => {
                r#"
Write-Host "=== 강인T 조교실 : Gemini CLI 연결 ===" -ForegroundColor Cyan
Write-Host "(참고: 개인 Google AI Pro 계정은 Antigravity(agy)에서 Gemini 한도가 표시됩니다.)" -ForegroundColor DarkYellow
$cmd = Get-Command gemini -ErrorAction SilentlyContinue
if (-not $cmd) {
  Write-Host "Gemini CLI를 설치합니다..." -ForegroundColor Yellow
  npm install -g @google/gemini-cli
}
Write-Host "`nGemini CLI가 실행되면 Google 계정으로 로그인하세요." -ForegroundColor Green
gemini
"#
            }
            "grok" => {
                r#"
Write-Host "=== 강인T 조교실 : Grok Build CLI 연결 ===" -ForegroundColor Cyan
$bin = (Get-Command grok -ErrorAction SilentlyContinue).Source
if (-not $bin -and (Test-Path "$env:USERPROFILE\.grok\bin\grok.exe")) { $bin = "$env:USERPROFILE\.grok\bin\grok.exe" }
if (-not $bin) {
  Write-Host "Grok Build CLI를 설치합니다..." -ForegroundColor Yellow
  irm https://x.ai/cli/install.ps1 | iex
  $env:Path = "$env:USERPROFILE\.grok\bin;" + $env:Path
  if (Test-Path "$env:USERPROFILE\.grok\bin\grok.exe") { $bin = "$env:USERPROFILE\.grok\bin\grok.exe" }
}
Write-Host "`n브라우저가 열리면 X / SuperGrok 계정으로 로그인하세요." -ForegroundColor Green
if ($bin) { & $bin login --oauth } else { Write-Host "새 PowerShell 창을 열고 grok login --oauth 를 실행하세요." -ForegroundColor Yellow }
"#
            }
            "copilot" => {
                r#"
Write-Host "=== 강인T 조교실 : GitHub Copilot 연결 ===" -ForegroundColor Cyan
$cmd = Get-Command gh -ErrorAction SilentlyContinue
if (-not $cmd) {
  Write-Host "GitHub CLI (gh)를 설치합니다..." -ForegroundColor Yellow
  winget install --id GitHub.cli -e --accept-source-agreements --accept-package-agreements
  $env:Path = [System.Environment]::GetEnvironmentVariable("Path","User") + ";" + [System.Environment]::GetEnvironmentVariable("Path","Machine")
}
Write-Host "`nGitHub.com -> HTTPS -> Login with a web browser 순서로 로그인하세요." -ForegroundColor Green
gh auth login
"#
            }
            _ => return Err("지원하지 않는 서비스입니다.".to_string()),
        };

        let utf16_bytes: Vec<u8> = script
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes())
            .collect();
        let encoded = base64::engine::general_purpose::STANDARD.encode(utf16_bytes);

        std::process::Command::new("cmd")
            .args([
                "/C",
                "start",
                "강인T 조교실 연결",
                "powershell.exe",
                "-NoProfile",
                "-NoExit",
                "-EncodedCommand",
                &encoded,
            ])
            .spawn()
            .map_err(|e| format!("PowerShell 실행 실패: {e}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = provider_id;
        Err("자동 터미널 연결은 Windows에서만 지원됩니다.".to_string())
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_settings = config::load_settings();
    let initial_shortcut = initial_settings.shortcut.clone();
    let initial_on_top = initial_settings.always_on_top;

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = app.emit("office:expand", ());
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        toggle_main_window(app);
                    }
                })
                .build(),
        )
        .manage(AppState {
            system_monitor: Arc::new(Mutex::new(SystemMonitor::default())),
            inbox: Mutex::new(desk::Inbox::load()),
            client: providers::build_http_client(),
            cache: ProviderCache::default(),
            settings: Mutex::new(initial_settings),
            alerted: Mutex::new(HashMap::new()),
            cli_cancel: Default::default(),
            startup_warnings: Mutex::new(vec![]),
            usage_gate: tokio::sync::Mutex::new(()),
            scan_gate: tokio::sync::Mutex::new(()),
            activity_tracker: Mutex::new(ActivityTracker::default()),
            move_seq: AtomicU64::new(0),
            programmatic_move: AtomicBool::new(false),
            is_peeking: AtomicBool::new(false),
        })
        .setup(move |app| {
            // Only apply this install-time opt-in on an explicit launch. Users can turn
            // either switch off again without subsequent launches overriding their choice.
            if std::env::args_os().any(|value| value == "--enable-office-start") {
                let state = app.state::<AppState>();
                if let Ok(mut next) = state.settings.lock() {
                    let startup = app.autolaunch();
                    let enabled = startup
                        .enable()
                        .and_then(|_| startup.is_enabled())
                        .unwrap_or(false);
                    next.autostart = enabled;
                    next.edge_auto_hide = true;
                    next.snap_to_edges = true;
                    if next.docked_edge == "none" {
                        next.docked_edge = "left".into()
                    }
                    if let Ok(mut warnings) = state.startup_warnings.lock() {
                        if !enabled {
                            warnings.push("Windows 시작 시 실행을 등록하지 못했습니다.".into())
                        }
                        if let Err(msg) = config::save_settings(&next) {
                            warnings.push(msg);
                        }
                    }
                };
            }
            let toggle_item = MenuItem::with_id(
                app,
                "toggle",
                "위젯 열기 / 숨기기 (Ctrl+Shift+U)",
                true,
                None::<&str>,
            )?;
            let refresh_item =
                MenuItem::with_id(app, "refresh", "지금 새로고침", true, None::<&str>)?;
            let sep1 = PredefinedMenuItem::separator(app)?;
            let dock_right = MenuItem::with_id(
                app,
                "dock_right",
                "오른쪽 가장자리에 붙이기",
                true,
                None::<&str>,
            )?;
            let dock_left = MenuItem::with_id(
                app,
                "dock_left",
                "왼쪽 가장자리에 붙이기",
                true,
                None::<&str>,
            )?;
            let dock_br =
                MenuItem::with_id(app, "dock_br", "오른쪽 아래로 이동", true, None::<&str>)?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let pin_item =
                MenuItem::with_id(app, "pin", "항상 위에 고정 / 해제", true, None::<&str>)?;
            let update_item =
                MenuItem::with_id(app, "check_update", "업데이트 확인", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "종료", true, None::<&str>)?;

            let menu = Menu::with_items(
                app,
                &[
                    &toggle_item,
                    &refresh_item,
                    &sep1,
                    &dock_right,
                    &dock_left,
                    &dock_br,
                    &sep2,
                    &pin_item,
                    &update_item,
                    &quit_item,
                ],
            )?;

            let mut tray_builder = TrayIconBuilder::with_id(TRAY_ID)
                .menu(&menu)
                .tooltip(APP_DISPLAY_NAME)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "toggle" => toggle_main_window(app),
                    "refresh" => {
                        let _ = app.emit("usage:refresh", ());
                    }
                    "dock_right" => {
                        let _ = apply_dock_to_edge(app, "right");
                    }
                    "dock_left" => {
                        let _ = apply_dock_to_edge(app, "left");
                    }
                    "dock_br" => {
                        let _ = apply_dock_to_edge(app, "bottom_right");
                    }
                    "pin" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let state = app.state::<AppState>();
                            if let Ok(mut guard) = state.settings.lock() {
                                let next = !guard.always_on_top;
                                if let Err(err) = window.set_always_on_top(next) {
                                    let _ = app.emit(
                                        "settings:error",
                                        format!("항상 위 설정 실패 · {err}"),
                                    );
                                    return;
                                }
                                guard.always_on_top = next;
                                if let Err(err) = config::save_settings(&guard) {
                                    guard.always_on_top = !next;
                                    let _ = window.set_always_on_top(!next);
                                    let _ = app.emit("settings:error", err);
                                    return;
                                }
                                let _ = app.emit("settings:updated", guard.clone());
                            };
                        }
                    }
                    "check_update" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                        let _ = app.emit("app:check-update", ());
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        toggle_main_window(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _tray = tray_builder.build(app)?;

            let shortcut_str = if initial_shortcut.trim().is_empty() {
                "CommandOrControl+Shift+U"
            } else {
                initial_shortcut.as_str()
            };
            let warn = |message: String| {
                if let Ok(mut warnings) = app.state::<AppState>().startup_warnings.lock() {
                    warnings.push(message);
                }
            };
            if let Err(e) = app.global_shortcut().register(shortcut_str) {
                warn(format!(
                    "단축키를 등록하지 못했습니다. 다른 앱에서 사용 중인지 확인하세요. {e}"
                ));
            }

            if let Some(window) = app.get_webview_window("main") {
                if let Err(e) = window.set_always_on_top(initial_on_top) {
                    warn(format!("항상 위 설정 실패 · {e}"));
                }
                restore_or_default_position(app.handle());

                let win_clone = window.clone();
                let app_handle = app.handle().clone();
                window.on_window_event(move |event| match event {
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        let _ = win_clone.hide();
                    }
                    WindowEvent::Moved(_) => {
                        let state = app_handle.state::<AppState>();
                        if state.programmatic_move.load(Ordering::SeqCst)
                            || state.is_peeking.load(Ordering::SeqCst)
                        {
                            return;
                        }
                        let seq = state.move_seq.fetch_add(1, Ordering::SeqCst) + 1;
                        let handle_for_task = app_handle.clone();
                        tauri::async_runtime::spawn(async move {
                            tokio::time::sleep(Duration::from_millis(190)).await;
                            let current = handle_for_task
                                .state::<AppState>()
                                .move_seq
                                .load(Ordering::SeqCst);
                            if current == seq {
                                snap_window_to_monitor_edges(&handle_for_task);
                            }
                        });
                    }
                    _ => {}
                });
            }

            // Background 5-second local session watcher & task-completion notifier
            // Runs even when the popup is docked/peeking or hidden in the system tray!
            tauri::async_runtime::spawn(reconnect::watch(app.handle().clone()));
            let bg_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(1200)).await;
                let mut last_emitted = HashMap::new();
                loop {
                    let state = bg_handle.state::<AppState>();
                    if let Ok(snapshot) = read_activity(&bg_handle, &state).await {
                        let live = state.settings.lock().is_ok_and(|s| s.show_live_activity);
                        if live && last_emitted != snapshot {
                            let _ = bg_handle.emit("activity:updated", &snapshot);
                            last_emitted = snapshot;
                        } else if !live {
                            last_emitted.clear();
                        }
                    }
                    tokio::time::sleep(Duration::from_secs(5)).await;
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            desk::get_inbox,
            desk::decide,
            desk::decide_bulk,
            desk::open_work,
            fetch_all_usage,
            refresh_provider_token,
            retry_provider,
            cancel_refresh,
            get_settings,
            take_startup_warnings,
            save_settings,
            save_secret,
            delete_secret,
            set_always_on_top,
            set_window_size,
            dock_to_edge,
            set_edge_peek,
            hide_to_tray,
            send_test_notification,
            launch_cli_setup,
            fetch_live_activities,
            fetch_system_resources,
            news::quota_news,
            news::open_quota_notice,
        ])
        .run(tauri::generate_context!())
        .expect("error while running 강인T 조교실");
}

fn process_activity_snapshot(
    app: &AppHandle,
    state: &AppState,
    snapshot: &HashMap<String, ProviderActivity>,
) {
    let Ok(settings) = state.settings.lock().map(|s| s.clone()) else {
        return;
    };
    let completed = match state.activity_tracker.lock() {
        Ok(mut tracker) => tracker.process_snapshot(snapshot, chrono::Utc::now()),
        Err(_) => Vec::new(),
    };

    if completed.is_empty() {
        return;
    }

    for mut ev in completed {
        if !settings.enabled_providers.includes(&ev.provider_id) {
            continue;
        }
        ev.provider_name = settings
            .assistant_name(&ev.provider_id, &ev.provider_name)
            .to_string();
        if settings.show_live_activity {
            let _ = app.emit("activity:completed", &ev);
        }
        if !settings.notify_task_complete {
            continue;
        }
        let title = format!("✓ {} 작업 완료", ev.provider_name);
        let body = if !settings.notification_titles || !settings.show_live_activity {
            "맡은 일을 마쳤어요.".to_string()
        } else {
            match &ev.project {
                Some(proj) if !proj.is_empty() => format!("[{proj}] {}", ev.session_name),
                _ => ev.session_name.clone(),
            }
        };
        let _ = app
            .notification()
            .builder()
            .title(&title)
            .body(&body)
            .show();
    }
}

#[tauri::command]
async fn fetch_live_activities(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<HashMap<String, ProviderActivity>, String> {
    if !state.settings.lock().is_ok_and(|s| s.show_live_activity) {
        return Ok(HashMap::new());
    }
    read_activity(&app, &state).await
}

async fn read_activity(
    app: &AppHandle,
    state: &AppState,
) -> Result<HashMap<String, ProviderActivity>, String> {
    let _serial = state.scan_gate.lock().await;
    let enabled = {
        let s = state.settings.lock().map_err(|_| "설정 잠금 오류")?;
        if !s.show_live_activity && !s.notify_task_complete {
            return Ok(HashMap::new());
        }
        s.enabled_providers.clone()
    };
    let (mut snapshot, mut batch) = tokio::task::spawn_blocking(move || {
        let mut batch = desk::Batch::default();
        let result = providers::activity::scan_all_live_activities(&enabled, &mut batch);
        (result, batch)
    })
    .await
    .map_err(|e| format!("작업 상태 조회 오류: {e}"))?;
    {
        let s = state.settings.lock().map_err(|_| "설정 잠금 오류")?;
        snapshot.retain(|id, _| s.enabled_providers.includes(id));
    }
    batch.include_others(&snapshot);
    desk::ingest(app, state, batch);
    process_activity_snapshot(app, state, &snapshot);
    if !state.settings.lock().is_ok_and(|s| s.show_live_activity) {
        snapshot.clear()
    }
    Ok(snapshot)
}

#[tauri::command]
async fn fetch_system_resources(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Option<SystemResourceSnapshot>, String> {
    if state.is_peeking.load(Ordering::SeqCst)
        || !state.settings.lock().is_ok_and(|s| s.show_system_monitor)
        || !window.is_visible().unwrap_or(false)
        || window.is_minimized().unwrap_or(false)
    {
        return Ok(None);
    }
    let monitor = state.system_monitor.clone();
    tokio::task::spawn_blocking(move || {
        let snap = monitor
            .lock()
            .map_err(|_| "PC 사용량을 읽지 못했습니다.")?
            .sample();
        if snap.memory_total_bytes == 0 {
            return Err("PC 사용량을 읽지 못했습니다.".to_string());
        }
        Ok(Some(snap))
    })
    .await
    .map_err(|e| format!("PC 사용량 조회 오류: {e}"))?
}
