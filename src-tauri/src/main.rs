use HyperIO as hyperio;
use std::sync::Arc;

mod commands;
mod platform;
mod raw_input;
mod storage;
mod support;
mod tray;
mod window_capture;

use commands::{
    allow_peer, check_permissions, clear_console_logs, clear_trust, close_window_stream,
    connect_peer, deny_peer, disconnect_peer, get_capture_capabilities, get_capture_provider,
    get_console_logs, get_input_mode, get_input_ownership_state, get_local_display_info,
    get_overlay_display_info, get_startup_settings, get_virtual_cursor_state,
    get_window_stream_diagnostics,
    get_window_frame_resource, get_window_stream_preview, list_peers,
    list_remote_window_stream_surfaces, list_streamable_windows, list_window_stream_events,
    list_window_stream_frame_snapshots, list_window_stream_previews, list_window_stream_sessions,
    log_console_line, move_window_stream_surface, open_logs, open_window_stream, relaunch_as_admin,
    remove_peer, set_capture_provider, set_controller_layout, set_input_mode, set_launch_on_boot,
    set_mouse_report_rate, set_pair_code, set_role, set_run_as_admin, set_silent_start,
    storage_get, storage_get_many, storage_remove, storage_set,
};
use platform::{is_elevated, relaunch_as_admin_impl};
use raw_input::{init_raw_input, restore_system_cursors};
use storage::UiStorage;
use support::{StartupSettings, ui_store_path};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
use tauri::{Manager, WindowEvent};
use tauri::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};
use tray::{hide_main_window, init_tray, show_main_window};

fn main() {
    let app_state = Arc::new(hyperio::start_backend());
    let startup_settings = StartupSettings::load();
    let ui_storage = UiStorage::new(ui_store_path());
    sync_controller_layout(&ui_storage, &app_state);

    #[cfg(windows)]
    if startup_settings.run_as_admin
        && !is_elevated()
        && !has_cli_flag("--no-admin")
        && relaunch_as_admin_impl().is_ok()
    {
        std::process::exit(0);
    }

    tauri::Builder::default()
        .on_menu_event(|app, event| match event.id().as_ref() {
            "tray_show" => {
                let _ = show_main_window(app);
            }
            "tray_hide" => {
                let _ = hide_main_window(app);
            }
            "tray_quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|app, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = show_main_window(app);
            }
        })
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .manage(app_state.clone())
        .manage(ui_storage)
        .setup(move |app| {
            init_tray(app)?;
            restore_system_cursors();
            if let Some(window) = app.get_webview_window("main") {
                if startup_settings.silent_start && !has_cli_flag("--no-silent") {
                    let _ = window.hide();
                }
                init_raw_input(window, app_state.clone());
            }
            setup_remote_overlay_window(app)?;
            spawn_remote_overlay_sync(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            set_pair_code,
            list_peers,
            allow_peer,
            deny_peer,
            remove_peer,
            clear_trust,
            connect_peer,
            disconnect_peer,
            set_role,
            check_permissions,
            relaunch_as_admin,
            set_mouse_report_rate,
            get_startup_settings,
            set_launch_on_boot,
            set_silent_start,
            set_run_as_admin,
            open_logs,
            get_console_logs,
            clear_console_logs,
            log_console_line,
            get_local_display_info,
            get_overlay_display_info,
            set_input_mode,
            get_input_mode,
            get_input_ownership_state,
            get_virtual_cursor_state,
            set_capture_provider,
            get_capture_provider,
            get_capture_capabilities,
            list_streamable_windows,
            list_window_stream_sessions,
            open_window_stream,
            close_window_stream,
            move_window_stream_surface,
            get_window_frame_resource,
            get_window_stream_diagnostics,
            get_window_stream_preview,
            list_window_stream_frame_snapshots,
            list_window_stream_previews,
            list_window_stream_events,
            list_remote_window_stream_surfaces,
            set_controller_layout,
            storage_get,
            storage_get_many,
            storage_set,
            storage_remove
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn sync_controller_layout(storage: &UiStorage, app_state: &Arc<hyperio::AppState>) {
    let Ok(Some(value)) = storage.get("hyperio.controller.positions.v1") else {
        return;
    };
    let Ok(layout) = serde_json::from_value::<
        std::collections::HashMap<String, hyperio::VirtualDisplayPosition>,
    >(value) else {
        return;
    };
    app_state.set_controller_layout(layout);
}

fn has_cli_flag(flag: &str) -> bool {
    std::env::args().any(|arg| arg == flag)
}

fn setup_remote_overlay_window(app: &mut tauri::App) -> tauri::Result<()> {
    if app.get_webview_window("remote_overlay").is_some() {
        return Ok(());
    }

    let overlay =
        WebviewWindowBuilder::new(app, "remote_overlay", WebviewUrl::App("index.html".into()))
            .title("HyperIO Remote Overlay")
            .visible(false)
            .transparent(true)
            .decorations(false)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .focused(false)
            .build()?;

    let _ = overlay.set_ignore_cursor_events(true);
    let _ = overlay.set_focusable(false);

    Ok(())
}

fn spawn_remote_overlay_sync(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let mut last_overlay_signature = String::new();
        loop {
            let surfaces = hyperio::stream::list_remote_window_stream_surfaces();
            let Some(window) = app.get_webview_window("remote_overlay") else {
                return;
            };

            if surfaces.is_empty() {
                let _ = window.hide();
                std::thread::sleep(std::time::Duration::from_millis(120));
                continue;
            }

            if surfaces.len() == 1 {
                let surface = &surfaces[0];
                let (visible_width, visible_height) =
                    hyperio::stream::remote_surface_visible_size(surface);
                let _ = window.set_position(LogicalPosition::new(
                    f64::from(surface.x),
                    f64::from(surface.y),
                ));
                let _ = window.set_size(LogicalSize::new(
                    f64::from(visible_width),
                    f64::from(visible_height),
                ));
            } else if let Some(bounds) = support::virtual_desktop_bounds(&app) {
                let _ = window.set_position(PhysicalPosition::new(bounds.x, bounds.y));
                let _ = window.set_size(PhysicalSize::new(bounds.width, bounds.height));
            }

            if let Some(bounds) = support::virtual_desktop_bounds(&app) {
                let outer = window.outer_size().ok();
                let inner = window.inner_size().ok();
                let position = window.outer_position().ok();
                let surface_summary = surfaces
                    .iter()
                    .map(|surface| {
                        let (visible_width, visible_height) =
                            hyperio::stream::remote_surface_visible_size(surface);
                        format!(
                            "{}@({}, {}) {}x{} visible={}x{} frame={}x{} crop={},{} {}x{}",
                            surface.session_id,
                            surface.x,
                            surface.y,
                            surface.width,
                            surface.height,
                            visible_width,
                            visible_height,
                            surface.frame_width,
                            surface.frame_height,
                            surface.crop_x,
                            surface.crop_y,
                            surface.crop_width,
                            surface.crop_height
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" | ");
                let signature = format!(
                    "bounds=({},{} {}x{}) pos=({}, {}) outer={}x{} inner={}x{} surfaces={} {}",
                    bounds.x,
                    bounds.y,
                    bounds.width,
                    bounds.height,
                    position.map(|value| value.x).unwrap_or_default(),
                    position.map(|value| value.y).unwrap_or_default(),
                    outer.map(|size| size.width).unwrap_or_default(),
                    outer.map(|size| size.height).unwrap_or_default(),
                    inner.map(|size| size.width).unwrap_or_default(),
                    inner.map(|size| size.height).unwrap_or_default(),
                    surfaces.len(),
                    surface_summary
                );
                if signature != last_overlay_signature {
                    last_overlay_signature = signature.clone();
                    hyperio::core::log::append_console_log_line(&format!("[overlay] {signature}"));
                }
            }

            let _ = window.show();
            std::thread::sleep(std::time::Duration::from_millis(120));
        }
    });
}
