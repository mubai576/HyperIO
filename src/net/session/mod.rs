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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionState {
    Pending,
    Approved,
    Connected,
}

#[derive(Clone, Debug)]
pub struct SessionManager {
    local_id: String,
    local_name: String,
    local_caps: u32,
    peers: Arc<RwLock<HashMap<String, SessionPeer>>>,
    trusted: Arc<RwLock<HashMap<String, TrustRecord>>>,
    storage: Storage,
}

impl SessionManager {
    pub fn new(local_id: String, local_name: String, local_caps: u32, storage: Storage) -> Self {
        let trusted_list = storage.load_trust();
        let mut trusted_map = HashMap::new();
        for t in trusted_list {
            trusted_map.insert(t.peer_id.clone(), t);
        }
        Self {
            local_id,
            local_name,
            local_caps,
            peers: Arc::new(RwLock::new(HashMap::new())),
            trusted: Arc::new(RwLock::new(trusted_map)),
            storage,
        }
    }

    pub fn on_discovered(
        &self,
        peer_id: String,
        peer_name: String,
        peer_addr: std::net::SocketAddr,
        peer_caps: u32,
    ) {
        if self.is_known(&peer_id) {
            return;
        }
        let intent = HandshakeIntent {
            peer_id,
            peer_name,
            peer_addr,
            requested_caps: self.local_caps,
        };
        self.insert_peer(intent.clone(), peer_caps, SessionState::Pending);
        self.initiate_handshake(intent);
    }

    pub fn on_handshake_received(
        &self,
        payload: protocol::HandshakePayload,
        peer_addr: std::net::SocketAddr,
    ) {
        if payload.device_id == self.local_id {
            return;
        }
        self.insert_peer(
            HandshakeIntent {
                peer_id: payload.device_id.clone(),
                peer_name: payload.device_name.clone(),
                peer_addr,
                requested_caps: payload.capabilities,
            },
            payload.capabilities,
            SessionState::Pending,
        );
        if self.is_trusted(&payload.device_id) {
            self.send_auth_response(&payload.device_id, true);
            return;
        }
        let bytes = build_auth_request(
            &payload.device_id,
            &payload.device_name,
            self.local_caps,
        );
        quic::send_auth_request(
            &quic::QuicPeer {
                peer_id: payload.device_id,
                peer_name: payload.device_name,
                addr: peer_addr,
            },
            &bytes,
        );
    }

    pub fn on_auth_request_received(
        &self,
        payload: protocol::AuthRequestPayload,
        peer_addr: std::net::SocketAddr,
    ) {
        self.insert_peer(
            HandshakeIntent {
                peer_id: payload.requester_id.clone(),
                peer_name: payload.requester_name.clone(),
                peer_addr,
                requested_caps: payload.requested_caps,
            },
            payload.requested_caps,
            SessionState::Pending,
        );
        if self.is_trusted(&payload.requester_id) {
            self.send_auth_response(&payload.requester_id, true);
            return;
        }
        crate::logln!(
            "[session] auth_request <- peer={} name={} caps=0x{:x}",
            payload.requester_id,
            payload.requester_name,
            payload.requested_caps
        );
    }

    pub fn on_auth_response_received(
        &self,
        payload: protocol::AuthResponsePayload,
        peer_id: &str,
    ) {
        self.handle_auth_response(peer_id, payload.accept, payload.allowed_caps);
    }

    pub fn handle_auth_response(&self, peer_id: &str, accept: bool, allowed_caps: u32) {
        if let Ok(mut peers) = self.peers.write() {
            if let Some(peer) = peers.get_mut(peer_id) {
                peer.caps = allowed_caps;
                peer.state = if accept {
                    SessionState::Approved
                } else {
                    SessionState::Pending
                };
                crate::logln!(
                    "[session] auth_response -> peer={} accept={} caps=0x{:x}",
                    peer_id, accept, allowed_caps
                );
            }
        }
    }

    pub fn allow_peer(&self, peer_id: &str) {
        self.send_auth_response(peer_id, true);
        self.persist_trust(peer_id);
    }

    pub fn deny_peer(&self, peer_id: &str) {
        self.send_auth_response(peer_id, false);
    }

    fn send_auth_response(&self, peer_id: &str, accept: bool) {
        let peer = match self.get_peer(peer_id) {
            Some(p) => p,
            None => return,
        };
        let bytes = build_auth_response(accept, peer.caps);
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

    fn initiate_handshake(&self, intent: HandshakeIntent) {
        let bytes = build_handshake(&self.local_id, &self.local_name, intent.requested_caps);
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

    fn insert_peer(&self, intent: HandshakeIntent, caps: u32, state: SessionState) {
        if let Ok(mut peers) = self.peers.write() {
            // Replace any existing peer that points to the same address.
            peers.retain(|_, p| p.peer_addr != intent.peer_addr);
            peers.insert(
                intent.peer_id.clone(),
                SessionPeer {
                    peer_id: intent.peer_id,
                    peer_name: intent.peer_name,
                    peer_addr: intent.peer_addr,
                    caps,
                    state,
                },
            );
        }
    }

    fn update_state(&self, peer_id: &str, state: SessionState) {
        if let Ok(mut peers) = self.peers.write() {
            if let Some(peer) = peers.get_mut(peer_id) {
                peer.state = state;
            }
        }
    }

    fn get_peer(&self, peer_id: &str) -> Option<SessionPeer> {
        self.peers.read().ok()?.get(peer_id).cloned()
    }

    fn is_known(&self, peer_id: &str) -> bool {
        self.peers.read().ok().map_or(false, |m| m.contains_key(peer_id))
    }

    pub fn peer_id_by_addr(&self, addr: std::net::SocketAddr) -> Option<String> {
        let peers = self.peers.read().ok()?;
        peers
            .values()
            .find(|p| p.peer_addr == addr)
            .map(|p| p.peer_id.clone())
    }

    pub fn list_peers(&self) -> Vec<SessionPeer> {
        self.peers
            .read()
            .map(|m| m.values().cloned().collect())
            .unwrap_or_default()
    }

    fn is_trusted(&self, peer_id: &str) -> bool {
        self.trusted
            .read()
            .ok()
            .map_or(false, |m| m.contains_key(peer_id))
    }

    fn persist_trust(&self, peer_id: &str) {
        let peer = match self.get_peer(peer_id) {
            Some(p) => p,
            None => return,
        };
        let record = TrustRecord {
            peer_id: peer.peer_id.clone(),
            peer_name: peer.peer_name.clone(),
            allowed_caps: peer.caps,
            trust_level: 1,
        };
        if let Ok(mut map) = self.trusted.write() {
            map.insert(record.peer_id.clone(), record);
            let list: Vec<TrustRecord> = map.values().cloned().collect();
            self.storage.save_trust(&list);
        }
    }
}

pub fn build_handshake(device_id: &str, device_name: &str, caps: u32) -> Vec<u8> {
    let codec = protocol::codec_from_env();
    let payload = protocol::HandshakePayload {
        device_id: device_id.to_string(),
        device_name: device_name.to_string(),
        platform: "windows".to_string(),
        version: "0.1.0".to_string(),
        capabilities: caps,
        nonce: rand_nonce(),
        protocol_version: protocol::PROTOCOL_VERSION,
    };
    let msg = Message::Handshake(payload);
    let env = protocol::wrap_envelope(1, now_ms(), &msg, codec);
    protocol::encode_envelope(codec, &env)
}

pub fn build_auth_request(peer_id: &str, peer_name: &str, caps: u32) -> Vec<u8> {
    let codec = protocol::codec_from_env();
    let payload = protocol::AuthRequestPayload {
        requester_id: peer_id.to_string(),
        requester_name: peer_name.to_string(),
        requested_caps: caps,
        request_time: now_ms(),
    };
    let msg = Message::AuthRequest(payload);
    let env = protocol::wrap_envelope(1, now_ms(), &msg, codec);
    protocol::encode_envelope(codec, &env)
}

pub fn build_auth_response(accept: bool, allowed_caps: u32) -> Vec<u8> {
    let codec = protocol::codec_from_env();
    let payload = protocol::AuthResponsePayload {
        accept,
        allowed_caps,
        reason: None,
    };
    let msg = Message::AuthResponse(payload);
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
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
