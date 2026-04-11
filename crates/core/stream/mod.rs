use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, OnceLock};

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
}

fn runtime_registry() -> &'static Mutex<HashMap<String, WindowStreamRuntime>> {
    static REGISTRY: OnceLock<Mutex<HashMap<String, WindowStreamRuntime>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

fn event_registry() -> &'static Mutex<VecDeque<WindowStreamEvent>> {
    static REGISTRY: OnceLock<Mutex<VecDeque<WindowStreamEvent>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(VecDeque::with_capacity(512)))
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
}

#[derive(Clone, Debug)]
pub struct RemotePreviewFrame {
    pub data_url: Option<String>,
    pub width: u32,
    pub height: u32,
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

fn remote_surface_registry() -> &'static Mutex<HashMap<String, RemoteWindowStreamSurface>> {
    static REGISTRY: OnceLock<Mutex<HashMap<String, RemoteWindowStreamSurface>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn init() {
    let _ = runtime_registry();
    let _ = event_registry();
    let _ = remote_surface_registry();
    crate::logln!("[stream] init");
}

pub fn apply_remote_window_stream_surface(surface: RemoteWindowStreamSurface) {
    if let Ok(mut registry) = remote_surface_registry().lock() {
        let preview_data_url = surface.preview_data_url.clone().or_else(|| {
            registry.get(&surface.session_id).and_then(|current| current.preview_data_url.clone())
        });
        registry.insert(
            surface.session_id.clone(),
            RemoteWindowStreamSurface { preview_data_url, ..surface },
        );
    }
}

pub fn remove_remote_window_stream_surface(session_id: &str) {
    if let Ok(mut registry) = remote_surface_registry().lock() {
        registry.remove(session_id);
    }
}

pub fn list_remote_window_stream_surfaces() -> Vec<RemoteWindowStreamSurface> {
    remote_surface_registry()
        .lock()
        .map(|registry| registry.values().cloned().collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{remote_surface_visible_size, RemoteWindowStreamSurface};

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
        };

        assert_eq!(remote_surface_visible_size(&surface), (960, 720));
    }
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
    };

    if let Ok(mut registry) = runtime_registry().lock() {
        registry.insert(request.session_id.clone(), runtime.clone());
    }

    crate::logln!(
        "[stream] event=start session={} window={} provider={:?}",
        request.session_id,
        runtime.window_id,
        runtime.capture_provider
    );
    push_event(WindowStreamEvent {
        session_id: request.session_id,
        ts_ms: now_ms(),
        event: "start".to_string(),
        capture_provider: runtime.capture_provider,
        effective_capture_provider: runtime.effective_capture_provider,
        capture_backend: runtime.capture_backend,
        message: format!("window={} provider={:?}", runtime.window_id, runtime.capture_provider),
    });

    runtime
}

pub fn stop_window_stream(session_id: &str) {
    if let Ok(mut registry) = runtime_registry().lock()
        && let Some(runtime) = registry.get_mut(session_id)
    {
        runtime.state = WindowStreamState::Stopped;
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
        runtime.pixel_format = frame.pixel_format;
        runtime.bytes_len = frame.bytes_len;
        runtime.preview_available = frame.preview_available;
        runtime.preview_updated_at_ms = frame.preview_updated_at_ms;
        let had_fallback = frame.fallback_reason.is_some();
        runtime.fallback_reason = frame.fallback_reason;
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
        if runtime.first_frame_latency_ms.is_none() {
            runtime.first_frame_latency_ms =
                Some(frame.meta.ts_ms.saturating_sub(runtime.started_at_ms));
            crate::logln!(
                "[stream] event=first_frame session={} effective_provider={:?} backend={:?} latency_ms={} capture_ms={} bytes={} preview={}",
                session_id,
                runtime.effective_capture_provider,
                runtime.capture_backend,
                runtime.first_frame_latency_ms.unwrap_or_default(),
                runtime.last_capture_duration_ms.unwrap_or_default(),
                runtime.bytes_len,
                runtime.preview_available
            );
            push_event(WindowStreamEvent {
                session_id: session_id.to_string(),
                ts_ms: frame.meta.ts_ms,
                event: "first_frame".to_string(),
                capture_provider: runtime.capture_provider,
                effective_capture_provider: runtime.effective_capture_provider,
                capture_backend: runtime.capture_backend,
                message: format!(
                    "latency_ms={} capture_ms={} bytes={} preview={}",
                    runtime.first_frame_latency_ms.unwrap_or_default(),
                    runtime.last_capture_duration_ms.unwrap_or_default(),
                    runtime.bytes_len,
                    runtime.preview_available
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

fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}
