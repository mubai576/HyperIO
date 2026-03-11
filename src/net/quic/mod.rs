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

pub fn init(_config: QuicConfig) {
    println!("[quic] init (stub)");
}

pub fn send_handshake(peer: &QuicPeer, bytes: &[u8]) {
    println!(
        "[quic] send handshake -> peer={} name={} addr={} bytes={}",
        peer.peer_id,
        peer.peer_name,
        peer.addr,
        bytes.len()
    );
}
