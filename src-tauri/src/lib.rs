mod config;
mod models;
mod providers;

use std::collections::HashMap;
use std::sync::Mutex;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, State, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_notification::NotificationExt;

use crate::models::{AppSettings, UsageDashboard};
use crate::providers::ProviderCache;

pub struct AppState {
    pub client: reqwest::Client,
    pub cache: ProviderCache,
    pub settings: Mutex<AppSettings>,
    pub alerted: Mutex<HashMap<String, String>>,
}

fn toggle_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let visible = window.is_visible().unwrap_or(false);
        if visible {
            let _ = window.hide();
        } else {
            let _ = window.show();
            let _ = window.set_focus();
        }
    }
}

fn position_bottom_right(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let Ok(Some(monitor)) = window.primary_monitor() else {
        return;
    };
    let scale = monitor.scale_factor();
    let mon_size = monitor.size();
    let mon_pos = monitor.position();
    let win_size = window.outer_size().unwrap_or(tauri::PhysicalSize {
        width: (344.0 * scale) as u32,
        height: (470.0 * scale) as u32,
    });

    let margin_x = (18.0 * scale) as i32;
    let taskbar_margin_y = (64.0 * scale) as i32;

    let x = mon_pos.x + (mon_size.width as i32) - (win_size.width as i32) - margin_x;
    let y = mon_pos.y + (mon_size.height as i32) - (win_size.height as i32) - taskbar_margin_y;

    let _ = window.set_position(PhysicalPosition::new(x.max(0), y.max(0)));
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
        for win in &provider.windows {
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
            // Don't downgrade from critical back to warn within the same reset window.
            if level == "warn"
                && alerted
                    .get(&key)
                    .is_some_and(|prev| prev == &format!("critical:{reset_sig}"))
            {
                continue;
            }

            let title = if level == "critical" {
                format!("[경고] {} {} 한도 {}% 도달", provider.name, win.label, win.used_percent.round() as u64)
            } else {
                format!("[주의] {} {} 사용량 {}%", provider.name, win.label, win.used_percent.round() as u64)
            };
            let body = "곧 제한에 도달할 수 있습니다. 팝업에서 리셋 시간을 확인하세요.";

            let _ = app.notification().builder().title(&title).body(body).show();
            alerted.insert(key, token);
        }
    }
}

#[tauri::command]
async fn fetch_all_usage(
    app: AppHandle,
    state: State<'_, AppState>,
    force: Option<bool>,
) -> Result<UsageDashboard, String> {
    let settings = state
        .settings
        .lock()
        .map_err(|_| "설정 잠금 오류".to_string())?
        .clone();

    let dashboard =
        providers::fetch_dashboard(&state.client, &state.cache, &settings, force.unwrap_or(false))
            .await;

    check_and_notify_thresholds(&app, &state, &settings, &dashboard);
    Ok(dashboard)
}

#[tauri::command]
async fn refresh_provider_token(
    app: AppHandle,
    state: State<'_, AppState>,
    provider_id: String,
) -> Result<UsageDashboard, String> {
    match provider_id.as_str() {
        "claude" => providers::claude::delegate_claude_cli_refresh(&state.cache).await?,
        "gemini" | "antigravity" => {
            providers::antigravity::fetch_via_agy_cli(&state.cache).await?;
        }
        _ => return Err("해당 프로바이더는 수동 갱신을 지원하지 않습니다.".to_string()),
    }

    let settings = state
        .settings
        .lock()
        .map_err(|_| "설정 잠금 오류".to_string())?
        .clone();
    let dashboard = providers::fetch_dashboard(&state.client, &state.cache, &settings, false).await;
    check_and_notify_thresholds(&app, &state, &settings, &dashboard);
    Ok(dashboard)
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
    let saved = config::save_settings(&settings)?;

    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_always_on_top(saved.always_on_top);
    }

    // Apply autostart change best-effort (do not fail saving other settings if OS denies).
    let autolaunch = app.autolaunch();
    if saved.autostart {
        let _ = autolaunch.enable();
    } else {
        let _ = autolaunch.disable();
    }

    if let Ok(mut guard) = state.settings.lock() {
        *guard = saved.clone();
    }
    Ok(saved)
}

#[tauri::command]
fn save_secret(
    state: State<'_, AppState>,
    key_name: String,
    value: String,
) -> Result<AppSettings, String> {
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
        guard.always_on_top = enabled;
        let _ = config::save_settings(&guard);
    }
    Ok(())
}

#[tauri::command]
fn set_window_size(app: AppHandle, width: f64, height: f64) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        let w = width.clamp(240.0, 420.0);
        let h = height.clamp(44.0, 680.0);
        window
            .set_size(LogicalSize::new(w, h))
            .map_err(|e| format!("창 크기 변경 실패: {e}"))?;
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
        .title("AI Usage Popup 알림 테스트")
        .body("사용량 임계치에 도달하면 이렇게 Windows 알림이 표시됩니다.")
        .show()
        .map_err(|e| format!("알림 전송 실패: {e}"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_settings = config::load_settings();
    let initial_shortcut = initial_settings.shortcut.clone();
    let initial_on_top = initial_settings.always_on_top;

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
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
            client: providers::build_http_client(),
            cache: ProviderCache::default(),
            settings: Mutex::new(initial_settings),
            alerted: Mutex::new(HashMap::new()),
        })
        .setup(move |app| {
            // Setup tray menu
            let toggle_item =
                MenuItem::with_id(app, "toggle", "팝업 열기 / 숨기기 (Ctrl+Shift+U)", true, None::<&str>)?;
            let refresh_item =
                MenuItem::with_id(app, "refresh", "지금 새로고침", true, None::<&str>)?;
            let pin_item =
                MenuItem::with_id(app, "pin", "항상 위 고정 전환", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "종료", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&toggle_item, &refresh_item, &pin_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("AI Usage Popup")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "toggle" => toggle_main_window(app),
                    "refresh" => {
                        let _ = app.emit("usage:refresh", ());
                    }
                    "pin" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let state = app.state::<AppState>();
                            if let Ok(mut guard) = state.settings.lock() {
                                guard.always_on_top = !guard.always_on_top;
                                let _ = window.set_always_on_top(guard.always_on_top);
                                let _ = config::save_settings(&guard);
                                let _ = app.emit("settings:updated", guard.clone());
                            };
                        }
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

            // Register global shortcut (best-effort so conflict with another app won't crash startup)
            let shortcut_str = if initial_shortcut.trim().is_empty() {
                "CommandOrControl+Shift+U"
            } else {
                initial_shortcut.as_str()
            };
            let _ = app.global_shortcut().register(shortcut_str);

            // Configure main window
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_always_on_top(initial_on_top);
                position_bottom_right(app.handle());

                let win_clone = window.clone();
                window.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = win_clone.hide();
                    }
                });
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            fetch_all_usage,
            refresh_provider_token,
            get_settings,
            save_settings,
            save_secret,
            delete_secret,
            set_always_on_top,
            set_window_size,
            hide_to_tray,
            send_test_notification,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ai-usage-popup");
}
