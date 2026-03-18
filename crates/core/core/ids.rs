use std::time::{SystemTime, UNIX_EPOCH};

pub fn new_device_id() -> String {
    let mac = mac_address::get_mac_address()
        .ok()
        .flatten()
        .map(|m| m.to_string().to_uppercase())
        .unwrap_or_else(|| "00:00:00:00:00:00".to_string());
    let suffix = random_byte();
    let base = format!("{mac}:{suffix:02X}");
    let prefix = std::env::var("HYPERIO_DEVICE_ID_PREFIX")
        .unwrap_or_default()
        .trim()
        .to_string();
    if prefix.is_empty() {
        base
    } else {
        format!("{prefix}-{base}")
    }
}

pub fn device_name() -> String {
    #[cfg(windows)]
    {
        if let Ok(name) = std::env::var("COMPUTERNAME") {
            if !name.trim().is_empty() {
                return name;
            }
        }
    }
    #[cfg(not(windows))]
    {
        if let Ok(name) = std::env::var("HOSTNAME") {
            if !name.trim().is_empty() {
                return name;
            }
        }
    }
    "HyperIO-PC".to_string()
}

fn random_byte() -> u8 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    (nanos & 0xFF) as u8
}
