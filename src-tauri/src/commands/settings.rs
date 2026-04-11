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

#[tauri::command]
pub(crate) fn log_console_line(message: String) {
    HyperIO::core::log::append_console_log_line(&message);
}

fn sync_launch_on_boot(settings: &StartupSettings) -> Result<(), String> {
    if settings.launch_on_boot {
        set_launch_on_boot_impl(&startup_command_line(settings)?)
    } else {
        clear_launch_on_boot_impl()
    }
}
