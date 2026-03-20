use HyperIO as hyperio;
use std::sync::Arc;

use crate::platform::{
    check_clipboard, clear_launch_on_boot_impl, is_elevated, open_path, relaunch_as_admin_impl,
    set_launch_on_boot_impl,
};
use crate::support::{
    StartupSettings, clear_console_logs_at_path, console_log_path, data_dir_path, log_open_target,
    read_console_logs_from_path, startup_command_line,
};

#[derive(Clone, serde::Serialize)]
pub(crate) struct PermissionStatus {
    platform: String,
    is_admin: bool,
    clipboard_ok: bool,
    clipboard_error: Option<String>,
}

#[derive(Clone, serde::Serialize)]
pub(crate) struct PeerInfo {
    id: String,
    name: String,
    addr: String,
    state: String,
    caps: u32,
    connected_online: bool,
    discovery_online: bool,
    last_error: Option<String>,
    pending_since_ms: Option<u64>,
    retry_count: u8,
    retry_enabled: bool,
    user_initiated: bool,
    screen_w: Option<u32>,
    screen_h: Option<u32>,
}

#[tauri::command]
pub(crate) fn set_pair_code(
    state: tauri::State<Arc<hyperio::AppState>>,
    code: String,
) -> Result<(), String> {
    state.set_pair_code(&code).map_err(|e: &str| e.to_string())
}

#[tauri::command]
pub(crate) fn list_peers(state: tauri::State<Arc<hyperio::AppState>>) -> Vec<PeerInfo> {
    state
        .peers()
        .into_iter()
        .map(|p| PeerInfo {
            id: p.id,
            name: p.name,
            addr: p.addr,
            state: p.state,
            caps: p.caps,
            connected_online: p.connected_online,
            discovery_online: p.discovery_online,
            last_error: p.last_error,
            pending_since_ms: p.pending_since_ms,
            retry_count: p.retry_count,
            retry_enabled: p.retry_enabled,
            user_initiated: p.user_initiated,
            screen_w: p.screen_w,
            screen_h: p.screen_h,
        })
        .collect()
}

#[tauri::command]
pub(crate) fn allow_peer(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.allow_peer(&peer_id);
}

#[tauri::command]
pub(crate) fn deny_peer(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.deny_peer(&peer_id);
}

#[tauri::command]
pub(crate) fn remove_peer(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.remove_peer(&peer_id);
}

#[tauri::command]
pub(crate) fn clear_trust(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.clear_trust(&peer_id);
}

#[tauri::command]
pub(crate) fn connect_peer(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.request_connection(&peer_id);
}

#[tauri::command]
pub(crate) fn disconnect_peer(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.disconnect_peer(&peer_id);
}

#[tauri::command]
pub(crate) fn set_role(
    state: tauri::State<Arc<hyperio::AppState>>,
    role: String,
) -> Result<(), String> {
    let role = match role.to_lowercase().as_str() {
        "controller" => hyperio::net::session::SessionRole::Controller,
        "controlled" => hyperio::net::session::SessionRole::Controlled,
        _ => return Err("invalid role".to_string()),
    };
    state.set_role(role);
    Ok(())
}

#[tauri::command]
pub(crate) fn check_permissions() -> PermissionStatus {
    let platform = std::env::consts::OS.to_string();
    let is_admin = is_elevated();
    let (clipboard_ok, clipboard_error) = check_clipboard();
    PermissionStatus { platform, is_admin, clipboard_ok, clipboard_error }
}

#[tauri::command]
pub(crate) fn relaunch_as_admin() -> Result<(), String> {
    relaunch_as_admin_impl()?;
    std::process::exit(0);
}

#[tauri::command]
pub(crate) fn set_mouse_report_rate(state: tauri::State<Arc<hyperio::AppState>>, hz: u32) {
    state.set_mouse_report_rate_hz(hz);
}

#[tauri::command]
pub(crate) fn get_startup_settings() -> StartupSettings {
    StartupSettings::load()
}

#[tauri::command]
pub(crate) fn set_launch_on_boot(enabled: bool) -> Result<StartupSettings, String> {
    let mut settings = StartupSettings::load();
    settings.launch_on_boot = enabled;
    settings.save()?;
    sync_launch_on_boot(&settings)?;
    Ok(settings)
}

#[tauri::command]
pub(crate) fn set_silent_start(enabled: bool) -> Result<StartupSettings, String> {
    let mut settings = StartupSettings::load();
    settings.silent_start = enabled;
    settings.save()?;
    if settings.launch_on_boot {
        sync_launch_on_boot(&settings)?;
    }
    Ok(settings)
}

#[tauri::command]
pub(crate) fn set_run_as_admin(enabled: bool) -> Result<StartupSettings, String> {
    let mut settings = StartupSettings::load();
    settings.run_as_admin = enabled;
    settings.save()?;
    Ok(settings)
}

#[tauri::command]
pub(crate) fn open_logs() -> Result<(), String> {
    let data_dir = data_dir_path();
    let log_path = console_log_path();
    if let Some(dir) = log_path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create log dir failed: {e}"))?;
    }

    open_path(&log_open_target(&log_path, &data_dir))
}

#[tauri::command]
pub(crate) fn get_console_logs(limit: Option<usize>) -> Result<String, String> {
    Ok(read_console_logs_from_path(&console_log_path(), limit))
}

#[tauri::command]
pub(crate) fn clear_console_logs() -> Result<(), String> {
    clear_console_logs_at_path(&console_log_path())
}

fn sync_launch_on_boot(settings: &StartupSettings) -> Result<(), String> {
    if settings.launch_on_boot {
        set_launch_on_boot_impl(&startup_command_line(settings)?)
    } else {
        clear_launch_on_boot_impl()
    }
}
