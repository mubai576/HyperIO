use tauri::Manager;
use tauri::menu::MenuBuilder;
use tauri::tray::TrayIconBuilder;

pub(crate) fn init_tray(app: &tauri::App) -> Result<(), tauri::Error> {
    let tray_menu = MenuBuilder::new(app)
        .text("tray_show", "显示主窗口")
        .text("tray_hide", "隐藏到托盘")
        .separator()
        .text("tray_quit", "退出")
        .build()?;

    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| tauri::Error::AssetNotFound("default window icon not found".into()))?;
    TrayIconBuilder::with_id("main-tray")
        .icon(icon)
        .tooltip("HyperIO")
        .menu(&tray_menu)
        .show_menu_on_left_click(false)
        .build(app)?;
    Ok(())
}

pub(crate) fn show_main_window<M: Manager<tauri::Wry>>(manager: &M) -> Result<(), String> {
    let window =
        manager.get_webview_window("main").ok_or_else(|| "main window not found".to_string())?;
    window.show().map_err(|e| e.to_string())?;
    let _ = window.unminimize();
    let _ = window.set_focus();
    Ok(())
}

pub(crate) fn hide_main_window<M: Manager<tauri::Wry>>(manager: &M) -> Result<(), String> {
    let window =
        manager.get_webview_window("main").ok_or_else(|| "main window not found".to_string())?;
    window.hide().map_err(|e| e.to_string())
}
