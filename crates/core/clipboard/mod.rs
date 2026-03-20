// 剪贴板同步（文本）

use crate::net::protocol::ClipboardTextPayload;
use std::sync::{Arc, RwLock};
use std::thread;
use std::time::Duration;

/// 剪贴板去重状态
#[derive(Clone, Debug)]
pub struct ClipboardState {
    last_token: Arc<RwLock<String>>,
}

impl ClipboardState {
    /// 创建状态
    pub fn new() -> Self {
        Self { last_token: Arc::new(RwLock::new(String::new())) }
    }

    /// 设置去重 token
    pub fn set_token(&self, token: String) {
        if let Ok(mut t) = self.last_token.write() {
            *t = token;
        }
    }

    /// 读取去重 token
    pub fn token(&self) -> String {
        self.last_token.read().map(|v| v.clone()).unwrap_or_default()
    }
}

impl Default for ClipboardState {
    fn default() -> Self {
        Self::new()
    }
}

/// 应用来自远端的剪贴板文本
pub fn apply_clipboard(payload: ClipboardTextPayload, state: &ClipboardState, local_id: &str) {
    // 本机发出的消息不再写回，避免环路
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

/// 启动剪贴板轮询，检测本地变更并回调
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
            if let Ok(text) = clipboard.get_text()
                && text != last_text
            {
                // 生成 token，判断是否为回写
                let token = make_token(&local_id, &text);
                if token != state.token() {
                    state.set_token(token);
                    on_change(text.clone());
                }
                last_text = text;
            }
            thread::sleep(Duration::from_millis(500));
        }
    });
}

/// 生成去重 token（source_id + 文本）
fn make_token(source_id: &str, text: &str) -> String {
    crate::core::crypto::sha256_hex(&format!("{source_id}:{text}"))
}
