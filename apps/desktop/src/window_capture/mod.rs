#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub(crate) use windows::spawn_window_capture_monitor;

#[cfg(not(windows))]
pub(crate) fn spawn_window_capture_monitor(_session_id: String, _window_id: String) {}
