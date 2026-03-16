use crate::net::protocol::{self, Message};
use crate::net::session;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, RwLock,
};
use std::thread;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct DiscoveryConfig {
    pub device_id: String,
    pub device_name: String,
    pub pair_code_hash: Arc<RwLock<String>>,
    pub listen_port: u16,
    pub capabilities: u32,
    pub discovery_port: u16,
    pub discovery_interval_secs: u64,
    pub sessions: Arc<session::SessionManager>,
}

#[derive(Debug)]
pub struct DiscoveryHandle {
    running: Arc<AtomicBool>,
}

pub fn start(config: DiscoveryConfig) -> DiscoveryHandle {
    let running = Arc::new(AtomicBool::new(true));

    spawn_broadcast_loop(config.clone(), running.clone());
    spawn_receive_loop(config.clone(), running.clone());

    crate::logln!(
        "[discovery] start device={} name={} port={} caps=0x{:x}",
        config.device_id, config.device_name, config.listen_port, config.capabilities
    );

    DiscoveryHandle { running }
}

impl DiscoveryHandle {
    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        crate::logln!("[discovery] stop");
    }
}

fn spawn_broadcast_loop(config: DiscoveryConfig, running: Arc<AtomicBool>) {
    thread::spawn(move || {
        use std::net::UdpSocket;

        let addr = format!("255.255.255.255:{}", config.discovery_port);

        let socket = match UdpSocket::bind("0.0.0.0:0") {
            Ok(s) => s,
            Err(e) => {
                crate::logln!("[discovery] warn: bind udp socket failed: {e}");
                return;
            }
        };

        if socket.set_broadcast(true).is_err() {
            crate::logln!("[discovery] warn: failed to enable broadcast");
        }

        let mut seq: u64 = 1;
        while running.load(Ordering::SeqCst) {
            let bytes = build_discovery_packet(&config, seq);
            if let Err(e) = socket.send_to(&bytes, &addr) {
                // Windows may return NetworkUnreachable when no active network route.
                if e.kind() != std::io::ErrorKind::NetworkUnreachable {
                    crate::logln!("[discovery] warn: send broadcast failed: {e}");
                }
            }
            seq = seq.wrapping_add(1);
            let base_ms = config.discovery_interval_secs.saturating_mul(1000);
            let jitter = jitter_ms(seq);
            thread::sleep(Duration::from_millis(base_ms + jitter));
        }
    });
}

fn spawn_receive_loop(config: DiscoveryConfig, running: Arc<AtomicBool>) {
    thread::spawn(move || {
        use std::net::UdpSocket;

        let socket = match UdpSocket::bind(format!("0.0.0.0:{}", config.discovery_port)) {
            Ok(s) => s,
            Err(e) => {
                crate::logln!("[discovery] warn: bind recv socket failed: {e}");
                return;
            }
        };

        if socket.set_nonblocking(true).is_err() {
            crate::logln!("[discovery] warn: recv socket nonblocking failed");
        }

        let mut buf = [0u8; 2048];
        while running.load(Ordering::SeqCst) {
            match socket.recv_from(&mut buf) {
                Ok((len, src)) => {
                    if let Some((codec, env)) = protocol::decode_envelope_auto(&buf[..len]) {
                        if env.msg_type == "discovery" {
                            if let Some(Message::Discovery(payload)) =
                                protocol::decode_message_auto(codec, &env.payload)
                            {
                                if payload.device_id != config.device_id {
                                    let current_hash = read_hash(&config.pair_code_hash);
                                    if !current_hash.is_empty()
                                        && payload.pair_code_hash != current_hash
                                    {
                                        continue;
                                    }
                                    let peer_addr = std::net::SocketAddr::new(
                                        src.ip(),
                                        payload.listen_port,
                                    );
                                    let is_new = config.sessions.on_discovered(
                                        payload.device_id.clone(),
                                        payload.device_name.clone(),
                                        peer_addr,
                                        payload.capabilities,
                                    );
                                    if is_new {
                                        crate::logln!(
                                            "[discovery] found device={} name={} addr={} caps=0x{:x}",
                                            payload.device_id,
                                            payload.device_name,
                                            peer_addr,
                                            payload.capabilities
                                        );
                                    }
                                }
                            }
                        } else {
                            crate::logln!(
                                "[discovery] debug: non-discovery msg_type={} from {}",
                                env.msg_type,
                                src
                            );
                        }
                    } else {
                        crate::logln!(
                            "[discovery] debug: decode failed len={} from {}",
                            len,
                            src
                        );
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(100));
                }
                Err(e) => {
                    crate::logln!("[discovery] warn: recv failed: {e}");
                    thread::sleep(Duration::from_millis(200));
                }
            }
        }
    });
}

fn build_discovery_packet(config: &DiscoveryConfig, seq: u64) -> Vec<u8> {
    let codec = protocol::codec_from_env();
    let msg = Message::Discovery(protocol::DiscoveryPayload {
        device_id: config.device_id.clone(),
        device_name: config.device_name.clone(),
        platform: "windows".to_string(),
        version: "0.1.0".to_string(),
        pair_code_hash: read_hash(&config.pair_code_hash),
        capabilities: config.capabilities,
        listen_port: config.listen_port,
        protocol_version: protocol::PROTOCOL_VERSION,
    });

    let env = protocol::wrap_envelope(seq, now_ms(), &msg, codec);
    protocol::encode_envelope(codec, &env)
}

fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn jitter_ms(seq: u64) -> u64 {
    // Add small jitter (0-250ms) to avoid synchronized broadcasts.
    (now_ms() ^ seq) % 250
}

fn read_hash(shared: &Arc<RwLock<String>>) -> String {
    shared.read().map(|v| v.clone()).unwrap_or_default()
}
