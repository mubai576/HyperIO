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

struct WindowFrameMeta {
    ts_ms: u64,
    source_x: i32,
    source_y: i32,
    width: u32,
    height: u32,
    minimized: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CaptureProviderKind {
    MetadataOnly,
    WindowsGraphicsCapture,
}

trait PixelCaptureProvider {
    fn kind(&self) -> CaptureProviderKind;
    fn capture(
        &self,
        hwnd: windows_sys::Win32::Foundation::HWND,
        meta: &WindowFrameMeta,
    ) -> Result<(String, usize), String>;
}

struct MetadataOnlyProvider;

impl PixelCaptureProvider for MetadataOnlyProvider {
    fn kind(&self) -> CaptureProviderKind {
        CaptureProviderKind::MetadataOnly
    }

    fn capture(
        &self,
        _hwnd: windows_sys::Win32::Foundation::HWND,
        meta: &WindowFrameMeta,
    ) -> Result<(String, usize), String> {
        if meta.width == 0 || meta.height == 0 {
            return Err("empty_frame".to_string());
        }
        Ok(("metadata_only".to_string(), 0))
    }
}

struct WindowsGraphicsCaptureProvider;

impl PixelCaptureProvider for WindowsGraphicsCaptureProvider {
    fn kind(&self) -> CaptureProviderKind {
        CaptureProviderKind::WindowsGraphicsCapture
    }

    fn capture(
        &self,
        _hwnd: windows_sys::Win32::Foundation::HWND,
        meta: &WindowFrameMeta,
    ) -> Result<(String, usize), String> {
        if meta.width == 0 || meta.height == 0 {
            return Err("empty_frame".to_string());
        }

        Err("windows_graphics_capture_not_implemented".to_string())
    }
}

fn selected_capture_provider() -> Box<dyn PixelCaptureProvider> {
    match std::env::var("HYPERIO_CAPTURE_PROVIDER")
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "wgc" | "windows_graphics_capture" => Box::new(WindowsGraphicsCaptureProvider),
        _ => Box::new(MetadataOnlyProvider),
    }
}

fn query_window_frame_meta(
    hwnd: windows_sys::Win32::Foundation::HWND,
) -> Result<WindowFrameMeta, String> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowRect, IsIconic, IsWindow, IsWindowVisible,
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

    Ok(WindowFrameMeta {
        ts_ms: now_ms(),
        source_x: rect.left,
        source_y: rect.top,
        width,
        height,
        minimized,
    })
}

fn capture_frame_pixels(
    hwnd: windows_sys::Win32::Foundation::HWND,
    meta: &WindowFrameMeta,
) -> Result<(String, usize), String> {
    let provider = selected_capture_provider();
    match provider.capture(hwnd, meta) {
        Ok(result) => Ok(result),
        Err(error) if provider.kind() == CaptureProviderKind::WindowsGraphicsCapture => {
            hyperio::core::log::append_console_log_line(&format!(
                "[window_capture] provider=wgc fallback=metadata_only reason={}",
                error
            ));
            MetadataOnlyProvider.capture(hwnd, meta)
        }
        Err(error) => Err(error),
    }
}

fn capture_once(window_id: &str) -> Result<hyperio::stream::CapturedFrame, String> {
    let Some(hwnd) = parse_window_handle(window_id) else {
        return Err("invalid_window_handle".to_string());
    };

    let meta = query_window_frame_meta(hwnd)?;
    let (pixel_format, bytes_len) = capture_frame_pixels(hwnd, &meta)?;

    Ok(hyperio::stream::CapturedFrame {
        meta: hyperio::stream::CapturedFrameMeta {
            ts_ms: meta.ts_ms,
            width: meta.width,
            height: meta.height,
            source_x: meta.source_x,
            source_y: meta.source_y,
            minimized: meta.minimized,
        },
        pixel_format,
        bytes_len,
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
                    let _ = hyperio::stream::submit_captured_frame(&session_id, frame);
                }
                Err(error) => {
                    let _ = hyperio::stream::fail_window_stream(&session_id, error);
                    return;
                }
            }
        }
    });
}
