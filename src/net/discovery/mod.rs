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
    println!(
        "[discovery] start device={} name={} port={} caps=0x{:x}",
        config.device_id, config.device_name, config.listen_port, config.capabilities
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
