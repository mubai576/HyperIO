// Clipboard sync (text only for now)

use crate::net::protocol::ClipboardTextPayload;
use std::sync::{Arc, RwLock};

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

pub fn apply_clipboard(_payload: ClipboardTextPayload) {
    // TODO: Use arboard to set clipboard text.
}

pub fn start_clipboard_watch(_state: ClipboardState) {
    // TODO: Use arboard polling to detect changes and send.
}
