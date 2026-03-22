#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub(crate) use windows::{
    WindowStreamPreview, clear_window_stream_preview, get_window_stream_preview,
    list_window_stream_previews, spawn_window_capture_monitor,
};

#[cfg(not(windows))]
pub(crate) fn spawn_window_capture_monitor(_session_id: String, _window_id: String) {}

#[cfg(not(windows))]
#[derive(Clone, serde::Serialize)]
pub(crate) struct WindowStreamPreview {
    pub session_id: String,
    pub data_url: String,
    pub updated_at_ms: u64,
    pub width: u32,
    pub height: u32,
}

#[cfg(not(windows))]
pub(crate) fn get_window_stream_preview(_session_id: &str) -> Option<WindowStreamPreview> {
    None
}

#[cfg(not(windows))]
pub(crate) fn clear_window_stream_preview(_session_id: &str) {}

#[cfg(not(windows))]
pub(crate) fn list_window_stream_previews(_session_ids: &[String]) -> Vec<WindowStreamPreview> {
    Vec::new()
}
