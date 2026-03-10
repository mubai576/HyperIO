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

    let _discovery = net::discovery::start(net::discovery::DiscoveryConfig {
        device_id: config.device_id.clone(),
        device_name: config.device_name.clone(),
        pair_code_hash: config.pair_code_hash.clone(),
        listen_port: config.listen_port,
        capabilities: net::CAP_INPUT | net::CAP_CLIPBOARD | net::CAP_FILE | net::CAP_STREAM,
    });

    println!("[daemon] running (stub)");
}
