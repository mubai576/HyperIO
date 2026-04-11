use std::collections::HashMap;
use std::io::Cursor;
use std::sync::{Mutex, OnceLock};

use HyperIO as hyperio;
use base64::Engine;
use image::codecs::png::PngEncoder;
use image::{ColorType, ImageEncoder};

use crate::window_capture::native_stream::{
    spawn_native_stream_worker, NativeStreamWorkerConfig, NativeStreamWorkerHandle, PendingFrame,
};

#[derive(Clone, Debug, serde::Serialize)]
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
    pub width: u32,
    pub height: u32,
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
    frame_width: u32,
    frame_height: u32,
    pixel_format: String,
    bytes_len: usize,
    raw_rgba: Option<Vec<u8>>,
    preview_png: Option<Vec<u8>>,
    fallback_reason: Option<String>,
}

struct CaptureOutput {
    frame: hyperio::stream::CapturedFrame,
    raw_rgba: Option<Vec<u8>>,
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
            frame_width: meta.width,
            frame_height: meta.height,
            pixel_format: "metadata_only".to_string(),
            bytes_len: 0,
            raw_rgba: None,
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

        let rgba = capture_window_rgba(hwnd, meta.width, meta.height)?;
        let png = encode_rgba_png(&rgba, meta.width, meta.height, "encode_png_failed")?;
        Ok(ProviderCapture {
            effective_capture_provider: hyperio::stream::CaptureProvider::WindowsGraphicsCapture,
            capture_backend: hyperio::stream::CaptureBackend::GdiCompat,
            frame_width: meta.width,
            frame_height: meta.height,
            pixel_format: "png_rgba8_gdi_compat".to_string(),
            bytes_len: png.len(),
            raw_rgba: Some(rgba),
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
        hwnd: windows_sys::Win32::Foundation::HWND,
        meta: &WindowFrameMeta,
    ) -> Result<ProviderCapture, String> {
        if meta.width == 0 || meta.height == 0 {
            return Err("empty_frame".to_string());
        }

        if !windows_graphics_capture_supported() {
            return Err("wgc_not_supported_on_this_system".to_string());
        }

        let capture_item = try_create_wgc_capture_item(hwnd)?;
        let size =
            capture_item.Size().map_err(|error| format!("wgc_item_size_query_failed:{error}"))?;
        if size.Width <= 0 || size.Height <= 0 {
            return Err("wgc_item_has_empty_size".to_string());
        }
        let capture = capture_window_frame_wgc(&capture_item, size.Width, size.Height)?;
        Ok(ProviderCapture {
            effective_capture_provider: hyperio::stream::CaptureProvider::WindowsGraphicsCapture,
            capture_backend: hyperio::stream::CaptureBackend::WindowsGraphicsCapture,
            frame_width: capture.width,
            frame_height: capture.height,
            pixel_format: "png_rgba8_wgc".to_string(),
            bytes_len: capture.png.len(),
            raw_rgba: Some(capture.rgba),
            preview_png: Some(capture.png),
            fallback_reason: None,
        })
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

pub(crate) fn windows_graphics_capture_ready() -> bool {
    windows_graphics_capture_supported()
}

fn dll_available(name: &str) -> bool {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::sync::OnceLock;
    use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;

    static CACHE: OnceLock<std::sync::Mutex<std::collections::HashMap<String, bool>>> =
        OnceLock::new();

    if let Some(value) = CACHE
        .get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
        .lock()
        .ok()
        .and_then(|cache| cache.get(name).copied())
    {
        return value;
    }

    let wide = OsStr::new(name)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect::<Vec<u16>>();
    let handle = unsafe { LoadLibraryW(wide.as_ptr()) };
    let available = !handle.is_null();
    if let Ok(mut cache) = CACHE
        .get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
        .lock()
    {
        cache.insert(name.to_string(), available);
    }
    available
}

#[cfg(windows)]
#[derive(Clone, Debug, Default)]
struct HevcEncoderProbe {
    hardware_encoder_count: u32,
    software_encoder_count: u32,
    activation_ready: bool,
    reason: Option<String>,
}

#[cfg(windows)]
fn hevc_encoder_probe() -> HevcEncoderProbe {
    static PROBE: OnceLock<HevcEncoderProbe> = OnceLock::new();
    PROBE.get_or_init(run_hevc_encoder_probe).clone()
}

#[cfg(windows)]
fn run_hevc_encoder_probe() -> HevcEncoderProbe {
    use windows::Win32::Media::MediaFoundation::{
        IMFTransform, MF_VERSION, MFMediaType_Video, MFShutdown, MFSTARTUP_LITE, MFStartup,
        MFT_ENUM_FLAG_HARDWARE, MFT_ENUM_FLAG_SYNCMFT, MFT_REGISTER_TYPE_INFO, MFVideoFormat_HEVC,
    };
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

    let mut should_uninitialize = false;
    if let Err(error) = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok() } {
        let code = format!("{:?}", error.code());
        if !code.contains("RPC_E_CHANGED_MODE") {
            return HevcEncoderProbe {
                reason: Some(format!("co_initialize_failed:{error}")),
                ..HevcEncoderProbe::default()
            };
        }
    } else {
        should_uninitialize = true;
    }

    if let Err(error) = unsafe { MFStartup(MF_VERSION, MFSTARTUP_LITE) } {
        if should_uninitialize {
            unsafe { CoUninitialize() };
        }
        return HevcEncoderProbe {
            reason: Some(format!("mf_startup_failed:{error}")),
            ..HevcEncoderProbe::default()
        };
    }

    let result = (|| {
        let output_type = MFT_REGISTER_TYPE_INFO {
            guidMajorType: MFMediaType_Video,
            guidSubtype: MFVideoFormat_HEVC,
        };

        let hardware = enum_hevc_encoder_activations(MFT_ENUM_FLAG_HARDWARE, &output_type)?;
        let software = enum_hevc_encoder_activations(MFT_ENUM_FLAG_SYNCMFT, &output_type)?;

        let activation_ready = if let Some(activate) = hardware.first().or_else(|| software.first()) {
            unsafe { activate.ActivateObject::<IMFTransform>() }
                .map(|_| true)
                .map_err(|error| format!("activate_encoder_failed:{error}"))?
        } else {
            false
        };

        Ok::<HevcEncoderProbe, String>(HevcEncoderProbe {
            hardware_encoder_count: hardware.len() as u32,
            software_encoder_count: software.len() as u32,
            activation_ready,
            reason: if hardware.is_empty() && software.is_empty() {
                Some("hevc_encoder_not_enumerated_via_media_foundation".to_string())
            } else if !activation_ready {
                Some("hevc_encoder_activation_failed".to_string())
            } else {
                None
            },
        })
    })();

    let _ = unsafe { MFShutdown() };
    if should_uninitialize {
        unsafe { CoUninitialize() };
    }

    result.unwrap_or_else(|reason| HevcEncoderProbe {
        reason: Some(reason),
        ..HevcEncoderProbe::default()
    })
}

#[cfg(windows)]
fn enum_hevc_encoder_activations(
    flags: windows::Win32::Media::MediaFoundation::MFT_ENUM_FLAG,
    output_type: &windows::Win32::Media::MediaFoundation::MFT_REGISTER_TYPE_INFO,
) -> Result<Vec<windows::Win32::Media::MediaFoundation::IMFActivate>, String> {
    use windows::Win32::Media::MediaFoundation::{IMFActivate, MFTEnum2, MFT_CATEGORY_VIDEO_ENCODER};
    use windows::Win32::System::Com::CoTaskMemFree;

    let mut activates_ptr: *mut Option<IMFActivate> = std::ptr::null_mut();
    let mut activate_count = 0u32;
    unsafe {
        MFTEnum2(
            MFT_CATEGORY_VIDEO_ENCODER,
            flags,
            None,
            Some(output_type as *const _),
            None::<&windows::Win32::Media::MediaFoundation::IMFAttributes>,
            &mut activates_ptr,
            &mut activate_count,
        )
    }
    .map_err(|error| format!("mft_enum2_failed:{error}"))?;

    if activates_ptr.is_null() || activate_count == 0 {
        return Ok(Vec::new());
    }

    let activations = unsafe {
        std::slice::from_raw_parts(activates_ptr, activate_count as usize)
            .iter()
            .filter_map(|activate| activate.clone())
            .collect::<Vec<_>>()
    };
    unsafe { CoTaskMemFree(Some(activates_ptr.cast())) };
    Ok(activations)
}

pub(crate) fn native_stream_capabilities() -> NativeStreamCapabilities {
    let wgc_supported = windows_graphics_capture_supported();
    let wgc_ready = windows_graphics_capture_ready();
    let mf_platform_available = dll_available("mfplat.dll");
    let probe = if mf_platform_available {
        Some(hevc_encoder_probe())
    } else {
        None
    };

    let h265_encoder_supported = probe
        .as_ref()
        .map(|probe| probe.hardware_encoder_count > 0 || probe.software_encoder_count > 0)
        .unwrap_or(false);
    let h265_encoder_ready = probe
        .as_ref()
        .map(|probe| probe.hardware_encoder_count > 0 && probe.activation_ready)
        .unwrap_or(false);
    let h265_encoder_reason = if !mf_platform_available {
        Some("media_foundation_platform_missing".to_string())
    } else {
        probe.and_then(|probe| probe.reason)
    };

    let native_streaming_supported = wgc_supported && h265_encoder_supported;
    let native_streaming_ready = wgc_ready && h265_encoder_ready;
    let native_streaming_reason = if !wgc_supported {
        Some("wgc_not_supported_on_this_system".to_string())
    } else if !wgc_ready {
        Some("wgc_backend_not_ready".to_string())
    } else {
        h265_encoder_reason.clone()
    };
    let native_playback_supported = false;
    let native_playback_ready = false;
    let native_playback_reason = Some("native_playback_not_implemented".to_string());

    NativeStreamCapabilities {
        h265_encoder_supported,
        h265_encoder_ready,
        h265_encoder_reason,
        native_streaming_supported,
        native_streaming_ready,
        native_streaming_reason,
        native_playback_supported,
        native_playback_ready,
        native_playback_reason,
    }
}

fn try_create_wgc_capture_item(
    hwnd: windows_sys::Win32::Foundation::HWND,
) -> Result<windows::Graphics::Capture::GraphicsCaptureItem, String> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
        use windows::Win32::System::WinRT::RoGetActivationFactory;
        use windows::core::HSTRING;
        use windows::Graphics::Capture::GraphicsCaptureItem;
        use windows::UI::WindowId;

        if hwnd.is_null() {
            return Err("invalid_window_handle".to_string());
        }

        let window_id = WindowId { Value: hwnd as u64 };
        match GraphicsCaptureItem::TryCreateFromWindowId(window_id) {
            Ok(item) => Ok(item),
            Err(primary_error) => {
                let class_name: HSTRING = "Windows.Graphics.Capture.GraphicsCaptureItem".into();
                let interop = unsafe { RoGetActivationFactory::<IGraphicsCaptureItemInterop>(&class_name) }
                    .map_err(|error| {
                        format!(
                            "wgc_activation_factory_failed:{error}; primary={primary_error}"
                        )
                    })?;
                unsafe { interop.CreateForWindow::<GraphicsCaptureItem>(HWND(hwnd.cast())) }.map_err(
                    |error| format!("wgc_item_creation_failed:{primary_error}; interop={error}"),
                )
            }
        }
    }

    #[cfg(not(windows))]
    {
        let _ = hwnd;
        Err("wgc_not_supported_on_this_platform".to_string())
    }
}

#[cfg(windows)]
struct WgcBootstrap {
    d3d_device: windows::Win32::Graphics::Direct3D11::ID3D11Device,
    frame_pool: windows::Graphics::Capture::Direct3D11CaptureFramePool,
    session: windows::Graphics::Capture::GraphicsCaptureSession,
}

#[cfg(windows)]
fn try_close_winrt<T>(value: &T)
where
    T: windows::core::Interface,
{
    use windows::Foundation::IClosable;

    if let Ok(closable) = value.cast::<IClosable>() {
        let _ = closable.Close();
    }
}

#[cfg(windows)]
fn try_create_wgc_bootstrap(
    item: &windows::Graphics::Capture::GraphicsCaptureItem,
    width: i32,
    height: i32,
) -> Result<WgcBootstrap, String> {
    use windows::Graphics::Capture::Direct3D11CaptureFramePool;
    use windows::Graphics::DirectX::DirectXPixelFormat;
    use windows::Graphics::SizeInt32;

    if width <= 0 || height <= 0 {
        return Err("wgc_bootstrap_empty_size".to_string());
    }

    let (d3d_device, device) = try_create_wgc_direct3d_device()?;
    let size = SizeInt32 { Width: width, Height: height };
    let frame_pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
        &device,
        DirectXPixelFormat::B8G8R8A8UIntNormalized,
        2,
        size,
    )
    .map_err(|error| format!("wgc_frame_pool_creation_failed:{error}"))?;
    let session = frame_pool
        .CreateCaptureSession(item)
        .map_err(|error| format!("wgc_capture_session_creation_failed:{error}"))?;
    session
        .SetIsCursorCaptureEnabled(false)
        .map_err(|error| format!("wgc_cursor_capture_config_failed:{error}"))?;
    session.StartCapture().map_err(|error| format!("wgc_start_capture_failed:{error}"))?;

    Ok(WgcBootstrap { d3d_device, frame_pool, session })
}

#[cfg(windows)]
fn capture_window_frame_wgc(
    item: &windows::Graphics::Capture::GraphicsCaptureItem,
    width: i32,
    height: i32,
) -> Result<WgcCapturedFrame, String> {
    let bootstrap = try_create_wgc_bootstrap(item, width, height)?;
    let frame = try_acquire_wgc_frame(&bootstrap.frame_pool)?;
    let capture_result = (|| {
        let content_size = frame
            .ContentSize()
            .map_err(|error| format!("wgc_frame_content_size_failed:{error}"))?;
        let capture_width = content_size.Width.max(1) as u32;
        let capture_height = content_size.Height.max(1) as u32;
        let surface =
            frame.Surface().map_err(|error| format!("wgc_frame_surface_failed:{error}"))?;
        let encode_result = (|| {
            let rgba = readback_wgc_surface_rgba(
                &bootstrap.d3d_device,
                &surface,
                capture_width,
                capture_height,
            )?;
            let png = encode_rgba_png(&rgba, capture_width, capture_height, "wgc_encode_png_failed")?;

            Ok(WgcCapturedFrame {
                width: capture_width,
                height: capture_height,
                rgba,
                png,
            })
        })();

        try_close_winrt(&surface);
        encode_result
    })();

    try_close_winrt(&frame);
    try_close_winrt(&bootstrap.session);
    try_close_winrt(&bootstrap.frame_pool);

    capture_result
}

#[cfg(windows)]
fn try_acquire_wgc_frame(
    frame_pool: &windows::Graphics::Capture::Direct3D11CaptureFramePool,
) -> Result<windows::Graphics::Capture::Direct3D11CaptureFrame, String> {
    for _ in 0..12 {
        match frame_pool.TryGetNextFrame() {
            Ok(frame) => return Ok(frame),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(16)),
        }
    }

    frame_pool.TryGetNextFrame().map_err(|error| format!("wgc_try_get_next_frame_failed:{error}"))
}

#[cfg(windows)]
fn readback_wgc_surface_rgba(
    d3d_device: &windows::Win32::Graphics::Direct3D11::ID3D11Device,
    surface: &windows::Graphics::DirectX::Direct3D11::IDirect3DSurface,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    use windows::Win32::Graphics::Direct3D11::{
        D3D11_CPU_ACCESS_READ, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_TEXTURE2D_DESC,
        D3D11_USAGE_STAGING, ID3D11Resource, ID3D11Texture2D,
    };
    use windows::Win32::System::WinRT::Direct3D11::IDirect3DDxgiInterfaceAccess;
    use windows::core::Interface;

    let access: IDirect3DDxgiInterfaceAccess =
        surface.cast().map_err(|error| format!("wgc_surface_access_cast_failed:{error}"))?;
    let source_texture: ID3D11Texture2D = unsafe { access.GetInterface() }
        .map_err(|error| format!("wgc_surface_texture_failed:{error}"))?;

    let mut source_desc = D3D11_TEXTURE2D_DESC::default();
    unsafe { source_texture.GetDesc(&mut source_desc) };
    let copy_width = width.min(source_desc.Width).max(1);
    let copy_height = height.min(source_desc.Height).max(1);

    let staging_desc = D3D11_TEXTURE2D_DESC {
        Width: source_desc.Width,
        Height: source_desc.Height,
        MipLevels: 1,
        ArraySize: 1,
        Format: source_desc.Format,
        SampleDesc: source_desc.SampleDesc,
        Usage: D3D11_USAGE_STAGING,
        BindFlags: Default::default(),
        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
        MiscFlags: Default::default(),
    };

    let mut staging_texture: Option<ID3D11Texture2D> = None;
    unsafe { d3d_device.CreateTexture2D(&staging_desc, None, Some(&mut staging_texture)) }
        .map_err(|error| format!("wgc_staging_texture_creation_failed:{error}"))?;
    let staging_texture = staging_texture
        .ok_or_else(|| "wgc_staging_texture_creation_failed:null_texture".to_string())?;

    let staging_resource: ID3D11Resource = staging_texture
        .cast()
        .map_err(|error| format!("wgc_staging_resource_cast_failed:{error}"))?;
    let source_resource: ID3D11Resource = source_texture
        .cast()
        .map_err(|error| format!("wgc_source_resource_cast_failed:{error}"))?;
    let context = unsafe { d3d_device.GetImmediateContext() }
        .map_err(|error| format!("wgc_immediate_context_failed:{error}"))?;
    unsafe {
        context.CopyResource(&staging_resource, &source_resource);
    }

    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
    unsafe { context.Map(&staging_resource, 0, D3D11_MAP_READ, 0, Some(&mut mapped)) }
        .map_err(|error| format!("wgc_map_staging_texture_failed:{error}"))?;
    let rgba = readback_mapped_bgra_surface(mapped, copy_width, copy_height);
    unsafe {
        context.Unmap(&staging_resource, 0);
    }
    rgba
}

#[cfg(windows)]
fn readback_mapped_bgra_surface(
    mapped: windows::Win32::Graphics::Direct3D11::D3D11_MAPPED_SUBRESOURCE,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    if mapped.pData.is_null() || width == 0 || height == 0 {
        return Err("wgc_mapped_surface_empty".to_string());
    }

    let width_usize = usize::try_from(width).map_err(|_| "wgc_frame_too_wide".to_string())?;
    let height_usize = usize::try_from(height).map_err(|_| "wgc_frame_too_tall".to_string())?;
    let row_len = width_usize.saturating_mul(4);
    let row_pitch =
        usize::try_from(mapped.RowPitch).map_err(|_| "wgc_invalid_row_pitch".to_string())?;
    if row_pitch < row_len {
        return Err("wgc_row_pitch_too_small".to_string());
    }

    let mut rgba = vec![0u8; width_usize.saturating_mul(height_usize).saturating_mul(4)];
    for y in 0..height_usize {
        let src_offset = y.saturating_mul(row_pitch);
        let dst_offset = y.saturating_mul(row_len);
        let src_row = unsafe {
            std::slice::from_raw_parts((mapped.pData as *const u8).add(src_offset), row_len)
        };
        let dst_row = &mut rgba[dst_offset..dst_offset + row_len];
        for (src_pixel, dst_pixel) in src_row.chunks_exact(4).zip(dst_row.chunks_exact_mut(4)) {
            dst_pixel[0] = src_pixel[2];
            dst_pixel[1] = src_pixel[1];
            dst_pixel[2] = src_pixel[0];
            dst_pixel[3] = src_pixel[3];
        }
    }

    Ok(rgba)
}

#[cfg(windows)]
fn try_create_wgc_direct3d_device() -> Result<
    (
        windows::Win32::Graphics::Direct3D11::ID3D11Device,
        windows::Graphics::DirectX::Direct3D11::IDirect3DDevice,
    ),
    String,
> {
    use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
    use windows::Win32::Graphics::Direct3D::{
        D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_11_0,
        D3D_FEATURE_LEVEL_11_1,
    };
    use windows::Win32::Graphics::Direct3D11::{
        D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device,
    };
    use windows::Win32::Graphics::Dxgi::IDXGIDevice;
    use windows::Win32::System::WinRT::Direct3D11::CreateDirect3D11DeviceFromDXGIDevice;
    use windows::core::Interface;

    fn create_d3d11_device_with_driver(
        driver_type: windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE,
        feature_levels: &[windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL],
    ) -> Result<ID3D11Device, String> {
        use windows::Win32::Foundation::HMODULE;

        let mut d3d_device = None;
        let mut feature_level = windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL(0);
        unsafe {
            D3D11CreateDevice(
                None::<&windows::Win32::Graphics::Dxgi::IDXGIAdapter>,
                driver_type,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(feature_levels),
                D3D11_SDK_VERSION,
                Some(&mut d3d_device),
                Some(&mut feature_level),
                None,
            )
        }
        .map_err(|error| format!("wgc_d3d11_device_creation_failed:{driver_type:?}:{error}"))?;
        d3d_device.ok_or_else(|| "wgc_d3d11_device_creation_failed:null_device".to_string())
    }

    let feature_levels: [D3D_FEATURE_LEVEL; 2] = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0];

    let d3d_device = create_d3d11_device_with_driver(D3D_DRIVER_TYPE_HARDWARE, &feature_levels)
        .or_else(|_| create_d3d11_device_with_driver(D3D_DRIVER_TYPE_WARP, &feature_levels))?;
    let dxgi_device: IDXGIDevice =
        d3d_device.cast().map_err(|error| format!("wgc_dxgi_device_cast_failed:{error}"))?;
    let inspectable = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi_device) }
        .map_err(|error| format!("wgc_winrt_device_creation_failed:{error}"))?;
    let direct3d_device = inspectable
        .cast::<IDirect3DDevice>()
        .map_err(|error| format!("wgc_direct3d_device_cast_failed:{error}"))?;
    Ok((d3d_device, direct3d_device))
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
                width,
                height,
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
    let capture_started_at_ms = now_ms();
    let Some(hwnd) = parse_window_handle(window_id) else {
        return Err("invalid_window_handle".to_string());
    };

    let meta = query_window_frame_meta(hwnd)?;
    let capture = capture_frame(hwnd, &meta, provider)?;
    let capture_duration_ms = now_ms().saturating_sub(capture_started_at_ms);
    let capture_error = capture.fallback_reason.clone();

    Ok(CaptureOutput {
        frame: hyperio::stream::CapturedFrame {
            meta: hyperio::stream::CapturedFrameMeta {
                ts_ms: meta.ts_ms,
                width: capture.frame_width,
                height: capture.frame_height,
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
            capture_started_at_ms: Some(capture_started_at_ms),
            capture_duration_ms: Some(capture_duration_ms),
            capture_error,
        },
        raw_rgba: capture.raw_rgba,
        preview_png: capture.preview_png,
    })
}

fn encode_rgba_png(
    rgba: &[u8],
    width: u32,
    height: u32,
    error_context: &str,
) -> Result<Vec<u8>, String> {
    let mut out = Cursor::new(Vec::new());
    let encoder = PngEncoder::new(&mut out);
    encoder
        .write_image(rgba, width, height, ColorType::Rgba8.into())
        .map_err(|error| format!("{error_context}:{error}"))?;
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

    const PW_RENDERFULLCONTENT: u32 = 0x0000_0002;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn PrintWindow(
            hwnd: windows_sys::Win32::Foundation::HWND,
            hdc_blt: HDC,
            n_flags: u32,
        ) -> i32;
    }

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
        let print_ok = if blit_ok == 0 {
            let printed = PrintWindow(hwnd, memory_dc, PW_RENDERFULLCONTENT);
            if printed == 0 {
                let fallback = PrintWindow(hwnd, memory_dc, 0);
                if fallback == 0 {
                    SelectObject(memory_dc, previous);
                    DeleteObject(bitmap as HGDIOBJ);
                    DeleteDC(memory_dc);
                    ReleaseDC(hwnd, window_dc);
                    return Err("capture_blit_failed; print_window_failed".to_string());
                }
                fallback
            } else {
                printed
            }
        } else {
            1
        };
        if blit_ok == 0 && print_ok == 0 {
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

pub(crate) fn spawn_window_capture_monitor(
    state: std::sync::Arc<hyperio::AppState>,
    session_id: String,
    window_id: String,
) {
    std::thread::spawn(move || {
        let mut last_surface_sent_at_ms = 0u64;
        let mut last_preview_surface_at_ms = 0u64;
        let mut last_stats_sent_at_ms = 0u64;
        let mut last_stream_signature = String::new();
        let mut native_worker: Option<NativeStreamWorkerHandle> = None;
        let mut native_worker_signature = String::new();
        loop {
            let loop_started_at_ms = now_ms();
            let native_caps = native_stream_capabilities();
            let Some(runtime) = hyperio::stream::get_window_stream_runtime(&session_id) else {
                if let Some(worker) = native_worker.take() {
                    worker.close();
                }
                remove_window_stream_preview(&session_id);
                return;
            };
            if runtime.state == hyperio::stream::WindowStreamState::Stopped
                || runtime.state == hyperio::stream::WindowStreamState::Failed
            {
                if let Some(worker) = native_worker.take() {
                    worker.close();
                }
                remove_window_stream_preview(&session_id);
                return;
            }

            let worker_signature = format!(
                "{:?}:{}:{}:{}",
                runtime.preferred_codec,
                runtime.preferred_target_fps,
                native_caps.native_streaming_ready,
                native_caps.native_streaming_reason.clone().unwrap_or_default()
            );
            if native_worker.is_none() || native_worker_signature != worker_signature {
                if let Some(worker) = native_worker.take() {
                    worker.close();
                }
                native_worker = Some(spawn_native_stream_worker(NativeStreamWorkerConfig {
                    session_id: session_id.clone(),
                    preferred_codec: runtime.preferred_codec,
                    preferred_target_fps: runtime.preferred_target_fps,
                    native_streaming_ready: native_caps.native_streaming_ready,
                    native_streaming_reason: native_caps.native_streaming_reason.clone(),
                }));
                native_worker_signature = worker_signature;
            }

            match capture_once(&window_id, runtime.capture_provider) {
                Ok(capture) => {
                    let frame = capture.frame.clone();
                    if let Some(preview_png) = capture.preview_png.as_ref() {
                        update_window_stream_preview(
                            &session_id,
                            preview_png,
                            frame.meta.ts_ms,
                            frame.meta.width,
                            frame.meta.height,
                            &frame.pixel_format,
                            frame.bytes_len,
                        );
                    }
                    let mut runtime = match hyperio::stream::submit_captured_frame(&session_id, frame.clone())
                    {
                        Some(runtime) => runtime,
                        None => continue,
                    };
                    if let (Some(worker), Some(raw_rgba), Some(preview_png)) = (
                        native_worker.as_ref(),
                        capture.raw_rgba.as_ref(),
                        capture.preview_png.as_ref(),
                    )
                    {
                        worker.submit_frame(PendingFrame {
                            source_ts_ms: frame.meta.ts_ms,
                            width: frame.meta.width,
                            height: frame.meta.height,
                            pixel_format: frame.pixel_format.clone(),
                            raw_rgba: raw_rgba.clone(),
                            png_bytes: preview_png.clone(),
                        });
                    }
                    let worker_snapshot = native_worker.as_ref().map(|worker| worker.snapshot());
                    let mut playback_state = runtime.playback_state.clone();
                    let host_peer_id = state
                        .get_window_stream_session(&session_id)
                        .map(|session| session.host_peer_id)
                        .unwrap_or_default();
                    let peer_native_playback_ready = if host_peer_id.is_empty() {
                        false
                    } else {
                        state
                            .peers()
                            .into_iter()
                            .find(|peer| peer.id == host_peer_id)
                            .map(|peer| (peer.caps & hyperio::net::CAP_NATIVE_PLAYBACK) != 0)
                            .unwrap_or(false)
                    };
                    playback_state.supports_native_streaming = native_caps.native_streaming_ready;
                    playback_state.native_playback_ready = peer_native_playback_ready;
                    playback_state.native_playback_reason = if peer_native_playback_ready {
                        None
                    } else {
                        Some("remote_peer_missing_native_playback_capability".to_string())
                    };
                    if let Some(snapshot) = worker_snapshot.as_ref() {
                        playback_state.native_encoder_state = snapshot.encoder_state.clone();
                        playback_state.native_encoder_reason = snapshot.encoder_reason.clone();
                    } else {
                        playback_state.native_encoder_state = "worker_unavailable".to_string();
                        playback_state.native_encoder_reason =
                            Some("worker_unavailable".to_string());
                    }
                    if playback_state.active_path
                        != hyperio::stream::WindowStreamActivePath::NativeStreaming
                    {
                        playback_state.fallback_reason = playback_state
                            .native_encoder_reason
                            .clone()
                            .or_else(|| native_caps.native_streaming_reason.clone())
                            .or_else(|| Some("native_encoder_probe_ready_preview_fallback_active".to_string()));
                    }
                    runtime = hyperio::stream::update_window_stream_playback_state(
                        &session_id,
                        playback_state,
                    )
                    .unwrap_or(runtime);
                    if let Some(snapshot) = worker_snapshot.as_ref() {
                        let mut stats = runtime.transport_stats.clone();
                        if let Some(latency_ms) = snapshot.last_encode_latency_ms {
                            stats.encode_latency_ms = latency_ms;
                        }
                        if snapshot.encode_fps > 0.0 {
                            stats.encode_fps = snapshot.encode_fps;
                        }
                        stats.dropped_frames = stats.dropped_frames.max(snapshot.dropped_old_frames);
                        runtime = hyperio::stream::update_window_stream_transport_stats(
                            &session_id,
                            stats,
                        )
                        .unwrap_or(runtime);
                    }
                    if let Some(session) = state.get_window_stream_session(&session_id) {
                        if session.host_peer_id.is_empty() {
                            let elapsed_ms = now_ms().saturating_sub(loop_started_at_ms);
                            let interval_ms =
                                hyperio::stream::target_frame_interval_ms(runtime.preferred_target_fps);
                            if elapsed_ms < interval_ms {
                                std::thread::sleep(std::time::Duration::from_millis(
                                    interval_ms - elapsed_ms,
                                ));
                            }
                            continue;
                        }

                        let playback = runtime.playback_state.clone();
                        let stream_signature = format!(
                            "{:?}:{:?}:{}:{}x{}:{}:{}:{}:{}",
                            playback.active_path,
                            playback.negotiated_codec,
                            playback.target_fps,
                            playback.frame_width,
                            playback.frame_height,
                            playback.pixel_format,
                            playback.native_encoder_state,
                            playback.native_encoder_reason.clone().unwrap_or_default(),
                            playback
                                .fallback_reason
                                .clone()
                                .unwrap_or_default()
                        );

                        let start_payload = hyperio::net::protocol::WindowStreamStartPayloadV2 {
                            session_id: session.session_id.clone(),
                            codec: playback.negotiated_codec,
                            target_fps: playback.target_fps,
                            quality_profile: playback.quality_profile,
                            frame_width: playback.frame_width,
                            frame_height: playback.frame_height,
                            pixel_format: playback.pixel_format.clone(),
                            latency_mode: playback.latency_mode.clone(),
                            active_path: playback.active_path,
                            supports_native_streaming: playback.supports_native_streaming,
                            native_encoder_state: playback.native_encoder_state.clone(),
                            native_encoder_reason: playback.native_encoder_reason.clone(),
                            native_playback_ready: playback.native_playback_ready,
                            native_playback_reason: playback.native_playback_reason.clone(),
                            fallback_reason: playback.fallback_reason.clone(),
                        };
                        if last_stream_signature.is_empty() {
                            state.send_window_stream_start_v2(&session.host_peer_id, start_payload);
                            last_stream_signature = stream_signature.clone();
                        } else if last_stream_signature != stream_signature {
                            state.send_window_stream_reconfigure_v2(
                                &session.host_peer_id,
                                hyperio::net::protocol::WindowStreamReconfigurePayloadV2 {
                                    session_id: session.session_id.clone(),
                                    codec: playback.negotiated_codec,
                                    target_fps: playback.target_fps,
                                    quality_profile: playback.quality_profile,
                                    frame_width: playback.frame_width,
                                    frame_height: playback.frame_height,
                                    pixel_format: playback.pixel_format.clone(),
                                    latency_mode: playback.latency_mode.clone(),
                                    active_path: playback.active_path,
                                    supports_native_streaming: playback.supports_native_streaming,
                                    native_encoder_state: playback.native_encoder_state.clone(),
                                    native_encoder_reason: playback.native_encoder_reason.clone(),
                                    native_playback_ready: playback.native_playback_ready,
                                    native_playback_reason: playback.native_playback_reason.clone(),
                                    fallback_reason: playback.fallback_reason.clone(),
                                },
                            );
                            last_stream_signature = stream_signature;
                        }

                        if let Some(worker) = native_worker.as_ref()
                            && let Some(packet) = worker.take_latest_packet()
                        {
                            let frame_payload =
                                hyperio::net::protocol::WindowStreamFramePayloadV2 {
                                    session_id: session.session_id.clone(),
                                    frame_id: packet.meta.frame_id.clone(),
                                    codec: packet.meta.codec,
                                    ts_ms: packet.meta.ts_ms,
                                    source_ts_ms: packet.meta.source_ts_ms,
                                    width: packet.meta.width,
                                    height: packet.meta.height,
                                    pixel_format: packet.pixel_format.clone(),
                                    key_frame: packet.meta.key_frame,
                                    dropped_old_frames: worker
                                        .snapshot()
                                        .dropped_old_frames,
                                    bytes: packet.bytes.clone(),
                                };
                            state.send_window_stream_frame_v2(
                                &session.host_peer_id,
                                frame_payload.clone(),
                            );
                            let _ = hyperio::stream::register_encoded_frame(
                                &session.session_id,
                                hyperio::stream::EncodedFrameMeta {
                                    session_id: frame_payload.session_id,
                                    frame_id: frame_payload.frame_id,
                                    codec: frame_payload.codec,
                                    ts_ms: frame_payload.ts_ms,
                                    source_ts_ms: frame_payload.source_ts_ms,
                                    width: frame_payload.width,
                                    height: frame_payload.height,
                                    bytes_len: frame_payload.bytes.len(),
                                    key_frame: frame_payload.key_frame,
                                    dropped_old_frames: frame_payload.dropped_old_frames,
                                },
                                Some(now_ms().saturating_sub(frame.meta.ts_ms) as f32),
                            );
                        }

                        if frame.meta.ts_ms.saturating_sub(last_stats_sent_at_ms) >= 1000 {
                            let stats = runtime.transport_stats.clone();
                            let _ = hyperio::stream::update_window_stream_transport_stats(
                                &session.session_id,
                                stats.clone(),
                            );
                            state.send_window_stream_stats_v2(
                                &session.host_peer_id,
                                hyperio::net::protocol::WindowStreamStatsPayloadV2 {
                                    session_id: session.session_id.clone(),
                                    stats,
                                },
                            );
                            last_stats_sent_at_ms = frame.meta.ts_ms;
                        }

                        if frame.meta.ts_ms.saturating_sub(last_surface_sent_at_ms) >= 125 {
                            let preview_data_url = if frame
                                .meta
                                .ts_ms
                                .saturating_sub(last_preview_surface_at_ms)
                                >= 500
                            {
                                last_preview_surface_at_ms = frame.meta.ts_ms;
                                get_window_stream_preview(&session_id).map(|preview| {
                                    hyperio::stream::RemotePreviewFrame {
                                        data_url: Some(preview.data_url),
                                        width: preview.width,
                                        height: preview.height,
                                    }
                                })
                            } else {
                                None
                            };
                            if let Some(payload) =
                                state.build_remote_window_stream_payload(&session, preview_data_url)
                            {
                                state.send_window_stream_surface(&session.host_peer_id, payload);
                            } else {
                                state.send_window_stream_close(
                                    &session.host_peer_id,
                                    session.session_id,
                                );
                            }
                            last_surface_sent_at_ms = frame.meta.ts_ms;
                        }
                    }
                }
                Err(error) => {
                    if let Some(worker) = native_worker.take() {
                        worker.close();
                    }
                    remove_window_stream_preview(&session_id);
                    if let Some(session) = state.get_window_stream_session(&session_id)
                        && !session.host_peer_id.is_empty()
                    {
                        state.send_window_stream_close(&session.host_peer_id, session_id.clone());
                    }
                    let _ = hyperio::stream::fail_window_stream(&session_id, error);
                    return;
                }
            }

            let target_fps = hyperio::stream::get_window_stream_runtime(&session_id)
                .map(|runtime| runtime.preferred_target_fps)
                .unwrap_or(60);
            let interval_ms = hyperio::stream::target_frame_interval_ms(target_fps);
            let elapsed_ms = now_ms().saturating_sub(loop_started_at_ms);
            if elapsed_ms < interval_ms {
                std::thread::sleep(std::time::Duration::from_millis(interval_ms - elapsed_ms));
            }
        }
    });
}
#[cfg(windows)]
struct WgcCapturedFrame {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    png: Vec<u8>,
}
