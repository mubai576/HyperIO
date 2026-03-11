pub mod core;
pub mod net;
pub mod input;
pub mod clipboard;
pub mod fs;
pub mod stream;
pub mod ui;
pub mod metrics;
pub mod storage;

pub fn run_daemon() {
    let config = core::Config::load();
    crate::logln!("[daemon] starting on port {}", config.listen_port);

    let pair_code_hash = core::crypto::shared_string(config.pair_code_hash.clone());
    let sessions = std::sync::Arc::new(net::session::SessionManager::new(
        config.device_id.clone(),
        config.device_name.clone(),
        net::CAP_INPUT | net::CAP_CLIPBOARD | net::CAP_FILE | net::CAP_STREAM,
    ));

    let mut discovery = net::discovery::start(net::discovery::DiscoveryConfig {
        device_id: config.device_id.clone(),
        device_name: config.device_name.clone(),
        pair_code_hash: pair_code_hash.clone(),
        listen_port: config.listen_port,
        capabilities: net::CAP_INPUT | net::CAP_CLIPBOARD | net::CAP_FILE | net::CAP_STREAM,
        discovery_port: config.discovery_port,
        discovery_interval_secs: config.discovery_interval_secs,
        sessions: sessions.clone(),
    });

    crate::logln!("[daemon] running (stub)");
    spawn_command_console(pair_code_hash, sessions);
    loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
        if false {
            discovery.stop();
            break;
        }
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
        }
    });
}
