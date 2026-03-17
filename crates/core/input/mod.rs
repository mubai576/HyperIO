// Input capture/inject (Windows only for now)

use crate::net::protocol::InputPayload;

const KIND_MOUSE_MOVE: &str = "mouse_move";
const KIND_MOUSE_BUTTON: &str = "mouse_button";
const KIND_MOUSE_WHEEL: &str = "mouse_wheel";
const KIND_KEY: &str = "key";

const KEY_RETURN: u32 = 1001;
const KEY_BACKSPACE: u32 = 1002;
const KEY_TAB: u32 = 1003;
const KEY_ESCAPE: u32 = 1004;
const KEY_LEFT: u32 = 1005;
const KEY_RIGHT: u32 = 1006;
const KEY_UP: u32 = 1007;
const KEY_DOWN: u32 = 1008;

pub fn apply_input(payload: InputPayload) {
    use enigo::{Enigo, KeyboardControllable, MouseControllable};
    use std::sync::{Mutex, OnceLock};

    static ENIGO: OnceLock<Mutex<Enigo>> = OnceLock::new();

    let enigo = ENIGO.get_or_init(|| Mutex::new(Enigo::new()));
    let mut enigo = match enigo.lock() {
        Ok(v) => v,
        Err(_) => return,
    };

    match payload.kind.as_str() {
        KIND_MOUSE_MOVE => {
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
        _ => {}
    }
}

pub fn start_capture(mut on_event: impl FnMut(InputPayload) + Send + 'static) {
    std::thread::spawn(move || {
        use rdev::Event;
        use std::time::{Duration, Instant};

        let mut last_move = Instant::now();
        let callback = move |event: Event| {
            let payload = match event_to_payload(event) {
                Some(p) => p,
                None => return,
            };
            if payload.kind == KIND_MOUSE_MOVE {
                if last_move.elapsed() < Duration::from_millis(8) {
                    return;
                }
                last_move = Instant::now();
            }
            on_event(payload);
        };
        if let Err(e) = rdev::listen(callback) {
            crate::logln!("[input] listen failed: {:?}", e);
        }
    });
}

fn event_to_payload(event: rdev::Event) -> Option<InputPayload> {
    use rdev::EventType;

    match event.event_type {
        EventType::MouseMove { x, y } => {
            let xi = x.round() as i32;
            let yi = y.round() as i32;
            Some(InputPayload {
                kind: KIND_MOUSE_MOVE.to_string(),
                code: xi.max(0) as u32,
                value: yi,
                flags: 0,
                ts_ms: now_ms(),
            })
        }
        EventType::ButtonPress(button) => Some(InputPayload {
            kind: KIND_MOUSE_BUTTON.to_string(),
            code: mouse_button_code(button)?,
            value: 1,
            flags: 0,
            ts_ms: now_ms(),
        }),
        EventType::ButtonRelease(button) => Some(InputPayload {
            kind: KIND_MOUSE_BUTTON.to_string(),
            code: mouse_button_code(button)?,
            value: 0,
            flags: 0,
            ts_ms: now_ms(),
        }),
        EventType::Wheel { delta_x, delta_y } => Some(InputPayload {
            kind: KIND_MOUSE_WHEEL.to_string(),
            code: delta_x as i32 as u32,
            value: delta_y as i32,
            flags: 0,
            ts_ms: now_ms(),
        }),
        EventType::KeyPress(key) => Some(InputPayload {
            kind: KIND_KEY.to_string(),
            code: key_code(key)?,
            value: 1,
            flags: 0,
            ts_ms: now_ms(),
        }),
        EventType::KeyRelease(key) => Some(InputPayload {
            kind: KIND_KEY.to_string(),
            code: key_code(key)?,
            value: 0,
            flags: 0,
            ts_ms: now_ms(),
        }),
        _ => None,
    }
}

fn mouse_button_code(button: rdev::Button) -> Option<u32> {
    use rdev::Button;
    match button {
        Button::Left => Some(1),
        Button::Right => Some(2),
        Button::Middle => Some(3),
        _ => None,
    }
}

fn mouse_button_from_code(code: u32) -> Option<enigo::MouseButton> {
    use enigo::MouseButton;
    match code {
        1 => Some(MouseButton::Left),
        2 => Some(MouseButton::Right),
        3 => Some(MouseButton::Middle),
        _ => None,
    }
}

fn key_code(key: rdev::Key) -> Option<u32> {
    use rdev::Key;
    let code = match key {
        Key::KeyA => 'a' as u32,
        Key::KeyB => 'b' as u32,
        Key::KeyC => 'c' as u32,
        Key::KeyD => 'd' as u32,
        Key::KeyE => 'e' as u32,
        Key::KeyF => 'f' as u32,
        Key::KeyG => 'g' as u32,
        Key::KeyH => 'h' as u32,
        Key::KeyI => 'i' as u32,
        Key::KeyJ => 'j' as u32,
        Key::KeyK => 'k' as u32,
        Key::KeyL => 'l' as u32,
        Key::KeyM => 'm' as u32,
        Key::KeyN => 'n' as u32,
        Key::KeyO => 'o' as u32,
        Key::KeyP => 'p' as u32,
        Key::KeyQ => 'q' as u32,
        Key::KeyR => 'r' as u32,
        Key::KeyS => 's' as u32,
        Key::KeyT => 't' as u32,
        Key::KeyU => 'u' as u32,
        Key::KeyV => 'v' as u32,
        Key::KeyW => 'w' as u32,
        Key::KeyX => 'x' as u32,
        Key::KeyY => 'y' as u32,
        Key::KeyZ => 'z' as u32,
        Key::Num0 => '0' as u32,
        Key::Num1 => '1' as u32,
        Key::Num2 => '2' as u32,
        Key::Num3 => '3' as u32,
        Key::Num4 => '4' as u32,
        Key::Num5 => '5' as u32,
        Key::Num6 => '6' as u32,
        Key::Num7 => '7' as u32,
        Key::Num8 => '8' as u32,
        Key::Num9 => '9' as u32,
        Key::Space => ' ' as u32,
        Key::Return => KEY_RETURN,
        Key::Backspace => KEY_BACKSPACE,
        Key::Tab => KEY_TAB,
        Key::Escape => KEY_ESCAPE,
        Key::LeftArrow => KEY_LEFT,
        Key::RightArrow => KEY_RIGHT,
        Key::UpArrow => KEY_UP,
        Key::DownArrow => KEY_DOWN,
        _ => return None,
    };
    Some(code)
}

fn key_from_code(code: u32) -> Option<enigo::Key> {
    use enigo::Key;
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

fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
