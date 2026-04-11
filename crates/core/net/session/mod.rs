use crate::net::protocol::{self, Message};
use crate::net::quic;
use crate::storage::Storage;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct TrustRecord {
    pub peer_id: String,
    pub peer_name: String,
    pub allowed_caps: u32,
    pub trust_level: u8,
    #[serde(default)]
    pub cert_fingerprint: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionRole {
    Controller,
    Controlled,
}

#[derive(Clone, Debug)]
pub struct HandshakeIntent {
    pub peer_id: String,
    pub peer_name: String,
    pub peer_addr: std::net::SocketAddr,
    pub requested_caps: u32,
}

#[derive(Clone, Debug)]
pub struct SessionPeer {
    pub peer_id: String,
    pub peer_name: String,
    pub peer_addr: std::net::SocketAddr,
    pub caps: u32,
    pub state: SessionState,
    pub last_seen_ms: u64,
    pub connected_online: bool,
    pub discovery_online: bool,
    pub last_discovery_ms: u64,
    pub last_error: Option<String>,
    pub pending_since_ms: Option<u64>,
    pub retry_count: u8,
    pub retry_enabled: bool,
    pub user_initiated: bool,
    pub auth_responded: bool,
    pub screen_w: Option<u32>,
    pub screen_h: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionState {
    Discovered,
    Pending,
    Approved,
    Connected,
}

pub struct SessionManager {
    local_id: String,
    local_name: String,
    local_caps: u32,
    local_screen_w: std::sync::atomic::AtomicU32,
    local_screen_h: std::sync::atomic::AtomicU32,
    peers: Arc<RwLock<HashMap<String, SessionPeer>>>,
    addr_index: Arc<RwLock<HashMap<std::net::SocketAddr, String>>>,
    trusted: Arc<RwLock<HashMap<String, TrustRecord>>>,
    storage: Storage,
    heartbeat_interval_ms: u64,
    heartbeat_timeout_ms: u64,
    discovery_timeout_ms: u64,
    clipboard_state: crate::clipboard::ClipboardState,
    role: Arc<RwLock<SessionRole>>,
    now_ms_fn: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl SessionManager {
    pub fn new(local_id: String, local_name: String, local_caps: u32, storage: Storage) -> Self {
        Self::new_with_time(local_id, local_name, local_caps, storage, Arc::new(now_ms))
    }

    pub fn new_with_time(
        local_id: String,
        local_name: String,
        local_caps: u32,
        storage: Storage,
        now_ms_fn: Arc<dyn Fn() -> u64 + Send + Sync>,
    ) -> Self {
        let trusted_list = storage.load_trust();
        let mut trusted_map = HashMap::new();
        for t in trusted_list {
            trusted_map.insert(t.peer_id.clone(), t);
        }
        Self {
            local_id,
            local_name,
            local_caps,
            local_screen_w: std::sync::atomic::AtomicU32::new(0),
            local_screen_h: std::sync::atomic::AtomicU32::new(0),
            peers: Arc::new(RwLock::new(HashMap::new())),
            addr_index: Arc::new(RwLock::new(HashMap::new())),
            trusted: Arc::new(RwLock::new(trusted_map)),
            storage,
            heartbeat_interval_ms: 2_000,
            heartbeat_timeout_ms: 6_000,
            discovery_timeout_ms: 6_000,
            clipboard_state: crate::clipboard::ClipboardState::new(),
            role: Arc::new(RwLock::new(SessionRole::Controlled)),
            now_ms_fn,
        }
    }

    fn now(&self) -> u64 {
        (self.now_ms_fn)()
    }

    pub fn set_role(&self, role: SessionRole) {
        if let Ok(mut r) = self.role.write() {
            *r = role;
        }
        crate::logln!("[session] role set -> {:?}", role);
    }

    pub fn set_local_screen_size(&self, w: u32, h: u32) {
        self.local_screen_w.store(w, std::sync::atomic::Ordering::Relaxed);
        self.local_screen_h.store(h, std::sync::atomic::Ordering::Relaxed);
        crate::logln!("[session] local screen size set {}x{}", w, h);
    }

    pub fn local_screen_size(&self) -> (u32, u32) {
        (
            self.local_screen_w.load(std::sync::atomic::Ordering::Relaxed),
            self.local_screen_h.load(std::sync::atomic::Ordering::Relaxed),
        )
    }

    pub fn local_device_name(&self) -> &str {
        &self.local_name
    }

    pub fn role(&self) -> SessionRole {
        self.role.read().map(|v| *v).unwrap_or(SessionRole::Controlled)
    }

    pub fn on_discovered(
        &self,
        peer_id: String,
        peer_name: String,
        peer_addr: std::net::SocketAddr,
        peer_caps: u32,
    ) -> bool {
        if self.is_known(&peer_id) {
            self.touch_peer_discovery(peer_id.as_str(), peer_addr);
            return false;
        }
        let intent =
            HandshakeIntent { peer_id, peer_name, peer_addr, requested_caps: self.local_caps };
        self.insert_peer(intent.clone(), peer_caps, SessionState::Discovered);
        self.touch_peer_discovery(intent.peer_id.as_str(), intent.peer_addr);
        true
    }

    pub fn on_handshake_received(
        &self,
        payload: protocol::HandshakePayload,
        peer_addr: std::net::SocketAddr,
    ) {
        if payload.device_id == self.local_id {
            return;
        }
        let allowed_caps = payload.capabilities & self.local_caps;
        self.insert_peer(
            HandshakeIntent {
                peer_id: payload.device_id.clone(),
                peer_name: payload.device_name.clone(),
                peer_addr,
                requested_caps: allowed_caps,
            },
            allowed_caps,
            SessionState::Pending,
        );
        self.touch_peer_discovery(payload.device_id.as_str(), peer_addr);
        self.touch_peer_connected(payload.device_id.as_str(), peer_addr);
        if let (Some(w), Some(h)) = (payload.screen_w, payload.screen_h) {
            self.set_peer_screen_size(&payload.device_id, w, h);
        }
        self.mark_user_initiated(&payload.device_id, false);
        if allowed_caps == 0 {
            self.send_auth_response_with_reason(
                &payload.device_id,
                false,
                "no_common_caps",
                protocol::auth_reason::NO_COMMON_CAPS,
            );
            return;
        }
        if self.is_trusted(&payload.device_id) {
            self.send_auth_response(&payload.device_id, true);
            return;
        }
        crate::logln!(
            "[session] pending approval <- peer={} name={}",
            payload.device_id,
            payload.device_name
        );
    }

    pub fn on_auth_request_received(
        &self,
        payload: protocol::AuthRequestPayload,
        peer_addr: std::net::SocketAddr,
    ) {
        let allowed_caps = payload.requested_caps & self.local_caps;
        self.insert_peer(
            HandshakeIntent {
                peer_id: payload.requester_id.clone(),
                peer_name: payload.requester_name.clone(),
                peer_addr,
                requested_caps: allowed_caps,
            },
            allowed_caps,
            SessionState::Pending,
        );
        self.touch_peer_discovery(payload.requester_id.as_str(), peer_addr);
        self.touch_peer_connected(payload.requester_id.as_str(), peer_addr);
        self.mark_user_initiated(&payload.requester_id, false);
        if allowed_caps == 0 {
            self.send_auth_response_with_reason(
                &payload.requester_id,
                false,
                "no_common_caps",
                protocol::auth_reason::NO_COMMON_CAPS,
            );
            return;
        }
        if self.is_trusted(&payload.requester_id) {
            self.send_auth_response(&payload.requester_id, true);
            return;
        }
        if self.role() == SessionRole::Controller {
            crate::logln!(
                "[session] auth_request ignored (controller) <- peer={} name={}",
                payload.requester_id,
                payload.requester_name
            );
            return;
        }
        crate::logln!(
            "[session] auth_request <- peer={} name={} caps=0x{:x}",
            payload.requester_id,
            payload.requester_name,
            allowed_caps
        );
    }

    pub fn on_auth_response_received(&self, payload: protocol::AuthResponsePayload, peer_id: &str) {
        self.touch_peer_by_id(peer_id);
        self.handle_auth_response(
            peer_id,
            payload.accept,
            payload.allowed_caps,
            payload.reason,
            payload.reason_code,
        );
    }

    pub fn on_heartbeat_received(
        &self,
        payload: protocol::HeartbeatPayload,
        peer_addr: std::net::SocketAddr,
    ) {
        self.touch_peer_connected(&payload.device_id, peer_addr);
    }

    pub fn on_input_received(&self, payload: protocol::InputPayload) {
        if self.role() == SessionRole::Controller {
            return;
        }
        crate::input::apply_input(payload);
    }

    pub fn on_clipboard_received(&self, payload: protocol::ClipboardTextPayload) {
        crate::clipboard::apply_clipboard(payload, &self.clipboard_state, &self.local_id);
    }

    pub fn on_window_stream_surface_received(&self, payload: protocol::WindowStreamSurfacePayload) {
        crate::stream::apply_remote_window_stream_surface(
            crate::stream::RemoteWindowStreamSurface {
                session_id: payload.session_id,
                host_peer_id: payload.host_peer_id,
                title: payload.title,
                app_name: payload.app_name,
                x: payload.x,
                y: payload.y,
                width: payload.width,
                height: payload.height,
                frame_width: payload.frame_width,
                frame_height: payload.frame_height,
                crop_x: payload.crop_x,
                crop_y: payload.crop_y,
                crop_width: payload.crop_width,
                crop_height: payload.crop_height,
                stream_state: payload.stream_state,
                preview_data_url: payload.preview_data_url,
                updated_at_ms: payload.updated_at_ms,
                playback_state: crate::stream::WindowStreamPlaybackState::default(),
                transport_stats: crate::stream::WindowStreamTransportStats::default(),
                latest_frame_resource_id: None,
            },
        );
    }

    pub fn on_window_stream_close_received(&self, payload: protocol::WindowStreamClosePayload) {
        crate::stream::remove_remote_window_stream_surface(&payload.session_id);
    }

    pub fn on_window_stream_start_v2_received(&self, payload: protocol::WindowStreamStartPayloadV2) {
        crate::stream::apply_remote_window_stream_start(
            &payload.session_id,
            crate::stream::WindowStreamPlaybackState {
                active_path: payload.active_path,
                negotiated_codec: payload.codec,
                target_fps: payload.target_fps,
                negotiated_fps: payload.target_fps,
                quality_profile: payload.quality_profile,
                frame_width: payload.frame_width,
                frame_height: payload.frame_height,
                pixel_format: payload.pixel_format,
                latency_mode: payload.latency_mode,
                supports_native_streaming: payload.supports_native_streaming,
                native_encoder_state: payload.native_encoder_state,
                native_encoder_reason: payload.native_encoder_reason,
                native_playback_ready: payload.native_playback_ready,
                native_playback_reason: payload.native_playback_reason,
                fallback_reason: payload.fallback_reason,
            },
        );
    }

    pub fn on_window_stream_frame_v2_received(&self, payload: protocol::WindowStreamFramePayloadV2) {
        crate::stream::apply_remote_window_stream_frame(
            crate::stream::EncodedFrameMeta {
                session_id: payload.session_id,
                frame_id: payload.frame_id,
                codec: payload.codec,
                ts_ms: payload.ts_ms,
                source_ts_ms: payload.source_ts_ms,
                width: payload.width,
                height: payload.height,
                bytes_len: payload.bytes.len(),
                key_frame: payload.key_frame,
                dropped_old_frames: payload.dropped_old_frames,
            },
            &payload.bytes,
        );
    }

    pub fn on_window_stream_reconfigure_v2_received(
        &self,
        payload: protocol::WindowStreamReconfigurePayloadV2,
    ) {
        crate::stream::apply_remote_window_stream_reconfigure(
            &payload.session_id,
            crate::stream::WindowStreamPlaybackState {
                active_path: payload.active_path,
                negotiated_codec: payload.codec,
                target_fps: payload.target_fps,
                negotiated_fps: payload.target_fps,
                quality_profile: payload.quality_profile,
                frame_width: payload.frame_width,
                frame_height: payload.frame_height,
                pixel_format: payload.pixel_format,
                latency_mode: payload.latency_mode,
                supports_native_streaming: payload.supports_native_streaming,
                native_encoder_state: payload.native_encoder_state,
                native_encoder_reason: payload.native_encoder_reason,
                native_playback_ready: payload.native_playback_ready,
                native_playback_reason: payload.native_playback_reason,
                fallback_reason: payload.fallback_reason,
            },
        );
    }

    pub fn on_window_stream_stats_v2_received(&self, payload: protocol::WindowStreamStatsPayloadV2) {
        crate::stream::apply_remote_window_stream_stats(&payload.session_id, payload.stats);
    }

    pub fn send_clipboard_text(&self, text: String) {
        let bytes = build_clipboard_text(&self.local_id, text);
        let peers = self.list_peers();
        for p in peers {
            if p.state != SessionState::Approved || !p.connected_online {
                continue;
            }
            quic::send_clipboard(
                &quic::QuicPeer {
                    peer_id: p.peer_id.clone(),
                    peer_name: p.peer_name.clone(),
                    addr: p.peer_addr,
                },
                &bytes,
            );
        }
    }

    pub fn start_clipboard_watch(self: Arc<Self>) {
        let local_id = self.local_id.clone();
        let state = self.clipboard_state.clone();
        let sessions = self.clone();
        crate::clipboard::start_clipboard_watch(state, local_id, move |text| {
            sessions.send_clipboard_text(text);
        });
    }

    pub fn start_input_capture(self: Arc<Self>) {
        let sessions = self.clone();
        crate::input::start_capture(move |payload| {
            if sessions.role() != SessionRole::Controller {
                return;
            }
            sessions.send_input(payload);
        });
    }

    pub fn send_input(&self, payload: protocol::InputPayload) {
        let bytes = build_input(payload);
        let peers = self.list_peers();
        for p in peers {
            if p.state != SessionState::Approved || !p.connected_online {
                continue;
            }
            if p.caps & crate::net::CAP_INPUT == 0 {
                continue;
            }
            quic::send_input(
                &quic::QuicPeer {
                    peer_id: p.peer_id.clone(),
                    peer_name: p.peer_name.clone(),
                    addr: p.peer_addr,
                },
                &bytes,
            );
        }
    }

    pub fn send_input_to(&self, peer_id: &str, payload: protocol::InputPayload) {
        let bytes = build_input(payload);
        let peer = match self.get_peer(peer_id) {
            Some(p) => p,
            None => return,
        };
        if peer.state != SessionState::Approved || !peer.connected_online {
            return;
        }
        if peer.caps & crate::net::CAP_INPUT == 0 {
            return;
        }
        quic::send_input(
            &quic::QuicPeer {
                peer_id: peer.peer_id.clone(),
                peer_name: peer.peer_name.clone(),
                addr: peer.peer_addr,
            },
            &bytes,
        );
    }

    pub fn send_window_stream_surface(
        &self,
        peer_id: &str,
        payload: protocol::WindowStreamSurfacePayload,
    ) {
        let bytes = build_window_stream_surface(payload);
        let peer = match self.get_peer(peer_id) {
            Some(p) => p,
            None => return,
        };
        if peer.state != SessionState::Approved || !peer.connected_online {
            return;
        }
        if peer.caps & crate::net::CAP_STREAM == 0 {
            return;
        }
        quic::send_window_stream(
            &quic::QuicPeer {
                peer_id: peer.peer_id.clone(),
                peer_name: peer.peer_name.clone(),
                addr: peer.peer_addr,
            },
            &bytes,
        );
    }

    pub fn send_window_stream_close(&self, peer_id: &str, session_id: String) {
        let bytes = build_window_stream_close(session_id);
        let peer = match self.get_peer(peer_id) {
            Some(p) => p,
            None => return,
        };
        if peer.state != SessionState::Approved || !peer.connected_online {
            return;
        }
        if peer.caps & crate::net::CAP_STREAM == 0 {
            return;
        }
        quic::send_window_stream(
            &quic::QuicPeer {
                peer_id: peer.peer_id.clone(),
                peer_name: peer.peer_name.clone(),
                addr: peer.peer_addr,
            },
            &bytes,
        );
    }

    pub fn send_window_stream_start_v2(
        &self,
        peer_id: &str,
        payload: protocol::WindowStreamStartPayloadV2,
    ) {
        let bytes = build_window_stream_start_v2(payload);
        let peer = match self.get_peer(peer_id) {
            Some(p) => p,
            None => return,
        };
        if peer.state != SessionState::Approved || !peer.connected_online {
            return;
        }
        if peer.caps & crate::net::CAP_STREAM == 0 {
            return;
        }
        quic::send_window_stream(
            &quic::QuicPeer {
                peer_id: peer.peer_id.clone(),
                peer_name: peer.peer_name.clone(),
                addr: peer.peer_addr,
            },
            &bytes,
        );
    }

    pub fn send_window_stream_frame_v2(
        &self,
        peer_id: &str,
        payload: protocol::WindowStreamFramePayloadV2,
    ) {
        let bytes = build_window_stream_frame_v2(payload);
        let peer = match self.get_peer(peer_id) {
            Some(p) => p,
            None => return,
        };
        if peer.state != SessionState::Approved || !peer.connected_online {
            return;
        }
        if peer.caps & crate::net::CAP_STREAM == 0 {
            return;
        }
        quic::send_window_stream(
            &quic::QuicPeer {
                peer_id: peer.peer_id.clone(),
                peer_name: peer.peer_name.clone(),
                addr: peer.peer_addr,
            },
            &bytes,
        );
    }

    pub fn send_window_stream_reconfigure_v2(
        &self,
        peer_id: &str,
        payload: protocol::WindowStreamReconfigurePayloadV2,
    ) {
        let bytes = build_window_stream_reconfigure_v2(payload);
        let peer = match self.get_peer(peer_id) {
            Some(p) => p,
            None => return,
        };
        if peer.state != SessionState::Approved || !peer.connected_online {
            return;
        }
        if peer.caps & crate::net::CAP_STREAM == 0 {
            return;
        }
        quic::send_window_stream(
            &quic::QuicPeer {
                peer_id: peer.peer_id.clone(),
                peer_name: peer.peer_name.clone(),
                addr: peer.peer_addr,
            },
            &bytes,
        );
    }

    pub fn send_window_stream_stats_v2(
        &self,
        peer_id: &str,
        payload: protocol::WindowStreamStatsPayloadV2,
    ) {
        let bytes = build_window_stream_stats_v2(payload);
        let peer = match self.get_peer(peer_id) {
            Some(p) => p,
            None => return,
        };
        if peer.state != SessionState::Approved || !peer.connected_online {
            return;
        }
        if peer.caps & crate::net::CAP_STREAM == 0 {
            return;
        }
        quic::send_window_stream(
            &quic::QuicPeer {
                peer_id: peer.peer_id.clone(),
                peer_name: peer.peer_name.clone(),
                addr: peer.peer_addr,
            },
            &bytes,
        );
    }

    pub fn handle_auth_response(
        &self,
        peer_id: &str,
        accept: bool,
        allowed_caps: u32,
        reason: Option<String>,
        reason_code: Option<u8>,
    ) {
        if let Ok(mut peers) = self.peers.write()
            && let Some(peer) = peers.get_mut(peer_id)
        {
            peer.caps = allowed_caps;
            peer.state = if accept { SessionState::Approved } else { SessionState::Pending };
            peer.last_error = if accept {
                None
            } else {
                Some(
                    reason
                        .or_else(|| {
                            reason_code.map(|code| match code {
                                crate::net::protocol::auth_reason::REJECTED => {
                                    "rejected".to_string()
                                }
                                crate::net::protocol::auth_reason::NO_COMMON_CAPS => {
                                    "no_common_caps".to_string()
                                }
                                _ => "unknown".to_string(),
                            })
                        })
                        .unwrap_or_else(|| "rejected".to_string()),
                )
            };
            if accept {
                peer.pending_since_ms = None;
                peer.retry_count = 0;
                peer.retry_enabled = false;
                peer.user_initiated = false;
                peer.auth_responded = false;
            }
            crate::logln!(
                "[session] auth_response -> peer={} accept={} caps=0x{:x}",
                peer_id,
                accept,
                allowed_caps
            );
        }
    }

    pub fn allow_peer(&self, peer_id: &str) {
        self.send_auth_response(peer_id, true);
        self.persist_trust(peer_id);
    }

    pub fn deny_peer(&self, peer_id: &str) {
        self.send_auth_response(peer_id, false);
    }

    pub fn set_peer_error(&self, peer_id: &str, message: String) {
        if let Ok(mut peers) = self.peers.write()
            && let Some(peer) = peers.get_mut(peer_id)
        {
            peer.last_error = Some(message);
        }
    }

    pub fn clear_trust(&self, peer_id: &str) {
        if let Ok(mut trusted) = self.trusted.write()
            && trusted.remove(peer_id).is_some()
        {
            let list: Vec<TrustRecord> = trusted.values().cloned().collect();
            self.storage.save_trust(&list);
        }
        if let Ok(mut peers) = self.peers.write()
            && let Some(peer) = peers.get_mut(peer_id)
        {
            peer.state = SessionState::Discovered;
            peer.last_error = Some("waiting_reconnect".to_string());
            peer.retry_enabled = false;
            peer.user_initiated = false;
            peer.auth_responded = false;
        }
        crate::logln!("[session] clear_trust -> peer={}", peer_id);
    }

    pub fn remove_peer(&self, peer_id: &str) {
        if let Ok(mut peers) = self.peers.write() {
            peers.remove(peer_id);
        }
        if let Ok(mut idx) = self.addr_index.write() {
            idx.retain(|_, v| v != peer_id);
        }
        if let Ok(mut trusted) = self.trusted.write()
            && trusted.remove(peer_id).is_some()
        {
            let list: Vec<TrustRecord> = trusted.values().cloned().collect();
            self.storage.save_trust(&list);
        }
        crate::logln!("[session] remove_peer -> {}", peer_id);
    }

    pub fn disconnect_peer(&self, peer_id: &str) {
        let peer = match self.get_peer(peer_id) {
            Some(p) => p,
            None => return,
        };
        quic::disconnect_by_addr(peer.peer_addr);
        if let Ok(mut peers) = self.peers.write()
            && let Some(p) = peers.get_mut(peer_id)
        {
            p.connected_online = false;
            p.state = SessionState::Discovered;
            p.last_error = Some("manual_disconnect".to_string());
            p.pending_since_ms = None;
            p.retry_count = 0;
            p.retry_enabled = false;
            p.user_initiated = false;
            p.auth_responded = false;
        }
        if self.role() == SessionRole::Controlled && (peer.caps & crate::net::CAP_INPUT) != 0 {
            crate::input::release_remote_cursor_lock();
        }
        crate::logln!("[session] disconnect_peer -> {}", peer_id);
    }

    pub fn request_connection(&self, peer_id: &str) {
        if self.role() != SessionRole::Controller {
            crate::logln!("[session] request_connection ignored (not controller)");
            return;
        }
        let peer = match self.take_peer_for_auth_response(peer_id) {
            Some(p) => p,
            None => return,
        };
        let intent = HandshakeIntent {
            peer_id: peer.peer_id.clone(),
            peer_name: peer.peer_name.clone(),
            peer_addr: peer.peer_addr,
            requested_caps: self.local_caps,
        };
        self.clear_peer_error(peer_id);
        self.initiate_handshake(intent);
        self.send_auth_request(peer_id);
        self.update_state(peer_id, SessionState::Pending);
        self.mark_pending(peer_id, true);
        self.mark_user_initiated(peer_id, true);
    }

    fn send_auth_response(&self, peer_id: &str, accept: bool) {
        let (reason_text, reason_code) =
            if accept { ("", 0u8) } else { ("rejected", protocol::auth_reason::REJECTED) };
        self.send_auth_response_with_reason(peer_id, accept, reason_text, reason_code);
    }

    fn send_auth_response_with_reason(
        &self,
        peer_id: &str,
        accept: bool,
        reason_text: &str,
        reason_code: u8,
    ) {
        let peer = match self.take_peer_for_auth_response(peer_id) {
            Some(p) => p,
            None => return,
        };
        let bytes =
            build_auth_response(accept, peer.caps, &self.local_id, reason_text, reason_code);
        quic::send_auth_response(
            &quic::QuicPeer {
                peer_id: peer.peer_id.clone(),
                peer_name: peer.peer_name.clone(),
                addr: peer.peer_addr,
            },
            &bytes,
        );
        if accept {
            self.update_state(peer_id, SessionState::Approved);
        }
    }

    fn take_peer_for_auth_response(&self, peer_id: &str) -> Option<SessionPeer> {
        if let Ok(mut peers) = self.peers.write()
            && let Some(peer) = peers.get_mut(peer_id)
        {
            if peer.auth_responded {
                return None;
            }
            peer.auth_responded = true;
            return Some(peer.clone());
        }
        None
    }

    fn initiate_handshake(&self, intent: HandshakeIntent) {
        let (w, h) = self.local_screen_size();
        let bytes = build_handshake(&self.local_id, &self.local_name, intent.requested_caps, w, h);
        crate::logln!(
            "[session] handshake -> peer={} name={} bytes={}",
            intent.peer_id,
            intent.peer_name,
            bytes.len()
        );
        quic::send_handshake(
            &quic::QuicPeer {
                peer_id: intent.peer_id,
                peer_name: intent.peer_name,
                addr: intent.peer_addr,
            },
            &bytes,
        );
    }

    fn send_auth_request(&self, peer_id: &str) {
        let peer = match self.get_peer(peer_id) {
            Some(p) => p,
            None => return,
        };
        let bytes = build_auth_request(&self.local_id, &self.local_name, self.local_caps);
        quic::send_auth_request(
            &quic::QuicPeer {
                peer_id: peer.peer_id.clone(),
                peer_name: peer.peer_name.clone(),
                addr: peer.peer_addr,
            },
            &bytes,
        );
        crate::logln!(
            "[session] auth_request -> peer={} name={} caps=0x{:x}",
            peer.peer_id,
            peer.peer_name,
            self.local_caps
        );
    }

    fn insert_peer(&self, intent: HandshakeIntent, caps: u32, state: SessionState) {
        if let Ok(mut peers) = self.peers.write() {
            // Replace any existing peer that points to the same address.
            peers.retain(|_, p| p.peer_addr != intent.peer_addr);
            let peer_id = intent.peer_id.clone();
            peers.insert(
                peer_id.clone(),
                SessionPeer {
                    peer_id,
                    peer_name: intent.peer_name,
                    peer_addr: intent.peer_addr,
                    caps,
                    state,
                    last_seen_ms: self.now(),
                    connected_online: false,
                    discovery_online: false,
                    last_discovery_ms: 0,
                    last_error: None,
                    pending_since_ms: None,
                    retry_count: 0,
                    retry_enabled: false,
                    user_initiated: false,
                    auth_responded: false,
                    screen_w: None,
                    screen_h: None,
                },
            );
            if let Ok(mut idx) = self.addr_index.write() {
                idx.insert(intent.peer_addr, intent.peer_id);
            }
        }
    }

    fn update_state(&self, peer_id: &str, state: SessionState) {
        if let Ok(mut peers) = self.peers.write()
            && let Some(peer) = peers.get_mut(peer_id)
        {
            peer.state = state;
        }
    }

    fn mark_pending(&self, peer_id: &str, enable_retry: bool) {
        if let Ok(mut peers) = self.peers.write()
            && let Some(peer) = peers.get_mut(peer_id)
        {
            peer.pending_since_ms = Some(self.now());
            peer.retry_count = 0;
            peer.retry_enabled = enable_retry;
        }
    }

    fn mark_user_initiated(&self, peer_id: &str, value: bool) {
        if let Ok(mut peers) = self.peers.write()
            && let Some(peer) = peers.get_mut(peer_id)
        {
            peer.user_initiated = value;
        }
    }

    fn clear_peer_error(&self, peer_id: &str) {
        if let Ok(mut peers) = self.peers.write()
            && let Some(peer) = peers.get_mut(peer_id)
        {
            peer.last_error = None;
        }
    }

    fn touch_peer_discovery(&self, peer_id: &str, peer_addr: std::net::SocketAddr) {
        if let Ok(mut peers) = self.peers.write()
            && let Some(peer) = peers.get_mut(peer_id)
        {
            peer.last_discovery_ms = self.now();
            peer.discovery_online = true;
            peer.peer_addr = peer_addr;
        }
        if let Ok(mut idx) = self.addr_index.write() {
            idx.insert(peer_addr, peer_id.to_string());
        }
    }

    fn touch_peer_connected(&self, peer_id: &str, peer_addr: std::net::SocketAddr) {
        if let Ok(mut peers) = self.peers.write()
            && let Some(peer) = peers.get_mut(peer_id)
        {
            peer.last_seen_ms = self.now();
            peer.connected_online = true;
            peer.peer_addr = peer_addr;
        }
        if let Ok(mut idx) = self.addr_index.write() {
            idx.insert(peer_addr, peer_id.to_string());
        }
    }

    fn touch_peer_by_id(&self, peer_id: &str) {
        if let Ok(mut peers) = self.peers.write()
            && let Some(peer) = peers.get_mut(peer_id)
        {
            peer.last_seen_ms = self.now();
            peer.connected_online = true;
        }
    }

    fn get_peer(&self, peer_id: &str) -> Option<SessionPeer> {
        self.peers.read().ok()?.get(peer_id).cloned()
    }

    fn is_known(&self, peer_id: &str) -> bool {
        self.peers.read().ok().is_some_and(|m| m.contains_key(peer_id))
    }

    pub fn peer_id_by_addr(&self, addr: std::net::SocketAddr) -> Option<String> {
        if let Ok(idx) = self.addr_index.read()
            && let Some(id) = idx.get(&addr)
        {
            return Some(id.clone());
        }
        let peers = self.peers.read().ok()?;
        peers.values().find(|p| p.peer_addr == addr).map(|p| p.peer_id.clone())
    }

    pub fn list_peers(&self) -> Vec<SessionPeer> {
        self.peers.read().map(|m| m.values().cloned().collect()).unwrap_or_default()
    }

    pub fn set_peer_screen_size(&self, peer_id: &str, w: u32, h: u32) {
        if let Ok(mut peers) = self.peers.write()
            && let Some(peer) = peers.get_mut(peer_id)
        {
            peer.screen_w = Some(w);
            peer.screen_h = Some(h);
        }
    }

    pub fn first_input_peer(&self) -> Option<SessionPeer> {
        self.peers.read().ok().and_then(|m| {
            m.values()
                .find(|p| {
                    p.state == SessionState::Approved
                        && p.connected_online
                        && (p.caps & crate::net::CAP_INPUT) != 0
                })
                .cloned()
        })
    }

    pub fn input_peers(&self) -> Vec<SessionPeer> {
        self.peers
            .read()
            .map(|m| {
                m.values()
                    .filter(|p| {
                        p.state == SessionState::Approved
                            && p.connected_online
                            && (p.caps & crate::net::CAP_INPUT) != 0
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    fn is_trusted(&self, peer_id: &str) -> bool {
        self.trusted.read().ok().is_some_and(|m| m.contains_key(peer_id))
    }

    fn persist_trust(&self, peer_id: &str) {
        let peer = match self.get_peer(peer_id) {
            Some(p) => p,
            None => return,
        };
        let fingerprint = crate::net::quic::fingerprint_by_addr(peer.peer_addr);
        let record = TrustRecord {
            peer_id: peer.peer_id.clone(),
            peer_name: peer.peer_name.clone(),
            allowed_caps: peer.caps,
            trust_level: 1,
            cert_fingerprint: fingerprint,
        };
        if let Ok(mut map) = self.trusted.write() {
            map.insert(record.peer_id.clone(), record);
            let list: Vec<TrustRecord> = map.values().cloned().collect();
            self.storage.save_trust(&list);
        }
    }

    pub fn is_fingerprint_allowed(&self, peer_id: &str, fingerprint: &str) -> bool {
        self.trusted
            .read()
            .ok()
            .and_then(|m| m.get(peer_id).cloned())
            .and_then(|t| t.cert_fingerprint)
            .map(|fp| fp == fingerprint)
            .unwrap_or(true)
    }

    pub fn start_heartbeat_loop(self: Arc<Self>) {
        std::thread::spawn(move || {
            loop {
                self.maintenance_tick();
                std::thread::sleep(std::time::Duration::from_millis(self.heartbeat_interval_ms));
            }
        });
    }

    pub fn maintenance_tick(&self) {
        self.send_heartbeats();
        self.check_timeouts();
    }

    fn send_heartbeats(&self) {
        let peers = self.list_peers();
        let bytes = build_heartbeat(&self.local_id);
        for p in peers {
            let qp = quic::QuicPeer {
                peer_id: p.peer_id.clone(),
                peer_name: p.peer_name.clone(),
                addr: p.peer_addr,
            };
            quic::send_heartbeat(&qp, &bytes);
        }
    }

    fn check_timeouts(&self) {
        let now = self.now();
        let role = self.role();
        let mut retry_targets: Vec<String> = Vec::new();
        let mut release_needed = false;
        if let Ok(mut peers) = self.peers.write() {
            for p in peers.values_mut() {
                if now.saturating_sub(p.last_seen_ms) > self.heartbeat_timeout_ms
                    && p.connected_online
                {
                    p.connected_online = false;
                    p.state = if p.user_initiated {
                        SessionState::Pending
                    } else {
                        SessionState::Discovered
                    };
                    p.last_error = Some("offline".to_string());
                    p.pending_since_ms = None;
                    p.retry_count = 0;
                    p.retry_enabled = false;
                    p.user_initiated = false;
                    p.auth_responded = false;
                    if role == SessionRole::Controlled && (p.caps & crate::net::CAP_INPUT) != 0 {
                        release_needed = true;
                    }
                    crate::logln!(
                        "[session] offline -> peer={} name={} state=Pending",
                        p.peer_id,
                        p.peer_name
                    );
                }
                if p.discovery_online
                    && now.saturating_sub(p.last_discovery_ms) > self.discovery_timeout_ms
                {
                    p.discovery_online = false;
                }
                if role == SessionRole::Controller
                    && p.state == SessionState::Pending
                    && p.retry_count < 5
                    && p.retry_enabled
                    && p.user_initiated
                    && let Some(since) = p.pending_since_ms
                    && now.saturating_sub(since) >= 3_000
                {
                    p.pending_since_ms = Some(now);
                    p.retry_count = p.retry_count.saturating_add(1);
                    retry_targets.push(p.peer_id.clone());
                }
                if role == SessionRole::Controller
                    && p.state == SessionState::Pending
                    && p.retry_count >= 5
                    && p.retry_enabled
                    && p.user_initiated
                {
                    p.state = SessionState::Discovered;
                    p.pending_since_ms = None;
                    p.last_error = Some("timeout".to_string());
                    p.retry_enabled = false;
                    p.user_initiated = false;
                }
            }
        }
        let mut any_connected_input = false;
        if role == SessionRole::Controlled
            && let Ok(peers) = self.peers.read()
        {
            for p in peers.values() {
                if p.connected_online && (p.caps & crate::net::CAP_INPUT) != 0 {
                    any_connected_input = true;
                    break;
                }
            }
        }
        if role == SessionRole::Controlled && (!any_connected_input || release_needed) {
            crate::input::release_remote_cursor_lock();
        }
        for peer_id in retry_targets {
            let peer = match self.get_peer(&peer_id) {
                Some(p) => p,
                None => continue,
            };
            let intent = HandshakeIntent {
                peer_id: peer.peer_id.clone(),
                peer_name: peer.peer_name.clone(),
                peer_addr: peer.peer_addr,
                requested_caps: self.local_caps,
            };
            self.initiate_handshake(intent);
            self.send_auth_request(&peer_id);
            crate::logln!("[session] retry -> peer={} count={}", peer_id, peer.retry_count);
        }
    }
}

pub fn build_handshake(
    device_id: &str,
    device_name: &str,
    caps: u32,
    screen_w: u32,
    screen_h: u32,
) -> Vec<u8> {
    let codec = protocol::codec_from_env();
    let payload = protocol::HandshakePayload {
        device_id: device_id.to_string(),
        device_name: device_name.to_string(),
        platform: "windows".to_string(),
        version: "0.1.0".to_string(),
        capabilities: caps,
        nonce: rand_nonce(),
        protocol_version: protocol::PROTOCOL_VERSION,
        screen_w: if screen_w > 0 { Some(screen_w) } else { None },
        screen_h: if screen_h > 0 { Some(screen_h) } else { None },
    };
    let msg = Message::Handshake(payload);
    let env = protocol::wrap_envelope(1, now_ms(), &msg, codec);
    protocol::encode_envelope(codec, &env)
}

pub fn build_auth_request(requester_id: &str, requester_name: &str, caps: u32) -> Vec<u8> {
    let codec = protocol::codec_from_env();
    let payload = protocol::AuthRequestPayload {
        requester_id: requester_id.to_string(),
        requester_name: requester_name.to_string(),
        requested_caps: caps,
        request_time: now_ms(),
    };
    let msg = Message::AuthRequest(payload);
    let env = protocol::wrap_envelope(1, now_ms(), &msg, codec);
    protocol::encode_envelope(codec, &env)
}

pub fn build_auth_response(
    accept: bool,
    allowed_caps: u32,
    responder_id: &str,
    reason_text: &str,
    reason_code: u8,
) -> Vec<u8> {
    let codec = protocol::codec_from_env();
    let payload = protocol::AuthResponsePayload {
        accept,
        allowed_caps,
        reason: if accept {
            None
        } else if reason_text.is_empty() {
            Some("rejected".to_string())
        } else {
            Some(reason_text.to_string())
        },
        responder_id: Some(responder_id.to_string()),
        reason_code: if accept {
            None
        } else if reason_code == 0 {
            Some(protocol::auth_reason::REJECTED)
        } else {
            Some(reason_code)
        },
    };
    let msg = Message::AuthResponse(payload);
    let env = protocol::wrap_envelope(1, now_ms(), &msg, codec);
    protocol::encode_envelope(codec, &env)
}

pub fn build_heartbeat(device_id: &str) -> Vec<u8> {
    let codec = protocol::codec_from_env();
    let payload = protocol::HeartbeatPayload { device_id: device_id.to_string(), ts_ms: now_ms() };
    let msg = Message::Heartbeat(payload);
    let env = protocol::wrap_envelope(1, now_ms(), &msg, codec);
    protocol::encode_envelope(codec, &env)
}

pub fn build_clipboard_text(source_id: &str, text: String) -> Vec<u8> {
    let codec = protocol::codec_from_env();
    let payload =
        protocol::ClipboardTextPayload { text, source_id: source_id.to_string(), ts_ms: now_ms() };
    let msg = Message::ClipboardText(payload);
    let env = protocol::wrap_envelope(1, now_ms(), &msg, codec);
    protocol::encode_envelope(codec, &env)
}

pub fn build_input(payload: protocol::InputPayload) -> Vec<u8> {
    let codec = protocol::codec_from_env();
    let msg = Message::Input(payload);
    let env = protocol::wrap_envelope(1, now_ms(), &msg, codec);
    protocol::encode_envelope(codec, &env)
}

pub fn build_window_stream_surface(payload: protocol::WindowStreamSurfacePayload) -> Vec<u8> {
    let codec = protocol::codec_from_env();
    let msg = Message::WindowStreamSurface(payload);
    let env = protocol::wrap_envelope(1, now_ms(), &msg, codec);
    protocol::encode_envelope(codec, &env)
}

pub fn build_window_stream_close(session_id: String) -> Vec<u8> {
    let codec = protocol::codec_from_env();
    let msg = Message::WindowStreamClose(protocol::WindowStreamClosePayload { session_id });
    let env = protocol::wrap_envelope(1, now_ms(), &msg, codec);
    protocol::encode_envelope(codec, &env)
}

pub fn build_window_stream_start_v2(payload: protocol::WindowStreamStartPayloadV2) -> Vec<u8> {
    let codec = protocol::codec_from_env();
    let msg = Message::WindowStreamStartV2(payload);
    let env = protocol::wrap_envelope(1, now_ms(), &msg, codec);
    protocol::encode_envelope(codec, &env)
}

pub fn build_window_stream_frame_v2(payload: protocol::WindowStreamFramePayloadV2) -> Vec<u8> {
    let codec = protocol::codec_from_env();
    let msg = Message::WindowStreamFrameV2(payload);
    let env = protocol::wrap_envelope(1, now_ms(), &msg, codec);
    protocol::encode_envelope(codec, &env)
}

pub fn build_window_stream_reconfigure_v2(
    payload: protocol::WindowStreamReconfigurePayloadV2,
) -> Vec<u8> {
    let codec = protocol::codec_from_env();
    let msg = Message::WindowStreamReconfigureV2(payload);
    let env = protocol::wrap_envelope(1, now_ms(), &msg, codec);
    protocol::encode_envelope(codec, &env)
}

pub fn build_window_stream_stats_v2(payload: protocol::WindowStreamStatsPayloadV2) -> Vec<u8> {
    let codec = protocol::codec_from_env();
    let msg = Message::WindowStreamStatsV2(payload);
    let env = protocol::wrap_envelope(1, now_ms(), &msg, codec);
    protocol::encode_envelope(codec, &env)
}

fn rand_nonce() -> [u8; 16] {
    // Placeholder; replaced with secure RNG later.
    let mut n = [0u8; 16];
    for (i, v) in n.iter_mut().enumerate() {
        *v = (i as u8).wrapping_mul(17).wrapping_add(13);
    }
    n
}

fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}
