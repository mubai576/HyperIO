use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use HyperIO as hyperio;
use tauri::Manager;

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
}

#[tauri::command]
fn set_pair_code(state: tauri::State<Arc<hyperio::AppState>>, code: String) -> Result<(), String> {
    state
        .set_pair_code(&code)
        .map_err(|e: &str| e.to_string())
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
    PermissionStatus {
        platform,
        is_admin,
        clipboard_ok,
        clipboard_error,
    }
}

#[tauri::command]
fn relaunch_as_admin() -> Result<(), String> {
    relaunch_as_admin_impl()?;
    std::process::exit(0);
}

fn main() {
    let app_state = Arc::new(hyperio::start_backend());
    tauri::Builder::default()
        .manage(app_state.clone())
        .setup(move |app| {
            #[cfg(windows)]
            {
                restore_system_cursors();
                start_controlled_cursor_manager(app_state.clone());
            }
            if let Some(window) = app.get_webview_window("main") {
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
            set_role,
            check_permissions,
            relaunch_as_admin
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(windows)]
struct RawState {
    last_move: std::time::Instant,
    cursor_hidden: bool,
    local_w: i32,
    local_h: i32,
    gx: f64,
    gy: f64,
    has_pos: bool,
    app_state: Arc<hyperio::AppState>,
}

#[cfg(windows)]
static CURSOR_HIDDEN: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[cfg(windows)]
static LAST_INPUT_MS: AtomicU64 = AtomicU64::new(0);

#[cfg(windows)]
fn set_cursor_visible(visible: bool, guard: &mut RawState) {
    use windows_sys::Win32::UI::WindowsAndMessaging::ShowCursor;
    if guard.cursor_hidden == !visible {
        return;
    }
    let mut count = 0;
    loop {
        let res = unsafe { ShowCursor(if visible { 1 } else { 0 }) };
        count += 1;
        if visible && res >= 0 {
            break;
        }
        if !visible && res < 0 {
            break;
        }
        if count > 32 {
            break;
        }
    }
    if visible {
        restore_system_cursors();
    } else {
        hide_system_cursors();
    }
    guard.cursor_hidden = !visible;
}

#[cfg(windows)]
fn lock_cursor_to_corner(guard: &mut RawState) {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::ClipCursor;
    let x = guard.local_w.saturating_sub(1);
    let y = guard.local_h.saturating_sub(1);
    let mut rect = RECT {
        left: x,
        top: y,
        right: x + 1,
        bottom: y + 1,
    };
    unsafe { ClipCursor(&mut rect) };
}

#[cfg(windows)]
fn unlock_cursor() {
    use windows_sys::Win32::UI::WindowsAndMessaging::ClipCursor;
    unsafe { ClipCursor(std::ptr::null()) };
}

#[cfg(windows)]
fn hide_system_cursors() {
    use std::sync::atomic::Ordering;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateCursor, SetSystemCursor, OCR_APPSTARTING, OCR_CROSS, OCR_HAND, OCR_HELP, OCR_IBEAM,
        OCR_NO, OCR_NORMAL, OCR_SIZEALL, OCR_SIZENESW, OCR_SIZENS, OCR_SIZENWSE, OCR_SIZEWE,
        OCR_UP, OCR_WAIT,
    };

    if CURSOR_HIDDEN.load(Ordering::Relaxed) {
        return;
    }

    // Create a 32x32 fully transparent monochrome cursor.
    let and_mask = [0xFFu8; 128];
    let xor_mask = [0x00u8; 128];
    let cursor = unsafe {
        CreateCursor(
            std::ptr::null_mut(),
            0,
            0,
            32,
            32,
            and_mask.as_ptr() as *const _,
            xor_mask.as_ptr() as *const _,
        )
    };
    if cursor == std::ptr::null_mut() {
        return;
    }

    unsafe {
        let _ = SetSystemCursor(cursor, OCR_NORMAL);
        let _ = SetSystemCursor(cursor, OCR_IBEAM);
        let _ = SetSystemCursor(cursor, OCR_CROSS);
        let _ = SetSystemCursor(cursor, OCR_HAND);
        let _ = SetSystemCursor(cursor, OCR_WAIT);
        let _ = SetSystemCursor(cursor, OCR_APPSTARTING);
        let _ = SetSystemCursor(cursor, OCR_NO);
        let _ = SetSystemCursor(cursor, OCR_SIZEALL);
        let _ = SetSystemCursor(cursor, OCR_SIZENESW);
        let _ = SetSystemCursor(cursor, OCR_SIZENS);
        let _ = SetSystemCursor(cursor, OCR_SIZENWSE);
        let _ = SetSystemCursor(cursor, OCR_SIZEWE);
        let _ = SetSystemCursor(cursor, OCR_UP);
        let _ = SetSystemCursor(cursor, OCR_HELP);
    }

    CURSOR_HIDDEN.store(true, Ordering::Relaxed);
}

#[cfg(windows)]
fn restore_system_cursors() {
    use std::sync::atomic::Ordering;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_SETCURSORS};

    if !CURSOR_HIDDEN.load(Ordering::Relaxed) {
        return;
    }
    unsafe {
        SystemParametersInfoW(SPI_SETCURSORS, 0, std::ptr::null_mut(), 0);
    }
    CURSOR_HIDDEN.store(false, Ordering::Relaxed);
}

#[cfg(windows)]
fn start_controlled_cursor_manager(state: Arc<hyperio::AppState>) {
    hyperio::input::set_input_activity_hook(Arc::new(|| {
        LAST_INPUT_MS.store(now_ms(), Ordering::Relaxed);
    }));
    std::thread::spawn(move || {
        let mut last_role = state.role();
        loop {
            std::thread::sleep(std::time::Duration::from_millis(200));
            let role = state.role();
            if role != last_role {
                if role == hyperio::net::session::SessionRole::Controller {
                    restore_system_cursors();
                }
                last_role = role;
            }
            if role == hyperio::net::session::SessionRole::Controlled {
                let now = now_ms();
                let last = LAST_INPUT_MS.load(Ordering::Relaxed);
                if last > 0 && now.saturating_sub(last) < 1000 {
                    hide_system_cursors();
                } else {
                    restore_system_cursors();
                }
            }
        }
    });
}

#[cfg(windows)]
fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(windows)]
fn init_raw_input(window: tauri::WebviewWindow, state: Arc<hyperio::AppState>) {
    use std::fs::OpenOptions;
    use std::io::Write;
    use std::mem::size_of;
    use std::sync::{Mutex, OnceLock};
    use std::time::Instant;
    use windows_sys::Win32::Foundation::{GetLastError, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::UI::Input::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use std::sync::atomic::{AtomicBool, Ordering};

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
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open("data/input.log")
        {
            let _ = writeln!(file, "{} {}", ts, message);
        }
        eprintln!("{} {}", ts, message);
    }

    static STATE: OnceLock<Mutex<RawState>> = OnceLock::new();
    static PREV_WNDPROC: OnceLock<isize> = OnceLock::new();
    static REMOTE_ACTIVE: AtomicBool = AtomicBool::new(false);
    static LAST_BLOCK_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    static LAST_LOG_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    static mut MOUSE_HOOK: HHOOK = std::ptr::null_mut();
    static mut KEY_HOOK: HHOOK = std::ptr::null_mut();

    fn send_button(state: &mut RawState, peer_id: &str, code: u32, down: bool) {
        if state.app_state.role() != hyperio::net::session::SessionRole::Controller {
            return;
        }
        state.app_state.send_input_to(peer_id, hyperio::net::protocol::InputPayload {
            kind: "mouse_button".to_string(),
            code,
            value: if down { 1 } else { 0 },
            flags: 0,
            ts_ms: now_ms(),
        });
    }

    unsafe extern "system" fn raw_wnd_proc(
        hwnd: windows_sys::Win32::Foundation::HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_SETCURSOR {
            if let Some(state) = STATE.get() {
                if let Ok(mut guard) = state.lock() {
                    let remote_mode = guard.gx < 0.0;
                    if remote_mode {
                        set_cursor_visible(false, &mut guard);
                        unsafe { SetCursor(std::ptr::null_mut()) };
                        return 1;
                    } else if guard.cursor_hidden {
                        set_cursor_visible(true, &mut guard);
                    }
                }
            }
        }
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
            let now = now_ms();
            LAST_BLOCK_MS.store(now, Ordering::Relaxed);
            let last = LAST_LOG_MS.load(Ordering::Relaxed);
            if now.saturating_sub(last) > 500 {
                LAST_LOG_MS.store(now, Ordering::Relaxed);
                log_line("[input] mouse hook blocked");
            }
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
        let Some(state) = STATE.get() else { return; };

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
            let mut guard = match state.lock() {
                Ok(v) => v,
                Err(_) => return,
            };
            let remote_mode = guard.gx < 0.0;
            if !remote_mode || guard.app_state.role() != hyperio::net::session::SessionRole::Controller {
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
                guard.app_state.send_input_to(&peer_id, hyperio::net::protocol::InputPayload {
                    kind: "key".to_string(),
                    code: KEY_RAW_FLAG | (vkey & 0xFFFF),
                    value: if down { 1 } else { 0 },
                    flags: 0,
                    ts_ms: now_ms(),
                });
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

        let last_block = LAST_BLOCK_MS.load(Ordering::Relaxed);
        if last_block > 0 && now_ms().saturating_sub(last_block) < 30 {
            unsafe { SetCursorPos(0, cursor_y) };
            let now = now_ms();
            let last = LAST_LOG_MS.load(Ordering::Relaxed);
            if now.saturating_sub(last) > 500 {
                LAST_LOG_MS.store(now, Ordering::Relaxed);
                log_line("[input] cursor snapped");
            }
        }

        if guard.app_state.role() != hyperio::net::session::SessionRole::Controller {
            if guard.cursor_hidden {
                set_cursor_visible(true, &mut guard);
            }
            return;
        }

        let (peer_id, remote_w, remote_h) = match guard.app_state.input_target() {
            Some(v) => v,
            None => {
                if guard.cursor_hidden {
                    set_cursor_visible(true, &mut guard);
                }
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

        if !guard.has_pos {
            guard.gx = cursor_x as f64;
            guard.gy = cursor_y as f64;
            guard.has_pos = true;
        }

        let (remote_w, remote_h) = match remote_dims {
            Some(v) => v,
            None => (0.0, 0.0),
        };

        let min_gx = if remote_w > 1.0 { -(remote_w - 1.0) } else { 0.0 };
        guard.gx = (guard.gx + dx as f64).clamp(min_gx, local_w - 1.0);
        guard.gy = (guard.gy + dy as f64).clamp(0.0, local_h - 1.0);

        let remote_mode = remote_w > 1.0 && remote_h > 1.0 && guard.gx < 0.0;
        if remote_mode {
            REMOTE_ACTIVE.store(true, Ordering::Relaxed);
            lock_cursor_to_corner(&mut guard);
        } else {
            REMOTE_ACTIVE.store(false, Ordering::Relaxed);
            unlock_cursor();
            // Smooth handoff back to local cursor position using virtual coordinates.
            unsafe { SetCursorPos(guard.gx.round() as i32, guard.gy.round() as i32) };
        }

        if guard.last_move.elapsed().as_millis() >= 8 {
            guard.last_move = Instant::now();
            if dx != 0 || dy != 0 {
                if remote_mode {
                    let mapped_x = (guard.gx + (remote_w - 1.0)).round() as u32;
                    let mapped_y =
                        ((guard.gy / (local_h - 1.0)) * (remote_h - 1.0)).round() as i32;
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
        }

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
        if flags & RI_MOUSE_WHEEL != 0 {
            let delta = (data as i32) / WHEEL_DELTA;
            if delta != 0 {
                if remote_mode {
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
        }
        if flags & RI_MOUSE_HWHEEL != 0 {
            let delta = (data as i32) / WHEEL_DELTA;
            if delta != 0 {
                if remote_mode {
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
    }

    fn encode_i32(value: i32) -> u32 {
        ((value << 1) ^ (value >> 31)) as u32
    }

    fn now_ms() -> u64 {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
    }

    let local_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let local_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    state.set_local_screen_size(local_w as u32, local_h as u32);

    let _ = STATE.set(Mutex::new(RawState {
        last_move: Instant::now(),
        cursor_hidden: false,
        local_w,
        local_h,
        gx: 0.0,
        gy: 0.0,
        has_pos: false,
        app_state: state,
    }));

    let hwnd = match window.hwnd() {
        Ok(h) => h.0 as windows_sys::Win32::Foundation::HWND,
        Err(e) => {
            log_line(&format!("[input] hwnd failed: {e}"));
            return;
        }
    };

    let prev = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, raw_wnd_proc as _) };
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
    if unsafe { RegisterRawInputDevices(devices.as_ptr(), 2, size_of::<RAWINPUTDEVICE>() as u32) } == 0 {
        log_line(&format!("[input] RegisterRawInputDevices failed err={}", unsafe { GetLastError() }));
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
}

#[cfg(not(windows))]
fn init_raw_input(_window: tauri::WebviewWindow, _state: Arc<hyperio::AppState>) {}

#[cfg(windows)]
fn is_elevated() -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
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
            if ok {
                (true, None)
            } else {
                (false, Some("clipboard readback mismatch".to_string()))
            }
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
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    let exe = std::env::current_exe()
        .map_err(|e| format!("current_exe failed: {e}"))?
        .to_string_lossy()
        .to_string();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args_joined = args.join(" ");

    let verb = to_wide("runas");
    let exe_w = to_wide(&exe);
    let args_w = if args_joined.is_empty() {
        None
    } else {
        Some(to_wide(&args_joined))
    };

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
