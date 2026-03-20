use HyperIO as hyperio;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use super::cursor::RawState;
use super::{
    BTN_BACK, BTN_FORWARD, BTN_LEFT, BTN_MIDDLE, BTN_RIGHT, KEY_HOOK, KEY_RAW_FLAG, MOUSE_HOOK,
    PREV_WNDPROC, REMOTE_ACTIVE, RI_MOUSE_BUTTON_4_DOWN, RI_MOUSE_BUTTON_4_UP,
    RI_MOUSE_BUTTON_5_DOWN, RI_MOUSE_BUTTON_5_UP, RI_MOUSE_HWHEEL, RI_MOUSE_LEFT_BUTTON_DOWN,
    RI_MOUSE_LEFT_BUTTON_UP, RI_MOUSE_MIDDLE_BUTTON_DOWN, RI_MOUSE_MIDDLE_BUTTON_UP,
    RI_MOUSE_RIGHT_BUTTON_DOWN, RI_MOUSE_RIGHT_BUTTON_UP, RI_MOUSE_WHEEL, STATE, WHEEL_DELTA,
    lock_cursor_to_corner, log_line, now_ms, release_local_buttons, unlock_cursor,
};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::UI::Input::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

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

pub(super) unsafe extern "system" fn raw_wnd_proc(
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

pub(super) unsafe extern "system" fn mouse_hook(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 && REMOTE_ACTIVE.load(Ordering::Relaxed) {
        return 1;
    }
    unsafe { CallNextHookEx(MOUSE_HOOK, code, wparam, lparam) }
}

pub(super) unsafe extern "system" fn key_hook(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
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
    let header_size = std::mem::size_of::<RAWINPUTHEADER>() as u32;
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
        forward_keyboard_input(state, raw);
        return;
    }

    if raw.header.dwType != RIM_TYPEMOUSE {
        return;
    }

    forward_mouse_input(state, raw);
}

fn forward_keyboard_input(state: &std::sync::Mutex<RawState>, raw: &RAWINPUT) {
    let kb = unsafe { raw.data.keyboard };
    let msg = kb.Message;
    let vkey = kb.VKey as u32;
    let guard = match state.lock() {
        Ok(v) => v,
        Err(_) => return,
    };
    let remote_mode = guard.cursor.is_remote();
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
}

fn forward_mouse_input(state: &std::sync::Mutex<RawState>, raw: &RAWINPUT) {
    let mouse = unsafe { raw.data.mouse };
    let flags = unsafe { mouse.Anonymous.Anonymous.usButtonFlags };
    let data = unsafe { mouse.Anonymous.Anonymous.usButtonData } as i16;
    let dx = mouse.lLastX;
    let dy = mouse.lLastY;

    let mut pt = POINT { x: 0, y: 0 };
    let _ = unsafe { GetCursorPos(&mut pt) };

    let mut guard = match state.lock() {
        Ok(v) => v,
        Err(_) => return,
    };

    if guard.app_state.role() != hyperio::net::session::SessionRole::Controller {
        return;
    }

    let (peer_id, remote_w, remote_h) = match guard.app_state.input_target() {
        Some(v) => v,
        None => return,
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

    guard.cursor.init_from_cursor(pt.x, pt.y);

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
        unsafe { SetCursorPos(guard.cursor.gx().round() as i32, guard.cursor.gy().round() as i32) };
    }
    guard.remote_active = remote_mode;

    let interval_ms = guard.app_state.mouse_report_interval_ms() as u128;
    if guard.last_move.elapsed().as_millis() >= interval_ms {
        guard.last_move = now;
        if (dx != 0 || dy != 0) && remote_mode {
            let mapped_x = (guard.cursor.gx() + (remote_w - 1.0)).round() as u32;
            let mapped_y =
                ((guard.cursor.gy() / (local_h - 1.0)) * (remote_h - 1.0)).round() as i32;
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

    let within_enter_cooldown =
        guard.remote_entered_at.map(|t| now.duration_since(t).as_millis() < 300).unwrap_or(false);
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

pub(super) fn spawn_target_monitor(state: Arc<hyperio::AppState>) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_millis(200));
            if state.role() != hyperio::net::session::SessionRole::Controller {
                continue;
            }
            if state.input_target().is_some() {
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
            let x = guard.cursor.gx().round().clamp(0.0, (guard.local_w.max(1) - 1) as f64);
            let y = guard.cursor.gy().round().clamp(0.0, (guard.local_h.max(1) - 1) as f64);
            unsafe { SetCursorPos(x as i32, y as i32) };
            log_line("[input] remote cleared (no input target)");
        }
    });
}
