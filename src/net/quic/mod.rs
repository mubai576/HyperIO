#[derive(Clone, Debug)]
pub struct QuicConfig {
    pub listen_port: u16,
}

pub fn init(_config: QuicConfig) {
    println!("[quic] init (stub)");
}
