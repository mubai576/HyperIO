#[derive(Clone, Debug)]
pub struct Config {
    pub device_id: String,
    pub device_name: String,
    pub listen_port: u16,
    pub pair_code_hash: String,
}

impl Config {
    pub fn load() -> Self {
        Self {
            device_id: super::ids::new_device_id(),
            device_name: "HyperIO-PC".to_string(),
            listen_port: 38601,
            pair_code_hash: "".to_string(),
        }
    }
}
