use HyperIO as hyperio;
use std::sync::Arc;
use tauri::menu::MenuBuilder;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, WindowEvent};

#[derive(Clone, serde::Serialize)]
struct PermissionStatus {
    platform: String,
    is_admin: bool,
    clipboard_ok: bool,
    clipboard_error: Option<String>,
}

#[derive(Clone, serde::Serialize)]
struct PeerInfo {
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

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
struct StartupSettings {
    run_as_admin: bool,
    launch_on_boot: bool,
    silent_start: bool,
}

impl StartupSettings {
    fn load() -> Self {
        Self::load_from_path(&startup_settings_path())
    }

    fn load_from_path(path: &std::path::Path) -> Self {
        let data = std::fs::read_to_string(path).unwrap_or_default();
        if data.trim().is_empty() {
            return Self::default();
        }
        serde_json::from_str(&data).unwrap_or_default()
    }

    fn save(&self) -> Result<(), String> {
        self.save_to_path(&startup_settings_path())
    }

    fn save_to_path(&self, path: &std::path::Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("create settings dir failed: {e}"))?;
        }
        let data = serde_json::to_string_pretty(self)
            .map_err(|e| format!("serialize settings failed: {e}"))?;
        std::fs::write(path, data).map_err(|e| format!("write settings failed: {e}"))
    }
}

#[tauri::command]
fn set_pair_code(state: tauri::State<Arc<hyperio::AppState>>, code: String) -> Result<(), String> {
    state.set_pair_code(&code).map_err(|e: &str| e.to_string())
}

#[tauri::command]
fn list_peers(state: tauri::State<Arc<hyperio::AppState>>) -> Vec<PeerInfo> {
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
fn allow_peer(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.allow_peer(&peer_id);
}

#[tauri::command]
fn deny_peer(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.deny_peer(&peer_id);
}

#[tauri::command]
fn remove_peer(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.remove_peer(&peer_id);
}

#[tauri::command]
fn clear_trust(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.clear_trust(&peer_id);
}

#[tauri::command]
fn connect_peer(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.request_connection(&peer_id);
}

#[tauri::command]
fn disconnect_peer(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.disconnect_peer(&peer_id);
}

#[tauri::command]
fn set_role(state: tauri::State<Arc<hyperio::AppState>>, role: String) -> Result<(), String> {
    let role = match role.to_lowercase().as_str() {
        "controller" => hyperio::net::session::SessionRole::Controller,
        "controlled" => hyperio::net::session::SessionRole::Controlled,
        _ => return Err("invalid role".to_string()),
    };
    state.set_role(role);
    Ok(())
}

#[tauri::command]
fn check_permissions() -> PermissionStatus {
    let platform = std::env::consts::OS.to_string();
    let is_admin = is_elevated();
    let (clipboard_ok, clipboard_error) = check_clipboard();
    PermissionStatus { platform, is_admin, clipboard_ok, clipboard_error }
}

#[tauri::command]
fn relaunch_as_admin() -> Result<(), String> {
    relaunch_as_admin_impl()?;
    std::process::exit(0);
}

#[tauri::command]
fn set_mouse_report_rate(state: tauri::State<Arc<hyperio::AppState>>, hz: u32) {
    state.set_mouse_report_rate_hz(hz);
}

#[tauri::command]
fn get_startup_settings() -> StartupSettings {
    StartupSettings::load()
}

#[tauri::command]
fn set_launch_on_boot(enabled: bool) -> Result<StartupSettings, String> {
    let mut settings = StartupSettings::load();
    settings.launch_on_boot = enabled;
    settings.save()?;
    sync_launch_on_boot(&settings)?;
    Ok(settings)
}

#[tauri::command]
fn set_silent_start(enabled: bool) -> Result<StartupSettings, String> {
    let mut settings = StartupSettings::load();
    settings.silent_start = enabled;
    settings.save()?;
    if settings.launch_on_boot {
        sync_launch_on_boot(&settings)?;
    }
    Ok(settings)
}

#[tauri::command]
fn set_run_as_admin(enabled: bool) -> Result<StartupSettings, String> {
    let mut settings = StartupSettings::load();
    settings.run_as_admin = enabled;
    settings.save()?;
    Ok(settings)
}

#[tauri::command]
fn open_logs() -> Result<(), String> {
    let data_dir = std::path::PathBuf::from("data");
    let log_path = data_dir.join("console.log");
    if let Some(dir) = log_path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create log dir failed: {e}"))?;
    }

    if log_path.exists() { open_path(&log_path) } else { open_path(&data_dir) }
}

#[tauri::command]
fn get_console_logs(limit: Option<usize>) -> Result<String, String> {
    let path = std::path::PathBuf::from("data").join("console.log");
    let content = std::fs::read_to_string(path).unwrap_or_default();
    Ok(trim_console_logs(&content, limit))
}

#[tauri::command]
fn clear_console_logs() -> Result<(), String> {
    let path = std::path::PathBuf::from("data").join("console.log");
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create log dir failed: {e}"))?;
    }
    std::fs::write(path, "").map_err(|e| format!("clear log failed: {e}"))
}

fn main() {
    let app_state = Arc::new(hyperio::start_backend());
    let startup_settings = StartupSettings::load();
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
        .setup(move |app| {
            init_tray(app)?;
            #[cfg(windows)]
            {
                restore_system_cursors();
            }
            if let Some(window) = app.get_webview_window("main") {
                if startup_settings.silent_start && !has_cli_flag("--no-silent") {
                    let _ = window.hide();
                }
                init_raw_input(window, app_state.clone());
            }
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
            clear_console_logs
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn startup_settings_path() -> std::path::PathBuf {
    std::path::PathBuf::from("data").join("settings.json")
}

fn has_cli_flag(flag: &str) -> bool {
    std::env::args().any(|arg| arg == flag)
}

fn startup_command_line(settings: &StartupSettings) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| format!("current_exe failed: {e}"))?;
    Ok(startup_command_line_for_path(&exe, settings))
}

fn startup_command_line_for_path(exe: &std::path::Path, settings: &StartupSettings) -> String {
    let mut command = format!("\"{}\"", exe.to_string_lossy());
    if settings.silent_start {
        command.push_str(" --silent");
    }
    command
}

fn trim_console_logs(content: &str, limit: Option<usize>) -> String {
    let limit = limit.unwrap_or(300).clamp(1, 300);
    let lines: Vec<&str> = content.lines().collect();
    let start = lines.len().saturating_sub(limit);
    lines[start..].join("\n")
}

fn sync_launch_on_boot(settings: &StartupSettings) -> Result<(), String> {
    if settings.launch_on_boot {
        set_launch_on_boot_impl(&startup_command_line(settings)?)
    } else {
        clear_launch_on_boot_impl()
    }
}

#[cfg(windows)]
fn open_path(path: &std::path::Path) -> Result<(), String> {
    std::process::Command::new("cmd")
        .args(["/C", "start", "", &path.to_string_lossy()])
        .spawn()
        .map_err(|e| format!("open path failed: {e}"))?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn open_path(path: &std::path::Path) -> Result<(), String> {
    std::process::Command::new("open")
        .arg(path)
        .spawn()
        .map_err(|e| format!("open path failed: {e}"))?;
    Ok(())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn open_path(path: &std::path::Path) -> Result<(), String> {
    std::process::Command::new("xdg-open")
        .arg(path)
        .spawn()
        .map_err(|e| format!("open path failed: {e}"))?;
    Ok(())
}

fn init_tray(app: &tauri::App) -> Result<(), tauri::Error> {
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

fn show_main_window<M: Manager<tauri::Wry>>(manager: &M) -> Result<(), String> {
    let window =
        manager.get_webview_window("main").ok_or_else(|| "main window not found".to_string())?;
    window.show().map_err(|e| e.to_string())?;
    let _ = window.unminimize();
    let _ = window.set_focus();
    Ok(())
}

fn hide_main_window<M: Manager<tauri::Wry>>(manager: &M) -> Result<(), String> {
    let window =
        manager.get_webview_window("main").ok_or_else(|| "main window not found".to_string())?;
    window.hide().map_err(|e| e.to_string())
}

#[cfg(windows)]
struct RawState {
    last_move: std::time::Instant,
    local_w: i32,
    local_h: i32,
    cursor: VirtualCursor,
    remote_active: bool,
    remote_entered_at: Option<std::time::Instant>,
    app_state: Arc<hyperio::AppState>,
}

#[cfg(windows)]
#[derive(Clone, Copy, Debug)]
struct VirtualCursor {
    gx: f64,
    gy: f64,
    initialized: bool,
}

#[cfg(windows)]
impl VirtualCursor {
    fn new() -> Self {
        Self { gx: 0.0, gy: 0.0, initialized: false }
    }

    fn init_from_cursor(&mut self, x: i32, y: i32) {
        if !self.initialized {
            self.gx = x as f64;
            self.gy = y as f64;
            self.initialized = true;
        }
    }

    fn update(&mut self, dx: i32, dy: i32, min_gx: f64, max_gx: f64, max_gy: f64) {
        self.gx = (self.gx + dx as f64).clamp(min_gx, max_gx);
        self.gy = (self.gy + dy as f64).clamp(0.0, max_gy);
    }

    fn is_remote(&self) -> bool {
        self.gx < 0.0
    }
}

#[cfg(windows)]
fn release_local_buttons() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTUP,
        MOUSEINPUT, SendInput,
    };

    unsafe {
        let mut inputs = [
            INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: 0,
                        dwFlags: MOUSEEVENTF_LEFTUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
            INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: 0,
                        dwFlags: MOUSEEVENTF_RIGHTUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
            INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: 0,
                        dwFlags: MOUSEEVENTF_MIDDLEUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
        ];
        let _ = SendInput(
            inputs.len() as u32,
            inputs.as_mut_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }
}

#[cfg(windows)]
fn lock_cursor_to_corner(guard: &mut RawState) {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::ClipCursor;
    let x = guard.local_w.saturating_sub(1);
    let y = guard.local_h.saturating_sub(1);
    let rect = RECT { left: x, top: y, right: x + 1, bottom: y + 1 };
    unsafe { ClipCursor(&rect) };
}

#[cfg(windows)]
fn unlock_cursor() {
    use windows_sys::Win32::UI::WindowsAndMessaging::ClipCursor;
    unsafe { ClipCursor(std::ptr::null()) };
}

#[cfg(windows)]
fn restore_system_cursors() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_SETCURSORS, SystemParametersInfoW};

    unsafe {
        SystemParametersInfoW(SPI_SETCURSORS, 0, std::ptr::null_mut(), 0);
    }
}

#[cfg(windows)]
fn init_raw_input(window: tauri::WebviewWindow, state: Arc<hyperio::AppState>) {
    use std::mem::size_of;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, OnceLock};
    use std::time::Instant;
    use windows_sys::Win32::Foundation::{GetLastError, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const RI_MOUSE_LEFT_BUTTON_DOWN: u16 = 0x0001;
    const RI_MOUSE_LEFT_BUTTON_UP: u16 = 0x0002;
    const RI_MOUSE_RIGHT_BUTTON_DOWN: u16 = 0x0004;
    const RI_MOUSE_RIGHT_BUTTON_UP: u16 = 0x0008;
    const RI_MOUSE_MIDDLE_BUTTON_DOWN: u16 = 0x0010;
    const RI_MOUSE_MIDDLE_BUTTON_UP: u16 = 0x0020;
    const RI_MOUSE_BUTTON_4_DOWN: u16 = 0x0040;
    const RI_MOUSE_BUTTON_4_UP: u16 = 0x0080;
    const RI_MOUSE_BUTTON_5_DOWN: u16 = 0x0100;
    const RI_MOUSE_BUTTON_5_UP: u16 = 0x0200;
    const RI_MOUSE_WHEEL: u16 = 0x0400;
    const RI_MOUSE_HWHEEL: u16 = 0x0800;
    const WHEEL_DELTA: i32 = 120;
    const KEY_RAW_FLAG: u32 = 0x8000_0000;

    const BTN_LEFT: u32 = 1;
    const BTN_RIGHT: u32 = 2;
    const BTN_MIDDLE: u32 = 3;
    const BTN_BACK: u32 = 4;
    const BTN_FORWARD: u32 = 5;

    fn log_line(message: &str) {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let line = format!("{} {}", ts, message);
        hyperio::core::log::append_console_log_line(&line);
        eprintln!("{line}");
    }

    static STATE: OnceLock<Mutex<RawState>> = OnceLock::new();
    static PREV_WNDPROC: OnceLock<isize> = OnceLock::new();
    static REMOTE_ACTIVE: AtomicBool = AtomicBool::new(false);
    static mut MOUSE_HOOK: HHOOK = std::ptr::null_mut();
    static mut KEY_HOOK: HHOOK = std::ptr::null_mut();

    fn send_button(state: &mut RawState, peer_id: &str, code: u32, down: bool) {
        if state.app_state.role() != hyperio::net::session::SessionRole::Controller {
            return;
        }
        state.app_state.send_input_to(
            peer_id,
            hyperio::net::protocol::InputPayload {
                kind: "mouse_button".to_string(),
                code,
                value: if down { 1 } else { 0 },
                flags: 0,
                ts_ms: now_ms(),
            },
        );
    }

    unsafe extern "system" fn raw_wnd_proc(
        hwnd: windows_sys::Win32::Foundation::HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_INPUT {
            unsafe { handle_raw_input(lparam) };
            return 0;
        }
        let prev = PREV_WNDPROC.get().copied().unwrap_or(0);
        if prev != 0 {
            let prev_proc: WNDPROC = unsafe { std::mem::transmute(prev) };
            return unsafe { CallWindowProcW(prev_proc, hwnd, msg, wparam, lparam) };
        }
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    unsafe extern "system" fn mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 && REMOTE_ACTIVE.load(Ordering::Relaxed) {
            return 1;
        }
        unsafe { CallNextHookEx(MOUSE_HOOK, code, wparam, lparam) }
    }

    unsafe extern "system" fn key_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 && REMOTE_ACTIVE.load(Ordering::Relaxed) {
            return 1;
        }
        unsafe { CallNextHookEx(KEY_HOOK, code, wparam, lparam) }
    }

    unsafe fn handle_raw_input(lparam: LPARAM) {
        let Some(state) = STATE.get() else {
            return;
        };

        let mut size: u32 = 0;
        let header_size = size_of::<RAWINPUTHEADER>() as u32;
        let res = unsafe {
            GetRawInputData(
                lparam as HRAWINPUT,
                RID_INPUT,
                std::ptr::null_mut(),
                &mut size,
                header_size,
            )
        };
        if res == u32::MAX || size == 0 {
            return;
        }
        let mut buf = vec![0u8; size as usize];
        let res = unsafe {
            GetRawInputData(
                lparam as HRAWINPUT,
                RID_INPUT,
                buf.as_mut_ptr() as *mut _,
                &mut size,
                header_size,
            )
        };
        if res == u32::MAX {
            return;
        }
        let raw = unsafe { &*(buf.as_ptr() as *const RAWINPUT) };
        if raw.header.dwType == RIM_TYPEKEYBOARD {
            let kb = unsafe { raw.data.keyboard };
            let msg = kb.Message;
            let vkey = kb.VKey as u32;
            let guard = match state.lock() {
                Ok(v) => v,
                Err(_) => return,
            };
            let remote_mode = guard.cursor.is_remote();
            if !remote_mode
                || guard.app_state.role() != hyperio::net::session::SessionRole::Controller
            {
                return;
            }
            let (peer_id, remote_w, remote_h) = match guard.app_state.input_target() {
                Some(v) => v,
                None => return,
            };
            if remote_w.is_none() || remote_h.is_none() {
                return;
            }
            let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
            if down || up {
                guard.app_state.send_input_to(
                    &peer_id,
                    hyperio::net::protocol::InputPayload {
                        kind: "key".to_string(),
                        code: KEY_RAW_FLAG | (vkey & 0xFFFF),
                        value: if down { 1 } else { 0 },
                        flags: 0,
                        ts_ms: now_ms(),
                    },
                );
            }
            return;
        }

        if raw.header.dwType != RIM_TYPEMOUSE {
            return;
        }
        let mouse = unsafe { raw.data.mouse };
        let flags = unsafe { mouse.Anonymous.Anonymous.usButtonFlags };
        let data = unsafe { mouse.Anonymous.Anonymous.usButtonData } as i16;
        let dx = mouse.lLastX;
        let dy = mouse.lLastY;

        let mut pt = POINT { x: 0, y: 0 };
        let _ = unsafe { GetCursorPos(&mut pt) };
        let cursor_x = pt.x;
        let cursor_y = pt.y;

        let mut guard = match state.lock() {
            Ok(v) => v,
            Err(_) => return,
        };

        if guard.app_state.role() != hyperio::net::session::SessionRole::Controller {
            return;
        }

        let (peer_id, remote_w, remote_h) = match guard.app_state.input_target() {
            Some(v) => v,
            None => {
                return;
            }
        };
        let remote_dims = match (remote_w, remote_h) {
            (Some(w), Some(h)) if w > 0 && h > 0 => Some((w as f64, h as f64)),
            _ => None,
        };

        let local_w = guard.local_w.max(1) as f64;
        let local_h = guard.local_h.max(1) as f64;
        if local_w <= 1.0 || local_h <= 1.0 {
            return;
        }

        guard.cursor.init_from_cursor(cursor_x, cursor_y);

        let (remote_w, remote_h) = remote_dims.unwrap_or((0.0, 0.0));

        let min_gx = if remote_w > 1.0 { -(remote_w - 1.0) } else { 0.0 };
        guard.cursor.update(dx, dy, min_gx, local_w - 1.0, local_h - 1.0);

        let now = Instant::now();
        let remote_mode = remote_w > 1.0 && remote_h > 1.0 && guard.cursor.is_remote();
        let was_remote = guard.remote_active;

        if remote_mode != was_remote {
            guard.app_state.send_input_to(
                &peer_id,
                hyperio::net::protocol::InputPayload {
                    kind: "cursor_visible".to_string(),
                    code: 0,
                    value: if remote_mode { 1 } else { 0 },
                    flags: 0,
                    ts_ms: now_ms(),
                },
            );
            guard.app_state.send_input_to(
                &peer_id,
                hyperio::net::protocol::InputPayload {
                    kind: "cursor_lock".to_string(),
                    code: 0,
                    value: if remote_mode { 0 } else { 1 },
                    flags: 0,
                    ts_ms: now_ms(),
                },
            );
        }
        if remote_mode {
            if !guard.remote_active {
                release_local_buttons();
                guard.remote_entered_at = Some(now);
            }
            REMOTE_ACTIVE.store(true, Ordering::Relaxed);
            lock_cursor_to_corner(&mut guard);
        } else {
            REMOTE_ACTIVE.store(false, Ordering::Relaxed);
            unlock_cursor();
            guard.remote_entered_at = None;
            // Smooth handoff back to local cursor position using virtual coordinates.
            unsafe { SetCursorPos(guard.cursor.gx.round() as i32, guard.cursor.gy.round() as i32) };
        }
        guard.remote_active = remote_mode;

        let interval_ms = guard.app_state.mouse_report_interval_ms() as u128;
        if guard.last_move.elapsed().as_millis() >= interval_ms {
            guard.last_move = now;
            if (dx != 0 || dy != 0) && remote_mode {
                let mapped_x = (guard.cursor.gx + (remote_w - 1.0)).round() as u32;
                let mapped_y =
                    ((guard.cursor.gy / (local_h - 1.0)) * (remote_h - 1.0)).round() as i32;
                guard.app_state.send_input_to(
                    &peer_id,
                    hyperio::net::protocol::InputPayload {
                        kind: "mouse_move_abs".to_string(),
                        code: mapped_x,
                        value: mapped_y,
                        flags: 0,
                        ts_ms: now_ms(),
                    },
                );
            }
        }

        let within_enter_cooldown = guard
            .remote_entered_at
            .map(|t| now.duration_since(t).as_millis() < 300)
            .unwrap_or(false);
        if remote_mode && !within_enter_cooldown {
            if flags & RI_MOUSE_LEFT_BUTTON_DOWN != 0 {
                send_button(&mut guard, &peer_id, BTN_LEFT, true);
            }
            if flags & RI_MOUSE_LEFT_BUTTON_UP != 0 {
                send_button(&mut guard, &peer_id, BTN_LEFT, false);
            }
            if flags & RI_MOUSE_RIGHT_BUTTON_DOWN != 0 {
                send_button(&mut guard, &peer_id, BTN_RIGHT, true);
            }
            if flags & RI_MOUSE_RIGHT_BUTTON_UP != 0 {
                send_button(&mut guard, &peer_id, BTN_RIGHT, false);
            }
            if flags & RI_MOUSE_MIDDLE_BUTTON_DOWN != 0 {
                send_button(&mut guard, &peer_id, BTN_MIDDLE, true);
            }
            if flags & RI_MOUSE_MIDDLE_BUTTON_UP != 0 {
                send_button(&mut guard, &peer_id, BTN_MIDDLE, false);
            }
            if flags & RI_MOUSE_BUTTON_4_DOWN != 0 {
                send_button(&mut guard, &peer_id, BTN_BACK, true);
            }
            if flags & RI_MOUSE_BUTTON_4_UP != 0 {
                send_button(&mut guard, &peer_id, BTN_BACK, false);
            }
            if flags & RI_MOUSE_BUTTON_5_DOWN != 0 {
                send_button(&mut guard, &peer_id, BTN_FORWARD, true);
            }
            if flags & RI_MOUSE_BUTTON_5_UP != 0 {
                send_button(&mut guard, &peer_id, BTN_FORWARD, false);
            }
        }
        if flags & RI_MOUSE_WHEEL != 0 {
            let delta = (data as i32) / WHEEL_DELTA;
            if delta != 0 && remote_mode {
                guard.app_state.send_input_to(
                    &peer_id,
                    hyperio::net::protocol::InputPayload {
                        kind: "mouse_wheel".to_string(),
                        code: 0,
                        value: delta,
                        flags: 0,
                        ts_ms: now_ms(),
                    },
                );
            }
        }
        if flags & RI_MOUSE_HWHEEL != 0 {
            let delta = (data as i32) / WHEEL_DELTA;
            if delta != 0 && remote_mode {
                guard.app_state.send_input_to(
                    &peer_id,
                    hyperio::net::protocol::InputPayload {
                        kind: "mouse_wheel".to_string(),
                        code: delta as u32,
                        value: 0,
                        flags: 0,
                        ts_ms: now_ms(),
                    },
                );
            }
        }
    }

    fn now_ms() -> u64 {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
    }

    let local_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let local_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    state.set_local_screen_size(local_w as u32, local_h as u32);

    let _ = STATE.set(Mutex::new(RawState {
        last_move: Instant::now(),
        local_w,
        local_h,
        cursor: VirtualCursor::new(),
        remote_active: false,
        remote_entered_at: None,
        app_state: state.clone(),
    }));

    let hwnd = match window.hwnd() {
        Ok(h) => h.0 as windows_sys::Win32::Foundation::HWND,
        Err(e) => {
            log_line(&format!("[input] hwnd failed: {e}"));
            return;
        }
    };

    let prev = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, raw_wnd_proc as *const () as _) };
    if prev == 0 {
        log_line(&format!("[input] SetWindowLongPtrW failed err={}", unsafe { GetLastError() }));
        return;
    }
    let _ = PREV_WNDPROC.set(prev);

    let mouse_rid = RAWINPUTDEVICE {
        usUsagePage: 0x01,
        usUsage: 0x02,
        dwFlags: RIDEV_INPUTSINK,
        hwndTarget: hwnd,
    };
    let key_rid = RAWINPUTDEVICE {
        usUsagePage: 0x01,
        usUsage: 0x06,
        dwFlags: RIDEV_INPUTSINK,
        hwndTarget: hwnd,
    };
    let devices = [mouse_rid, key_rid];
    if unsafe { RegisterRawInputDevices(devices.as_ptr(), 2, size_of::<RAWINPUTDEVICE>() as u32) }
        == 0
    {
        log_line(&format!("[input] RegisterRawInputDevices failed err={}", unsafe {
            GetLastError()
        }));
    } else {
        log_line("[input] raw input ready (mouse+keyboard)");
    }

    unsafe {
        let hmod = GetModuleHandleW(std::ptr::null());
        MOUSE_HOOK = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), hmod, 0);
        KEY_HOOK = SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_hook), hmod, 0);
        if MOUSE_HOOK.is_null() || KEY_HOOK.is_null() {
            log_line(&format!("[input] hook failed err={}", GetLastError()));
        } else {
            log_line("[input] hooks ready");
        }
    }

    let monitor_state = state.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_millis(200));
            if monitor_state.role() != hyperio::net::session::SessionRole::Controller {
                continue;
            }
            if monitor_state.input_target().is_some() {
                continue;
            }
            if !REMOTE_ACTIVE.load(Ordering::Relaxed) {
                continue;
            }
            let Some(raw_state) = STATE.get() else {
                continue;
            };
            let mut guard = match raw_state.lock() {
                Ok(v) => v,
                Err(_) => continue,
            };
            REMOTE_ACTIVE.store(false, Ordering::Relaxed);
            guard.remote_active = false;
            guard.remote_entered_at = None;
            unlock_cursor();
            let x = guard.cursor.gx.round().clamp(0.0, (guard.local_w.max(1) - 1) as f64);
            let y = guard.cursor.gy.round().clamp(0.0, (guard.local_h.max(1) - 1) as f64);
            unsafe { SetCursorPos(x as i32, y as i32) };
            log_line("[input] remote cleared (no input target)");
        }
    });
}

#[cfg(not(windows))]
fn init_raw_input(_window: tauri::WebviewWindow, _state: Arc<hyperio::AppState>) {}

#[cfg(windows)]
fn set_launch_on_boot_impl(command: &str) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
        RegCreateKeyExW, RegSetValueExW,
    };

    fn to_wide(value: &str) -> Vec<u16> {
        std::ffi::OsStr::new(value).encode_wide().chain(std::iter::once(0)).collect()
    }

    let subkey = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let value_name = to_wide("HyperIO");
    let data = to_wide(command);

    unsafe {
        let mut key: HKEY = std::ptr::null_mut();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            std::ptr::null_mut(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        );
        if status != ERROR_SUCCESS {
            return Err(format!("RegCreateKeyExW failed: {status}"));
        }

        let set_status = RegSetValueExW(
            key,
            value_name.as_ptr(),
            0,
            REG_SZ,
            data.as_ptr() as *const u8,
            (data.len() * std::mem::size_of::<u16>()) as u32,
        );
        RegCloseKey(key);
        if set_status != ERROR_SUCCESS {
            return Err(format!("RegSetValueExW failed: {set_status}"));
        }
    }

    Ok(())
}

#[cfg(not(windows))]
fn set_launch_on_boot_impl(_command: &str) -> Result<(), String> {
    Err("launch_on_boot is only supported on Windows".to_string())
}

#[cfg(windows)]
fn clear_launch_on_boot_impl() -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{
        ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS,
    };
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, RegCloseKey, RegDeleteValueW, RegOpenKeyExW,
    };

    fn to_wide(value: &str) -> Vec<u16> {
        std::ffi::OsStr::new(value).encode_wide().chain(std::iter::once(0)).collect()
    }

    let subkey = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let value_name = to_wide("HyperIO");

    unsafe {
        let mut key: HKEY = std::ptr::null_mut();
        let status = RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_SET_VALUE, &mut key);
        if status == ERROR_FILE_NOT_FOUND || status == ERROR_PATH_NOT_FOUND {
            return Ok(());
        }
        if status != ERROR_SUCCESS {
            return Err(format!("RegOpenKeyExW failed: {status}"));
        }

        let delete_status = RegDeleteValueW(key, value_name.as_ptr());
        RegCloseKey(key);
        if delete_status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        if delete_status != ERROR_SUCCESS {
            return Err(format!("RegDeleteValueW failed: {delete_status}"));
        }
    }

    Ok(())
}

#[cfg(not(windows))]
fn clear_launch_on_boot_impl() -> Result<(), String> {
    Err("launch_on_boot is only supported on Windows".to_string())
}

#[cfg(windows)]
fn is_elevated() -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Security::{
        GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token: *mut std::ffi::c_void = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut size: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut _,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut size,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

#[cfg(not(windows))]
fn is_elevated() -> bool {
    false
}

fn check_clipboard() -> (bool, Option<String>) {
    let mut clipboard = match arboard::Clipboard::new() {
        Ok(c) => c,
        Err(e) => return (false, Some(format!("clipboard init failed: {e}"))),
    };
    let original = clipboard.get_text().ok();
    let sentinel = format!(
        "hyperio_perm_check_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
    );
    if let Err(e) = clipboard.set_text(sentinel.clone()) {
        return (false, Some(format!("clipboard set failed: {e}")));
    }
    match clipboard.get_text() {
        Ok(text) => {
            let ok = text == sentinel;
            if let Some(prev) = original {
                let _ = clipboard.set_text(prev);
            }
            if ok { (true, None) } else { (false, Some("clipboard readback mismatch".to_string())) }
        }
        Err(e) => (false, Some(format!("clipboard read failed: {e}"))),
    }
}

#[cfg(windows)]
fn relaunch_as_admin_impl() -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOW;

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    let exe = std::env::current_exe()
        .map_err(|e| format!("current_exe failed: {e}"))?
        .to_string_lossy()
        .to_string();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args_joined = args.join(" ");

    let verb = to_wide("runas");
    let exe_w = to_wide(&exe);
    let args_w = if args_joined.is_empty() { None } else { Some(to_wide(&args_joined)) };

    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            exe_w.as_ptr(),
            args_w.as_ref().map(|v| v.as_ptr()).unwrap_or(std::ptr::null()),
            std::ptr::null(),
            SW_SHOW,
        )
    };
    if (result as isize) <= 32 {
        Err(format!("ShellExecuteW failed: {:?}", result))
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn relaunch_as_admin_impl() -> Result<(), String> {
    Err("relaunch_as_admin is only supported on Windows".to_string())
}

#[cfg(test)]
mod tests {
    use super::{StartupSettings, startup_command_line_for_path, trim_console_logs};

    fn temp_path(name: &str) -> std::path::PathBuf {
        let mut path = std::env::temp_dir();
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        path.push(format!("hyperio_desktop_test_{name}_{stamp}"));
        path
    }

    #[test]
    fn startup_settings_roundtrip_uses_json_file() {
        let path = temp_path("settings").join("settings.json");
        let settings =
            StartupSettings { run_as_admin: true, launch_on_boot: true, silent_start: false };

        settings.save_to_path(&path).unwrap();
        let loaded = StartupSettings::load_from_path(&path);

        assert!(loaded.run_as_admin);
        assert!(loaded.launch_on_boot);
        assert!(!loaded.silent_start);
    }

    #[test]
    fn startup_settings_load_defaults_on_invalid_json() {
        let path = temp_path("invalid").join("settings.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{not-json").unwrap();

        let loaded = StartupSettings::load_from_path(&path);

        assert!(!loaded.run_as_admin);
        assert!(!loaded.launch_on_boot);
        assert!(!loaded.silent_start);
    }

    #[test]
    fn startup_command_line_appends_silent_flag() {
        let exe = std::path::Path::new(r"C:\Program Files\HyperIO\HyperIO.exe");
        let settings =
            StartupSettings { run_as_admin: false, launch_on_boot: false, silent_start: true };

        let command = startup_command_line_for_path(exe, &settings);

        assert_eq!(command, r#""C:\Program Files\HyperIO\HyperIO.exe" --silent"#);
    }

    #[test]
    fn trim_console_logs_keeps_latest_lines_and_caps_limit() {
        let content = (1..=5).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n");

        assert_eq!(trim_console_logs(&content, Some(2)), "line 4\nline 5");
        assert_eq!(trim_console_logs(&content, Some(999)), content);
        assert_eq!(trim_console_logs(&content, Some(0)), "line 5");
    }

    #[test]
    fn trim_console_logs_handles_empty_and_trailing_newlines() {
        assert_eq!(trim_console_logs("", Some(10)), "");
        assert_eq!(trim_console_logs("\n", Some(10)), "");
        assert_eq!(trim_console_logs("line 1\nline 2\n", Some(10)), "line 1\nline 2");
    }

    #[test]
    fn trim_console_logs_caps_to_latest_three_hundred_lines() {
        let content = (1..=350).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n");
        let trimmed = trim_console_logs(&content, Some(350));
        let lines = trimmed.lines().collect::<Vec<_>>();

        assert_eq!(lines.len(), 300);
        assert_eq!(lines.first().copied(), Some("line 51"));
        assert_eq!(lines.last().copied(), Some("line 350"));
    }
}
