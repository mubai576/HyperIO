#[derive(Clone, Debug)]
pub struct Config {
    pub device_id: String,
    pub device_name: String,
    pub listen_port: u16,
    pub pair_code_hash: String,
    pub discovery_port: u16,
    pub discovery_interval_secs: u64,
}

impl Config {
    pub fn load_with_device_id_and_name(device_id: String, device_name: String) -> Self {
        let pair_code = std::env::var("HYPERIO_PAIR_CODE").unwrap_or_default();
        let pair_code_hash = if super::crypto::is_valid_pair_code(&pair_code) {
            super::crypto::sha256_hex(&pair_code)
        } else {
            if !pair_code.is_empty() {
                crate::logln!("[config] warn: invalid HYPERIO_PAIR_CODE, expected 6 digits");
            }
            String::new()
        };

        Self {
            device_id,
            device_name,
            listen_port: 38601,
            pair_code_hash,
            discovery_port: 38600,
            discovery_interval_secs: 2,
        }
    }
}
