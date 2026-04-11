#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub(crate) use windows::{init_raw_input, restore_system_cursors};

#[cfg(not(windows))]
use HyperIO as hyperio;
#[cfg(not(windows))]
use std::sync::Arc;

#[cfg(not(windows))]
pub(crate) fn restore_system_cursors() {}

#[cfg(not(windows))]
pub(crate) fn init_raw_input(_window: tauri::WebviewWindow, _state: Arc<hyperio::AppState>) {}
