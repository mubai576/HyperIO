#[cfg(windows)]
mod native_stream;

#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub(crate) use windows::{
    WindowFrameResource, WindowStreamFrameSnapshot, WindowStreamPreview,
    clear_window_stream_preview, get_frame_resource, get_window_stream_preview,
    native_stream_capabilities,
    list_window_stream_frame_snapshots, list_window_stream_previews, spawn_window_capture_monitor,
    windows_graphics_capture_ready, windows_graphics_capture_supported,
};

#[cfg(not(windows))]
#[derive(Clone, serde::Serialize)]
pub(crate) struct NativeStreamCapabilities {
    pub h265_encoder_supported: bool,
    pub h265_encoder_ready: bool,
    pub h265_encoder_reason: Option<String>,
    pub native_streaming_supported: bool,
    pub native_streaming_ready: bool,
    pub native_streaming_reason: Option<String>,
    pub native_playback_supported: bool,
    pub native_playback_ready: bool,
    pub native_playback_reason: Option<String>,
}

#[cfg(not(windows))]
pub(crate) fn spawn_window_capture_monitor(
    _state: std::sync::Arc<HyperIO::AppState>,
    _session_id: String,
    _window_id: String,
) {
}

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
#[derive(Clone, serde::Serialize)]
pub(crate) struct WindowStreamFrameSnapshot {
    pub session_id: String,
    pub resource_id: String,
    pub updated_at_ms: u64,
    pub width: u32,
    pub height: u32,
    pub pixel_format: String,
    pub bytes_len: usize,
}

#[cfg(not(windows))]
#[derive(Clone, serde::Serialize)]
pub(crate) struct WindowFrameResource {
    pub resource_id: String,
    pub data_url: String,
    pub mime_type: String,
    pub bytes_len: usize,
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

#[cfg(not(windows))]
pub(crate) fn list_window_stream_frame_snapshots(
    _session_ids: &[String],
) -> Vec<WindowStreamFrameSnapshot> {
    Vec::new()
}

#[cfg(not(windows))]
pub(crate) fn get_frame_resource(_resource_id: &str) -> Option<WindowFrameResource> {
    None
}

#[cfg(not(windows))]
pub(crate) fn windows_graphics_capture_supported() -> bool {
    false
}

#[cfg(not(windows))]
pub(crate) fn windows_graphics_capture_ready() -> bool {
    false
}

#[cfg(not(windows))]
pub(crate) fn native_stream_capabilities() -> NativeStreamCapabilities {
    NativeStreamCapabilities {
        h265_encoder_supported: false,
        h265_encoder_ready: false,
        h265_encoder_reason: Some("windows_only".to_string()),
        native_streaming_supported: false,
        native_streaming_ready: false,
        native_streaming_reason: Some("windows_only".to_string()),
        native_playback_supported: false,
        native_playback_ready: false,
        native_playback_reason: Some("windows_only".to_string()),
    }
}
