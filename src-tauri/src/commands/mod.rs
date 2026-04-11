mod peer;
mod settings;
mod storage;
mod window_streaming;

pub(crate) use peer::{
    allow_peer, clear_trust, connect_peer, deny_peer, disconnect_peer, get_capture_capabilities,
    get_capture_provider, get_input_mode, get_input_ownership_state, get_local_display_info,
    get_overlay_display_info, get_virtual_cursor_state, list_peers, remove_peer,
    set_capture_provider, set_controller_layout, set_input_mode, set_mouse_report_rate,
    set_pair_code, set_role,
};
pub(crate) use settings::{
    check_permissions, clear_console_logs, get_console_logs, get_startup_settings,
    log_console_line, open_logs, relaunch_as_admin, set_launch_on_boot, set_run_as_admin,
    set_silent_start,
};
pub(crate) use storage::{storage_get, storage_get_many, storage_remove, storage_set};
pub(crate) use window_streaming::{
    close_window_stream, get_window_frame_resource, get_window_stream_diagnostics,
    get_window_stream_preview, list_remote_window_stream_surfaces, list_streamable_windows,
    list_window_stream_events, list_window_stream_frame_snapshots, list_window_stream_previews,
    list_window_stream_sessions, move_window_stream_surface, open_window_stream,
};
