use HyperIO as hyperio;
use std::sync::Arc;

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
pub(crate) fn restore_system_cursors() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_SETCURSORS, SystemParametersInfoW};

    unsafe {
        SystemParametersInfoW(SPI_SETCURSORS, 0, std::ptr::null_mut(), 0);
    }
}

#[cfg(not(windows))]
pub(crate) fn restore_system_cursors() {}

#[cfg(windows)]
pub(crate) fn init_raw_input(window: tauri::WebviewWindow, state: Arc<hyperio::AppState>) {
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
        let line = format!("{ts} {message}");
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
pub(crate) fn init_raw_input(_window: tauri::WebviewWindow, _state: Arc<hyperio::AppState>) {}
