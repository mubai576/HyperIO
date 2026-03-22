use HyperIO as hyperio;

fn parse_window_handle(window_id: &str) -> Option<windows_sys::Win32::Foundation::HWND> {
    let value = window_id.strip_prefix("hwnd:")?.parse::<usize>().ok()?;
    Some(value as windows_sys::Win32::Foundation::HWND)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn capture_once(window_id: &str) -> Result<hyperio::stream::CapturedFrame, String> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowRect, IsIconic, IsWindow, IsWindowVisible,
    };

    let Some(hwnd) = parse_window_handle(window_id) else {
        return Err("invalid_window_handle".to_string());
    };

    if unsafe { IsWindow(hwnd) } == 0 || unsafe { IsWindowVisible(hwnd) } == 0 {
        return Err("window_unavailable".to_string());
    }

    let mut rect = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
        return Err("get_window_rect_failed".to_string());
    }

    let width = rect.right.saturating_sub(rect.left).max(0) as u32;
    let height = rect.bottom.saturating_sub(rect.top).max(0) as u32;
    let minimized = unsafe { IsIconic(hwnd) } != 0;

    Ok(hyperio::stream::CapturedFrame {
        meta: hyperio::stream::CapturedFrameMeta {
            ts_ms: now_ms(),
            width,
            height,
            source_x: rect.left,
            source_y: rect.top,
            minimized,
        },
        pixel_format: "metadata_only".to_string(),
        bytes_len: 0,
    })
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

            match capture_once(&window_id) {
                Ok(frame) => {
                    let _ = hyperio::stream::submit_captured_frame(&session_id, frame.meta);
                }
                Err(error) => {
                    let _ = hyperio::stream::fail_window_stream(&session_id, error);
                    return;
                }
            }
        }
    });
}
