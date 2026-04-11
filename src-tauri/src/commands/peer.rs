use HyperIO as hyperio;
use std::sync::Arc;

#[derive(Clone, serde::Serialize)]
pub(crate) struct PeerInfo {
    id: String,
    name: String,
    addr: String,
    state: String,
    caps: u32,
    connected_online: bool,
    discovery_online: bool,
    last_error: Option<String>,
    pending_since_ms: Option<u64>,
    retry_count: u8,
    retry_enabled: bool,
    user_initiated: bool,
    screen_w: Option<u32>,
    screen_h: Option<u32>,
}

#[derive(Clone, serde::Deserialize)]
pub(crate) struct VirtualDisplayPosition {
    x: i32,
    y: i32,
}

#[derive(Clone, serde::Serialize)]
pub(crate) struct CaptureCapabilities {
    windows_graphics_capture_supported: bool,
    windows_graphics_capture_ready: bool,
    windows_graphics_capture_reason: Option<String>,
    h265_encoder_supported: bool,
    h265_encoder_ready: bool,
    h265_encoder_reason: Option<String>,
    native_streaming_supported: bool,
    native_streaming_ready: bool,
    native_streaming_reason: Option<String>,
    native_playback_supported: bool,
    native_playback_ready: bool,
    native_playback_reason: Option<String>,
}

#[tauri::command]
pub(crate) fn set_pair_code(
    state: tauri::State<Arc<hyperio::AppState>>,
    code: String,
) -> Result<(), String> {
    state.set_pair_code(&code).map_err(|e: &str| e.to_string())
}

#[tauri::command]
pub(crate) fn list_peers(state: tauri::State<Arc<hyperio::AppState>>) -> Vec<PeerInfo> {
    state
        .peers()
        .into_iter()
        .map(|p| PeerInfo {
            id: p.id,
            name: p.name,
            addr: p.addr,
            state: p.state,
            caps: p.caps,
            connected_online: p.connected_online,
            discovery_online: p.discovery_online,
            last_error: p.last_error,
            pending_since_ms: p.pending_since_ms,
            retry_count: p.retry_count,
            retry_enabled: p.retry_enabled,
            user_initiated: p.user_initiated,
            screen_w: p.screen_w,
            screen_h: p.screen_h,
        })
        .collect()
}

#[tauri::command]
pub(crate) fn get_local_display_info(
    state: tauri::State<Arc<hyperio::AppState>>,
) -> hyperio::LocalDisplayInfo {
    state.local_display_info()
}

#[tauri::command]
pub(crate) fn get_overlay_display_info(
    app: tauri::AppHandle,
    state: tauri::State<Arc<hyperio::AppState>>,
) -> hyperio::LocalDisplayInfo {
    let surfaces = hyperio::stream::list_remote_window_stream_surfaces();
    if surfaces.len() == 1 {
        let surface = &surfaces[0];
        let (visible_width, visible_height) = hyperio::stream::remote_surface_visible_size(surface);
        return hyperio::LocalDisplayInfo {
            name: "Overlay Surface".to_string(),
            screen_w: Some(visible_width),
            screen_h: Some(visible_height),
            origin_x: Some(-surface.x),
            origin_y: Some(-surface.y),
            desktop_w: Some(visible_width),
            desktop_h: Some(visible_height),
        };
    }

    if let Some(bounds) = crate::support::overlay_display_info(&app) {
        return hyperio::LocalDisplayInfo {
            name: bounds.name,
            screen_w: Some(bounds.monitor_width),
            screen_h: Some(bounds.monitor_height),
            origin_x: Some(bounds.offset_x),
            origin_y: Some(bounds.offset_y),
            desktop_w: Some(bounds.desktop_width),
            desktop_h: Some(bounds.desktop_height),
        };
    }
    state.local_display_info()
}

#[tauri::command]
pub(crate) fn set_input_mode(
    state: tauri::State<Arc<hyperio::AppState>>,
    mode: String,
) -> Result<(), String> {
    let mode = match mode.to_lowercase().as_str() {
        "remote_control" => hyperio::InputMode::RemoteControl,
        "window_streaming" => hyperio::InputMode::WindowStreaming,
        _ => return Err("invalid input mode".to_string()),
    };
    state.set_input_mode(mode);
    Ok(())
}

#[tauri::command]
pub(crate) fn get_input_mode(state: tauri::State<Arc<hyperio::AppState>>) -> String {
    match state.input_mode() {
        hyperio::InputMode::RemoteControl => "remote_control".to_string(),
        hyperio::InputMode::WindowStreaming => "window_streaming".to_string(),
    }
}

#[tauri::command]
pub(crate) fn get_virtual_cursor_state(
    state: tauri::State<Arc<hyperio::AppState>>,
) -> hyperio::VirtualCursorState {
    state.virtual_cursor_state()
}

#[tauri::command]
pub(crate) fn get_input_ownership_state(
    state: tauri::State<Arc<hyperio::AppState>>,
) -> hyperio::input::InputOwnershipState {
    state.input_ownership_state()
}

#[tauri::command]
pub(crate) fn set_capture_provider(
    state: tauri::State<Arc<hyperio::AppState>>,
    provider: String,
) -> Result<(), String> {
    let provider = match provider.to_lowercase().as_str() {
        "metadata_only" => hyperio::stream::CaptureProvider::MetadataOnly,
        "windows_graphics_capture" | "wgc" => hyperio::stream::CaptureProvider::WindowsGraphicsCapture,
        _ => return Err("invalid capture provider".to_string()),
    };
    state.set_capture_provider(provider);
    Ok(())
}

#[tauri::command]
pub(crate) fn get_capture_provider(state: tauri::State<Arc<hyperio::AppState>>) -> String {
    match state.capture_provider() {
        hyperio::stream::CaptureProvider::MetadataOnly => "metadata_only".to_string(),
        hyperio::stream::CaptureProvider::WindowsGraphicsCapture => {
            "windows_graphics_capture".to_string()
        }
    }
}

#[tauri::command]
pub(crate) fn get_capture_capabilities() -> CaptureCapabilities {
    let supported = crate::window_capture::windows_graphics_capture_supported();
    let ready = crate::window_capture::windows_graphics_capture_ready();
    let native = crate::window_capture::native_stream_capabilities();
    CaptureCapabilities {
        windows_graphics_capture_supported: supported,
        windows_graphics_capture_ready: ready,
        windows_graphics_capture_reason: if !supported {
            Some("wgc_not_supported_on_this_system".to_string())
        } else if !ready {
            Some("wgc_backend_not_ready".to_string())
        } else {
            None
        },
        h265_encoder_supported: native.h265_encoder_supported,
        h265_encoder_ready: native.h265_encoder_ready,
        h265_encoder_reason: native.h265_encoder_reason,
        native_streaming_supported: native.native_streaming_supported,
        native_streaming_ready: native.native_streaming_ready,
        native_streaming_reason: native.native_streaming_reason,
        native_playback_supported: native.native_playback_supported,
        native_playback_ready: native.native_playback_ready,
        native_playback_reason: native.native_playback_reason,
    }
}

#[cfg(test)]
mod tests {
    use HyperIO as hyperio;

    fn resolve_capture_provider_for_test(provider: &str) -> Result<hyperio::stream::CaptureProvider, String> {
        match provider.to_lowercase().as_str() {
            "metadata_only" => Ok(hyperio::stream::CaptureProvider::MetadataOnly),
            "windows_graphics_capture" | "wgc" => {
                Ok(hyperio::stream::CaptureProvider::WindowsGraphicsCapture)
            }
            _ => Err("invalid capture provider".to_string()),
        }
    }

    #[test]
    fn windows_graphics_capture_selection_is_accepted_without_capability_gate() {
        let provider = resolve_capture_provider_for_test("windows_graphics_capture").unwrap();
        assert_eq!(provider, hyperio::stream::CaptureProvider::WindowsGraphicsCapture);
    }

    #[test]
    fn metadata_only_selection_remains_available() {
        let provider = resolve_capture_provider_for_test("metadata_only").unwrap();
        assert_eq!(provider, hyperio::stream::CaptureProvider::MetadataOnly);
    }
}

#[tauri::command]
pub(crate) fn set_controller_layout(
    state: tauri::State<Arc<hyperio::AppState>>,
    layout: std::collections::HashMap<String, VirtualDisplayPosition>,
) {
    state.set_controller_layout(
        layout
            .into_iter()
            .map(|(device_id, position)| {
                (device_id, hyperio::VirtualDisplayPosition { x: position.x, y: position.y })
            })
            .collect(),
    );
}

#[tauri::command]
pub(crate) fn allow_peer(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.allow_peer(&peer_id);
}

#[tauri::command]
pub(crate) fn deny_peer(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.deny_peer(&peer_id);
}

#[tauri::command]
pub(crate) fn remove_peer(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.remove_peer(&peer_id);
}

#[tauri::command]
pub(crate) fn clear_trust(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.clear_trust(&peer_id);
}

#[tauri::command]
pub(crate) fn connect_peer(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.request_connection(&peer_id);
}

#[tauri::command]
pub(crate) fn disconnect_peer(state: tauri::State<Arc<hyperio::AppState>>, peer_id: String) {
    state.disconnect_peer(&peer_id);
}

#[tauri::command]
pub(crate) fn set_role(
    state: tauri::State<Arc<hyperio::AppState>>,
    role: String,
) -> Result<(), String> {
    let role = match role.to_lowercase().as_str() {
        "controller" => hyperio::net::session::SessionRole::Controller,
        "controlled" => hyperio::net::session::SessionRole::Controlled,
        _ => return Err("invalid role".to_string()),
    };
    state.set_role(role);
    Ok(())
}

#[tauri::command]
pub(crate) fn set_mouse_report_rate(state: tauri::State<Arc<hyperio::AppState>>, hz: u32) {
    state.set_mouse_report_rate_hz(hz);
}
