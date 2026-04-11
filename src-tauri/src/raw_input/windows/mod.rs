mod cursor;
mod runtime;

use HyperIO as hyperio;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, OnceLock};

use cursor::{RawState, VirtualCursor};
use runtime::{key_hook, mouse_hook, raw_wnd_proc, spawn_target_monitor};
use windows_sys::Win32::Foundation::GetLastError;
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

static STATE: OnceLock<Mutex<RawState>> = OnceLock::new();
static PREV_WNDPROC: OnceLock<isize> = OnceLock::new();
static REMOTE_ACTIVE: AtomicBool = AtomicBool::new(false);
static mut MOUSE_HOOK: HHOOK = std::ptr::null_mut();
static mut KEY_HOOK: HHOOK = std::ptr::null_mut();

fn log_line(message: &str) {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let line = format!("{ts} {message}");
    hyperio::core::log::append_console_log_line(&line);
    eprintln!("{line}");
}

fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};

    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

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

fn lock_cursor_to_corner(guard: &mut RawState) {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::ClipCursor;

    let x = guard.local_w.saturating_sub(1);
    let y = guard.local_h.saturating_sub(1);
    let rect = RECT { left: x, top: y, right: x + 1, bottom: y + 1 };
    unsafe { ClipCursor(&rect) };
}

fn unlock_cursor() {
    use windows_sys::Win32::UI::WindowsAndMessaging::ClipCursor;

    unsafe { ClipCursor(std::ptr::null()) };
}

pub(super) fn set_system_cursor_visible(visible: bool) {
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows_sys::Win32::UI::WindowsAndMessaging::ShowCursor;

    static CURSOR_VISIBLE: AtomicBool = AtomicBool::new(true);

    if CURSOR_VISIBLE.load(Ordering::Relaxed) == visible {
        return;
    }

    let mut tries = 0;
    if visible {
        while unsafe { ShowCursor(1) } < 0 && tries < 16 {
            tries += 1;
        }
    } else {
        while unsafe { ShowCursor(0) } >= 0 && tries < 16 {
            tries += 1;
        }
    }

    CURSOR_VISIBLE.store(visible, Ordering::Relaxed);
}

pub(crate) fn restore_system_cursors() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_SETCURSORS, SystemParametersInfoW};

    unsafe {
        SystemParametersInfoW(SPI_SETCURSORS, 0, std::ptr::null_mut(), 0);
    }
}

pub(crate) fn init_raw_input(window: tauri::WebviewWindow, state: Arc<hyperio::AppState>) {
    let _ = STATE.set(Mutex::new(RawState {
        last_move: std::time::Instant::now(),
        local_w: 0,
        local_h: 0,
        cursor: VirtualCursor::new(),
        arbiter: hyperio::input::InputArbiter::new(),
        remote_active: false,
        active_peer_id: None,
        active_peer_origin_x: 0,
        active_peer_origin_y: 0,
        active_peer_w: 0,
        active_peer_h: 0,
        remote_entered_at: None,
        app_state: state.clone(),
    }));
    state.update_virtual_cursor(0.0, 0.0, false, false);
    state.set_input_ownership_state(hyperio::input::InputOwnershipState::default());

    let hwnd = match window.hwnd() {
        Ok(h) => h.0 as windows_sys::Win32::Foundation::HWND,
        Err(e) => {
            log_line(&format!("[input] hwnd failed: {e}"));
            return;
        }
    };

    let (local_w, local_h) = query_monitor_size(hwnd).unwrap_or_else(|| unsafe {
        (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
    });
    state.set_local_screen_size(local_w as u32, local_h as u32);
    if let Some(raw_state) = STATE.get()
        && let Ok(mut guard) = raw_state.lock()
    {
        guard.local_w = local_w;
        guard.local_h = local_h;
    }

    let prev = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, raw_wnd_proc as *const () as _) };
    if prev == 0 {
        log_line(&format!("[input] SetWindowLongPtrW failed err={}", unsafe { GetLastError() }));
        return;
    }
    let _ = PREV_WNDPROC.set(prev);

    let devices = [
        RAWINPUTDEVICE {
            usUsagePage: 0x01,
            usUsage: 0x02,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        },
        RAWINPUTDEVICE {
            usUsagePage: 0x01,
            usUsage: 0x06,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        },
    ];
    if unsafe {
        RegisterRawInputDevices(
            devices.as_ptr(),
            devices.len() as u32,
            std::mem::size_of::<RAWINPUTDEVICE>() as u32,
        )
    } == 0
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

    spawn_target_monitor(state);
}

fn query_monitor_size(hwnd: windows_sys::Win32::Foundation::HWND) -> Option<(i32, i32)> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };

    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if monitor.is_null() {
            return None;
        }

        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            rcMonitor: RECT::default(),
            rcWork: RECT::default(),
            dwFlags: 0,
        };
        if GetMonitorInfoW(monitor, &mut info as *mut MONITORINFO) == 0 {
            return None;
        }

        let width = info.rcMonitor.right.saturating_sub(info.rcMonitor.left);
        let height = info.rcMonitor.bottom.saturating_sub(info.rcMonitor.top);
        if width <= 0 || height <= 0 {
            return None;
        }

        Some((width, height))
    }
}
