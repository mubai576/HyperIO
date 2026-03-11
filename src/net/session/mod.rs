use crate::net::protocol::{self, Codec, Message};
use crate::net::quic;

#[derive(Clone, Debug)]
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

pub fn build_handshake(device_id: &str, device_name: &str, caps: u32) -> Vec<u8> {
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
    let env = protocol::wrap_envelope(1, now_ms(), &msg, Codec::Bincode);
    protocol::encode_envelope(Codec::Bincode, &env)
}

pub fn decode_handshake(bytes: &[u8]) -> Option<protocol::HandshakePayload> {
    let env = protocol::decode_envelope(Codec::Bincode, bytes)?;
    if env.msg_type != "handshake" {
        return None;
    }
    match protocol::decode_message(Codec::Bincode, &env.payload) {
        Some(Message::Handshake(payload)) => Some(payload),
        _ => None,
    }
}

pub fn initiate_handshake(intent: HandshakeIntent, local_id: &str, local_name: &str) {
    let bytes = build_handshake(local_id, local_name, intent.requested_caps);
    println!(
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
