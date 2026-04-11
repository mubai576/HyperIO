use HyperIO as hyperio;
use std::sync::Arc;

#[tauri::command]
pub(crate) fn list_streamable_windows() -> Vec<hyperio::StreamableWindowInfo> {
    crate::platform::list_streamable_windows()
}

#[tauri::command]
pub(crate) fn list_window_stream_sessions(
    state: tauri::State<Arc<hyperio::AppState>>,
) -> Vec<hyperio::WindowStreamSession> {
    state.window_stream_sessions()
}

#[tauri::command]
pub(crate) fn get_window_stream_diagnostics(
    state: tauri::State<Arc<hyperio::AppState>>,
    session_id: String,
) -> Option<hyperio::WindowStreamSession> {
    state.get_window_stream_session(&session_id)
}

#[tauri::command]
pub(crate) fn open_window_stream(
    state: tauri::State<Arc<hyperio::AppState>>,
    window: hyperio::StreamableWindowInfo,
    host_peer_id: String,
) -> hyperio::WindowStreamSession {
    let source_window_id = window.window_id.clone();
    let session = state.open_window_stream(window, host_peer_id);
    crate::window_capture::spawn_window_capture_monitor(
        state.inner().clone(),
        session.session_id.clone(),
        source_window_id,
    );
    session
}

#[tauri::command]
pub(crate) fn close_window_stream(state: tauri::State<Arc<hyperio::AppState>>, session_id: String) {
    state.close_window_stream(&session_id);
    crate::window_capture::clear_window_stream_preview(&session_id);
}

#[tauri::command]
pub(crate) fn move_window_stream_surface(
    state: tauri::State<Arc<hyperio::AppState>>,
    session_id: String,
    x: i32,
    y: i32,
) {
    state.move_window_stream_surface(&session_id, x, y);
}

#[tauri::command]
pub(crate) fn get_window_stream_preview(
    session_id: String,
) -> Option<crate::window_capture::WindowStreamPreview> {
    crate::window_capture::get_window_stream_preview(&session_id)
}

#[tauri::command]
pub(crate) fn list_window_stream_previews(
    session_ids: Vec<String>,
) -> Vec<crate::window_capture::WindowStreamPreview> {
    crate::window_capture::list_window_stream_previews(&session_ids)
}

#[tauri::command]
pub(crate) fn list_window_stream_frame_snapshots(
    session_ids: Vec<String>,
) -> Vec<crate::window_capture::WindowStreamFrameSnapshot> {
    crate::window_capture::list_window_stream_frame_snapshots(&session_ids)
}

#[tauri::command]
pub(crate) fn list_window_stream_events(
    session_ids: Vec<String>,
    limit: Option<usize>,
) -> Vec<hyperio::stream::WindowStreamEvent> {
    hyperio::stream::list_window_stream_events(&session_ids, limit.unwrap_or(64))
}

#[tauri::command]
pub(crate) fn get_window_frame_resource(
    resource_id: String,
) -> Option<crate::window_capture::WindowFrameResource> {
    crate::window_capture::get_frame_resource(&resource_id)
}

#[tauri::command]
pub(crate) fn list_remote_window_stream_surfaces() -> Vec<hyperio::stream::RemoteWindowStreamSurface>
{
    hyperio::stream::list_remote_window_stream_surfaces()
}
