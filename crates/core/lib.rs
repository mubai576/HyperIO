pub mod clipboard;
pub mod core;
pub mod fs;
pub mod input;
pub mod metrics;
pub mod net;
pub mod storage;
pub mod stream;
pub mod ui;

#[derive(Clone, Debug, serde::Serialize)]
pub struct PeerInfo {
    pub id: String,
    pub name: String,
    pub addr: String,
    pub state: String,
    pub caps: u32,
    pub connected_online: bool,
    pub discovery_online: bool,
    pub last_error: Option<String>,
    pub pending_since_ms: Option<u64>,
    pub retry_count: u8,
    pub retry_enabled: bool,
    pub user_initiated: bool,
    pub screen_w: Option<u32>,
    pub screen_h: Option<u32>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct VirtualDisplayPosition {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputMode {
    RemoteControl,
    WindowStreaming,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct VirtualCursorState {
    pub x: f64,
    pub y: f64,
    pub visible: bool,
    pub remote_active: bool,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct LocalDisplayInfo {
    pub name: String,
    pub screen_w: Option<u32>,
    pub screen_h: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin_x: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin_y: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desktop_w: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desktop_h: Option<u32>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct StreamableWindowInfo {
    pub window_id: String,
    pub title: String,
    pub app_name: String,
    pub process_id: u32,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub minimized: bool,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct WindowStreamSession {
    pub session_id: String,
    pub window_id: String,
    pub title: String,
    pub app_name: String,
    pub host_peer_id: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub active: bool,
    pub stream_state: stream::WindowStreamState,
    pub started_at_ms: u64,
    pub last_frame_ts_ms: Option<u64>,
    pub frame_count: u64,
    pub error: Option<String>,
    pub source_x: i32,
    pub source_y: i32,
    pub minimized: bool,
    pub capture_provider: stream::CaptureProvider,
    pub effective_capture_provider: stream::CaptureProvider,
    pub capture_backend: stream::CaptureBackend,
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
    pub preferred_codec: stream::StreamCodec,
    pub preferred_quality_profile: stream::StreamQualityProfile,
    pub preferred_target_fps: u32,
    pub playback_state: stream::WindowStreamPlaybackState,
    pub transport_stats: stream::WindowStreamTransportStats,
    pub last_encoded_frame: Option<stream::EncodedFrameMeta>,
}

pub struct AppState {
    sessions: std::sync::Arc<net::session::SessionManager>,
    pair_code_hash: core::crypto::SharedString,
    mouse_report_interval_ms: std::sync::atomic::AtomicU64,
    input_mode: std::sync::RwLock<InputMode>,
    capture_provider: std::sync::RwLock<stream::CaptureProvider>,
    virtual_cursor_state: std::sync::RwLock<VirtualCursorState>,
    input_ownership_state: std::sync::RwLock<input::InputOwnershipState>,
    window_stream_sessions: std::sync::RwLock<Vec<WindowStreamSession>>,
    controller_layout: std::sync::Arc<
        std::sync::RwLock<std::collections::HashMap<String, VirtualDisplayPosition>>,
    >,
}

impl Clone for AppState {
    fn clone(&self) -> Self {
        Self {
            sessions: self.sessions.clone(),
            pair_code_hash: self.pair_code_hash.clone(),
            mouse_report_interval_ms: std::sync::atomic::AtomicU64::new(
                self.mouse_report_interval_ms.load(std::sync::atomic::Ordering::Relaxed),
            ),
            input_mode: std::sync::RwLock::new(self.input_mode()),
            capture_provider: std::sync::RwLock::new(self.capture_provider()),
            virtual_cursor_state: std::sync::RwLock::new(self.virtual_cursor_state()),
            input_ownership_state: std::sync::RwLock::new(self.input_ownership_state()),
            window_stream_sessions: std::sync::RwLock::new(self.window_stream_sessions()),
            controller_layout: self.controller_layout.clone(),
        }
    }
}

impl AppState {
    fn hydrate_window_stream_session(
        &self,
        mut session: WindowStreamSession,
    ) -> WindowStreamSession {
        if let Some(runtime) = stream::get_window_stream_runtime(&session.session_id) {
            session.stream_state = runtime.state;
            session.started_at_ms = runtime.started_at_ms;
            session.last_frame_ts_ms = runtime.last_frame_ts_ms;
            session.frame_count = runtime.frame_count;
            session.error = runtime.error;
            if runtime.source_width > 0 {
                session.width = runtime.source_width;
            }
            if runtime.source_height > 0 {
                session.height = runtime.source_height;
            }
            session.source_x = runtime.source_x;
            session.source_y = runtime.source_y;
            session.minimized = runtime.minimized;
            session.capture_provider = runtime.capture_provider;
            session.effective_capture_provider = runtime.effective_capture_provider;
            session.capture_backend = runtime.capture_backend;
            session.pixel_format = runtime.pixel_format;
            session.bytes_len = runtime.bytes_len;
            session.preview_available = runtime.preview_available;
            session.preview_updated_at_ms = runtime.preview_updated_at_ms;
            session.fallback_reason = runtime.fallback_reason;
            session.first_frame_latency_ms = runtime.first_frame_latency_ms;
            session.last_capture_started_at_ms = runtime.last_capture_started_at_ms;
            session.last_capture_duration_ms = runtime.last_capture_duration_ms;
            session.consecutive_fallback_count = runtime.consecutive_fallback_count;
            session.last_capture_error = runtime.last_capture_error;
            session.preferred_codec = runtime.preferred_codec;
            session.preferred_quality_profile = runtime.preferred_quality_profile;
            session.preferred_target_fps = runtime.preferred_target_fps;
            session.playback_state = runtime.playback_state;
            session.transport_stats = runtime.transport_stats;
            session.last_encoded_frame = runtime.last_encoded_frame;
        }
        session
    }

    pub fn set_pair_code(&self, code: &str) -> Result<(), &'static str> {
        if core::crypto::update_pair_code_hash(&self.pair_code_hash, code) {
            Ok(())
        } else {
            Err("invalid pair code")
        }
    }

    pub fn allow_peer(&self, peer_id: &str) {
        self.sessions.allow_peer(peer_id);
    }

    pub fn deny_peer(&self, peer_id: &str) {
        self.sessions.deny_peer(peer_id);
    }

    pub fn remove_peer(&self, peer_id: &str) {
        self.sessions.remove_peer(peer_id);
    }

    pub fn request_connection(&self, peer_id: &str) {
        self.sessions.request_connection(peer_id);
    }

    pub fn disconnect_peer(&self, peer_id: &str) {
        self.sessions.disconnect_peer(peer_id);
    }

    pub fn set_role(&self, role: net::session::SessionRole) {
        self.sessions.set_role(role);
    }

    pub fn clear_trust(&self, peer_id: &str) {
        self.sessions.clear_trust(peer_id);
    }

    pub fn role(&self) -> net::session::SessionRole {
        self.sessions.role()
    }

    pub fn set_local_screen_size(&self, w: u32, h: u32) {
        self.sessions.set_local_screen_size(w, h);
    }

    pub fn set_input_mode(&self, mode: InputMode) {
        if let Ok(mut current) = self.input_mode.write() {
            *current = mode;
        }
        crate::logln!("[input] mode -> {:?}", mode);
    }

    pub fn input_mode(&self) -> InputMode {
        self.input_mode.read().map(|mode| *mode).unwrap_or(InputMode::RemoteControl)
    }

    pub fn update_virtual_cursor(&self, x: f64, y: f64, visible: bool, remote_active: bool) {
        if let Ok(mut cursor) = self.virtual_cursor_state.write() {
            cursor.x = x;
            cursor.y = y;
            cursor.visible = visible;
            cursor.remote_active = remote_active;
        }
    }

    pub fn set_capture_provider(&self, provider: stream::CaptureProvider) {
        if let Ok(mut current) = self.capture_provider.write() {
            *current = provider;
        }
        crate::logln!("[stream] capture_provider -> {:?}", provider);
    }

    pub fn capture_provider(&self) -> stream::CaptureProvider {
        self.capture_provider
            .read()
            .map(|provider| *provider)
            .unwrap_or(stream::CaptureProvider::MetadataOnly)
    }

    pub fn virtual_cursor_state(&self) -> VirtualCursorState {
        self.virtual_cursor_state.read().map(|state| state.clone()).unwrap_or(VirtualCursorState {
            x: 0.0,
            y: 0.0,
            visible: false,
            remote_active: false,
        })
    }

    pub fn set_input_ownership_state(&self, next: input::InputOwnershipState) {
        if let Ok(mut state) = self.input_ownership_state.write() {
            *state = next;
        }
    }

    pub fn input_ownership_state(&self) -> input::InputOwnershipState {
        self.input_ownership_state.read().map(|state| state.clone()).unwrap_or_default()
    }

    pub fn open_window_stream(
        &self,
        info: StreamableWindowInfo,
        host_peer_id: String,
    ) -> WindowStreamSession {
        let session_id = format!("ws-{}-{}", info.window_id, now_ms());
        let runtime = stream::start_window_stream(stream::StartWindowStreamRequest {
            session_id: session_id.clone(),
            window_id: info.window_id.clone(),
            capture_provider: self.capture_provider(),
            preferred_codec: stream::StreamCodec::H265,
            preferred_quality_profile: stream::StreamQualityProfile::Balanced,
            preferred_target_fps: 60,
        });
        let session = WindowStreamSession {
            session_id,
            window_id: info.window_id,
            title: info.title,
            app_name: info.app_name,
            host_peer_id,
            x: info.x,
            y: info.y,
            width: info.width,
            height: info.height,
            active: true,
            stream_state: runtime.state,
            started_at_ms: runtime.started_at_ms,
            last_frame_ts_ms: runtime.last_frame_ts_ms,
            frame_count: runtime.frame_count,
            error: runtime.error,
            source_x: runtime.source_x,
            source_y: runtime.source_y,
            minimized: runtime.minimized,
            capture_provider: runtime.capture_provider,
            effective_capture_provider: runtime.effective_capture_provider,
            capture_backend: runtime.capture_backend,
            pixel_format: runtime.pixel_format,
            bytes_len: runtime.bytes_len,
            preview_available: runtime.preview_available,
            preview_updated_at_ms: runtime.preview_updated_at_ms,
            fallback_reason: runtime.fallback_reason,
            first_frame_latency_ms: runtime.first_frame_latency_ms,
            last_capture_started_at_ms: runtime.last_capture_started_at_ms,
            last_capture_duration_ms: runtime.last_capture_duration_ms,
            consecutive_fallback_count: runtime.consecutive_fallback_count,
            last_capture_error: runtime.last_capture_error,
            preferred_codec: runtime.preferred_codec,
            preferred_quality_profile: runtime.preferred_quality_profile,
            preferred_target_fps: runtime.preferred_target_fps,
            playback_state: runtime.playback_state.clone(),
            transport_stats: runtime.transport_stats.clone(),
            last_encoded_frame: runtime.last_encoded_frame.clone(),
        };
        if let Ok(mut sessions) = self.window_stream_sessions.write() {
            sessions.retain(|item| item.window_id != session.window_id);
            sessions.push(session.clone());
        }
        session
    }

    pub fn close_window_stream(&self, session_id: &str) {
        let peer_id = self.window_stream_sessions.read().ok().and_then(|sessions| {
            sessions
                .iter()
                .find(|item| item.session_id == session_id)
                .map(|item| item.host_peer_id.clone())
        });
        stream::stop_window_stream(session_id);
        if let Ok(mut sessions) = self.window_stream_sessions.write() {
            sessions.retain(|item| item.session_id != session_id);
        }
        if let Some(peer_id) = peer_id {
            self.sessions.send_window_stream_close(&peer_id, session_id.to_string());
        }
    }

    pub fn move_window_stream_surface(&self, session_id: &str, x: i32, y: i32) {
        if let Ok(mut sessions) = self.window_stream_sessions.write()
            && let Some(session) = sessions.iter_mut().find(|item| item.session_id == session_id)
        {
            let previous_host_peer_id = session.host_peer_id.clone();
            session.x = x;
            session.y = y;
            session.host_peer_id = self
                .pick_window_stream_host_peer(x, y, session.width, session.height)
                .unwrap_or_default();

            if !previous_host_peer_id.is_empty() && previous_host_peer_id != session.host_peer_id {
                self.sessions
                    .send_window_stream_close(&previous_host_peer_id, session.session_id.clone());
            }

            let payload = self.build_remote_window_stream_payload(session, None);
            if let Some(payload) = payload {
                self.sessions.send_window_stream_surface(&session.host_peer_id, payload);
            } else if !session.host_peer_id.is_empty() {
                self.sessions
                    .send_window_stream_close(&session.host_peer_id, session.session_id.clone());
            }
        }
    }

    pub fn get_window_stream_session(&self, session_id: &str) -> Option<WindowStreamSession> {
        self.window_stream_sessions.read().ok().and_then(|sessions| {
            sessions
                .iter()
                .find(|item| item.session_id == session_id)
                .cloned()
                .map(|session| self.hydrate_window_stream_session(session))
        })
    }

    pub fn send_window_stream_surface(
        &self,
        peer_id: &str,
        payload: net::protocol::WindowStreamSurfacePayload,
    ) {
        self.sessions.send_window_stream_surface(peer_id, payload);
    }

    pub fn send_window_stream_close(&self, peer_id: &str, session_id: String) {
        self.sessions.send_window_stream_close(peer_id, session_id);
    }

    pub fn send_window_stream_start_v2(
        &self,
        peer_id: &str,
        payload: net::protocol::WindowStreamStartPayloadV2,
    ) {
        self.sessions.send_window_stream_start_v2(peer_id, payload);
    }

    pub fn send_window_stream_frame_v2(
        &self,
        peer_id: &str,
        payload: net::protocol::WindowStreamFramePayloadV2,
    ) {
        self.sessions.send_window_stream_frame_v2(peer_id, payload);
    }

    pub fn send_window_stream_reconfigure_v2(
        &self,
        peer_id: &str,
        payload: net::protocol::WindowStreamReconfigurePayloadV2,
    ) {
        self.sessions.send_window_stream_reconfigure_v2(peer_id, payload);
    }

    pub fn send_window_stream_stats_v2(
        &self,
        peer_id: &str,
        payload: net::protocol::WindowStreamStatsPayloadV2,
    ) {
        self.sessions.send_window_stream_stats_v2(peer_id, payload);
    }

    pub fn build_remote_window_stream_payload(
        &self,
        session: &WindowStreamSession,
        preview: Option<crate::stream::RemotePreviewFrame>,
    ) -> Option<net::protocol::WindowStreamSurfacePayload> {
        let (display_x, display_y, display_w, display_h) =
            self.virtual_peer_display_bounds(&session.host_peer_id)?;
        let intersection_left = session.x.max(display_x);
        let intersection_top = session.y.max(display_y);
        let intersection_right =
            (session.x + session.width as i32).min(display_x + display_w as i32);
        let intersection_bottom =
            (session.y + session.height as i32).min(display_y + display_h as i32);

        if intersection_right <= intersection_left || intersection_bottom <= intersection_top {
            return None;
        }

        let crop_x = (intersection_left - session.x).max(0) as u32;
        let crop_y = (intersection_top - session.y).max(0) as u32;
        let crop_width = (intersection_right - intersection_left).max(1) as u32;
        let crop_height = (intersection_bottom - intersection_top).max(1) as u32;
        let preview = preview.unwrap_or(crate::stream::RemotePreviewFrame {
            data_url: None,
            width: session.width.max(1),
            height: session.height.max(1),
        });
        let frame_width = preview.width.max(1);
        let frame_height = preview.height.max(1);
        let frame_crop_x = ((crop_x as u64).saturating_mul(frame_width as u64)
            / session.width.max(1) as u64) as u32;
        let frame_crop_y = ((crop_y as u64).saturating_mul(frame_height as u64)
            / session.height.max(1) as u64) as u32;
        let frame_crop_width = ((crop_width as u64).saturating_mul(frame_width as u64)
            / session.width.max(1) as u64)
            .max(1) as u32;
        let frame_crop_height = ((crop_height as u64).saturating_mul(frame_height as u64)
            / session.height.max(1) as u64)
            .max(1) as u32;

        crate::logln!(
            "[stream] remote_surface session={} host={} window=({},{} {}x{}) frame={}x{} display=({},{} {}x{}) crop_window=({},{} {}x{}) crop_frame=({},{} {}x{})",
            session.session_id,
            session.host_peer_id,
            session.x,
            session.y,
            session.width,
            session.height,
            frame_width,
            frame_height,
            display_x,
            display_y,
            display_w,
            display_h,
            crop_x,
            crop_y,
            crop_width,
            crop_height,
            frame_crop_x,
            frame_crop_y,
            frame_crop_width,
            frame_crop_height
        );

        Some(net::protocol::WindowStreamSurfacePayload {
            session_id: session.session_id.clone(),
            host_peer_id: session.host_peer_id.clone(),
            title: session.title.clone(),
            app_name: session.app_name.clone(),
            x: intersection_left - display_x,
            y: intersection_top - display_y,
            width: session.width,
            height: session.height,
            frame_width,
            frame_height,
            crop_x: frame_crop_x,
            crop_y: frame_crop_y,
            crop_width: frame_crop_width,
            crop_height: frame_crop_height,
            stream_state: format!("{:?}", session.stream_state).to_lowercase(),
            preview_data_url: preview.data_url,
            updated_at_ms: now_ms(),
        })
    }

    fn virtual_peer_display_bounds(&self, peer_id: &str) -> Option<(i32, i32, u32, u32)> {
        let layout = self.controller_layout.read().ok()?;
        let position = layout.get(peer_id)?;
        let peer = self.sessions.input_peers().into_iter().find(|peer| peer.peer_id == peer_id)?;
        let (screen_w, screen_h) = match (peer.screen_w, peer.screen_h) {
            (Some(screen_w), Some(screen_h)) if screen_w > 0 && screen_h > 0 => {
                (screen_w, screen_h)
            }
            _ => return None,
        };
        Some((position.x, position.y, screen_w, screen_h))
    }

    pub fn virtual_peer_bounds(&self, peer_id: &str) -> Option<(i32, i32, u32, u32)> {
        self.virtual_peer_display_bounds(peer_id)
    }

    fn pick_window_stream_host_peer(
        &self,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    ) -> Option<String> {
        let layout = self.controller_layout.read().ok()?;
        let mut best_peer_id: Option<String> = None;
        let mut best_area = 0u64;

        for peer in self.sessions.input_peers() {
            let Some(position) = layout.get(&peer.peer_id) else {
                continue;
            };
            let (screen_w, screen_h) = match (peer.screen_w, peer.screen_h) {
                (Some(screen_w), Some(screen_h)) if screen_w > 0 && screen_h > 0 => {
                    (screen_w as i32, screen_h as i32)
                }
                _ => continue,
            };

            let intersection_left = x.max(position.x);
            let intersection_top = y.max(position.y);
            let intersection_right = (x + width as i32).min(position.x + screen_w);
            let intersection_bottom = (y + height as i32).min(position.y + screen_h);
            if intersection_right <= intersection_left || intersection_bottom <= intersection_top {
                continue;
            }

            let area = (intersection_right - intersection_left) as u64
                * (intersection_bottom - intersection_top) as u64;
            if area > best_area {
                best_area = area;
                best_peer_id = Some(peer.peer_id);
            }
        }

        best_peer_id
    }

    pub fn window_stream_sessions(&self) -> Vec<WindowStreamSession> {
        self.window_stream_sessions
            .read()
            .map(|sessions| {
                sessions
                    .iter()
                    .cloned()
                    .map(|session| self.hydrate_window_stream_session(session))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn local_display_info(&self) -> LocalDisplayInfo {
        let (screen_w, screen_h) = self.sessions.local_screen_size();
        LocalDisplayInfo {
            name: self.sessions.local_device_name().to_string(),
            screen_w: if screen_w > 0 { Some(screen_w) } else { None },
            screen_h: if screen_h > 0 { Some(screen_h) } else { None },
            origin_x: None,
            origin_y: None,
            desktop_w: None,
            desktop_h: None,
        }
    }

    pub fn input_target(&self) -> Option<(String, Option<u32>, Option<u32>)> {
        self.sessions.first_input_peer().map(|p| (p.peer_id, p.screen_w, p.screen_h))
    }

    pub fn set_controller_layout(
        &self,
        layout: std::collections::HashMap<String, VirtualDisplayPosition>,
    ) {
        if let Ok(mut current) = self.controller_layout.write() {
            *current = layout;
        }
    }

    pub fn controller_layout(&self) -> std::collections::HashMap<String, VirtualDisplayPosition> {
        self.controller_layout.read().map(|layout| layout.clone()).unwrap_or_default()
    }

    pub fn virtual_peer_target_at(&self, x: f64, y: f64) -> Option<(String, i32, i32, u32, u32)> {
        let layout = self.controller_layout.read().ok()?;

        self.sessions.input_peers().into_iter().find_map(|peer| {
            let position = layout.get(&peer.peer_id)?;
            let (screen_w, screen_h) = match (peer.screen_w, peer.screen_h) {
                (Some(screen_w), Some(screen_h)) if screen_w > 0 && screen_h > 0 => {
                    (screen_w, screen_h)
                }
                _ => return None,
            };

            let within_x = x >= position.x as f64 && x < (position.x + screen_w as i32) as f64;
            let within_y = y >= position.y as f64 && y < (position.y + screen_h as i32) as f64;
            if within_x && within_y {
                Some((peer.peer_id, position.x, position.y, screen_w, screen_h))
            } else {
                None
            }
        })
    }

    pub fn send_input_to(&self, peer_id: &str, payload: net::protocol::InputPayload) {
        self.sessions.send_input_to(peer_id, payload);
    }

    pub fn set_mouse_report_rate_hz(&self, hz: u32) {
        let hz = hz.clamp(1, 1000);
        let interval_ms = 1000u32.div_ceil(hz);
        self.mouse_report_interval_ms
            .store(interval_ms as u64, std::sync::atomic::Ordering::Relaxed);
        crate::logln!("[input] report_rate_hz={} interval_ms={}", hz, interval_ms);
    }

    pub fn mouse_report_interval_ms(&self) -> u64 {
        self.mouse_report_interval_ms.load(std::sync::atomic::Ordering::Relaxed).max(1)
    }

    pub fn peers(&self) -> Vec<PeerInfo> {
        self.sessions
            .list_peers()
            .into_iter()
            .map(|p| PeerInfo {
                id: p.peer_id,
                name: p.peer_name,
                addr: p.peer_addr.to_string(),
                state: match p.state {
                    net::session::SessionState::Discovered => "discovered".to_string(),
                    net::session::SessionState::Pending => "pending".to_string(),
                    net::session::SessionState::Approved => "approved".to_string(),
                    net::session::SessionState::Connected => "connected".to_string(),
                },
                caps: p.caps,
                connected_online: p.connected_online,
                discovery_online: p.discovery_online,
                last_error: p.last_error.clone(),
                pending_since_ms: p.pending_since_ms,
                retry_count: p.retry_count,
                retry_enabled: p.retry_enabled,
                user_initiated: p.user_initiated,
                screen_w: p.screen_w,
                screen_h: p.screen_h,
            })
            .collect()
    }
}

pub fn start_backend() -> AppState {
    let storage = storage::Storage::new(std::path::PathBuf::from("data"));
    let device_id = storage.load_or_create_device_id();
    let device_name = storage.load_or_create_device_name();
    let config = core::Config::load_with_device_id_and_name(device_id, device_name);
    crate::logln!("[daemon] starting on port {}", config.listen_port);

    let pair_code_hash = core::crypto::shared_string(config.pair_code_hash.clone());
    stream::init();
    let sessions = std::sync::Arc::new(net::session::SessionManager::new(
        config.device_id.clone(),
        config.device_name.clone(),
        net::CAP_INPUT | net::CAP_CLIPBOARD | net::CAP_FILE | net::CAP_STREAM,
        storage,
    ));
    sessions.clone().start_heartbeat_loop();
    sessions.clone().start_clipboard_watch();

    net::quic::init(net::quic::QuicConfig { listen_port: config.listen_port }, sessions.clone());
    let _discovery = net::discovery::start(net::discovery::DiscoveryConfig {
        device_id: config.device_id.clone(),
        device_name: config.device_name.clone(),
        pair_code_hash: pair_code_hash.clone(),
        listen_port: config.listen_port,
        capabilities: net::CAP_INPUT | net::CAP_CLIPBOARD | net::CAP_FILE | net::CAP_STREAM,
        discovery_port: config.discovery_port,
        discovery_interval_secs: config.discovery_interval_secs,
        sessions: sessions.clone(),
    });

    AppState {
        sessions,
        pair_code_hash,
        mouse_report_interval_ms: std::sync::atomic::AtomicU64::new(8),
        input_mode: std::sync::RwLock::new(InputMode::RemoteControl),
        capture_provider: std::sync::RwLock::new(stream::CaptureProvider::WindowsGraphicsCapture),
        virtual_cursor_state: std::sync::RwLock::new(VirtualCursorState {
            x: 0.0,
            y: 0.0,
            visible: false,
            remote_active: false,
        }),
        input_ownership_state: std::sync::RwLock::new(input::InputOwnershipState::default()),
        window_stream_sessions: std::sync::RwLock::new(Vec::new()),
        controller_layout: std::sync::Arc::new(std::sync::RwLock::new(
            std::collections::HashMap::new(),
        )),
    }
}

pub fn run_daemon() {
    let state = start_backend();
    let pair_code_hash = state.pair_code_hash.clone();

    crate::logln!("[daemon] running (stub)");
    spawn_command_console(pair_code_hash, state.sessions);
    loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

fn spawn_command_console(
    pair_code_hash: core::crypto::SharedString,
    sessions: std::sync::Arc<net::session::SessionManager>,
) {
    std::thread::spawn(move || {
        use std::io::{self, Write};

        crate::logln!("[daemon] command: 'code 123456' update pair code, 'code' clear");
        crate::logln!("[daemon] command: 'allow <peer_id>' or 'deny <peer_id>'");
        crate::logln!("[daemon] command: 'rx handshake|auth_request|auth_response'");
        crate::logln!("[daemon] command: 'discover <ip>' (send discovery unicast)");
        crate::logln!("[daemon] command: 'peers' (list known peers)");
        let stdin = io::stdin();
        let mut input = String::new();
        loop {
            input.clear();
            let _ = write!(io::stdout(), "> ");
            let _ = io::stdout().flush();
            if stdin.read_line(&mut input).is_err() {
                break;
            }
            let line = input.trim();
            if let Some(code) = line.strip_prefix("code") {
                let code = code.trim();
                if core::crypto::update_pair_code_hash(&pair_code_hash, code) {
                    if code.is_empty() {
                        crate::logln!("[daemon] pair code cleared");
                    } else {
                        crate::logln!("[daemon] pair code updated");
                    }
                } else {
                    crate::logln!("[daemon] invalid pair code, expected 6 digits");
                }
            }
            if let Some(rest) = line.strip_prefix("allow") {
                let peer_id = rest.trim();
                if !peer_id.is_empty() {
                    sessions.allow_peer(peer_id);
                }
            }
            if let Some(rest) = line.strip_prefix("deny") {
                let peer_id = rest.trim();
                if !peer_id.is_empty() {
                    sessions.deny_peer(peer_id);
                }
            }
            if let Some(rest) = line.strip_prefix("rx") {
                let kind = rest.trim();
                simulate_rx(kind, &sessions);
            }
            if let Some(rest) = line.strip_prefix("discover") {
                let ip = rest.trim();
                if !ip.is_empty() {
                    send_unicast_discovery(ip, &pair_code_hash);
                }
            }
            if line == "peers" {
                print_peers(&sessions);
            }
        }
    });
}

fn simulate_rx(kind: &str, sessions: &std::sync::Arc<net::session::SessionManager>) {
    let peer_id = "peer-sim-1";
    let peer_name = "SimDevice";
    let peer_addr: std::net::SocketAddr = "127.0.0.1:38601".parse().unwrap();
    match kind {
        "handshake" => {
            let payload = net::protocol::HandshakePayload {
                device_id: peer_id.to_string(),
                device_name: peer_name.to_string(),
                platform: "windows".to_string(),
                version: "0.1.0".to_string(),
                capabilities: net::CAP_INPUT | net::CAP_CLIPBOARD,
                nonce: [1u8; 16],
                protocol_version: net::protocol::PROTOCOL_VERSION,
                screen_w: None,
                screen_h: None,
            };
            sessions.on_handshake_received(payload, peer_addr);
        }
        "auth_request" => {
            let payload = net::protocol::AuthRequestPayload {
                requester_id: peer_id.to_string(),
                requester_name: peer_name.to_string(),
                requested_caps: net::CAP_INPUT | net::CAP_CLIPBOARD,
                request_time: 0,
            };
            sessions.on_auth_request_received(payload, peer_addr);
        }
        "auth_response" => {
            let payload = net::protocol::AuthResponsePayload {
                accept: true,
                allowed_caps: net::CAP_INPUT | net::CAP_CLIPBOARD,
                reason: None,
                responder_id: Some(peer_id.to_string()),
                reason_code: None,
            };
            sessions.on_auth_response_received(payload, peer_id);
        }
        _ => crate::logln!("[daemon] unknown rx kind"),
    }
}

fn send_unicast_discovery(ip: &str, pair_code_hash: &core::crypto::SharedString) {
    use std::net::UdpSocket;

    let addr = format!("{ip}:38600");
    let hash = pair_code_hash.read().map(|v| v.clone()).unwrap_or_default();
    let msg = net::protocol::Message::Discovery(net::protocol::DiscoveryPayload {
        device_id: "manual".to_string(),
        device_name: "ManualDiscover".to_string(),
        platform: "windows".to_string(),
        version: "0.1.0".to_string(),
        pair_code_hash: hash,
        capabilities: net::CAP_INPUT | net::CAP_CLIPBOARD | net::CAP_FILE | net::CAP_STREAM,
        listen_port: 38601,
        protocol_version: net::protocol::PROTOCOL_VERSION,
        screen_w: None,
        screen_h: None,
    });
    let codec = net::protocol::codec_from_env();
    let env = net::protocol::wrap_envelope(1, 0, &msg, codec);
    let bytes = net::protocol::encode_envelope(codec, &env);

    if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
        let _ = socket.send_to(&bytes, &addr);
        crate::logln!("[daemon] discover -> {}", addr);
    } else {
        crate::logln!("[daemon] discover failed: bind error");
    }
}

fn print_peers(sessions: &std::sync::Arc<net::session::SessionManager>) {
    let list = sessions.list_peers();
    if list.is_empty() {
        crate::logln!("[peers] empty");
        return;
    }
    for p in list {
        crate::logln!(
            "[peers] id={} name={} addr={} state={:?} caps=0x{:x}",
            p.peer_id,
            p.peer_name,
            p.peer_addr,
            p.state,
            p.caps
        );
    }
}

fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}
