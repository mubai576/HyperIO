#[derive(Clone, Debug)]
pub struct QuicConfig {
    pub listen_port: u16,
}

#[derive(Clone, Debug)]
pub struct QuicPeer {
    pub peer_id: String,
    pub peer_name: String,
    pub addr: std::net::SocketAddr,
}

use std::net::UdpSocket;
use std::sync::{Arc, OnceLock};

static SOCKET: OnceLock<Arc<UdpSocket>> = OnceLock::new();

pub fn init(config: QuicConfig, sessions: Arc<crate::net::session::SessionManager>) {
    let socket = match UdpSocket::bind(format!("0.0.0.0:{}", config.listen_port)) {
        Ok(s) => s,
        Err(e) => {
            crate::logln!("[quic] warn: bind failed: {e}");
            return;
        }
    };
    if socket.set_nonblocking(true).is_err() {
        crate::logln!("[quic] warn: set_nonblocking failed");
    }
    let socket = Arc::new(socket);
    if SOCKET.set(socket.clone()).is_err() {
        crate::logln!("[quic] warn: socket already initialized");
        return;
    }
    crate::logln!("[quic] init listen_port={}", config.listen_port);
    spawn_recv_loop(socket, sessions);
}

fn spawn_recv_loop(socket: Arc<UdpSocket>, sessions: Arc<crate::net::session::SessionManager>) {
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            match socket.recv_from(&mut buf) {
                Ok((len, src)) => {
                    handle_packet(&buf[..len], src, &sessions);
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => {
                    // Windows UDP can surface ICMP "port unreachable" as ConnectionReset.
                    // Ignore to avoid log spam.
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                Err(e) => {
                    crate::logln!("[quic] warn: recv failed: {e}");
                    std::thread::sleep(std::time::Duration::from_millis(200));
                }
            }
        }
    });
}

fn handle_packet(
    bytes: &[u8],
    src: std::net::SocketAddr,
    sessions: &crate::net::session::SessionManager,
) {
    use crate::net::protocol::{self, Message};

    let (codec, env) = match protocol::decode_envelope_auto(bytes) {
        Some(v) => v,
        None => return,
    };
    match protocol::decode_message_auto(codec, &env.payload) {
        Some(Message::Handshake(payload)) => {
            sessions.on_handshake_received(payload, src);
        }
        Some(Message::AuthRequest(payload)) => {
            sessions.on_auth_request_received(payload, src);
        }
        Some(Message::AuthResponse(payload)) => {
            if let Some(peer_id) = sessions.peer_id_by_addr(src) {
                sessions.on_auth_response_received(payload, &peer_id);
            } else {
                crate::logln!("[quic] warn: auth_response from unknown addr {}", src);
            }
        }
        Some(Message::Heartbeat(payload)) => {
            sessions.on_heartbeat_received(payload, src);
        }
        Some(Message::Input(payload)) => {
            sessions.on_input_received(payload);
        }
        Some(Message::ClipboardText(payload)) => {
            sessions.on_clipboard_received(payload);
        }
        _ => {}
    }
}

pub fn send_handshake(peer: &QuicPeer, bytes: &[u8]) {
    if let Some(socket) = SOCKET.get() {
        let _ = socket.send_to(bytes, peer.addr);
    } else {
        crate::logln!("[quic] warn: send without init");
    }
    crate::logln!(
        "[quic] send handshake -> peer={} name={} addr={} bytes={}",
        peer.peer_id,
        peer.peer_name,
        peer.addr,
        bytes.len()
    );
}

pub fn send_auth_request(peer: &QuicPeer, bytes: &[u8]) {
    if let Some(socket) = SOCKET.get() {
        let _ = socket.send_to(bytes, peer.addr);
    } else {
        crate::logln!("[quic] warn: send without init");
    }
    crate::logln!(
        "[quic] send auth_request -> peer={} name={} addr={} bytes={}",
        peer.peer_id,
        peer.peer_name,
        peer.addr,
        bytes.len()
    );
}

pub fn send_auth_response(peer: &QuicPeer, bytes: &[u8]) {
    if let Some(socket) = SOCKET.get() {
        let _ = socket.send_to(bytes, peer.addr);
    } else {
        crate::logln!("[quic] warn: send without init");
    }
    crate::logln!(
        "[quic] send auth_response -> peer={} name={} addr={} bytes={}",
        peer.peer_id,
        peer.peer_name,
        peer.addr,
        bytes.len()
    );
}

pub fn send_heartbeat(peer: &QuicPeer, bytes: &[u8]) {
    if let Some(socket) = SOCKET.get() {
        let _ = socket.send_to(bytes, peer.addr);
    } else {
        crate::logln!("[quic] warn: send without init");
    }
}

pub fn send_clipboard(peer: &QuicPeer, bytes: &[u8]) {
    if let Some(socket) = SOCKET.get() {
        let _ = socket.send_to(bytes, peer.addr);
    } else {
        crate::logln!("[quic] warn: send without init");
    }
}
