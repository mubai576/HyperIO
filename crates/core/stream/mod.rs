use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, OnceLock};

use base64::Engine;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowStreamState {
    Starting,
    Streaming,
    Stopped,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureProvider {
    MetadataOnly,
    WindowsGraphicsCapture,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureBackend {
    MetadataOnly,
    GdiCompat,
    WindowsGraphicsCapture,
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum StreamCodec {
    #[default]
    Unknown,
    PngPreview,
    H265,
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum StreamQualityProfile {
    Low,
    #[default]
    Balanced,
    High,
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum WindowStreamActivePath {
    NativeStreaming,
    #[default]
    WebviewPreview,
    Fallback,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct EncodedFrameMeta {
    pub session_id: String,
    pub frame_id: String,
    pub codec: StreamCodec,
    pub ts_ms: u64,
    pub source_ts_ms: u64,
    pub width: u32,
    pub height: u32,
    pub bytes_len: usize,
    pub key_frame: bool,
    pub dropped_old_frames: u64,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct WindowStreamTransportStats {
    pub target_fps: u32,
    pub capture_fps: f32,
    pub encode_fps: f32,
    pub send_fps: f32,
    pub decode_fps: f32,
    pub render_fps: f32,
    pub encode_latency_ms: f32,
    pub transport_latency_ms: f32,
    pub dropped_frames: u64,
    pub current_bitrate_kbps: u32,
    pub sent_frames: u64,
    pub decoded_frames: u64,
    pub rendered_frames: u64,
    pub last_frame_bytes: usize,
    pub updated_at_ms: u64,
}

impl Default for WindowStreamTransportStats {
    fn default() -> Self {
        Self {
            target_fps: 60,
            capture_fps: 0.0,
            encode_fps: 0.0,
            send_fps: 0.0,
            decode_fps: 0.0,
            render_fps: 0.0,
            encode_latency_ms: 0.0,
            transport_latency_ms: 0.0,
            dropped_frames: 0,
            current_bitrate_kbps: 0,
            sent_frames: 0,
            decoded_frames: 0,
            rendered_frames: 0,
            last_frame_bytes: 0,
            updated_at_ms: 0,
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct WindowStreamPlaybackState {
    pub active_path: WindowStreamActivePath,
    pub negotiated_codec: StreamCodec,
    pub target_fps: u32,
    pub negotiated_fps: u32,
    pub quality_profile: StreamQualityProfile,
    pub frame_width: u32,
    pub frame_height: u32,
    pub pixel_format: String,
    pub latency_mode: String,
    pub supports_native_streaming: bool,
    pub native_encoder_state: String,
    pub native_encoder_reason: Option<String>,
    pub native_playback_ready: bool,
    pub native_playback_reason: Option<String>,
    pub fallback_reason: Option<String>,
}

impl Default for WindowStreamPlaybackState {
    fn default() -> Self {
        Self {
            active_path: WindowStreamActivePath::WebviewPreview,
            negotiated_codec: StreamCodec::Unknown,
            target_fps: 60,
            negotiated_fps: 0,
            quality_profile: StreamQualityProfile::Balanced,
            frame_width: 0,
            frame_height: 0,
            pixel_format: "unknown".to_string(),
            latency_mode: "low_latency".to_string(),
            supports_native_streaming: false,
            native_encoder_state: "disabled".to_string(),
            native_encoder_reason: Some("native_streaming_not_available".to_string()),
            native_playback_ready: false,
            native_playback_reason: Some("native_playback_not_negotiated".to_string()),
            fallback_reason: Some("native_streaming_not_available".to_string()),
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct WindowStreamRuntime {
    pub session_id: String,
    pub window_id: String,
    pub state: WindowStreamState,
    pub started_at_ms: u64,
    pub last_frame_ts_ms: Option<u64>,
    pub frame_count: u64,
    pub error: Option<String>,
    pub source_x: i32,
    pub source_y: i32,
    pub source_width: u32,
    pub source_height: u32,
    pub minimized: bool,
    pub capture_provider: CaptureProvider,
    pub effective_capture_provider: CaptureProvider,
    pub capture_backend: CaptureBackend,
    pub pixel_format: String,
    pub bytes_len: usize,
    pub preview_available: bool,
    pub preview_updated_at_ms: Option<u64>,
    pub fallback_reason: Option<String>,
    pub first_frame_latency_ms: Option<u64>,
    pub last_capture_started_at_ms: Option<u64>,
    pub last_capture_duration_ms: Option<u64>,
    pub consecutive_fallback_count: u64,
    pub last_capture_error: Option<String>,
    pub preferred_codec: StreamCodec,
    pub preferred_quality_profile: StreamQualityProfile,
    pub preferred_target_fps: u32,
    pub playback_state: WindowStreamPlaybackState,
    pub transport_stats: WindowStreamTransportStats,
    pub last_encoded_frame: Option<EncodedFrameMeta>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct CapturedFrameMeta {
    pub ts_ms: u64,
    pub width: u32,
    pub height: u32,
    pub source_x: i32,
    pub source_y: i32,
    pub minimized: bool,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct CapturedFrame {
    pub meta: CapturedFrameMeta,
    pub effective_capture_provider: CaptureProvider,
    pub capture_backend: CaptureBackend,
    pub pixel_format: String,
    pub bytes_len: usize,
    pub preview_available: bool,
    pub preview_updated_at_ms: Option<u64>,
    pub fallback_reason: Option<String>,
    pub capture_started_at_ms: Option<u64>,
    pub capture_duration_ms: Option<u64>,
    pub capture_error: Option<String>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct WindowStreamEvent {
    pub session_id: String,
    pub ts_ms: u64,
    pub event: String,
    pub capture_provider: CaptureProvider,
    pub effective_capture_provider: CaptureProvider,
    pub capture_backend: CaptureBackend,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct StartWindowStreamRequest {
    pub session_id: String,
    pub window_id: String,
    pub capture_provider: CaptureProvider,
    pub preferred_codec: StreamCodec,
    pub preferred_quality_profile: StreamQualityProfile,
    pub preferred_target_fps: u32,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RemoteWindowStreamSurface {
    pub session_id: String,
    pub host_peer_id: String,
    pub title: String,
    pub app_name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub frame_width: u32,
    pub frame_height: u32,
    pub crop_x: u32,
    pub crop_y: u32,
    pub crop_width: u32,
    pub crop_height: u32,
    pub stream_state: String,
    pub preview_data_url: Option<String>,
    pub updated_at_ms: u64,
    pub playback_state: WindowStreamPlaybackState,
    pub transport_stats: WindowStreamTransportStats,
    pub latest_frame_resource_id: Option<String>,
}

#[derive(Clone, Debug)]
pub struct RemotePreviewFrame {
    pub data_url: Option<String>,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RemoteWindowFrameResource {
    pub resource_id: String,
    pub data_url: String,
    pub mime_type: String,
    pub bytes_len: usize,
    pub updated_at_ms: u64,
    pub width: u32,
    pub height: u32,
    pub codec: StreamCodec,
}

fn runtime_registry() -> &'static Mutex<HashMap<String, WindowStreamRuntime>> {
    static REGISTRY: OnceLock<Mutex<HashMap<String, WindowStreamRuntime>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

fn event_registry() -> &'static Mutex<VecDeque<WindowStreamEvent>> {
    static REGISTRY: OnceLock<Mutex<VecDeque<WindowStreamEvent>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(VecDeque::with_capacity(512)))
}

fn remote_surface_registry() -> &'static Mutex<HashMap<String, RemoteWindowStreamSurface>> {
    static REGISTRY: OnceLock<Mutex<HashMap<String, RemoteWindowStreamSurface>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

fn remote_frame_resource_registry(
) -> &'static Mutex<HashMap<String, RemoteWindowFrameResource>> {
    static REGISTRY: OnceLock<Mutex<HashMap<String, RemoteWindowFrameResource>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn init() {
    let _ = runtime_registry();
    let _ = event_registry();
    let _ = remote_surface_registry();
    let _ = remote_frame_resource_registry();
    crate::logln!("[stream] init");
}

pub fn remote_surface_visible_size(surface: &RemoteWindowStreamSurface) -> (u32, u32) {
    let safe_frame_width = surface.frame_width.max(1) as u64;
    let safe_frame_height = surface.frame_height.max(1) as u64;
    let visible_width =
        ((surface.width as u64).saturating_mul(surface.crop_width as u64) / safe_frame_width)
            .max(1) as u32;
    let visible_height =
        ((surface.height as u64).saturating_mul(surface.crop_height as u64) / safe_frame_height)
            .max(1) as u32;
    (visible_width, visible_height)
}

pub fn apply_remote_window_stream_surface(surface: RemoteWindowStreamSurface) {
    if let Ok(mut registry) = remote_surface_registry().lock() {
        let current = registry.get(&surface.session_id).cloned();
        let preview_data_url = surface.preview_data_url.clone().or_else(|| {
            current
                .as_ref()
                .and_then(|value| value.preview_data_url.clone())
        });
        registry.insert(
            surface.session_id.clone(),
            RemoteWindowStreamSurface {
                preview_data_url,
                playback_state: current
                    .as_ref()
                    .map(|value| value.playback_state.clone())
                    .unwrap_or_else(|| surface.playback_state.clone()),
                transport_stats: current
                    .as_ref()
                    .map(|value| value.transport_stats.clone())
                    .unwrap_or_else(|| surface.transport_stats.clone()),
                latest_frame_resource_id: current
                    .as_ref()
                    .and_then(|value| value.latest_frame_resource_id.clone()),
                ..surface
            },
        );
    }
}

pub fn apply_remote_window_stream_start(
    session_id: &str,
    playback_state: WindowStreamPlaybackState,
) {
    update_remote_surface(session_id, |surface| {
        surface.playback_state = playback_state;
    });
}

pub fn apply_remote_window_stream_reconfigure(
    session_id: &str,
    playback_state: WindowStreamPlaybackState,
) {
    update_remote_surface(session_id, |surface| {
        surface.playback_state = playback_state;
    });
}

pub fn apply_remote_window_stream_stats(
    session_id: &str,
    transport_stats: WindowStreamTransportStats,
) {
    update_remote_surface(session_id, |surface| {
        surface.transport_stats = transport_stats;
    });
}

pub fn apply_remote_window_stream_frame(frame: EncodedFrameMeta, bytes: &[u8]) {
    let mime_type = match frame.codec {
        StreamCodec::PngPreview => "image/png",
        StreamCodec::H265 => "video/h265",
        StreamCodec::Unknown => "application/octet-stream",
    };
    let data_url = if bytes.is_empty() {
        None
    } else {
        Some(format!(
            "data:{mime_type};base64,{}",
            base64::engine::general_purpose::STANDARD.encode(bytes)
        ))
    };

    if let Some(data_url) = data_url.clone() {
        if let Ok(mut registry) = remote_frame_resource_registry().lock() {
            let prefix = format!("{}:", frame.session_id);
            registry.retain(|resource_id, _| !resource_id.starts_with(&prefix));
            registry.insert(
                frame.frame_id.clone(),
                RemoteWindowFrameResource {
                    resource_id: frame.frame_id.clone(),
                    data_url,
                    mime_type: mime_type.to_string(),
                    bytes_len: frame.bytes_len,
                    updated_at_ms: frame.ts_ms,
                    width: frame.width,
                    height: frame.height,
                    codec: frame.codec,
                },
            );
        }
    }

    let now = now_ms();
    update_remote_surface(&frame.session_id, |surface| {
        if data_url.is_some() {
            surface.latest_frame_resource_id = Some(frame.frame_id.clone());
        }
        if frame.codec == StreamCodec::PngPreview
            && let Some(data_url) = data_url.clone()
        {
            surface.preview_data_url = Some(data_url);
        }
        surface.playback_state.active_path = if bytes.is_empty() {
            WindowStreamActivePath::Fallback
        } else {
            WindowStreamActivePath::WebviewPreview
        };
        surface.playback_state.negotiated_codec = frame.codec;
        surface.playback_state.frame_width = frame.width;
        surface.playback_state.frame_height = frame.height;
        surface.transport_stats.transport_latency_ms =
            now.saturating_sub(frame.source_ts_ms) as f32;
        surface.transport_stats.decode_fps =
            fps_from_delta(surface.transport_stats.updated_at_ms, now);
        surface.transport_stats.render_fps = surface.transport_stats.decode_fps;
        surface.transport_stats.decoded_frames =
            surface.transport_stats.decoded_frames.saturating_add(1);
        surface.transport_stats.rendered_frames =
            surface.transport_stats.rendered_frames.saturating_add(1);
        surface.transport_stats.last_frame_bytes = frame.bytes_len;
        surface.transport_stats.current_bitrate_kbps = bitrate_kbps(
            frame.bytes_len,
            surface.transport_stats.decode_fps.max(1.0),
        );
        surface.transport_stats.updated_at_ms = now;
    });
}

pub fn remove_remote_window_stream_surface(session_id: &str) {
    if let Ok(mut registry) = remote_surface_registry().lock() {
        registry.remove(session_id);
    }
    if let Ok(mut registry) = remote_frame_resource_registry().lock() {
        let prefix = format!("{session_id}:");
        registry.retain(|resource_id, _| !resource_id.starts_with(&prefix));
    }
}

pub fn list_remote_window_stream_surfaces() -> Vec<RemoteWindowStreamSurface> {
    remote_surface_registry()
        .lock()
        .map(|registry| registry.values().cloned().collect())
        .unwrap_or_default()
}

pub fn get_remote_window_frame_resource(resource_id: &str) -> Option<RemoteWindowFrameResource> {
    remote_frame_resource_registry().lock().ok()?.get(resource_id).cloned()
}

fn push_event(event: WindowStreamEvent) {
    if let Ok(mut events) = event_registry().lock() {
        if events.len() >= 512 {
            let _ = events.pop_front();
        }
        events.push_back(event);
    }
}

pub fn start_window_stream(request: StartWindowStreamRequest) -> WindowStreamRuntime {
    let playback_state = WindowStreamPlaybackState {
        target_fps: request.preferred_target_fps.max(1),
        quality_profile: request.preferred_quality_profile,
        ..WindowStreamPlaybackState::default()
    };
    let runtime = WindowStreamRuntime {
        session_id: request.session_id.clone(),
        window_id: request.window_id,
        state: WindowStreamState::Starting,
        started_at_ms: now_ms(),
        last_frame_ts_ms: None,
        frame_count: 0,
        error: None,
        source_x: 0,
        source_y: 0,
        source_width: 0,
        source_height: 0,
        minimized: false,
        capture_provider: request.capture_provider,
        effective_capture_provider: request.capture_provider,
        capture_backend: CaptureBackend::MetadataOnly,
        pixel_format: "unknown".to_string(),
        bytes_len: 0,
        preview_available: false,
        preview_updated_at_ms: None,
        fallback_reason: None,
        first_frame_latency_ms: None,
        last_capture_started_at_ms: None,
        last_capture_duration_ms: None,
        consecutive_fallback_count: 0,
        last_capture_error: None,
        preferred_codec: request.preferred_codec,
        preferred_quality_profile: request.preferred_quality_profile,
        preferred_target_fps: request.preferred_target_fps.max(1),
        playback_state: playback_state.clone(),
        transport_stats: WindowStreamTransportStats {
            target_fps: request.preferred_target_fps.max(1),
            ..WindowStreamTransportStats::default()
        },
        last_encoded_frame: None,
    };

    if let Ok(mut registry) = runtime_registry().lock() {
        registry.insert(request.session_id.clone(), runtime.clone());
    }

    crate::logln!(
        "[stream] event=start session={} window={} provider={:?} target_fps={} preferred_codec={:?} quality={:?}",
        request.session_id,
        runtime.window_id,
        runtime.capture_provider,
        runtime.preferred_target_fps,
        runtime.preferred_codec,
        runtime.preferred_quality_profile
    );
    push_event(WindowStreamEvent {
        session_id: request.session_id,
        ts_ms: now_ms(),
        event: "start".to_string(),
        capture_provider: runtime.capture_provider,
        effective_capture_provider: runtime.effective_capture_provider,
        capture_backend: runtime.capture_backend,
        message: format!(
            "window={} provider={:?} target_fps={} preferred_codec={:?} quality={:?}",
            runtime.window_id,
            runtime.capture_provider,
            runtime.preferred_target_fps,
            runtime.preferred_codec,
            runtime.preferred_quality_profile
        ),
    });

    runtime
}

pub fn stop_window_stream(session_id: &str) {
    if let Ok(mut registry) = runtime_registry().lock()
        && let Some(runtime) = registry.get_mut(session_id)
    {
        runtime.state = WindowStreamState::Stopped;
        runtime.playback_state.active_path = WindowStreamActivePath::Fallback;
    }
    crate::logln!("[stream] stop session={session_id}");
}

pub fn mark_window_streaming(session_id: &str) -> Option<WindowStreamRuntime> {
    let mut updated = None;
    if let Ok(mut registry) = runtime_registry().lock()
        && let Some(runtime) = registry.get_mut(session_id)
    {
        let was_starting = runtime.state == WindowStreamState::Starting;
        runtime.state = WindowStreamState::Streaming;
        if was_starting {
            crate::logln!(
                "[stream] event=streaming session={} provider={:?}",
                session_id,
                runtime.capture_provider
            );
            push_event(WindowStreamEvent {
                session_id: session_id.to_string(),
                ts_ms: now_ms(),
                event: "streaming".to_string(),
                capture_provider: runtime.capture_provider,
                effective_capture_provider: runtime.effective_capture_provider,
                capture_backend: runtime.capture_backend,
                message: format!("provider={:?}", runtime.capture_provider),
            });
        }
        updated = Some(runtime.clone());
    }
    updated
}

pub fn record_stub_frame(session_id: &str) -> Option<WindowStreamRuntime> {
    let runtime = get_window_stream_runtime(session_id)?;
    submit_captured_frame(
        session_id,
        CapturedFrame {
            meta: CapturedFrameMeta {
                ts_ms: now_ms(),
                width: runtime.source_width.max(1),
                height: runtime.source_height.max(1),
                source_x: runtime.source_x,
                source_y: runtime.source_y,
                minimized: runtime.minimized,
            },
            pixel_format: runtime.pixel_format,
            bytes_len: runtime.bytes_len,
            effective_capture_provider: runtime.effective_capture_provider,
            capture_backend: runtime.capture_backend,
            preview_available: runtime.preview_available,
            preview_updated_at_ms: runtime.preview_updated_at_ms,
            fallback_reason: runtime.fallback_reason,
            capture_started_at_ms: runtime.last_capture_started_at_ms,
            capture_duration_ms: runtime.last_capture_duration_ms,
            capture_error: runtime.last_capture_error,
        },
    )
}

pub fn submit_captured_frame(
    session_id: &str,
    frame: CapturedFrame,
) -> Option<WindowStreamRuntime> {
    let mut updated = None;
    if let Ok(mut registry) = runtime_registry().lock()
        && let Some(runtime) = registry.get_mut(session_id)
    {
        let previous_frame_ts = runtime.last_frame_ts_ms;
        let previous_path = runtime.playback_state.active_path;
        runtime.state = WindowStreamState::Streaming;
        runtime.frame_count = runtime.frame_count.saturating_add(1);
        runtime.last_frame_ts_ms = Some(frame.meta.ts_ms);
        runtime.source_x = frame.meta.source_x;
        runtime.source_y = frame.meta.source_y;
        runtime.source_width = frame.meta.width;
        runtime.source_height = frame.meta.height;
        runtime.minimized = frame.meta.minimized;
        runtime.effective_capture_provider = frame.effective_capture_provider;
        runtime.capture_backend = frame.capture_backend;
        runtime.pixel_format = frame.pixel_format.clone();
        runtime.bytes_len = frame.bytes_len;
        runtime.preview_available = frame.preview_available;
        runtime.preview_updated_at_ms = frame.preview_updated_at_ms;
        let had_fallback = frame.fallback_reason.is_some();
        runtime.fallback_reason = frame.fallback_reason.clone();
        runtime.last_capture_started_at_ms = frame.capture_started_at_ms;
        runtime.last_capture_duration_ms = frame.capture_duration_ms;
        runtime.last_capture_error = frame.capture_error.clone();

        let previous_fallback_count = runtime.consecutive_fallback_count;
        if had_fallback {
            runtime.consecutive_fallback_count =
                runtime.consecutive_fallback_count.saturating_add(1);
        } else {
            runtime.consecutive_fallback_count = 0;
        }

        runtime.playback_state.active_path = if frame.preview_available {
            WindowStreamActivePath::WebviewPreview
        } else {
            WindowStreamActivePath::Fallback
        };
        runtime.playback_state.negotiated_codec = if frame.preview_available {
            StreamCodec::PngPreview
        } else {
            StreamCodec::Unknown
        };
        runtime.playback_state.target_fps = runtime.preferred_target_fps;
        runtime.playback_state.quality_profile = runtime.preferred_quality_profile;
        runtime.playback_state.frame_width = frame.meta.width;
        runtime.playback_state.frame_height = frame.meta.height;
        runtime.playback_state.pixel_format = frame.pixel_format.clone();
        runtime.playback_state.fallback_reason = if frame.preview_available {
            frame.fallback_reason.clone()
        } else {
            frame
                .fallback_reason
                .clone()
                .or_else(|| Some("metadata_only_or_no_video".to_string()))
        };

        runtime.transport_stats.target_fps = runtime.preferred_target_fps;
        runtime.transport_stats.capture_fps = previous_frame_ts
            .map(|previous| fps_from_delta(previous, frame.meta.ts_ms))
            .unwrap_or(0.0);
        runtime.transport_stats.encode_fps = runtime.transport_stats.capture_fps;
        runtime.transport_stats.send_fps = runtime.transport_stats.capture_fps;
        runtime.transport_stats.encode_latency_ms =
            frame.capture_duration_ms.unwrap_or_default() as f32;
        runtime.transport_stats.last_frame_bytes = frame.bytes_len;
        runtime.transport_stats.sent_frames =
            runtime.transport_stats.sent_frames.saturating_add(1);
        runtime.transport_stats.current_bitrate_kbps = bitrate_kbps(
            frame.bytes_len,
            runtime.transport_stats.send_fps.max(1.0),
        );
        runtime.transport_stats.updated_at_ms = frame.meta.ts_ms;

        if let Some(capture_duration_ms) = frame.capture_duration_ms {
            let target_interval_ms = target_frame_interval_ms(runtime.preferred_target_fps);
            if capture_duration_ms > target_interval_ms {
                runtime.transport_stats.dropped_frames = runtime
                    .transport_stats
                    .dropped_frames
                    .saturating_add((capture_duration_ms / target_interval_ms).saturating_sub(1));
            }
        }

        if runtime.first_frame_latency_ms.is_none() {
            runtime.first_frame_latency_ms =
                Some(frame.meta.ts_ms.saturating_sub(runtime.started_at_ms));
            crate::logln!(
                "[stream] event=first_frame session={} effective_provider={:?} backend={:?} latency_ms={} capture_ms={} bytes={} preview={} path={:?}",
                session_id,
                runtime.effective_capture_provider,
                runtime.capture_backend,
                runtime.first_frame_latency_ms.unwrap_or_default(),
                runtime.last_capture_duration_ms.unwrap_or_default(),
                runtime.bytes_len,
                runtime.preview_available,
                runtime.playback_state.active_path
            );
            push_event(WindowStreamEvent {
                session_id: session_id.to_string(),
                ts_ms: frame.meta.ts_ms,
                event: "first_frame".to_string(),
                capture_provider: runtime.capture_provider,
                effective_capture_provider: runtime.effective_capture_provider,
                capture_backend: runtime.capture_backend,
                message: format!(
                    "latency_ms={} capture_ms={} bytes={} preview={} path={:?}",
                    runtime.first_frame_latency_ms.unwrap_or_default(),
                    runtime.last_capture_duration_ms.unwrap_or_default(),
                    runtime.bytes_len,
                    runtime.preview_available,
                    runtime.playback_state.active_path
                ),
            });
        }

        if previous_path != runtime.playback_state.active_path {
            crate::logln!(
                "[stream] event=path_change session={} path={:?} codec={:?} target_fps={} reason={}",
                session_id,
                runtime.playback_state.active_path,
                runtime.playback_state.negotiated_codec,
                runtime.playback_state.target_fps,
                runtime
                    .playback_state
                    .fallback_reason
                    .as_deref()
                    .unwrap_or("none")
            );
            push_event(WindowStreamEvent {
                session_id: session_id.to_string(),
                ts_ms: frame.meta.ts_ms,
                event: "path_change".to_string(),
                capture_provider: runtime.capture_provider,
                effective_capture_provider: runtime.effective_capture_provider,
                capture_backend: runtime.capture_backend,
                message: format!(
                    "path={:?} codec={:?} target_fps={} reason={}",
                    runtime.playback_state.active_path,
                    runtime.playback_state.negotiated_codec,
                    runtime.playback_state.target_fps,
                    runtime
                        .playback_state
                        .fallback_reason
                        .as_deref()
                        .unwrap_or("none")
                ),
            });
        }

        if had_fallback {
            crate::logln!(
                "[stream] event=fallback session={} effective_provider={:?} backend={:?} streak={} reason={}",
                session_id,
                runtime.effective_capture_provider,
                runtime.capture_backend,
                runtime.consecutive_fallback_count,
                runtime.last_capture_error.as_deref().unwrap_or("unknown")
            );
            push_event(WindowStreamEvent {
                session_id: session_id.to_string(),
                ts_ms: frame.meta.ts_ms,
                event: "fallback".to_string(),
                capture_provider: runtime.capture_provider,
                effective_capture_provider: runtime.effective_capture_provider,
                capture_backend: runtime.capture_backend,
                message: format!(
                    "streak={} reason={}",
                    runtime.consecutive_fallback_count,
                    runtime.last_capture_error.as_deref().unwrap_or("unknown")
                ),
            });
        } else if previous_fallback_count > 0 {
            crate::logln!(
                "[stream] event=recovered session={} backend={:?} previous_fallback_streak={} capture_ms={}",
                session_id,
                runtime.capture_backend,
                previous_fallback_count,
                runtime.last_capture_duration_ms.unwrap_or_default()
            );
            push_event(WindowStreamEvent {
                session_id: session_id.to_string(),
                ts_ms: frame.meta.ts_ms,
                event: "recovered".to_string(),
                capture_provider: runtime.capture_provider,
                effective_capture_provider: runtime.effective_capture_provider,
                capture_backend: runtime.capture_backend,
                message: format!(
                    "previous_fallback_streak={} capture_ms={}",
                    previous_fallback_count,
                    runtime.last_capture_duration_ms.unwrap_or_default()
                ),
            });
        }
        updated = Some(runtime.clone());
    }
    updated
}

pub fn register_encoded_frame(
    session_id: &str,
    frame: EncodedFrameMeta,
    transport_latency_ms: Option<f32>,
) -> Option<WindowStreamRuntime> {
    let mut updated = None;
    if let Ok(mut registry) = runtime_registry().lock()
        && let Some(runtime) = registry.get_mut(session_id)
    {
        runtime.last_encoded_frame = Some(frame.clone());
        runtime.playback_state.negotiated_codec = frame.codec;
        runtime.playback_state.frame_width = frame.width;
        runtime.playback_state.frame_height = frame.height;
        runtime.playback_state.negotiated_fps = runtime.transport_stats.send_fps.round() as u32;
        if frame.codec == StreamCodec::H265 {
            runtime.playback_state.supports_native_streaming = true;
            runtime.playback_state.fallback_reason = None;
        } else if runtime.preview_available {
            runtime.playback_state.active_path = WindowStreamActivePath::WebviewPreview;
        }
        runtime.transport_stats.sent_frames =
            runtime.transport_stats.sent_frames.max(runtime.frame_count);
        runtime.transport_stats.last_frame_bytes = frame.bytes_len;
        runtime.transport_stats.current_bitrate_kbps = bitrate_kbps(
            frame.bytes_len,
            runtime.transport_stats.send_fps.max(1.0),
        );
        runtime.transport_stats.updated_at_ms = frame.ts_ms;
        if let Some(transport_latency_ms) = transport_latency_ms {
            runtime.transport_stats.transport_latency_ms = transport_latency_ms;
        }
        updated = Some(runtime.clone());
    }
    updated
}

pub fn update_window_stream_playback_state(
    session_id: &str,
    playback_state: WindowStreamPlaybackState,
) -> Option<WindowStreamRuntime> {
    let mut updated = None;
    if let Ok(mut registry) = runtime_registry().lock()
        && let Some(runtime) = registry.get_mut(session_id)
    {
        runtime.playback_state = playback_state;
        updated = Some(runtime.clone());
    }
    updated
}

pub fn update_window_stream_transport_stats(
    session_id: &str,
    transport_stats: WindowStreamTransportStats,
) -> Option<WindowStreamRuntime> {
    let mut updated = None;
    if let Ok(mut registry) = runtime_registry().lock()
        && let Some(runtime) = registry.get_mut(session_id)
    {
        runtime.transport_stats = transport_stats;
        updated = Some(runtime.clone());
    }
    updated
}

pub fn update_window_source(
    session_id: &str,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    minimized: bool,
) -> Option<WindowStreamRuntime> {
    let mut updated = None;
    if let Ok(mut registry) = runtime_registry().lock()
        && let Some(runtime) = registry.get_mut(session_id)
    {
        runtime.source_x = x;
        runtime.source_y = y;
        runtime.source_width = width;
        runtime.source_height = height;
        runtime.minimized = minimized;
        updated = Some(runtime.clone());
    }
    updated
}

pub fn fail_window_stream(session_id: &str, error: String) -> Option<WindowStreamRuntime> {
    let mut updated = None;
    if let Ok(mut registry) = runtime_registry().lock()
        && let Some(runtime) = registry.get_mut(session_id)
    {
        runtime.state = WindowStreamState::Failed;
        runtime.error = Some(error.clone());
        runtime.last_capture_error = Some(error);
        runtime.playback_state.active_path = WindowStreamActivePath::Fallback;
        runtime.playback_state.fallback_reason = runtime.last_capture_error.clone();
        crate::logln!(
            "[stream] event=failed session={} provider={:?} backend={:?} frames={} fallback_streak={} error={}",
            session_id,
            runtime.capture_provider,
            runtime.capture_backend,
            runtime.frame_count,
            runtime.consecutive_fallback_count,
            runtime.last_capture_error.as_deref().unwrap_or("unknown")
        );
        push_event(WindowStreamEvent {
            session_id: session_id.to_string(),
            ts_ms: now_ms(),
            event: "failed".to_string(),
            capture_provider: runtime.capture_provider,
            effective_capture_provider: runtime.effective_capture_provider,
            capture_backend: runtime.capture_backend,
            message: format!(
                "frames={} fallback_streak={} error={}",
                runtime.frame_count,
                runtime.consecutive_fallback_count,
                runtime.last_capture_error.as_deref().unwrap_or("unknown")
            ),
        });
        updated = Some(runtime.clone());
    }
    updated
}

pub fn get_window_stream_runtime(session_id: &str) -> Option<WindowStreamRuntime> {
    runtime_registry().lock().ok()?.get(session_id).cloned()
}

pub fn list_window_stream_runtimes() -> Vec<WindowStreamRuntime> {
    runtime_registry()
        .lock()
        .map(|registry| registry.values().cloned().collect())
        .unwrap_or_default()
}

pub fn list_window_stream_events(session_ids: &[String], limit: usize) -> Vec<WindowStreamEvent> {
    let Ok(events) = event_registry().lock() else {
        return Vec::new();
    };
    let session_filter = !session_ids.is_empty();
    events
        .iter()
        .rev()
        .filter(|event| !session_filter || session_ids.iter().any(|id| id == &event.session_id))
        .take(limit.max(1))
        .cloned()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect()
}

pub fn target_frame_interval_ms(target_fps: u32) -> u64 {
    1000u64 / u64::from(target_fps.max(1))
}

fn update_remote_surface(
    session_id: &str,
    update: impl FnOnce(&mut RemoteWindowStreamSurface),
) {
    if let Ok(mut registry) = remote_surface_registry().lock() {
        let entry = registry.entry(session_id.to_string()).or_insert_with(|| {
            RemoteWindowStreamSurface {
                session_id: session_id.to_string(),
                host_peer_id: String::new(),
                title: String::new(),
                app_name: String::new(),
                x: 0,
                y: 0,
                width: 1,
                height: 1,
                frame_width: 1,
                frame_height: 1,
                crop_x: 0,
                crop_y: 0,
                crop_width: 1,
                crop_height: 1,
                stream_state: "starting".to_string(),
                preview_data_url: None,
                updated_at_ms: now_ms(),
                playback_state: WindowStreamPlaybackState::default(),
                transport_stats: WindowStreamTransportStats::default(),
                latest_frame_resource_id: None,
            }
        });
        update(entry);
        entry.updated_at_ms = now_ms();
    }
}

fn fps_from_delta(previous_ts_ms: u64, current_ts_ms: u64) -> f32 {
    let delta_ms = current_ts_ms.saturating_sub(previous_ts_ms);
    if delta_ms == 0 {
        0.0
    } else {
        1000.0 / delta_ms as f32
    }
}

fn bitrate_kbps(bytes_len: usize, fps: f32) -> u32 {
    (((bytes_len as f32) * 8.0 * fps) / 1000.0).round().max(0.0) as u32
}

fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::{
        apply_remote_window_stream_frame, apply_remote_window_stream_start,
        get_remote_window_frame_resource, list_remote_window_stream_surfaces,
        get_window_stream_runtime, register_encoded_frame, remote_surface_visible_size,
        start_window_stream, stop_window_stream, submit_captured_frame,
        remove_remote_window_stream_surface, EncodedFrameMeta, RemoteWindowStreamSurface,
        StartWindowStreamRequest, StreamCodec, StreamQualityProfile, WindowStreamActivePath,
        WindowStreamPlaybackState,
    };

    #[test]
    fn visible_size_uses_crop_dimensions() {
        let surface = RemoteWindowStreamSurface {
            session_id: "session".to_string(),
            host_peer_id: "peer".to_string(),
            title: "title".to_string(),
            app_name: "app".to_string(),
            x: 120,
            y: 80,
            width: 1200,
            height: 900,
            frame_width: 1200,
            frame_height: 900,
            crop_x: 300,
            crop_y: 0,
            crop_width: 600,
            crop_height: 900,
            stream_state: "streaming".to_string(),
            preview_data_url: None,
            updated_at_ms: 0,
            playback_state: WindowStreamPlaybackState::default(),
            transport_stats: Default::default(),
            latest_frame_resource_id: None,
        };

        assert_eq!(remote_surface_visible_size(&surface), (600, 900));
    }

    #[test]
    fn visible_size_scales_from_frame_space() {
        let surface = RemoteWindowStreamSurface {
            session_id: "session".to_string(),
            host_peer_id: "peer".to_string(),
            title: "title".to_string(),
            app_name: "app".to_string(),
            x: 0,
            y: 0,
            width: 1440,
            height: 900,
            frame_width: 720,
            frame_height: 450,
            crop_x: 120,
            crop_y: 45,
            crop_width: 480,
            crop_height: 360,
            stream_state: "streaming".to_string(),
            preview_data_url: None,
            updated_at_ms: 0,
            playback_state: WindowStreamPlaybackState::default(),
            transport_stats: Default::default(),
            latest_frame_resource_id: None,
        };

        assert_eq!(remote_surface_visible_size(&surface), (960, 720));
    }

    #[test]
    fn remote_frame_updates_resource_registry() {
        let session_id = "remote-frame-updates-resource-registry";
        remove_remote_window_stream_surface(session_id);
        apply_remote_window_stream_start(
            session_id,
            WindowStreamPlaybackState {
                active_path: WindowStreamActivePath::WebviewPreview,
                negotiated_codec: StreamCodec::PngPreview,
                target_fps: 60,
                negotiated_fps: 60,
                quality_profile: StreamQualityProfile::Balanced,
                frame_width: 640,
                frame_height: 360,
                pixel_format: "png".to_string(),
                latency_mode: "low_latency".to_string(),
                supports_native_streaming: false,
                native_encoder_state: "disabled".to_string(),
                native_encoder_reason: None,
                native_playback_ready: false,
                native_playback_reason: Some("native_playback_not_negotiated".to_string()),
                fallback_reason: None,
            },
        );
        let frame = EncodedFrameMeta {
            session_id: session_id.to_string(),
            frame_id: format!("{session_id}:1"),
            codec: StreamCodec::PngPreview,
            ts_ms: 10,
            source_ts_ms: 5,
            width: 32,
            height: 18,
            bytes_len: 4,
            key_frame: true,
            dropped_old_frames: 0,
        };

        apply_remote_window_stream_frame(frame.clone(), &[1, 2, 3, 4]);

        let resource = get_remote_window_frame_resource(&frame.frame_id).unwrap();
        assert_eq!(resource.codec, StreamCodec::PngPreview);
        assert_eq!(resource.bytes_len, 4);
        assert!(resource.data_url.starts_with("data:image/png;base64,"));
    }

    #[test]
    fn h265_frame_keeps_preview_surface_and_stays_on_webview_path_until_native_renderer_exists() {
        let session_id = "remote-h265-keeps-preview";
        remove_remote_window_stream_surface(session_id);
        apply_remote_window_stream_start(
            session_id,
            WindowStreamPlaybackState {
                active_path: WindowStreamActivePath::WebviewPreview,
                negotiated_codec: StreamCodec::PngPreview,
                target_fps: 60,
                negotiated_fps: 60,
                quality_profile: StreamQualityProfile::Balanced,
                frame_width: 640,
                frame_height: 360,
                pixel_format: "png".to_string(),
                latency_mode: "low_latency".to_string(),
                supports_native_streaming: false,
                native_encoder_state: "disabled".to_string(),
                native_encoder_reason: None,
                native_playback_ready: false,
                native_playback_reason: Some("native_playback_not_negotiated".to_string()),
                fallback_reason: None,
            },
        );

        let preview_frame = EncodedFrameMeta {
            session_id: session_id.to_string(),
            frame_id: format!("{session_id}:preview"),
            codec: StreamCodec::PngPreview,
            ts_ms: 10,
            source_ts_ms: 5,
            width: 32,
            height: 18,
            bytes_len: 4,
            key_frame: true,
            dropped_old_frames: 0,
        };
        apply_remote_window_stream_frame(preview_frame, &[1, 2, 3, 4]);

        let h265_frame = EncodedFrameMeta {
            session_id: session_id.to_string(),
            frame_id: format!("{session_id}:h265"),
            codec: StreamCodec::H265,
            ts_ms: 20,
            source_ts_ms: 15,
            width: 32,
            height: 18,
            bytes_len: 4,
            key_frame: true,
            dropped_old_frames: 0,
        };
        apply_remote_window_stream_frame(h265_frame.clone(), &[5, 6, 7, 8]);

        let surface = list_remote_window_stream_surfaces()
            .into_iter()
            .find(|surface| surface.session_id == session_id)
            .unwrap();
        assert!(surface.preview_data_url.unwrap().starts_with("data:image/png;base64,"));
        assert_eq!(surface.playback_state.active_path, WindowStreamActivePath::WebviewPreview);
        assert_eq!(surface.playback_state.negotiated_codec, StreamCodec::H265);
        assert_eq!(surface.latest_frame_resource_id, Some(h265_frame.frame_id.clone()));

        let resource = get_remote_window_frame_resource(&h265_frame.frame_id).unwrap();
        assert_eq!(resource.codec, StreamCodec::H265);
        assert!(resource.data_url.starts_with("data:video/h265;base64,"));
    }

    #[test]
    fn sender_runtime_keeps_webview_path_until_native_renderer_is_available() {
        let session_id = "sender-h265-stays-webview";
        start_window_stream(StartWindowStreamRequest {
            session_id: session_id.to_string(),
            window_id: "window-1".to_string(),
            capture_provider: super::CaptureProvider::WindowsGraphicsCapture,
            preferred_codec: StreamCodec::H265,
            preferred_quality_profile: StreamQualityProfile::Balanced,
            preferred_target_fps: 60,
        });

        submit_captured_frame(
            session_id,
            super::CapturedFrame {
                meta: super::CapturedFrameMeta {
                    ts_ms: 100,
                    width: 640,
                    height: 360,
                    source_x: 0,
                    source_y: 0,
                    minimized: false,
                },
                effective_capture_provider: super::CaptureProvider::WindowsGraphicsCapture,
                capture_backend: super::CaptureBackend::WindowsGraphicsCapture,
                pixel_format: "png_rgba8_wgc".to_string(),
                bytes_len: 1024,
                preview_available: true,
                preview_updated_at_ms: Some(100),
                fallback_reason: None,
                capture_started_at_ms: Some(95),
                capture_duration_ms: Some(5),
                capture_error: None,
            },
        )
        .unwrap();

        register_encoded_frame(
            session_id,
            EncodedFrameMeta {
                session_id: session_id.to_string(),
                frame_id: format!("{session_id}:h265"),
                codec: StreamCodec::H265,
                ts_ms: 110,
                source_ts_ms: 100,
                width: 640,
                height: 360,
                bytes_len: 2048,
                key_frame: true,
                dropped_old_frames: 0,
            },
            Some(3.0),
        )
        .unwrap();

        let runtime = get_window_stream_runtime(session_id).unwrap();
        assert_eq!(runtime.playback_state.active_path, WindowStreamActivePath::WebviewPreview);
        assert_eq!(runtime.playback_state.negotiated_codec, StreamCodec::H265);
        assert!(runtime.playback_state.supports_native_streaming);

        stop_window_stream(session_id);
    }
}
