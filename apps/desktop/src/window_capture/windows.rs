use std::collections::HashMap;
use std::io::Cursor;
use std::sync::{Mutex, OnceLock};

use HyperIO as hyperio;
use base64::Engine;
use image::codecs::png::PngEncoder;
use image::{ColorType, ImageEncoder};

#[derive(Clone, serde::Serialize)]
pub(crate) struct WindowStreamPreview {
    pub session_id: String,
    pub data_url: String,
    pub updated_at_ms: u64,
    pub width: u32,
    pub height: u32,
}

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

#[derive(Clone, serde::Serialize)]
pub(crate) struct WindowFrameResource {
    pub resource_id: String,
    pub data_url: String,
    pub mime_type: String,
    pub bytes_len: usize,
    pub updated_at_ms: u64,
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
    GdiCompat,
    WindowsGraphicsCapture,
}

struct ProviderCapture {
    effective_capture_provider: hyperio::stream::CaptureProvider,
    capture_backend: hyperio::stream::CaptureBackend,
    pixel_format: String,
    bytes_len: usize,
    preview_png: Option<Vec<u8>>,
    fallback_reason: Option<String>,
}

struct CaptureOutput {
    frame: hyperio::stream::CapturedFrame,
    preview_png: Option<Vec<u8>>,
}

trait PixelCaptureProvider {
    fn kind(&self) -> CaptureProviderKind;
    fn capture(
        &self,
        hwnd: windows_sys::Win32::Foundation::HWND,
        meta: &WindowFrameMeta,
    ) -> Result<ProviderCapture, String>;
}

struct MetadataOnlyProvider;
struct GdiCompatProvider;

impl PixelCaptureProvider for MetadataOnlyProvider {
    fn kind(&self) -> CaptureProviderKind {
        CaptureProviderKind::MetadataOnly
    }

    fn capture(
        &self,
        _hwnd: windows_sys::Win32::Foundation::HWND,
        meta: &WindowFrameMeta,
    ) -> Result<ProviderCapture, String> {
        if meta.width == 0 || meta.height == 0 {
            return Err("empty_frame".to_string());
        }
        Ok(ProviderCapture {
            effective_capture_provider: hyperio::stream::CaptureProvider::MetadataOnly,
            capture_backend: hyperio::stream::CaptureBackend::MetadataOnly,
            pixel_format: "metadata_only".to_string(),
            bytes_len: 0,
            preview_png: None,
            fallback_reason: None,
        })
    }
}

impl PixelCaptureProvider for GdiCompatProvider {
    fn kind(&self) -> CaptureProviderKind {
        CaptureProviderKind::GdiCompat
    }

    fn capture(
        &self,
        hwnd: windows_sys::Win32::Foundation::HWND,
        meta: &WindowFrameMeta,
    ) -> Result<ProviderCapture, String> {
        if meta.width == 0 || meta.height == 0 {
            return Err("empty_frame".to_string());
        }

        let png = capture_window_preview_png(hwnd, meta.width, meta.height)?;
        Ok(ProviderCapture {
            effective_capture_provider: hyperio::stream::CaptureProvider::WindowsGraphicsCapture,
            capture_backend: hyperio::stream::CaptureBackend::GdiCompat,
            pixel_format: "png_rgba8_gdi_compat".to_string(),
            bytes_len: png.len(),
            preview_png: Some(png),
            fallback_reason: None,
        })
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
    ) -> Result<ProviderCapture, String> {
        if meta.width == 0 || meta.height == 0 {
            return Err("empty_frame".to_string());
        }

        if !windows_graphics_capture_supported() {
            return Err("wgc_not_supported_on_this_system".to_string());
        }

        Err("windows_graphics_capture_not_implemented".to_string())
    }
}

pub(crate) fn windows_graphics_capture_supported() -> bool {
    #[cfg(windows)]
    {
        matches!(windows::Graphics::Capture::GraphicsCaptureSession::IsSupported(), Ok(true))
    }

    #[cfg(not(windows))]
    {
        false
    }
}

fn preview_registry() -> &'static Mutex<HashMap<String, WindowStreamPreview>> {
    static REGISTRY: OnceLock<Mutex<HashMap<String, WindowStreamPreview>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

fn snapshot_registry() -> &'static Mutex<HashMap<String, WindowStreamFrameSnapshot>> {
    static REGISTRY: OnceLock<Mutex<HashMap<String, WindowStreamFrameSnapshot>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

fn frame_resource_registry() -> &'static Mutex<HashMap<String, WindowFrameResource>> {
    static REGISTRY: OnceLock<Mutex<HashMap<String, WindowFrameResource>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(crate) fn get_window_stream_preview(session_id: &str) -> Option<WindowStreamPreview> {
    preview_registry().lock().ok()?.get(session_id).cloned()
}

pub(crate) fn list_window_stream_previews(session_ids: &[String]) -> Vec<WindowStreamPreview> {
    let Ok(registry) = preview_registry().lock() else {
        return Vec::new();
    };

    session_ids.iter().filter_map(|session_id| registry.get(session_id).cloned()).collect()
}

pub(crate) fn list_window_stream_frame_snapshots(
    session_ids: &[String],
) -> Vec<WindowStreamFrameSnapshot> {
    let Ok(registry) = snapshot_registry().lock() else {
        return Vec::new();
    };

    session_ids.iter().filter_map(|session_id| registry.get(session_id).cloned()).collect()
}

pub(crate) fn get_frame_resource(resource_id: &str) -> Option<WindowFrameResource> {
    frame_resource_registry().lock().ok()?.get(resource_id).cloned()
}

fn update_window_stream_preview(
    session_id: &str,
    png_bytes: &[u8],
    ts_ms: u64,
    width: u32,
    height: u32,
    pixel_format: &str,
    bytes_len: usize,
) {
    let data_url = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png_bytes)
    );
    let resource_id = format!("{session_id}:{ts_ms}");
    if let Ok(mut registry) = preview_registry().lock() {
        registry.insert(
            session_id.to_string(),
            WindowStreamPreview {
                session_id: session_id.to_string(),
                data_url: data_url.clone(),
                updated_at_ms: ts_ms,
                width,
                height,
            },
        );
    }
    if let Ok(mut registry) = snapshot_registry().lock() {
        registry.insert(
            session_id.to_string(),
            WindowStreamFrameSnapshot {
                session_id: session_id.to_string(),
                resource_id: resource_id.clone(),
                updated_at_ms: ts_ms,
                width,
                height,
                pixel_format: pixel_format.to_string(),
                bytes_len,
            },
        );
    }
    if let Ok(mut registry) = frame_resource_registry().lock() {
        let prefix = format!("{session_id}:");
        registry.retain(|existing_resource_id, _| !existing_resource_id.starts_with(&prefix));
        registry.insert(
            resource_id.clone(),
            WindowFrameResource {
                resource_id,
                data_url,
                mime_type: "image/png".to_string(),
                bytes_len,
                updated_at_ms: ts_ms,
            },
        );
    }
}

fn remove_window_stream_preview(session_id: &str) {
    if let Ok(mut registry) = preview_registry().lock() {
        registry.remove(session_id);
    }
    if let Ok(mut registry) = snapshot_registry().lock() {
        registry.remove(session_id);
    }
    if let Ok(mut registry) = frame_resource_registry().lock() {
        let prefix = format!("{session_id}:");
        registry.retain(|resource_id, _| !resource_id.starts_with(&prefix));
    }
}

pub(crate) fn clear_window_stream_preview(session_id: &str) {
    remove_window_stream_preview(session_id);
}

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

fn selected_capture_provider(
    provider: hyperio::stream::CaptureProvider,
) -> Box<dyn PixelCaptureProvider> {
    match provider {
        hyperio::stream::CaptureProvider::WindowsGraphicsCapture => {
            Box::new(WindowsGraphicsCaptureProvider)
        }
        hyperio::stream::CaptureProvider::MetadataOnly => Box::new(MetadataOnlyProvider),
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

fn capture_frame(
    hwnd: windows_sys::Win32::Foundation::HWND,
    meta: &WindowFrameMeta,
    provider: hyperio::stream::CaptureProvider,
) -> Result<ProviderCapture, String> {
    let capture_provider = selected_capture_provider(provider);
    match capture_provider.capture(hwnd, meta) {
        Ok(result) => Ok(result),
        Err(error) if capture_provider.kind() == CaptureProviderKind::WindowsGraphicsCapture => {
            hyperio::core::log::append_console_log_line(&format!(
                "[window_capture] provider=wgc fallback=gdi_compat reason={error}"
            ));
            match GdiCompatProvider.capture(hwnd, meta) {
                Ok(mut fallback) => {
                    fallback.fallback_reason = Some(error);
                    Ok(fallback)
                }
                Err(gdi_error) => {
                    let combined_error = format!("{error}; gdi_compat_failed:{gdi_error}");
                    hyperio::core::log::append_console_log_line(&format!(
                        "[window_capture] provider=wgc fallback=metadata_only reason={combined_error}"
                    ));
                    let mut fallback = MetadataOnlyProvider.capture(hwnd, meta)?;
                    fallback.fallback_reason = Some(combined_error);
                    Ok(fallback)
                }
            }
        }
        Err(error) => Err(error),
    }
}

fn capture_once(
    window_id: &str,
    provider: hyperio::stream::CaptureProvider,
) -> Result<CaptureOutput, String> {
    let Some(hwnd) = parse_window_handle(window_id) else {
        return Err("invalid_window_handle".to_string());
    };

    let meta = query_window_frame_meta(hwnd)?;
    let capture = capture_frame(hwnd, &meta, provider)?;

    Ok(CaptureOutput {
        frame: hyperio::stream::CapturedFrame {
            meta: hyperio::stream::CapturedFrameMeta {
                ts_ms: meta.ts_ms,
                width: meta.width,
                height: meta.height,
                source_x: meta.source_x,
                source_y: meta.source_y,
                minimized: meta.minimized,
            },
            effective_capture_provider: capture.effective_capture_provider,
            capture_backend: capture.capture_backend,
            pixel_format: capture.pixel_format,
            bytes_len: capture.bytes_len,
            preview_available: capture.preview_png.is_some(),
            preview_updated_at_ms: capture.preview_png.as_ref().map(|_| meta.ts_ms),
            fallback_reason: capture.fallback_reason,
        },
        preview_png: capture.preview_png,
    })
}

fn capture_window_preview_png(
    hwnd: windows_sys::Win32::Foundation::HWND,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    let rgba = capture_window_rgba(hwnd, width, height)?;
    let mut out = Cursor::new(Vec::new());
    let encoder = PngEncoder::new(&mut out);
    encoder
        .write_image(&rgba, width, height, ColorType::Rgba8.into())
        .map_err(|error| format!("encode_png_failed:{error}"))?;
    Ok(out.into_inner())
}

fn capture_window_rgba(
    hwnd: windows_sys::Win32::Foundation::HWND,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleBitmap,
        CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits, GetWindowDC,
        HBITMAP, HDC, HGDIOBJ, ReleaseDC, SRCCOPY, SelectObject,
    };
    if width == 0 || height == 0 {
        return Err("empty_frame".to_string());
    }

    let width_i32 = i32::try_from(width).map_err(|_| "frame_too_wide".to_string())?;
    let height_i32 = i32::try_from(height).map_err(|_| "frame_too_tall".to_string())?;
    let bytes_len = usize::try_from(width)
        .ok()
        .and_then(|w| usize::try_from(height).ok().map(|h| w.saturating_mul(h)))
        .map(|pixel_count| pixel_count.saturating_mul(4))
        .ok_or_else(|| "frame_allocation_overflow".to_string())?;

    unsafe {
        let window_dc: HDC = GetWindowDC(hwnd);
        if window_dc.is_null() {
            return Err("get_window_dc_failed".to_string());
        }

        let memory_dc: HDC = CreateCompatibleDC(window_dc);
        if memory_dc.is_null() {
            ReleaseDC(hwnd, window_dc);
            return Err("create_compatible_dc_failed".to_string());
        }

        let bitmap: HBITMAP = CreateCompatibleBitmap(window_dc, width_i32, height_i32);
        if bitmap.is_null() {
            DeleteDC(memory_dc);
            ReleaseDC(hwnd, window_dc);
            return Err("create_bitmap_failed".to_string());
        }

        let previous = SelectObject(memory_dc, bitmap as HGDIOBJ);
        if previous.is_null() {
            DeleteObject(bitmap as HGDIOBJ);
            DeleteDC(memory_dc);
            ReleaseDC(hwnd, window_dc);
            return Err("select_bitmap_failed".to_string());
        }

        let blit_ok =
            BitBlt(memory_dc, 0, 0, width_i32, height_i32, window_dc, 0, 0, SRCCOPY | CAPTUREBLT);
        if blit_ok == 0 {
            SelectObject(memory_dc, previous);
            DeleteObject(bitmap as HGDIOBJ);
            DeleteDC(memory_dc);
            ReleaseDC(hwnd, window_dc);
            return Err("capture_blit_failed".to_string());
        }

        let mut bitmap_info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width_i32,
                biHeight: -height_i32,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            bmiColors: [Default::default(); 1],
        };
        let mut bgra = vec![0u8; bytes_len];
        let rows = GetDIBits(
            memory_dc,
            bitmap,
            0,
            height,
            bgra.as_mut_ptr().cast(),
            &mut bitmap_info,
            DIB_RGB_COLORS,
        );

        SelectObject(memory_dc, previous);
        DeleteObject(bitmap as HGDIOBJ);
        DeleteDC(memory_dc);
        ReleaseDC(hwnd, window_dc);

        if rows == 0 {
            return Err("get_dibits_failed".to_string());
        }

        for pixel in bgra.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }

        Ok(bgra)
    }
}

pub(crate) fn spawn_window_capture_monitor(session_id: String, window_id: String) {
    std::thread::spawn(move || {
        let _ = hyperio::stream::mark_window_streaming(&session_id);

        loop {
            let Some(runtime) = hyperio::stream::get_window_stream_runtime(&session_id) else {
                remove_window_stream_preview(&session_id);
                return;
            };
            if runtime.state == hyperio::stream::WindowStreamState::Stopped
                || runtime.state == hyperio::stream::WindowStreamState::Failed
            {
                remove_window_stream_preview(&session_id);
                return;
            }

            match capture_once(&window_id, runtime.capture_provider) {
                Ok(capture) => {
                    if let Some(preview_png) = capture.preview_png.as_ref() {
                        update_window_stream_preview(
                            &session_id,
                            preview_png,
                            capture.frame.meta.ts_ms,
                            capture.frame.meta.width,
                            capture.frame.meta.height,
                            &capture.frame.pixel_format,
                            capture.frame.bytes_len,
                        );
                    }
                    let _ = hyperio::stream::submit_captured_frame(&session_id, capture.frame);
                }
                Err(error) => {
                    remove_window_stream_preview(&session_id);
                    let _ = hyperio::stream::fail_window_stream(&session_id, error);
                    return;
                }
            }

            std::thread::sleep(std::time::Duration::from_millis(250));
        }
    });
}
