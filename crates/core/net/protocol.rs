use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u16 = 1;
pub const MIN_COMPATIBLE_VERSION: u16 = 1;

#[derive(Clone, Copy, Debug)]
pub enum Codec {
    Bincode,
    Json,
}

pub fn codec_from_env() -> Codec {
    match std::env::var("HYPERIO_CODEC") {
        Ok(v) if v.eq_ignore_ascii_case("json") => Codec::Json,
        _ => Codec::Bincode,
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Envelope {
    pub msg_type: String,
    pub protocol_version: u16,
    pub seq: u64,
    pub ts_ms: u64,
    pub payload: Vec<u8>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct DiscoveryPayload {
    pub device_id: String,
    pub device_name: String,
    pub platform: String,
    pub version: String,
    pub pair_code_hash: String,
    pub capabilities: u32,
    pub listen_port: u16,
    pub protocol_version: u16,
    #[serde(default)]
    pub screen_w: Option<u32>,
    #[serde(default)]
    pub screen_h: Option<u32>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct HandshakePayload {
    pub device_id: String,
    pub device_name: String,
    pub platform: String,
    pub version: String,
    pub capabilities: u32,
    pub nonce: [u8; 16],
    pub protocol_version: u16,
    #[serde(default)]
    pub screen_w: Option<u32>,
    #[serde(default)]
    pub screen_h: Option<u32>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct AuthRequestPayload {
    pub requester_id: String,
    pub requester_name: String,
    pub requested_caps: u32,
    pub request_time: u64,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct AuthResponsePayload {
    pub accept: bool,
    pub allowed_caps: u32,
    pub reason: Option<String>,
    #[serde(default)]
    pub responder_id: Option<String>,
    #[serde(default)]
    pub reason_code: Option<u8>,
}

pub mod auth_reason {
    pub const REJECTED: u8 = 1;
    pub const NO_COMMON_CAPS: u8 = 2;
    pub const UNKNOWN: u8 = 255;
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct InputPayload {
    pub kind: String,
    pub code: u32,
    pub value: i32,
    pub flags: u32,
    pub ts_ms: u64,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ClipboardTextPayload {
    pub text: String,
    pub source_id: String,
    pub ts_ms: u64,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct HeartbeatPayload {
    pub device_id: String,
    pub ts_ms: u64,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct GoodbyePayload {
    pub device_id: String,
    pub reason: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct WindowStreamSurfacePayload {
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

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct WindowStreamClosePayload {
    pub session_id: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct WindowStreamStartPayloadV2 {
    pub session_id: String,
    pub codec: crate::stream::StreamCodec,
    pub target_fps: u32,
    pub quality_profile: crate::stream::StreamQualityProfile,
    pub frame_width: u32,
    pub frame_height: u32,
    pub pixel_format: String,
    pub latency_mode: String,
    pub active_path: crate::stream::WindowStreamActivePath,
    pub supports_native_streaming: bool,
    pub native_encoder_state: String,
    pub native_encoder_reason: Option<String>,
    pub native_playback_ready: bool,
    pub native_playback_reason: Option<String>,
    pub fallback_reason: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct WindowStreamFramePayloadV2 {
    pub session_id: String,
    pub frame_id: String,
    pub codec: crate::stream::StreamCodec,
    pub ts_ms: u64,
    pub source_ts_ms: u64,
    pub width: u32,
    pub height: u32,
    pub pixel_format: String,
    pub key_frame: bool,
    pub dropped_old_frames: u64,
    pub bytes: Vec<u8>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct WindowStreamReconfigurePayloadV2 {
    pub session_id: String,
    pub codec: crate::stream::StreamCodec,
    pub target_fps: u32,
    pub quality_profile: crate::stream::StreamQualityProfile,
    pub frame_width: u32,
    pub frame_height: u32,
    pub pixel_format: String,
    pub latency_mode: String,
    pub active_path: crate::stream::WindowStreamActivePath,
    pub supports_native_streaming: bool,
    pub native_encoder_state: String,
    pub native_encoder_reason: Option<String>,
    pub native_playback_ready: bool,
    pub native_playback_reason: Option<String>,
    pub fallback_reason: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct WindowStreamStatsPayloadV2 {
    pub session_id: String,
    pub stats: crate::stream::WindowStreamTransportStats,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum Message {
    Discovery(DiscoveryPayload),
    Handshake(HandshakePayload),
    AuthRequest(AuthRequestPayload),
    AuthResponse(AuthResponsePayload),
    Input(InputPayload),
    ClipboardText(ClipboardTextPayload),
    Heartbeat(HeartbeatPayload),
    Goodbye(GoodbyePayload),
    WindowStreamSurface(WindowStreamSurfacePayload),
    WindowStreamClose(WindowStreamClosePayload),
    WindowStreamStartV2(WindowStreamStartPayloadV2),
    WindowStreamFrameV2(WindowStreamFramePayloadV2),
    WindowStreamReconfigureV2(WindowStreamReconfigurePayloadV2),
    WindowStreamStatsV2(WindowStreamStatsPayloadV2),
}

pub fn encode_message(codec: Codec, msg: &Message) -> Vec<u8> {
    match codec {
        Codec::Bincode => bincode::serialize(msg).unwrap_or_default(),
        Codec::Json => serde_json::to_vec(msg).unwrap_or_default(),
    }
}

pub fn decode_message(codec: Codec, bytes: &[u8]) -> Option<Message> {
    match codec {
        Codec::Bincode => bincode::deserialize(bytes).ok(),
        Codec::Json => serde_json::from_slice(bytes).ok(),
    }
}

pub fn wrap_envelope(seq: u64, ts_ms: u64, msg: &Message, codec: Codec) -> Envelope {
    let (msg_type, payload) = match msg {
        Message::Discovery(_) => ("discovery", encode_message(codec, msg)),
        Message::Handshake(_) => ("handshake", encode_message(codec, msg)),
        Message::AuthRequest(_) => ("auth_request", encode_message(codec, msg)),
        Message::AuthResponse(_) => ("auth_response", encode_message(codec, msg)),
        Message::Input(_) => ("input", encode_message(codec, msg)),
        Message::ClipboardText(_) => ("clipboard_text", encode_message(codec, msg)),
        Message::Heartbeat(_) => ("heartbeat", encode_message(codec, msg)),
        Message::Goodbye(_) => ("goodbye", encode_message(codec, msg)),
        Message::WindowStreamSurface(_) => ("window_stream_surface", encode_message(codec, msg)),
        Message::WindowStreamClose(_) => ("window_stream_close", encode_message(codec, msg)),
        Message::WindowStreamStartV2(_) => ("window_stream_start_v2", encode_message(codec, msg)),
        Message::WindowStreamFrameV2(_) => ("window_stream_frame_v2", encode_message(codec, msg)),
        Message::WindowStreamReconfigureV2(_) => {
            ("window_stream_reconfigure_v2", encode_message(codec, msg))
        }
        Message::WindowStreamStatsV2(_) => ("window_stream_stats_v2", encode_message(codec, msg)),
    };

    Envelope {
        msg_type: msg_type.to_string(),
        protocol_version: PROTOCOL_VERSION,
        seq,
        ts_ms,
        payload,
    }
}

pub fn encode_envelope(codec: Codec, envelope: &Envelope) -> Vec<u8> {
    match codec {
        Codec::Bincode => bincode::serialize(envelope).unwrap_or_default(),
        Codec::Json => serde_json::to_vec(envelope).unwrap_or_default(),
    }
}

pub fn decode_envelope(codec: Codec, bytes: &[u8]) -> Option<Envelope> {
    match codec {
        Codec::Bincode => bincode::deserialize(bytes).ok(),
        Codec::Json => serde_json::from_slice(bytes).ok(),
    }
}

pub fn decode_envelope_auto(bytes: &[u8]) -> Option<(Codec, Envelope)> {
    let preferred = codec_from_env();
    if let Some(env) = decode_envelope(preferred, bytes) {
        return Some((preferred, env));
    }
    let fallback = match preferred {
        Codec::Bincode => Codec::Json,
        Codec::Json => Codec::Bincode,
    };
    decode_envelope(fallback, bytes).map(|env| (fallback, env))
}

pub fn decode_message_auto(codec: Codec, bytes: &[u8]) -> Option<Message> {
    decode_message(codec, bytes)
}
