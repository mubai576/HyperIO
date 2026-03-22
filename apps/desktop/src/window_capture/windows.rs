use HyperIO as hyperio;

fn parse_window_handle(window_id: &str) -> Option<windows_sys::Win32::Foundation::HWND> {
    let value = window_id.strip_prefix("hwnd:")?.parse::<usize>().ok()?;
    Some(value as windows_sys::Win32::Foundation::HWND)
}

pub(crate) fn spawn_window_capture_monitor(session_id: String, window_id: String) {
    std::thread::spawn(move || {
        let _ = hyperio::stream::mark_window_streaming(&session_id);

        for _ in 0..120 {
            std::thread::sleep(std::time::Duration::from_millis(250));

            let Some(runtime) = hyperio::stream::get_window_stream_runtime(&session_id) else {
                return;
            };
            if runtime.state == hyperio::stream::WindowStreamState::Stopped
                || runtime.state == hyperio::stream::WindowStreamState::Failed
            {
                return;
            }

            use windows_sys::Win32::Foundation::RECT;
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                GetWindowRect, IsIconic, IsWindow, IsWindowVisible,
            };

            let Some(hwnd) = parse_window_handle(&window_id) else {
                let _ = hyperio::stream::fail_window_stream(
                    &session_id,
                    "invalid_window_handle".to_string(),
                );
                return;
            };

            if unsafe { IsWindow(hwnd) } == 0 || unsafe { IsWindowVisible(hwnd) } == 0 {
                let _ = hyperio::stream::fail_window_stream(
                    &session_id,
                    "window_unavailable".to_string(),
                );
                return;
            }

            let mut rect = RECT::default();
            if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
                let _ = hyperio::stream::fail_window_stream(
                    &session_id,
                    "get_window_rect_failed".to_string(),
                );
                return;
            }

            let width = rect.right.saturating_sub(rect.left).max(0) as u32;
            let height = rect.bottom.saturating_sub(rect.top).max(0) as u32;
            let minimized = unsafe { IsIconic(hwnd) } != 0;
            let ts_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64;

            let _ = hyperio::stream::submit_captured_frame(
                &session_id,
                hyperio::stream::CapturedFrameMeta {
                    ts_ms,
                    width,
                    height,
                    source_x: rect.left,
                    source_y: rect.top,
                    minimized,
                },
            );
        }
    });
}
