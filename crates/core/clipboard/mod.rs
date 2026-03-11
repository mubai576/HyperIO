// Clipboard sync (text only for now)

use crate::net::protocol::ClipboardTextPayload;
use std::sync::{Arc, RwLock};
use std::thread;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct ClipboardState {
    last_token: Arc<RwLock<String>>,
}

impl ClipboardState {
    pub fn new() -> Self {
        Self {
            last_token: Arc::new(RwLock::new(String::new())),
        }
    }

    pub fn set_token(&self, token: String) {
        if let Ok(mut t) = self.last_token.write() {
            *t = token;
        }
    }

    pub fn token(&self) -> String {
        self.last_token.read().map(|v| v.clone()).unwrap_or_default()
    }
}

pub fn apply_clipboard(payload: ClipboardTextPayload, state: &ClipboardState, local_id: &str) {
    if payload.source_id == local_id {
        return;
    }
    let token = make_token(&payload.source_id, &payload.text);
    state.set_token(token);

    let mut clipboard = match arboard::Clipboard::new() {
        Ok(c) => c,
        Err(_) => return,
    };
    let _ = clipboard.set_text(payload.text);
}

pub fn start_clipboard_watch(
    state: ClipboardState,
    local_id: String,
    mut on_change: impl FnMut(String) + Send + 'static,
) {
    thread::spawn(move || {
        let mut clipboard = match arboard::Clipboard::new() {
            Ok(c) => c,
            Err(_) => return,
        };
        let mut last_text = String::new();
        loop {
            if let Ok(text) = clipboard.get_text() {
                if text != last_text {
                    let token = make_token(&local_id, &text);
                    if token != state.token() {
                        state.set_token(token);
                        on_change(text.clone());
                    }
                    last_text = text;
                }
            }
            thread::sleep(Duration::from_millis(500));
        }
    });
}

fn make_token(source_id: &str, text: &str) -> String {
    crate::core::crypto::sha256_hex(&format!("{source_id}:{text}"))
}
