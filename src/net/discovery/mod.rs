use crate::net::protocol::{self, Codec, Message};

#[derive(Clone, Debug)]
pub struct DiscoveryConfig {
    pub device_id: String,
    pub device_name: String,
    pub pair_code_hash: String,
    pub listen_port: u16,
    pub capabilities: u32,
}

#[derive(Debug)]
pub struct DiscoveryHandle {
    running: bool,
}

pub fn start(config: DiscoveryConfig) -> DiscoveryHandle {
    let msg = Message::Discovery(protocol::DiscoveryPayload {
        device_id: config.device_id.clone(),
        device_name: config.device_name.clone(),
        platform: "windows".to_string(),
        version: "0.1.0".to_string(),
        pair_code_hash: config.pair_code_hash.clone(),
        capabilities: config.capabilities,
        listen_port: config.listen_port,
        protocol_version: protocol::PROTOCOL_VERSION,
    });

    let env = protocol::wrap_envelope(1, now_ms(), &msg, Codec::Bincode);
    let bytes = protocol::encode_envelope(Codec::Bincode, &env);

    println!(
        "[discovery] start device={} name={} port={} caps=0x{:x} packet={} bytes",
        config.device_id,
        config.device_name,
        config.listen_port,
        config.capabilities,
        bytes.len()
    );

    DiscoveryHandle { running: true }
}

impl DiscoveryHandle {
    pub fn stop(&mut self) {
        if self.running {
            println!("[discovery] stop");
            self.running = false;
        }
    }
}

fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
