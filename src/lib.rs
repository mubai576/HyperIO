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
    println!("[daemon] starting on port {}", config.listen_port);

    let pair_code_hash = core::crypto::shared_string(config.pair_code_hash.clone());

    let mut discovery = net::discovery::start(net::discovery::DiscoveryConfig {
        device_id: config.device_id.clone(),
        device_name: config.device_name.clone(),
        pair_code_hash: pair_code_hash.clone(),
        listen_port: config.listen_port,
        capabilities: net::CAP_INPUT | net::CAP_CLIPBOARD | net::CAP_FILE | net::CAP_STREAM,
        discovery_port: config.discovery_port,
        discovery_interval_secs: config.discovery_interval_secs,
    });

    println!("[daemon] running (stub)");
    spawn_pair_code_console(pair_code_hash);
    loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
        if false {
            discovery.stop();
            break;
        }
    }
}

fn spawn_pair_code_console(pair_code_hash: core::crypto::SharedString) {
    std::thread::spawn(move || {
        use std::io::{self, BufRead};

        println!("[daemon] enter 'code 123456' to update pair code, 'code' to clear");
        let stdin = io::stdin();
        for line in stdin.lock().lines().flatten() {
            let line = line.trim();
            if let Some(code) = line.strip_prefix("code") {
                let code = code.trim();
                if core::crypto::update_pair_code_hash(&pair_code_hash, code) {
                    if code.is_empty() {
                        println!("[daemon] pair code cleared");
                    } else {
                        println!("[daemon] pair code updated");
                    }
                } else {
                    println!("[daemon] invalid pair code, expected 6 digits");
                }
            }
        }
    });
}
