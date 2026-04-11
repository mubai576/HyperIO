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
    lock_cursor_to_corner, log_line, now_ms, release_local_buttons, set_system_cursor_visible,
    unlock_cursor,
};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::UI::Input::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

fn point_in_rect(x: f64, y: f64, left: i32, top: i32, width: i32, height: i32) -> bool {
    x >= left as f64
        && x < (left + width.max(0)) as f64
        && y >= top as f64
        && y < (top + height.max(0)) as f64
}

fn clamp_to_rect(x: f64, y: f64, left: i32, top: i32, width: i32, height: i32) -> (f64, f64) {
    let max_x = left.saturating_add(width.saturating_sub(1));
    let max_y = top.saturating_add(height.saturating_sub(1));
    (x.clamp(left as f64, max_x as f64), y.clamp(top as f64, max_y as f64))
}

fn cursor_lock_value_for_mode(mode: hyperio::InputMode, active: bool) -> Option<i32> {
    if mode == hyperio::InputMode::WindowStreaming {
        return None;
    }
    Some(if active { 0 } else { 1 })
}

fn send_cursor_state(
    state: &hyperio::AppState,
    peer_id: &str,
    active: bool,
    mode: hyperio::InputMode,
) {
    state.send_input_to(
        peer_id,
        hyperio::net::protocol::InputPayload {
            kind: "cursor_visible".to_string(),
            code: 0,
            value: if active { 1 } else { 0 },
            flags: 0,
            ts_ms: now_ms(),
        },
    );
    if let Some(lock_value) = cursor_lock_value_for_mode(mode, active) {
        state.send_input_to(
            peer_id,
            hyperio::net::protocol::InputPayload {
                kind: "cursor_lock".to_string(),
                code: 0,
                value: lock_value,
                flags: 0,
                ts_ms: now_ms(),
            },
        );
    }
}

fn owner_bounds_for(
    state: &hyperio::AppState,
    peer_id: &str,
    candidate_target: Option<&(String, i32, i32, u32, u32)>,
) -> Option<(i32, i32, u32, u32)> {
    if let Some((candidate_peer_id, x, y, w, h)) = candidate_target
        && candidate_peer_id == peer_id
    {
        return Some((*x, *y, *w, *h));
    }
    state.virtual_peer_bounds(peer_id)
}

fn update_active_peer(
    guard: &mut RawState,
    candidate_target: Option<&(String, i32, i32, u32, u32)>,
    now: Instant,
    mode: hyperio::InputMode,
) {
    let previous_peer_id = guard.active_peer_id.clone();
    let next_peer_id = guard.arbiter.active_owner().map(str::to_string);

    if previous_peer_id != next_peer_id {
        if let Some(peer_id) = previous_peer_id.as_deref() {
            send_cursor_state(&guard.app_state, peer_id, false, mode);
        }
        if let Some(peer_id) = next_peer_id.as_deref() {
            send_cursor_state(&guard.app_state, peer_id, true, mode);
            guard.remote_entered_at = Some(now);
        } else {
            guard.remote_entered_at = None;
        }
    }

    guard.active_peer_id = next_peer_id;
    if let Some(peer_id) = guard.active_peer_id.as_deref() {
        if let Some((origin_x, origin_y, width, height)) =
            owner_bounds_for(&guard.app_state, peer_id, candidate_target)
        {
            guard.active_peer_origin_x = origin_x;
            guard.active_peer_origin_y = origin_y;
            guard.active_peer_w = width;
            guard.active_peer_h = height;
        }
        guard.remote_active = true;
    } else {
        guard.active_peer_origin_x = 0;
        guard.active_peer_origin_y = 0;
        guard.active_peer_w = 0;
        guard.active_peer_h = 0;
        guard.remote_active = false;
    }
}

fn publish_ownership_state(
    guard: &RawState,
    previous: &hyperio::input::InputOwnershipState,
    reason: &str,
) {
    let next = guard.arbiter.ownership_state();
    if &next != previous {
        log_line(&format!(
            "[input] ownership reason={} pointer={:?} drag={:?} phase={:?} buttons={:?}",
            reason, next.pointer_owner, next.drag_owner, next.phase, next.buttons
        ));
    }
    guard.app_state.set_input_ownership_state(next);
}

fn queue_button_down(
    guard: &mut RawState,
    candidate_owner: &Option<String>,
    code: u32,
    queued_buttons: &mut Vec<(String, u32, bool)>,
) {
    guard.arbiter.on_button_down(code, candidate_owner.clone());
    if let Some(owner_id) = guard.arbiter.active_owner().map(str::to_string) {
        queued_buttons.push((owner_id, code, true));
    }
}

fn queue_button_up(
    guard: &mut RawState,
    candidate_owner: &Option<String>,
    code: u32,
    queued_buttons: &mut Vec<(String, u32, bool)>,
) {
    let owner_before_release = guard.arbiter.active_owner().map(str::to_string);
    guard.arbiter.on_button_up(code, candidate_owner.clone());
    if let Some(owner_id) = owner_before_release {
        queued_buttons.push((owner_id, code, false));
    }
}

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
    let Some(peer_id) = guard.active_peer_id.as_deref() else {
        return;
    };
    if guard.app_state.role() != hyperio::net::session::SessionRole::Controller {
        return;
    }
    let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
    let up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
    if down || up {
        guard.app_state.send_input_to(
            peer_id,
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

    let local_w = guard.local_w.max(1) as f64;
    let local_h = guard.local_h.max(1) as f64;
    if local_w <= 1.0 || local_h <= 1.0 {
        return;
    }

    guard.cursor.init_from_cursor(pt.x, pt.y);

    let ownership_before = guard.arbiter.ownership_state();
    if let Some(owner_id) = guard.arbiter.active_owner().map(str::to_string)
        && guard.app_state.virtual_peer_bounds(&owner_id).is_none()
    {
        guard.arbiter.invalidate_owner(&owner_id);
    }

    let now = Instant::now();
    let candidate_x = guard.cursor.gx() + dx as f64;
    let candidate_y = guard.cursor.gy() + dy as f64;
    let local_contains =
        point_in_rect(candidate_x, candidate_y, 0, 0, guard.local_w, guard.local_h);
    let target_at_candidate = guard.app_state.virtual_peer_target_at(candidate_x, candidate_y);

    let (next_x, next_y) = if target_at_candidate.is_some() || local_contains {
        (candidate_x, candidate_y)
    } else if guard.remote_active {
        clamp_to_rect(
            candidate_x,
            candidate_y,
            guard.active_peer_origin_x,
            guard.active_peer_origin_y,
            guard.active_peer_w as i32,
            guard.active_peer_h as i32,
        )
    } else {
        clamp_to_rect(candidate_x, candidate_y, 0, 0, guard.local_w, guard.local_h)
    };
    guard.cursor.move_to(next_x, next_y);

    let target_at_cursor = guard.app_state.virtual_peer_target_at(next_x, next_y);
    let candidate_owner = target_at_cursor.as_ref().map(|(peer_id, _, _, _, _)| peer_id.clone());
    guard.arbiter.update_pointer_candidate(candidate_owner.clone());

    let mut queued_buttons: Vec<(String, u32, bool)> = Vec::new();
    if flags & RI_MOUSE_LEFT_BUTTON_DOWN != 0 {
        queue_button_down(&mut guard, &candidate_owner, BTN_LEFT, &mut queued_buttons);
    }
    if flags & RI_MOUSE_LEFT_BUTTON_UP != 0 {
        queue_button_up(&mut guard, &candidate_owner, BTN_LEFT, &mut queued_buttons);
    }
    if flags & RI_MOUSE_RIGHT_BUTTON_DOWN != 0 {
        queue_button_down(&mut guard, &candidate_owner, BTN_RIGHT, &mut queued_buttons);
    }
    if flags & RI_MOUSE_RIGHT_BUTTON_UP != 0 {
        queue_button_up(&mut guard, &candidate_owner, BTN_RIGHT, &mut queued_buttons);
    }
    if flags & RI_MOUSE_MIDDLE_BUTTON_DOWN != 0 {
        queue_button_down(&mut guard, &candidate_owner, BTN_MIDDLE, &mut queued_buttons);
    }
    if flags & RI_MOUSE_MIDDLE_BUTTON_UP != 0 {
        queue_button_up(&mut guard, &candidate_owner, BTN_MIDDLE, &mut queued_buttons);
    }
    if flags & RI_MOUSE_BUTTON_4_DOWN != 0 {
        queue_button_down(&mut guard, &candidate_owner, BTN_BACK, &mut queued_buttons);
    }
    if flags & RI_MOUSE_BUTTON_4_UP != 0 {
        queue_button_up(&mut guard, &candidate_owner, BTN_BACK, &mut queued_buttons);
    }
    if flags & RI_MOUSE_BUTTON_5_DOWN != 0 {
        queue_button_down(&mut guard, &candidate_owner, BTN_FORWARD, &mut queued_buttons);
    }
    if flags & RI_MOUSE_BUTTON_5_UP != 0 {
        queue_button_up(&mut guard, &candidate_owner, BTN_FORWARD, &mut queued_buttons);
    }

    let input_mode = guard.app_state.input_mode();
    let was_remote = guard.remote_active;
    update_active_peer(&mut guard, target_at_cursor.as_ref(), now, input_mode);
    publish_ownership_state(&guard, &ownership_before, "raw_input");
    let remote_mode = guard.remote_active;

    if remote_mode {
        if !was_remote {
            release_local_buttons();
        }
        REMOTE_ACTIVE.store(true, Ordering::Relaxed);
        if input_mode == hyperio::InputMode::RemoteControl {
            set_system_cursor_visible(true);
            lock_cursor_to_corner(&mut guard);
        } else {
            unlock_cursor();
            set_system_cursor_visible(false);
        }
    } else {
        REMOTE_ACTIVE.store(false, Ordering::Relaxed);
        unlock_cursor();
        set_system_cursor_visible(true);
        unsafe { SetCursorPos(guard.cursor.gx().round() as i32, guard.cursor.gy().round() as i32) };
    }

    guard.app_state.update_virtual_cursor(
        guard.cursor.gx(),
        guard.cursor.gy(),
        remote_mode && input_mode == hyperio::InputMode::WindowStreaming,
        remote_mode,
    );

    let within_enter_cooldown =
        guard.remote_entered_at.map(|t| now.duration_since(t).as_millis() < 300).unwrap_or(false);
    if !within_enter_cooldown {
        for (peer_id, code, down) in queued_buttons {
            send_button(&mut guard, &peer_id, code, down);
        }
    }

    let interval_ms = guard.app_state.mouse_report_interval_ms() as u128;
    if guard.last_move.elapsed().as_millis() >= interval_ms {
        guard.last_move = now;
        if (dx != 0 || dy != 0) && remote_mode {
            let Some(peer_id) = guard.active_peer_id.clone() else {
                return;
            };
            let mapped_x = (guard.cursor.gx() - guard.active_peer_origin_x as f64)
                .round()
                .clamp(0.0, guard.active_peer_w.saturating_sub(1) as f64)
                as u32;
            let mapped_y = (guard.cursor.gy() - guard.active_peer_origin_y as f64)
                .round()
                .clamp(0.0, guard.active_peer_h.saturating_sub(1) as f64)
                as i32;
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

    if flags & RI_MOUSE_WHEEL != 0 {
        let delta = (data as i32) / WHEEL_DELTA;
        if delta != 0 && remote_mode {
            let Some(peer_id) = guard.active_peer_id.as_deref() else {
                return;
            };
            guard.app_state.send_input_to(
                peer_id,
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
            let Some(peer_id) = guard.active_peer_id.as_deref() else {
                return;
            };
            guard.app_state.send_input_to(
                peer_id,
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
            if let Some(active_peer_id) = guard.active_peer_id.as_deref()
                && state
                    .peers()
                    .into_iter()
                    .any(|peer| peer.id == active_peer_id && peer.connected_online)
            {
                continue;
            }
            let ownership_before = guard.arbiter.ownership_state();
            let input_mode = guard.app_state.input_mode();
            guard.arbiter.force_clear();
            update_active_peer(&mut guard, None, Instant::now(), input_mode);
            publish_ownership_state(&guard, &ownership_before, "owner_invalidated");
            REMOTE_ACTIVE.store(false, Ordering::Relaxed);
            unlock_cursor();
            set_system_cursor_visible(true);
            guard.app_state.update_virtual_cursor(
                guard.cursor.gx(),
                guard.cursor.gy(),
                false,
                false,
            );
            let x = guard.cursor.gx().round().clamp(0.0, (guard.local_w.max(1) - 1) as f64);
            let y = guard.cursor.gy().round().clamp(0.0, (guard.local_h.max(1) - 1) as f64);
            unsafe { SetCursorPos(x as i32, y as i32) };
            log_line("[input] remote cleared (no input target)");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::cursor_lock_value_for_mode;
    use HyperIO as hyperio;

    #[test]
    fn window_streaming_mode_does_not_emit_cursor_lock_message() {
        assert_eq!(cursor_lock_value_for_mode(hyperio::InputMode::WindowStreaming, true), None);
        assert_eq!(cursor_lock_value_for_mode(hyperio::InputMode::WindowStreaming, false), None);
    }

    #[test]
    fn remote_control_mode_keeps_cursor_lock_behavior() {
        assert_eq!(cursor_lock_value_for_mode(hyperio::InputMode::RemoteControl, true), Some(0));
        assert_eq!(cursor_lock_value_for_mode(hyperio::InputMode::RemoteControl, false), Some(1));
    }
}
