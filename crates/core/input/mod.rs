// Input capture/inject (Windows only for now)

mod arbiter;

use crate::net::protocol::InputPayload;
pub use arbiter::{DragSessionState, InputArbiter, InputOwnershipState, InputPhase};
use std::sync::{Mutex, OnceLock};
const KIND_MOUSE_MOVE_REL: &str = "mouse_move_rel";
const KIND_MOUSE_BUTTON: &str = "mouse_button";
const KIND_MOUSE_WHEEL: &str = "mouse_wheel";
const KIND_KEY: &str = "key";
const KIND_MOUSE_MOVE_ABS: &str = "mouse_move_abs";
const KIND_CURSOR_VISIBLE: &str = "cursor_visible";
const KIND_CURSOR_LOCK: &str = "cursor_lock";

const KEY_RETURN: u32 = 1001;
const KEY_BACKSPACE: u32 = 1002;
const KEY_TAB: u32 = 1003;
const KEY_ESCAPE: u32 = 1004;
const KEY_LEFT: u32 = 1005;
const KEY_RIGHT: u32 = 1006;
const KEY_UP: u32 = 1007;
const KEY_DOWN: u32 = 1008;
const KEY_RAW_FLAG: u32 = 0x8000_0000;

const BTN_LEFT: u32 = 1;
const BTN_RIGHT: u32 = 2;
const BTN_MIDDLE: u32 = 3;
const BTN_BACK: u32 = 4;
const BTN_FORWARD: u32 = 5;

pub fn apply_input(payload: InputPayload) {
    use enigo::{Enigo, KeyboardControllable, MouseControllable};

    static ENIGO: OnceLock<Mutex<Enigo>> = OnceLock::new();

    let enigo = ENIGO.get_or_init(|| Mutex::new(Enigo::new()));
    let mut enigo = match enigo.lock() {
        Ok(v) => v,
        Err(_) => return,
    };

    match payload.kind.as_str() {
        KIND_MOUSE_MOVE_REL => {
            let dx = decode_i32(payload.code);
            let dy = payload.value;
            if dx != 0 || dy != 0 {
                enigo.mouse_move_relative(dx, dy);
            }
        }
        KIND_MOUSE_MOVE_ABS => {
            let x = payload.code as i32;
            let y = payload.value;
            enigo.mouse_move_to(x, y);
        }
        KIND_MOUSE_BUTTON => {
            let button = match mouse_button_from_code(payload.code) {
                Some(b) => b,
                None => return,
            };
            if payload.value != 0 {
                enigo.mouse_down(button);
            } else {
                enigo.mouse_up(button);
            }
        }
        KIND_MOUSE_WHEEL => {
            let dx = payload.code as i32;
            let dy = payload.value;
            if dx != 0 {
                enigo.mouse_scroll_x(dx);
            }
            if dy != 0 {
                enigo.mouse_scroll_y(dy);
            }
        }
        KIND_KEY => {
            let key = match key_from_code(payload.code) {
                Some(k) => k,
                None => return,
            };
            if payload.value != 0 {
                enigo.key_down(key);
            } else {
                enigo.key_up(key);
            }
        }
        KIND_CURSOR_VISIBLE => {
            set_cursor_visible(payload.value != 0);
        }
        KIND_CURSOR_LOCK => {
            set_cursor_lock(payload.value != 0);
        }
        _ => {}
    }
}

pub fn release_remote_cursor_lock() {
    set_cursor_lock(false);
    set_cursor_visible(true);
}

pub fn start_capture(_on_event: impl FnMut(InputPayload) + Send + 'static) {
    // Raw input capture is implemented in src-tauri on Windows.
}

fn mouse_button_from_code(code: u32) -> Option<enigo::MouseButton> {
    use enigo::MouseButton;
    match code {
        BTN_LEFT => Some(MouseButton::Left),
        BTN_RIGHT => Some(MouseButton::Right),
        BTN_MIDDLE => Some(MouseButton::Middle),
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        BTN_BACK => Some(MouseButton::Back),
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        BTN_FORWARD => Some(MouseButton::Forward),
        _ => None,
    }
}

fn key_from_code(code: u32) -> Option<enigo::Key> {
    use enigo::Key;
    if (code & KEY_RAW_FLAG) != 0 {
        return Some(Key::Raw((code & 0xFFFF) as u16));
    }
    match code {
        97..=122 => {
            let ch = char::from_u32(code)?;
            Some(Key::Layout(ch))
        }
        48..=57 => {
            let ch = char::from_u32(code)?;
            Some(Key::Layout(ch))
        }
        32 => Some(Key::Space),
        KEY_RETURN => Some(Key::Return),
        KEY_BACKSPACE => Some(Key::Backspace),
        KEY_TAB => Some(Key::Tab),
        KEY_ESCAPE => Some(Key::Escape),
        KEY_LEFT => Some(Key::LeftArrow),
        KEY_RIGHT => Some(Key::RightArrow),
        KEY_UP => Some(Key::UpArrow),
        KEY_DOWN => Some(Key::DownArrow),
        _ => None,
    }
}

fn decode_i32(value: u32) -> i32 {
    ((value >> 1) as i32) ^ (-((value & 1) as i32))
}

#[cfg(windows)]
fn set_cursor_visible(visible: bool) {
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

#[cfg(not(windows))]
fn set_cursor_visible(_visible: bool) {}

#[cfg(windows)]
fn set_cursor_lock(lock: bool) {
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        ClipCursor, GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
    };

    static CURSOR_LOCKED: AtomicBool = AtomicBool::new(false);

    if CURSOR_LOCKED.load(Ordering::Relaxed) == lock {
        return;
    }

    if lock {
        let w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1);
        let h = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1);
        let x = w.saturating_sub(1);
        let y = h.saturating_sub(1);
        let rect = RECT { left: x, top: y, right: x + 1, bottom: y + 1 };
        unsafe { ClipCursor(&rect) };
    } else {
        unsafe { ClipCursor(std::ptr::null()) };
    }

    CURSOR_LOCKED.store(lock, Ordering::Relaxed);
}

#[cfg(not(windows))]
fn set_cursor_lock(_lock: bool) {}

#[allow(dead_code)]
fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}
